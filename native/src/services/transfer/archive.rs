use super::*;
use std::{
    fs::{self, File},
    io::{BufReader, BufWriter},
};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

pub fn destination(source: &Path, extract: bool) -> Result<PathBuf> {
    let name = if extract {
        ensure!(
            source
                .extension()
                .is_some_and(|x| x.eq_ignore_ascii_case("zip")),
            "请选择 ZIP 文件"
        );
        source
            .file_stem()
            .and_then(|s| s.to_str())
            .context("名称无效")?
            .to_owned()
    } else {
        format!(
            "{}.zip",
            source
                .file_name()
                .and_then(|s| s.to_str())
                .context("名称无效")?
        )
    };
    rename::validate(std::slice::from_ref(&name))?;
    Ok(source.with_file_name(name))
}

fn stream(
    from: &mut impl Read,
    to: &mut impl Write,
    expected: u64,
    progress: &mut dyn FnMut(u64),
    cancel: &AtomicBool,
) -> Result<()> {
    let mut buf = [0; 65536];
    let mut done = 0u64;
    loop {
        check_cancel(cancel)?;
        let n = from.read(&mut buf)?;
        if n == 0 {
            break;
        }
        done += n as u64;
        ensure!(done <= expected, "文件大小与预期不符");
        to.write_all(&buf[..n])?;
        progress(n as u64);
    }
    ensure!(done == expected, "文件大小与预期不符");
    Ok(())
}

fn compress(
    source: &Path,
    parent: &Path,
    target: &Path,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(u64),
) -> Result<()> {
    let tmp = tempfile::Builder::new()
        .prefix(".assistant-zip-")
        .tempfile_in(parent)?;
    let mut zip = ZipWriter::new(BufWriter::new(tmp.reopen()?));
    let mut todo = vec![(source.to_owned(), String::new())];
    while let Some((path, prefix)) = todo.pop() {
        check_cancel(cancel)?;
        ordinary(&path)?;
        let name = path
            .file_name()
            .and_then(|s| s.to_str())
            .context("名称无效")?;
        let entry = format!("{prefix}{name}");
        if path.is_dir() {
            zip.add_directory(format!("{entry}/"), SimpleFileOptions::default())?;
            for child in fs::read_dir(&path)? {
                check_cancel(cancel)?;
                todo.push((child?.path(), format!("{entry}/")));
            }
        } else {
            let mut file = File::open(path)?;
            let size = file.metadata()?.len();
            zip.start_file(
                entry,
                SimpleFileOptions::default()
                    .compression_method(zip::CompressionMethod::Deflated)
                    .large_file(size >= u32::MAX as u64),
            )?;
            stream(&mut file, &mut zip, size, progress, cancel)?;
        }
    }
    zip.finish()?.into_inner()?.sync_all()?;
    check_cancel(cancel)?;
    tmp.persist_noclobber(target)?;
    Ok(())
}

fn extract(
    source: &Path,
    parent: &Path,
    target: &Path,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(u64),
) -> Result<()> {
    let mut zip = ZipArchive::new(BufReader::new(File::open(source)?))?;
    let tmp = tempfile::Builder::new()
        .prefix(".assistant-unzip-")
        .tempdir_in(parent)?;
    let output = tmp.path().join("files");
    fs::create_dir(&output)?;
    for index in 0..zip.len() {
        check_cancel(cancel)?;
        let mut entry = zip.by_index(index)?;
        ensure!(!entry.is_symlink(), "不支持 ZIP 中的符号链接");
        let mut path = output.clone();
        let name = entry.name()?;
        for part in name.strip_suffix('/').unwrap_or(&name).split('/') {
            rename::validate(&[part.to_string()]).context("ZIP 中包含无效路径")?;
            path.push(part);
        }
        if entry.is_dir() {
            fs::create_dir_all(path)?;
        } else {
            let size = entry.size();
            fs::create_dir_all(path.parent().context("ZIP 路径无效")?)?;
            let mut dest = BufWriter::new(File::create_new(path)?);
            stream(&mut entry, &mut dest, size, progress, cancel)?;
            dest.flush()?;
        }
    }
    check_cancel(cancel)?;
    apply(Operation::Move, &output, target)
}

