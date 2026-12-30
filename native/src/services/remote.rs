//! SFTP v3 over the installed OpenSSH subsystem. Filenames are length-prefixed data.
use anyhow::{Context, Result, bail, ensure};
use std::{
    io::{Read, Write},
    path::PathBuf,
    process::Stdio,
    sync::atomic::{AtomicBool, AtomicU64, Ordering},
    time::Duration,
};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
pub struct Entry {
    pub name: String,
    pub dir: bool,
    pub size: u64,
}
pub enum Job {
    List,
    Download(String, PathBuf),
    Upload(PathBuf),
    Rename(String, String),
    Remove(String),
    Mkdir(String),
}
const BLOCK: u32 = 32768;
#[derive(Default)]
pub struct Progress {
    cancelled: AtomicBool,
    stop: tokio::sync::Notify,
    done: AtomicU64,
    total: AtomicU64,
    upload: bool,
}
impl Progress {
    pub fn new(upload: bool, total: u64) -> Self {
        Self {
            upload,
            total: AtomicU64::new(total),
            ..Self::default()
        }
    }
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Release);
        self.stop.notify_one();
    }
    pub fn cancelling(&self) -> bool {
        self.cancelled.load(Ordering::Acquire)
    }
    pub fn bytes(&self) -> (u64, u64) {
        (
            self.done.load(Ordering::Relaxed),
            self.total.load(Ordering::Relaxed),
        )
    }
    pub fn direction(&self) -> &'static str {
        if self.upload { "上传" } else { "下载" }
    }
    fn check(&self) -> Result<()> {
        if self.cancelling() {
            if self.upload {
                bail!("上传已取消，请刷新目录检查远端是否留有未完成的文件")
            }
            bail!("下载已取消")
        }
        Ok(())
    }
}
fn valid(name: &str) -> bool {
    !name.is_empty()
        && !matches!(name, "." | "..")
        && !name.contains(['/', '\\', ':'])
        && !name.chars().any(char::is_control)
}
fn string(data: &[u8]) -> Vec<u8> {
    [(data.len() as u32).to_be_bytes().as_slice(), data].concat()
}
fn take<'a>(p: &mut &'a [u8], n: usize) -> Result<&'a [u8]> {
    let (head, tail) = p.split_at_checked(n).context("远端响应不完整")?;
    *p = tail;
    Ok(head)
}
fn number(p: &mut &[u8]) -> Result<u32> {
    Ok(u32::from_be_bytes(take(p, 4)?.try_into()?))
}
fn field<'a>(p: &mut &'a [u8]) -> Result<&'a [u8]> {
    let n = number(p)?;
    take(p, n as usize)
}
fn parse_names(mut data: &[u8], out: &mut Vec<Entry>) -> Result<()> {
    let count = number(&mut data)?;
    ensure!(count > 0 && count <= 10000, "远端目录记录异常");
    for _ in 0..count {
        let name = field(&mut data)?;
        field(&mut data)?;
        let flags = number(&mut data)?;
        let size = if flags & 1 != 0 {
            u64::from_be_bytes(take(&mut data, 8)?.try_into()?)
        } else {
            0
        };
        if flags & 2 != 0 {
            take(&mut data, 8)?;
        }
        let kind = if flags & 4 != 0 {
            number(&mut data)? & 0o170000
        } else {
            0
        };
        if flags & 8 != 0 {
            take(&mut data, 8)?;
        }
        if flags & 0x80000000 != 0 {
            for _ in 0..number(&mut data)? {
                field(&mut data)?;
                field(&mut data)?;
            }
        }
        if let Ok(name) = std::str::from_utf8(name)
            && valid(name)
            && matches!(kind, 0o040000 | 0o100000)
        {
            out.push(Entry {
                name: name.into(),
                dir: kind == 0o040000,
                size,
            });
        }
    }
    Ok(())
}
struct Sftp<R, W> {
    rx: R,
    tx: W,
    id: u32,
}
impl<R: AsyncRead + Unpin, W: AsyncWrite + Unpin> Sftp<R, W> {
    async fn frame(&mut self, data: &[u8]) -> Result<Vec<u8>> {
        self.tx.write_u32(data.len() as u32).await?;
        self.tx.write_all(data).await?;
        self.tx.flush().await?;
        let len = self
            .rx
            .read_u32()
            .await
            .context("SSH 连接中断，请检查主机信任和密钥")?;
        ensure!((5..=1024 * 1024).contains(&len), "远端数据长度异常");
        let mut buf = vec![0; len as usize];
        self.rx.read_exact(&mut buf).await?;
        Ok(buf)
    }
    async fn call(&mut self, kind: u8, body: &[u8], expected: u8) -> Result<Option<Vec<u8>>> {
        self.id += 1;
        let raw = self
            .frame(&[&[kind][..], &self.id.to_be_bytes(), body].concat())
            .await?;
        let mut data = &raw[1..];
        ensure!(number(&mut data)? == self.id, "响应序号不匹配");
        if raw[0] == 101 {
            match number(&mut data)? {
                0 if expected == 101 => return Ok(Some(vec![])),
                1 if matches!(kind, 5 | 12) => return Ok(None),
                2 => bail!("远端文件不存在"),
                3 => bail!("远端拒绝访问"),
                code => bail!("SFTP 操作失败（{code}），请核对权限及目标是否已存在"),
            }
        }
        ensure!(raw[0] == expected, "SFTP 响应类型错误");
        Ok(Some(data.into()))
    }
    async fn handle(&mut self, kind: u8, body: &[u8]) -> Result<Vec<u8>> {
        let data = self.call(kind, body, 102).await?.context("未获取句柄")?;
        Ok(string(field(&mut data.as_slice())?))
    }
    async fn run(&mut self, path: &str, job: Job, progress: &Progress) -> Result<Vec<Entry>> {
        progress.check()?;
        tokio::select! {
            biased;
            _ = progress.stop.notified() => {progress.check()?; bail!("传输中断")},
            result = self.transfer(path,job,progress) => result,
        }
    }
    async fn transfer(&mut self, path: &str, job: Job, progress: &Progress) -> Result<Vec<Entry>> {
        let ver = self.frame(&[1, 0, 0, 0, 3]).await?;
        ensure!(ver.starts_with(&[2, 0, 0, 0, 3]), "需要 SFTP v3");
        let mut rows = vec![];
        let handle = match job {
            Job::Rename(from, to) => {
                ensure!(valid(&from) && valid(&to) && from != to, "无效的远端名称");
                let mut body = string(format!("{path}/{from}").as_bytes());
                body.extend(string(format!("{path}/{to}").as_bytes()));
                self.call(18, &body, 101).await?;
                return Ok(rows);
            }
            Job::Remove(name) => {
                ensure!(valid(&name), "无效的远端名称");
                self.call(13, &string(format!("{path}/{name}").as_bytes()), 101)
                    .await?;
                return Ok(rows);
            }
            Job::Mkdir(name) => {
                ensure!(valid(&name), "无效的远端名称");
                let mut body = string(format!("{path}/{name}").as_bytes());
                body.extend([0; 4]);
                self.call(14, &body, 101).await?;
                return Ok(rows);
            }
            Job::List => {
                let h = self.handle(11, &string(path.as_bytes())).await?;
                let mut packets = 0;
                while let Some(data) = self.call(12, &h, 104).await? {
                    parse_names(&data, &mut rows)?;
                    packets += 1;
                    ensure!(rows.len() <= 10000 && packets <= 10000, "目录超过 10000 项");
                }
                rows.sort_by_cached_key(|e| (!e.dir, e.name.to_lowercase()));
                h
            }
            Job::Download(name, target) => {
                ensure!(
                    valid(&name) && !target.try_exists()?,
                    "文件名无效或目标已存在"
                );
                let mut tmp =
                    tempfile::NamedTempFile::new_in(target.parent().context("缺少保存目录")?)?;
                let mut body = string(format!("{path}/{name}").as_bytes());
                body.extend([0, 0, 0, 1, 0, 0, 0, 0]);
                let h = self.handle(3, &body).await?;
                let mut offset = 0u64;
                while let Some(data) = self
                    .call(
                        5,
                        &[&h[..], &offset.to_be_bytes(), &BLOCK.to_be_bytes()].concat(),
                        103,
                    )
                    .await?
                {
                    let bytes = field(&mut data.as_slice())?;
                    ensure!(
                        !bytes.is_empty() && bytes.len() <= BLOCK as usize,
                        "无效数据块"
                    );
                    tmp.write_all(bytes)?;
                    offset += bytes.len() as u64;
                    progress.done.store(offset, Ordering::Relaxed);
                    progress.check()?;
                }
                self.call(4, &h, 101).await?;
                tmp.as_file().sync_all()?;
                progress.check()?;
                tmp.persist_noclobber(target)?;
                return Ok(rows);
            }
            Job::Upload(source) => {
                let name = source
                    .file_name()
                    .and_then(|n| n.to_str())
                    .context("文件名无效")?;
                ensure!(
                    valid(name) && source.is_file() && !source.is_symlink(),
                    "请选择普通文件"
                );
                let mut file = std::fs::File::open(&source)?;
                progress
                    .total
                    .store(file.metadata()?.len(), Ordering::Relaxed);
                let mut body = string(format!("{path}/{name}").as_bytes());
                // WRITE | CREAT | EXCL. Never truncate an existing destination.
                body.extend([0, 0, 0, 42, 0, 0, 0, 0]);
                let h = self.handle(3, &body).await?;
                let mut offset = 0u64;
                let mut buf = [0u8; BLOCK as usize];
                loop {
                    progress.check()?;
                    let n = file.read(&mut buf)?;
                    if n == 0 {
                        break;
                    }
                    let body = [&h[..], &offset.to_be_bytes(), &string(&buf[..n])].concat();
                    self.call(6, &body, 101).await?;
                    offset += n as u64;
                    progress.done.store(offset, Ordering::Relaxed);
                }
                h
            }
        };
        self.call(4, &handle, 101).await?;
        Ok(rows)
    }
}

