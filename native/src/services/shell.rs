use anyhow::{Result, ensure};
use portable_pty::{CommandBuilder, PtySize, native_pty_system};
use std::{
    io::{Read, Write},
    path::PathBuf,
    sync::mpsc,
    time::Duration,
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Cmd,
    PowerShell,
    Ssh,
    Sftp,
}
impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Self::Ssh => "SSH",
            Self::Sftp => "SFTP",
            Self::Cmd => "CMD",
            Self::PowerShell => "PowerShell",
        }
    }
    fn command(self) -> CommandBuilder {
        let mut cmd = CommandBuilder::new(match self {
            Self::Ssh => "ssh.exe",
            Self::Sftp => "sftp.exe",
            Self::Cmd => "cmd.exe",
            Self::PowerShell => "powershell.exe",
        });
        match self {
            // Only fill gaps in the local CMD session. Never shadow installed
            // programs or rewrite input sent to a child program.
            Self::Cmd => {
                cmd.args(["/D","/K"]);
                for (index,(name,alias)) in [
                    ("ls","ls=dir"),("pwd","pwd=cd"),("clear","clear=cls"),("cat","cat=type"),
                ].into_iter().enumerate(){
                    if index>0 {cmd.arg("&");}
                    cmd.args([r"%SystemRoot%\System32\where.exe",name,">nul","2>nul","||",r"%SystemRoot%\System32\doskey.exe",alias,"$*"]);
                }
            }
            Self::PowerShell => cmd.args(["-NoLogo", "-NoProfile"]),
            Self::Ssh | Self::Sftp => {}
        }
        cmd
    }
}

pub enum Input {
    Write(Vec<u8>),
    Resize(u16, u16),
}
impl From<Vec<u8>> for Input {
    fn from(bytes: Vec<u8>) -> Self {
        Self::Write(bytes)
    }
}

pub enum Event {
    Output(Vec<u8>),
    End(String),
}
pub struct Replies(mpsc::SyncSender<Input>);
impl vt100::Callbacks for Replies {
    fn unhandled_csi(
        &mut self,
        screen: &mut vt100::Screen,
        i1: Option<u8>,
        i2: Option<u8>,
        params: &[&[u16]],
        c: char,
    ) {
        // ConPTY with INHERIT_CURSOR waits for a cursor position report.
        if i1.is_none() && i2.is_none() && c == 'n' && params == [&[6u16][..]] {
            let (row, col) = screen.cursor_position();
            let _ = self
                .0
                .try_send(format!("\x1b[{};{}R", row + 1, col + 1).into_bytes().into());
        }
    }
}
pub fn parser(input: &mpsc::SyncSender<Input>, scrollback: usize) -> vt100::Parser<Replies> {
    vt100::Parser::new_with_callbacks(ROWS, COLS, scrollback, Replies(input.clone()))
}
pub struct Pipe {
    pub input: mpsc::SyncSender<Input>,
    pub output: async_channel::Receiver<Event>,
}
pub const ROWS: u16 = 26;
pub const COLS: u16 = 94;

fn valid_remote(target: &str) -> bool {
    !target.is_empty()
        && target.len() <= 255
        && !target.starts_with('-')
        && target
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"@._-".contains(&c))
        && target.split('@').count() <= 2
        && target
            .split('@')
            .all(|p| !p.is_empty() && !p.starts_with('-'))
}
// The target is data, never an SSH option, command or URI. Keep the optional
// port separate so SSH and both SFTP paths use the same known_hosts entry.
pub(crate) fn remote_args(target: &str, interactive: bool) -> Result<(Vec<String>, &str)> {
    let (host, port) = match target.rsplit_once(':') {
        Some((host, raw)) => {
            ensure!(
                !raw.is_empty() && raw.bytes().all(|b| b.is_ascii_digit()),
                "端口无效"
            );
            let port = raw
                .parse::<u16>()
                .ok()
                .filter(|p| *p > 0)
                .ok_or_else(|| anyhow::anyhow!("端口范围为 1 到 65535"))?;
            (host, Some(port))
        }
        None => (target, None),
    };
    ensure!(
        valid_remote(host),
        "请输入 SSH 别名或 user@host，可附加 :端口"
    );
    let mut args = [
        if interactive {
            "-oBatchMode=no"
        } else {
            "-oBatchMode=yes"
        },
        if interactive {
            "-oStrictHostKeyChecking=ask"
        } else {
            "-oStrictHostKeyChecking=yes"
        },
        "-oFingerprintHash=sha256",
        "-oVerifyHostKeyDNS=no",
        "-oUpdateHostKeys=no",
        "-oCheckHostIP=no",
        "-oForwardAgent=no",
        "-oClearAllForwardings=yes",
        "-oControlPath=none",
        "-oConnectTimeout=12",
    ]
    .map(String::from)
    .to_vec();
    if let Some(port) = port {
        args.push(format!("-oPort={port}"));
    }
    Ok((args, host))
}
pub fn start(kind: Kind, dir: PathBuf, remote: String) -> Result<Pipe> {
    if matches!(kind, Kind::Ssh | Kind::Sftp) {
        remote_args(&remote, true)?;
    }
    let (input, rx) = mpsc::sync_channel(32);
    let (tx, output) = async_channel::bounded(64);
    std::thread::Builder::new()
        .name("local-pty".into())
        .spawn(move || {
            let result = run(kind, dir, remote, rx, &tx);
            let message = match result {
                Ok(s) => s,
                Err(e) => format!("{} 启动或连接失败 · {e}", kind.name()),
            };
            let _ = tx.send_blocking(Event::End(message));
        })?;
    Ok(Pipe { input, output })
}

