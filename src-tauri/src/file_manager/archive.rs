use super::archive_progress::Progress;
use super::{paths, transfer};
use std::{
    fs::{self, File},
    io::{self, BufReader, BufWriter, ErrorKind},
    path::{Path, PathBuf},
};
use zip::{write::SimpleFileOptions, CompressionMethod, ZipArchive, ZipWriter};

pub(super) fn compress(source: &Path, progress: &mut Progress) -> io::Result<()> {
    let parent = fs::canonicalize(source.parent().ok_or(ErrorKind::InvalidInput)?)?;
    let name = source
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or(ErrorKind::InvalidInput)?;
    let destination = parent.join(format!("{name}.zip"));
    let input = parent.join(name);
    let (bytes, entries) = measure(&input)?;
    progress.start(bytes, entries);
    let temp = tempfile::Builder::new()
        .prefix(".assistant-zip-")
        .tempfile_in(&parent)?;
    let mut zip = ZipWriter::new(BufWriter::new(temp.reopen()?));
    add_entry(&mut zip, &input, name, progress)?;
    zip.finish()?.into_inner()?.sync_all()?;
    temp.persist_noclobber(destination)?;
    progress.send(true);
    Ok(())
}

fn measure(source: &Path) -> io::Result<(u64, u64)> {
    let metadata = transfer::plain_metadata(source)?;
    if !metadata.is_dir() {
        return Ok((metadata.len(), 1));
    }
    let (mut bytes, mut entries) = (0u64, 1u64);
    for child in fs::read_dir(source)? {
        let (child_bytes, child_entries) = measure(&child?.path())?;
        bytes = bytes.saturating_add(child_bytes);
        entries = entries.saturating_add(child_entries);
    }
    Ok((bytes, entries))
}

fn add_entry(
    zip: &mut ZipWriter<BufWriter<File>>,
    source: &Path,
    name: &str,
    progress: &mut Progress,
) -> io::Result<()> {
    let metadata = transfer::plain_metadata(source)?;
    progress.entry(name);
    if metadata.is_dir() {
        zip.add_directory(format!("{name}/"), SimpleFileOptions::default())?;
        for child in fs::read_dir(source)? {
            let child = child?;
            let child_name = child.file_name();
            let child_name = child_name.to_str().ok_or(ErrorKind::InvalidInput)?;
            add_entry(
                zip,
                &child.path(),
                &format!("{name}/{child_name}"),
                progress,
            )?;
        }
    } else {
        let options = SimpleFileOptions::default()
            .compression_method(CompressionMethod::Deflated)
            .large_file(metadata.len() >= u64::from(u32::MAX));
        zip.start_file(name, options)?;
        progress.copy(&mut File::open(source)?, zip)?;
    }
    progress.advance();
    Ok(())
}

pub(super) fn extract(source: &Path, progress: &mut Progress) -> io::Result<()> {
    let parent = fs::canonicalize(source.parent().ok_or(ErrorKind::InvalidInput)?)?;
    let stem = source
        .file_stem()
        .and_then(|name| name.to_str())
        .ok_or(ErrorKind::InvalidInput)?;
    let destination = parent.join(paths::name(stem).map_err(io::Error::other)?);
    let temp = tempfile::Builder::new()
        .prefix(".assistant-unzip-")
        .tempdir_in(parent)?;
    let output = temp.path().join("files");
    fs::create_dir(&output)?;
    let mut zip = ZipArchive::new(BufReader::new(File::open(source)?))?;
    let mut total_bytes = 0u64;
    for index in 0..zip.len() {
        let entry = zip.by_index_raw(index)?;
        if !entry.is_dir() {
            total_bytes = total_bytes.saturating_add(entry.size());
        }
    }
    progress.start(total_bytes, zip.len() as u64);
    for index in 0..zip.len() {
        let mut entry = zip.by_index(index)?;
        let name = entry.name()?;
        progress.entry(&name);
        let path = output.join(relative_name(&name)?);
        if entry.is_symlink() {
            return Err(io::Error::other("此操作不支持链接或特殊文件"));
        }
        if entry.is_dir() {
            fs::create_dir_all(path)?;
        } else {
            fs::create_dir_all(path.parent().ok_or(ErrorKind::InvalidInput)?)?;
            progress.copy(&mut entry, &mut File::create_new(path)?)?;
        }
        progress.advance();
    }
    paths::rename_without_replacing(&output, &destination)?;
    progress.send(true);
    Ok(())
}

fn relative_name(name: &str) -> io::Result<PathBuf> {
    let mut path = PathBuf::new();
    for part in name.strip_suffix('/').unwrap_or(name).split('/') {
        if part.contains('\\') {
            return Err(io::Error::other("ZIP 包含无效的路径"));
        }
        path.push(paths::name(part).map_err(|_| io::Error::other("ZIP 包含无效的路径"))?);
    }
    Ok(path)
}
