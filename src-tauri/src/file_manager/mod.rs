mod paths;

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