pub fn execute(host: &str, path: &str, job: Job, progress: &Progress) -> Result<Vec<Entry>> {
    progress.check()?;
    let (args, host) = super::shell::remote_args(host, false)?;
    ensure!(
        path == "."
            || path
                .strip_prefix("./")
                .is_some_and(|p| p.split('/').all(valid)),
        "目录无效"
    );
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?
        .block_on(async {
            let mut cmd = tokio::process::Command::new("ssh.exe");
            #[cfg(windows)]
            cmd.creation_flags(0x08000000);
            let mut child = cmd
                .args(args)
                .args(["-T", "-s", host, "sftp"])
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .kill_on_drop(true)
                .spawn()?;
            let mut s = Sftp {
                tx: child.stdin.take().unwrap(),
                rx: child.stdout.take().unwrap(),
                id: 0,
            };
            let result =
                tokio::time::timeout(Duration::from_secs(300), s.run(path, job, progress)).await;
            drop(s);
            let _ = child.kill().await;
            result.context("SFTP 操作超时")?
        })
}
#[cfg(test)]
mod tests {
    use super::*;
    fn packet(kind: u8, id: u32, bytes: &[u8]) -> Vec<u8> {
        string(&[&[kind][..], &id.to_be_bytes(), bytes].concat())
    }
    #[tokio::test]
    async fn round_trip() -> Result<()> {
        let root = tempfile::tempdir()?;
        let target = root.path().join("copy.txt");
        let base = [packet(2, 3, &[]), packet(102, 1, &string(b"H"))].concat();
        let eof = packet(101, 3, &1u32.to_be_bytes());
        let end = packet(101, 4, &0u32.to_be_bytes());
        let input = [base.clone(), packet(103, 2, &string(b"text")), eof, end].concat();
        let mut client = Sftp {
            rx: input.as_slice(),
            tx: Vec::new(),
            id: 0,
        };
        let download = Progress::new(false, 4);
        client
            .run(
                ".",
                Job::Download("test.txt".into(), target.clone()),
                &download,
            )
            .await?;
        assert_eq!(download.bytes(), (4, 4));
        assert_eq!(std::fs::read(&target)?, b"text");
        let input = [base, packet(101, 2, &[0; 4]), packet(101, 3, &[0; 4])].concat();
        let mut client = Sftp {
            rx: input.as_slice(),
            tx: Vec::new(),
            id: 0,
        };
        let upload = Progress::new(true, 0);
        client.run(".", Job::Upload(target), &upload).await?;
        assert_eq!(upload.bytes(), (4, 4));
        assert!(client.tx.windows(8).any(|p| p == [0, 0, 0, 42, 0, 0, 0, 0]));
        assert!(client.tx.windows(4).any(|p| p == b"text"));
        Ok(())
    }
    #[tokio::test]
    async fn cancel_stalled_transfer() -> Result<()> {
        let root = tempfile::tempdir()?;
        let target = root.path().join("copy.txt");
        for upload in [false, true] {
            let (mut server, rx) = tokio::io::duplex(256);
            let job = if upload {
                std::fs::write(&target, b"text")?;
                Job::Upload(target.clone())
            } else {
                Job::Download("file.txt".into(), target.clone())
            };
            let reply = if upload {
                packet(101, 2, &[0; 4])
            } else {
                packet(103, 2, &string(b"text"))
            };
            server
                .write_all(&[packet(2, 3, &[]), packet(102, 1, &string(b"H")), reply].concat())
                .await?;
            let mut client = Sftp {
                rx,
                tx: Vec::new(),
                id: 0,
            };
            let progress = Progress::new(upload, 8);
            let stop = async {
                while progress.bytes().0 != 4 {
                    tokio::task::yield_now().await
                }
                progress.cancel();
            };
            let (result, _) = tokio::time::timeout(Duration::from_secs(2), async {
                tokio::join!(client.run(".", job, &progress), stop)
            })
            .await?;
            assert!(result.err().unwrap().to_string().contains("已取消"));
            if upload {
                assert_eq!(std::fs::read(&target)?, b"text");
            } else {
                assert_eq!(std::fs::read_dir(root.path())?.count(), 0);
            }
        }
        Ok(())
    }
    #[tokio::test]
    async fn mutations() -> Result<()> {
        for (job, op) in [
            (Job::Rename("a".into(), "b".into()), 18),
            (Job::Remove("a".into()), 13),
            (Job::Mkdir("a".into()), 14),
        ] {
            let input = [packet(2, 3, &[]), packet(101, 1, &[0; 4])].concat();
            let mut c = Sftp {
                rx: input.as_slice(),
                tx: Vec::new(),
                id: 0,
            };
            c.run("./dir", job, &Progress::default()).await?;
            assert_eq!(c.tx[13], op);
            assert!(c.tx.windows(7).any(|s| s == b"./dir/a"));
        }
        for job in [
            Job::Rename("a".into(), "../b".into()),
            Job::Remove("..".into()),
            Job::Mkdir("".into()),
        ] {
            let input = packet(2, 3, &[]);
            let mut c = Sftp {
                rx: input.as_slice(),
                tx: Vec::new(),
                id: 0,
            };
            assert!(c.run(".", job, &Progress::default()).await.is_err());
            assert_eq!(c.tx.len(), 9);
        }
        Ok(())
    }
    #[test]
    fn directory_payload() -> Result<()> {
        let mut rows = vec![];
        let data = [
            1u32.to_be_bytes().to_vec(),
            string("文档".as_bytes()),
            string(b""),
            4u32.to_be_bytes().to_vec(),
            0o040755u32.to_be_bytes().to_vec(),
        ]
        .concat();
        parse_names(&data, &mut rows)?;
        assert!(rows[0].dir);
        assert!(parse_names(&data[..9], &mut rows).is_err());
        for bad in ["..", "a/b", "C:\\x", "a\nb"] {
            assert!(!valid(bad))
        }
        Ok(())
    }
}
