use super::paths;
use std::{
    fs,
    io::{self, ErrorKind},
    path::Path,
};

pub(super) fn plain_metadata(path: &Path) -> io::Result<fs::Metadata> {
    let metadata = fs::symlink_metadata(path)?;
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const REPARSE_POINT: u32 = 0x400;
        if metadata.file_attributes() & REPARSE_POINT != 0 {
            return Err(io::Error::other("此操作不支持链接或特殊文件"));
        }
    }
    if metadata.is_file() || metadata.is_dir() {
        Ok(metadata)
    } else {
        Err(io::Error::other("此操作不支持链接或特殊文件"))
    }
}

pub(super) fn paste(source: &Path, directory: &Path, cut: bool) -> io::Result<()> {
    let name = source.file_name().ok_or(ErrorKind::InvalidInput)?;
    let source_parent = fs::canonicalize(source.parent().ok_or(ErrorKind::InvalidInput)?)?;
    let source = source_parent.join(name);
    let metadata = plain_metadata(&source)?;
    let directory = fs::canonicalize(directory)?;
    let destination = directory.join(name);
    if cut && directory == source_parent {
        return Ok(());
    }
    if metadata.is_dir() && directory.starts_with(fs::canonicalize(&source)?) {
        return Err(io::Error::other("无法将文件夹粘贴到自身或其子文件夹"));
    }
    if cut {
        match paths::rename_without_replacing(&source, &destination) {
            Ok(()) => return Ok(()),
            Err(error) if error.kind() == ErrorKind::CrossesDevices => {}
            Err(error) => return Err(error),
        }
        move_across_devices(&source, &source_parent, &directory, &destination)
    } else {
        copy_into(&source, &directory, &destination)
    }
}

fn copy_into(source: &Path, directory: &Path, destination: &Path) -> io::Result<()> {
    if destination.symlink_metadata().is_ok() {
        return Err(ErrorKind::AlreadyExists.into());
    }
    let temp = tempfile::Builder::new()
        .prefix(".assistant-copy-")
        .tempdir_in(directory)?;
    let staged = temp.path().join("item");
    copy_tree(source, &staged)?;
    paths::rename_without_replacing(&staged, destination)
}

fn copy_tree(source: &Path, destination: &Path) -> io::Result<()> {
    if plain_metadata(source)?.is_dir() {
        fs::create_dir(destination)?;
        for entry in fs::read_dir(source)? {
            let entry = entry?;
            copy_tree(&entry.path(), &destination.join(entry.file_name()))?;
        }
    } else {
        fs::copy(source, destination)?;
    }
    Ok(())
}

fn move_across_devices(
    source: &Path,
    source_parent: &Path,
    directory: &Path,
    destination: &Path,
) -> io::Result<()> {
    // Hold the original on its own volume until the copy is committed at the destination.
    let temp = tempfile::Builder::new()
        .prefix(".assistant-move-")
        .tempdir_in(source_parent)?;
    let held = temp
        .path()
        .join(source.file_name().ok_or(ErrorKind::InvalidInput)?);
    paths::rename_without_replacing(source, &held)?;
    if let Err(error) = copy_into(&held, directory, destination) {
        if paths::rename_without_replacing(&held, source).is_err() {
            let recovery = temp
                .keep()
                .join(held.file_name().ok_or(ErrorKind::InvalidInput)?);
            return Err(io::Error::other(format!(
                "{error} ({})",
                paths::display(&recovery)
            )));
        }
        return Err(error);
    }
    Ok(())
}
