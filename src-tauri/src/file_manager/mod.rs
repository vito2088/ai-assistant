mod archive;
mod archive_progress;
mod paths;
pub(crate) mod preview;
mod recycle;
#[cfg(windows)]
pub(crate) mod recycle_bin;
pub(crate) mod transfer;
mod volumes;

use serde::Serialize;
use std::fs;
use std::path::PathBuf;
use std::time::UNIX_EPOCH;
use tauri::{AppHandle, Manager};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Entry {
    name: String,
    path: String,
    directory: bool,
    size: Option<u64>,
    modified: Option<u64>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Directory {
    path: String,
    parent: Option<String>,
    entries: Vec<Entry>,
}

async fn filesystem<T: Send + 'static>(
    task: impl FnOnce() -> std::io::Result<T> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(task)
        .await
        .map_err(|error| error.to_string())?
        .map_err(|error| error.to_string())
}

fn read_directory(path: PathBuf) -> std::io::Result<Directory> {
    let path = fs::canonicalize(path)?;
    let mut entries = Vec::new();
    for result in fs::read_dir(&path)? {
        let entry = result?;
        let name = entry.file_name();
        let Some(name) = name.to_str() else { continue };
        let entry_path = entry.path();
        let metadata = fs::metadata(&entry_path).ok();
        let directory = metadata.as_ref().is_some_and(|value| value.is_dir());
        entries.push(Entry {
            name: name.to_owned(),
            path: paths::display(&entry_path),
            directory,
            size: metadata
                .as_ref()
                .filter(|value| value.is_file())
                .map(|value| value.len()),
            modified: metadata
                .and_then(|value| value.modified().ok())
                .and_then(|value| value.duration_since(UNIX_EPOCH).ok())
                .map(|value| value.as_millis() as u64),
        });
    }
    Ok(Directory {
        path: paths::display(&path),
        parent: path.parent().map(paths::display),
        entries,
    })
}

#[tauri::command]
pub(crate) async fn files_locations(app: AppHandle) -> Result<Locations, String> {
    let downloads = app
        .path()
        .download_dir()
        .ok()
        .map(|path| paths::display(&path));
    Ok(Locations {
        volumes: filesystem(volumes::list).await?,
        downloads,
    })
}

#[derive(Serialize)]
pub(crate) struct Locations {
    volumes: Vec<volumes::Volume>,
    downloads: Option<String>,
}

#[tauri::command]
pub(crate) async fn files_list(app: AppHandle, path: Option<String>) -> Result<Directory, String> {
    let target = match path {
        Some(path) => paths::absolute(&path)?,
        None => app.path().home_dir().map_err(|error| error.to_string())?,
    };
    filesystem(move || read_directory(target)).await
}

#[tauri::command]
pub(crate) async fn files_create_folder(directory: String, name: String) -> Result<(), String> {
    let path = paths::absolute(&directory)?.join(paths::name(&name)?);
    filesystem(move || fs::create_dir(path)).await
}

#[tauri::command]
pub(crate) async fn files_create_file(directory: String, name: String) -> Result<(), String> {
    let path = paths::absolute(&directory)?.join(paths::name(&name)?);
    filesystem(move || fs::File::create_new(path).map(drop)).await
}

#[tauri::command]
pub(crate) async fn files_rename(
    directory: String,
    old_name: String,
    name: String,
) -> Result<(), String> {
    let directory = paths::absolute(&directory)?;
    let old = directory.join(paths::name(&old_name)?);
    let new = directory.join(paths::name(&name)?);
    if old == new && old_name == name {
        return Ok(());
    }
    filesystem(move || paths::rename_without_replacing(&old, &new)).await
}

#[tauri::command]
pub(crate) async fn files_open(path: String) -> Result<(), String> {
    let path = paths::absolute(&path)?;
    filesystem(move || {
        fs::metadata(&path)?;
        paths::open(&path)
    })
    .await
}

#[derive(Serialize)]
pub(crate) struct PickedPath {
    path: String,
    directory: bool,
    parent: Option<String>,
}

#[tauri::command]
pub(crate) async fn files_validate_selection(path: String) -> Result<PickedPath, String> {
    let path = paths::absolute(&path)?;
    filesystem(move || {
        let path = fs::canonicalize(path)?;
        let metadata = fs::metadata(&path)?;
        if !(metadata.is_file() || metadata.is_dir()) {
            return Err(std::io::Error::from(std::io::ErrorKind::InvalidInput));
        }
        Ok(PickedPath {
            directory: metadata.is_dir(),
            parent: path.parent().map(paths::display),
            path: paths::display(&path),
        })
    })
    .await
}

#[derive(Serialize)]
pub(crate) struct SaveTarget {
    path: String,
    exists: bool,
}

#[tauri::command]
pub(crate) async fn files_validate_save(
    directory: String,
    name: String,
) -> Result<SaveTarget, String> {
    let directory = paths::absolute(&directory)?;
    paths::name(&name)?;
    filesystem(move || {
        let directory = fs::canonicalize(directory)?;
        if !fs::metadata(&directory)?.is_dir() {
            return Err(std::io::Error::from(std::io::ErrorKind::NotADirectory));
        }
        let path = directory.join(name);
        let exists = match fs::symlink_metadata(&path) {
            Ok(metadata) if metadata.is_file() => true,
            Ok(_) => return Err(std::io::Error::from(std::io::ErrorKind::AlreadyExists)),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => false,
            Err(error) => return Err(error),
        };
        Ok(SaveTarget {
            path: paths::display(&path),
            exists,
        })
    })
    .await
}

#[tauri::command]
pub(crate) async fn files_paste_preview(
    sources: Vec<String>,
    directory: String,
) -> Result<Vec<transfer::Preview>, String> {
    let directory = paths::absolute(&directory)?;
    let sources = sources
        .iter()
        .map(|path| paths::absolute(path))
        .collect::<Result<Vec<_>, _>>()?;
    filesystem(move || {
        Ok(sources
            .iter()
            .map(|source| transfer::preview(source, &directory))
            .collect())
    })
    .await
}

#[tauri::command]
pub(crate) async fn files_paste(
    source: String,
    directory: String,
    cut: bool,
    decisions: Vec<transfer::Decision>,
    locale: String,
) -> Result<transfer::Outcome, String> {
    let source = paths::absolute(&source)?;
    let directory = paths::absolute(&directory)?;
    filesystem(move || transfer::paste(&source, &directory, cut, decisions, &locale)).await
}

#[tauri::command]
pub(crate) async fn files_recycle(path: String) -> Result<(), String> {
    let path = paths::absolute(&path)?;
    filesystem(move || {
        fs::symlink_metadata(&path)?;
        recycle::delete(&path)
    })
    .await
}

#[tauri::command]
pub(crate) async fn files_archive(
    path: String,
    extract: bool,
    progress: tauri::ipc::Channel<archive_progress::ArchiveProgress>,
) -> Result<(), String> {
    let path = paths::absolute(&path)?;
    filesystem(move || {
        let mut progress = archive_progress::Progress::new(Some(progress));
        if extract {
            archive::extract(&path, &mut progress)
        } else {
            archive::compress(&path, &mut progress)
        }
    })
    .await
}