fn run(
    kind: Kind,
    dir: PathBuf,
    remote: String,
    rx: mpsc::Receiver<Input>,
    tx: &async_channel::Sender<Event>,
) -> Result<String> {
    ensure!(dir.is_dir(), "工作目录不可用");
    let pair = native_pty_system().openpty(PtySize {
        rows: ROWS,
        cols: COLS,
        pixel_width: 0,
        pixel_height: 0,
    })?;
    let mut cmd = kind.command();
    if matches!(kind, Kind::Ssh | Kind::Sftp) {
        let (args, host) = remote_args(&remote, true)?;
        cmd.args(args);
        cmd.arg(host);
        cmd.env("SSH_ASKPASS_REQUIRE", "never");
    }
    cmd.cwd(dir);
    cmd.env("TERM", "xterm-256color");
    let mut reader = pair.master.try_clone_reader()?;
    let mut writer = pair.master.take_writer()?;
    let mut child = pair.slave.spawn_command(cmd)?;
    drop(pair.slave);
    let out = tx.clone();
    let read = std::thread::spawn(move || {
        let mut buf = [0; 8192];
        while let Ok(n) = reader.read(&mut buf) {
            if n == 0 || out.send_blocking(Event::Output(buf[..n].to_vec())).is_err() {
                break;
            }
        }
    });
    let status = loop {
        match rx.recv_timeout(Duration::from_millis(40)) {
            Ok(Input::Resize(rows, cols)) => {
                let _ = pair.master.resize(PtySize {
                    rows,
                    cols,
                    pixel_width: 0,
                    pixel_height: 0,
                });
            }
            Ok(Input::Write(bytes)) => {
                if writer
                    .write_all(&bytes)
                    .and_then(|_| writer.flush())
                    .is_err()
                {
                    break None;
                }
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => break None,
            Err(mpsc::RecvTimeoutError::Timeout) => {}
        }
        match child.try_wait() {
            Ok(None) => {}
            Ok(exit) => break exit,
            Err(_) => break None,
        }
    };
    if status.is_none() {
        let _ = child.kill();
        let _ = child.wait();
    }
    drop(writer);
    drop(pair.master);
    let _ = read.join();
    Ok(status.map_or_else(
        || "已关闭".into(),
        |s| format!("已退出 · {}", s.exit_code()),
    ))
}

#[cfg(all(test, windows))]
#[test]
fn cmd_roundtrip() -> Result<()> {
    let now = std::time::Instant::now();
    let pipe = start(Kind::Cmd, std::env::temp_dir(), String::new())?;
    let mut screen = parser(&pipe.input, 3000);
    let mut sent = false;
    while now.elapsed() < Duration::from_secs(12) {
        match pipe.output.try_recv() {
            Ok(Event::Output(bytes)) => {
                screen.process(&bytes);
                let body = screen.screen().contents();
                if !sent && body.contains('>') {
                    eprintln!("CMD prompt {:?}", now.elapsed());
                    pipe.input
                        .send(b"echo native-%COMSPEC%\r".to_vec().into())?;
                    sent = true;
                }
                if body.to_lowercase().contains("native-")
                    && body.to_lowercase().contains("cmd.exe")
                {
                    eprintln!("CMD echo {:?}", now.elapsed());
                    pipe.input.send(b"exit\r".to_vec().into())?;
                    return Ok(());
                }
            }
            Ok(Event::End(e)) => anyhow::bail!("{e}"),
            Err(_) => std::thread::sleep(Duration::from_millis(4)),
        }
    }
    anyhow::bail!(
        "CMD did not respond, sent={sent}, chars={}",
        screen.screen().contents().len()
    )
}

#[test]
fn host_verification_is_interactive_only_in_the_pty() {
    for interactive in [true, false] {
        let (args, host) = remote_args("user@host:2222", interactive).unwrap();
        assert_eq!(host, "user@host");
        let policy = if interactive { "ask" } else { "yes" };
        assert!(args.contains(&format!("-oStrictHostKeyChecking={policy}")));
        for option in [
            "-oPort=2222",
            "-oUpdateHostKeys=no",
            "-oVerifyHostKeyDNS=no",
            "-oFingerprintHash=sha256",
            "-oForwardAgent=no",
            "-oControlPath=none",
        ] {
            assert!(args.iter().any(|a| a == option));
        }
        assert!(args.iter().all(|a| !a.contains("accept-new")));
    }
    for invalid in [
        "a:0",
        "host:65536",
        "host:-p",
        "host:22:3",
        "host -oPort=22",
        "user:password@host",
        "host:1\n",
        "-Ffile",
    ] {
        assert!(remote_args(invalid, true).is_err());
    }
}

#[test]
fn remote_destination_is_one_host() {
    for valid in ["build-host", "dev@192.168.1.10"] {
        assert!(valid_remote(valid))
    }
    for invalid in ["", "-v", "remote -v", "host:22", "a@@b", "@host", "u@-x"] {
        assert!(!valid_remote(invalid))
    }
}