pub fn measure(source: &Path, unpack: bool, cancel: &AtomicBool) -> Result<u64> {
    check_cancel(cancel)?;
    ordinary(source)?;
    if unpack {
        let zip = ZipArchive::new(BufReader::new(File::open(source)?))?;
        return zip
            .decompressed_size()
            .and_then(|n| u64::try_from(n).ok())
            .context("无法计算 ZIP 大小");
    }
    let mut pending = vec![source.to_owned()];
    let mut bytes = 0u64;
    while let Some(path) = pending.pop() {
        check_cancel(cancel)?;
        ordinary(&path)?;
        let meta = path.symlink_metadata()?;
        if meta.is_dir() {
            for child in path.read_dir()? {
                check_cancel(cancel)?;
                pending.push(child?.path());
            }
        } else {
            bytes = bytes.checked_add(meta.len()).context("文件总大小溢出")?;
        }
    }
    Ok(bytes)
}
#[cfg(test)]
fn run(source: &Path, unpack: bool, cancel: &AtomicBool) -> Result<()> {
    run_with_progress(source, unpack, cancel, &mut |_| {})
}
pub fn run_with_progress(
    source: &Path,
    unpack: bool,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(u64),
) -> Result<()> {
    check_cancel(cancel)?;
    ordinary(source)?;
    let parent = source.parent().context("无效的来源目录")?;
    let target = destination(source, unpack)?;
    ensure!(!target.try_exists()?, "目标已存在 · {}", target.display());
    if unpack {
        extract(source, parent, &target, cancel, progress)
    } else {
        compress(source, parent, &target, cancel, progress)
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    #[test]
    fn progress_and_cancel_midstream() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let path = tmp.path().join("data");
        let size = 150_000;
        fs::write(&path, vec![0u8; size])?;
        let cancel = AtomicBool::new(false);
        assert_eq!(measure(&path, false, &cancel)?, size as u64);
        let mut bytes = 0;
        assert!(
            run_with_progress(&path, false, &cancel, &mut |n| {
                bytes += n;
                cancel.store(true, Ordering::Relaxed)
            })
            .is_err()
        );
        assert!(bytes > 0 && bytes < size as u64);
        assert_eq!(tmp.path().read_dir()?.count(), 1);
        cancel.store(false, Ordering::Relaxed);
        bytes = 0;
        run_with_progress(&path, false, &cancel, &mut |n| bytes += n)?;
        assert_eq!(bytes, size as u64);
        let zip = tmp.path().join("copy.zip");
        fs::rename(path.with_extension("zip"), &zip)?;
        assert_eq!(measure(&zip, true, &cancel)?, bytes);
        run_with_progress(&zip, true, &cancel, &mut |n| bytes -= n)?;
        assert_eq!(bytes, 0);
        Ok(())
    }
    #[test]
    fn zip_roundtrip() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let dir = tmp.path().join("目录");
        fs::create_dir_all(dir.join("空文件夹"))?;
        fs::write(dir.join("内容.txt"), "例子")?;
        let cancel = AtomicBool::new(false);
        run(&dir, false, &cancel)?;
        let archive = dir.with_file_name("目录.zip");
        assert!(run(&dir, false, &cancel).is_err());
        assert!(run(&archive, true, &cancel).is_err());
        let renamed = dir.with_file_name("副本.zip");
        fs::rename(&archive, &renamed)?;
        assert!(run(&renamed, true, &AtomicBool::new(true)).is_err());
        run(&renamed, true, &cancel)?;
        assert!(tmp.path().join("副本/目录/空文件夹").is_dir());
        assert_eq!(
            fs::read_to_string(tmp.path().join("副本/目录/内容.txt"))?,
            "例子"
        );
        Ok(())
    }
    #[test]
    fn reject_escape_and_remove_partial_output() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let path = tmp.path().join("test.zip");
        let mut zip = ZipWriter::new(File::create(&path)?);
        zip.start_file("valid.txt", SimpleFileOptions::default())?;
        zip.start_file("../escape.txt", SimpleFileOptions::default())?;
        drop(zip.finish()?);
        assert!(run(&path, true, &AtomicBool::new(false)).is_err());
        assert_eq!(tmp.path().read_dir()?.count(), 1);
        Ok(())
    }
}
