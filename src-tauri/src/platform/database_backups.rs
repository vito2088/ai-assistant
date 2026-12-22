use crate::documents::todo_images;
use rusqlite::Connection;
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};
use tauri::{AppHandle, Manager};
use uuid::Uuid;

const AUTOMATIC_PREFIX: &str = "startup-";
const BACKUP_SUFFIX: &str = ".sqlite3";
const STARTUP_BACKUPS: usize = 7;

pub(super) fn directory(data_dir: &Path) -> Result<PathBuf, String> {
    let mut name = data_dir
        .file_name()
        .ok_or("无法确定数据库备份目录")?
        .to_os_string();
    name.push("-backups");
    Ok(data_dir.with_file_name(name))
}

pub(super) fn snapshot(conn: &Connection, data_dir: &Path, label: &str) -> Result<PathBuf, String> {
    let dir = directory(data_dir)?;
    fs::create_dir_all(&dir).map_err(|e| format!("无法创建数据库备份目录：{e}"))?;
    let path = dir.join(format!(
        "{label}-{}-{}{BACKUP_SUFFIX}",
        crate::now_ms(),
        Uuid::new_v4()
    ));
    write_snapshot(conn, &path)?;
    Ok(path)
}

pub(super) fn temporary_snapshot(
    conn: &Connection,
    dir: &Path,
) -> Result<tempfile::TempPath, String> {
    let partial = tempfile::NamedTempFile::new_in(dir)
        .map_err(|e| e.to_string())?
        .into_temp_path();
    let partial_name = partial.to_str().ok_or("数据库备份路径无法转换为 UTF-8")?;
    conn.execute("VACUUM main INTO ?1", [partial_name])
        .map_err(|e| format!("无法创建数据库备份：{e}"))?;
    fs::OpenOptions::new()
        .write(true)
        .open(&partial)
        .and_then(|file| file.sync_all())
        .map_err(|e| format!("无法写入数据库备份：{e}"))?;
    Ok(partial)
}

pub(super) fn write_snapshot(conn: &Connection, path: &Path) -> Result<(), String> {
    let parent = path.parent().ok_or("无法确定数据库导出目录")?;
    let snapshot = temporary_snapshot(conn, parent)?;
    // Local backups share an independent pool of immutable PNGs. A task deletion
    // must not invalidate a previous snapshot or duplicate every image on startup.
    let copy = Connection::open(&snapshot).map_err(|e| e.to_string())?;
    let images = todo_images::copy_referenced(
        &copy,
        &todo_images::directory(conn)?,
        &parent.join(todo_images::DIRECTORY),
    )?;
    drop(copy);
    snapshot
        .persist_noclobber(path)
        .map_err(|e| format!("无法保存数据库备份：{e}"))?;
    images.commit();
    Ok(())
}

pub(super) fn prune_startup_backups(dir: &Path) -> std::io::Result<()> {
    let mut copies = Vec::new();
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let name = entry.file_name();
        let timestamp = name
            .to_str()
            .and_then(|name| name.strip_prefix(AUTOMATIC_PREFIX))
            .and_then(|name| name.strip_suffix(BACKUP_SUFFIX))
            .and_then(|name| name.split_once('-'))
            .and_then(|(timestamp, id)| {
                Uuid::parse_str(id).ok()?;
                timestamp.parse::<i64>().ok()
            });
        if let Some(timestamp) =
            timestamp.filter(|_| entry.file_type().is_ok_and(|kind| kind.is_file()))
        {
            copies.push((timestamp, entry.path()));
        }
    }
    copies.sort_unstable_by(|a, b| b.cmp(a));
    for (_, path) in copies.into_iter().skip(STARTUP_BACKUPS) {
        match fs::remove_file(path) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => return Err(error),
            _ => {}
        }
    }
    Ok(())
}

#[tauri::command]
pub(crate) async fn backup_database_now(app: AppHandle) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let data_dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
        snapshot(&crate::db(&app)?, &data_dir, "manual").map(|_| ())
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub(crate) fn open_database_backups(app: AppHandle) -> Result<(), String> {
    let dir = directory(&app.path().app_data_dir().map_err(|e| e.to_string())?)?;
    open_folder(dir)
}

#[tauri::command]
pub(crate) fn open_todo_images_folder(app: AppHandle) -> Result<(), String> {
    let dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
    open_folder(dir.join(todo_images::DIRECTORY))
}

fn open_folder(dir: PathBuf) -> Result<(), String> {
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    #[cfg(windows)]
    let command = "explorer.exe";
    #[cfg(target_os = "macos")]
    let command = "open";
    #[cfg(all(not(windows), not(target_os = "macos")))]
    let command = "xdg-open";
    Command::new(command)
        .arg(dir)
        .spawn()
        .map_err(|e| e.to_string())?;
    Ok(())
}
