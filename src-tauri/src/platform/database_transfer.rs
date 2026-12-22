use crate::{
    database_backups,
    documents::{todo_images, todos::validate_png},
    initialize_schema, schema_version,
};
use rusqlite::{
    backup::{Backup, StepResult},
    Connection, OpenFlags,
};
use serde::Serialize;
use std::io::{self, BufReader, BufWriter, Read, Write};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::Mutex,
    time::Duration,
};
use tauri::{AppHandle, Manager};
use tempfile::TempPath;
use uuid::Uuid;
use zip::{write::SimpleFileOptions, CompressionMethod, ZipArchive, ZipWriter};

const ZIP_DATABASE: &str = "assistant.sqlite3";
const PENDING_FILE: &str = "assistant.pending-import.sqlite3";

#[derive(Default)]
pub(crate) struct DatabaseTransfer {
    draft: Mutex<Option<ImportDraft>>,
    result: Mutex<Option<ImportResult>>,
}

struct ImportDraft {
    token: Uuid,
    snapshot: TempPath,
    staging: tempfile::TempDir,
}

#[derive(Serialize)]
pub(crate) struct ImportPreview {
    token: String,
    todos: i64,
    notes: i64,
    images: i64,
}

#[derive(Serialize)]
pub(crate) struct ImportResult {
    error: Option<String>,
}

fn profile_dir(app: &AppHandle) -> Result<PathBuf, String> {
    app.path().app_data_dir().map_err(|e| e.to_string())
}

fn open_source(path: &Path) -> Result<Connection, String> {
    let info = fs::metadata(path).map_err(|e| e.to_string())?;
    if !info.is_file() {
        return Err("请选择小助手的数据库文件。".into());
    }
    let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|e| e.to_string())?;
    conn.busy_timeout(Duration::from_secs(2))
        .map_err(|e| e.to_string())?;
    conn.pragma_update(None, "trusted_schema", false)
        .map_err(|e| e.to_string())?;
    Ok(conn)
}

fn verify_source(conn: &Connection) -> Result<(), String> {
    schema_version(conn)?;
    let required_tables: i64 = conn.query_row(
        "SELECT count(*) FROM sqlite_schema WHERE type='table' AND name IN ('todos', 'notes', 'settings')",
        [], |row| row.get(0),
    ).map_err(|e| e.to_string())?;
    if required_tables != 3 {
        return Err("该文件不是小助手的数据库备份。".into());
    }
    for query in [
        "SELECT id,text,completed,created_at FROM todos LIMIT 0",
        "SELECT id,content,created_at,updated_at FROM notes LIMIT 0",
        "SELECT key,value FROM settings LIMIT 0",
    ] {
        conn.prepare(query)
            .map_err(|e| format!("数据库备份的表结构不兼容：{e}"))?;
    }
    let integrity: String = conn
        .query_row("PRAGMA quick_check(1)", [], |row| row.get(0))
        .map_err(|e| e.to_string())?;
    if integrity != "ok" {
        return Err(format!("数据库备份完整性检查失败：{integrity}"));
    }
    Ok(())
}

fn export_zip(conn: &Connection, path: &Path) -> Result<(), String> {
    let parent = path.parent().ok_or("无法确定数据库导出目录")?;
    let snapshot = database_backups::temporary_snapshot(conn, parent)?;
    let copy = open_source(&snapshot)?;
    let temp = tempfile::NamedTempFile::new_in(parent).map_err(|e| e.to_string())?;
    let mut zip = ZipWriter::new(BufWriter::new(temp.as_file()));
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    let mut database = fs::File::open(&snapshot).map_err(|e| e.to_string())?;
    let size = database.metadata().map_err(|e| e.to_string())?.len();
    zip.start_file(
        ZIP_DATABASE,
        options.large_file(size >= u64::from(u32::MAX)),
    )
    .map_err(|e| e.to_string())?;
    io::copy(&mut database, &mut zip).map_err(|e| e.to_string())?;
    let dir = todo_images::directory(conn)?;
    for (name, size) in todo_images::references(&copy)? {
        let png = todo_images::read(&dir, &name, size)?;
        zip.start_file(format!("{}/{name}", todo_images::DIRECTORY), options)
            .map_err(|e| e.to_string())?;
        zip.write_all(&png).map_err(|e| e.to_string())?;
    }
    zip.finish()
        .map_err(|e| e.to_string())?
        .into_inner()
        .map_err(|e| e.to_string())?
        .sync_all()
        .map_err(|e| e.to_string())?;
    temp.persist_noclobber(path)
        .map_err(|e| format!("无法保存数据备份：{e}"))?;
    Ok(())
}

// Only read the fixed database entry and the exact PNGs referenced by that database.
// Never use archive-supplied paths as filesystem destinations.
type Archive = ZipArchive<BufReader<fs::File>>;

fn unpack_database(path: &Path, dir: &Path) -> Result<(TempPath, Archive), String> {
    let file = fs::File::open(path).map_err(|e| e.to_string())?;
    let length = file.metadata().map_err(|e| e.to_string())?.len();
    let mut archive = ZipArchive::new(BufReader::new(file)).map_err(|e| e.to_string())?;
    let mut temp = tempfile::NamedTempFile::new_in(dir).map_err(|e| e.to_string())?;
    {
        let entry = archive
            .by_name(ZIP_DATABASE)
            .map_err(|_| "压缩包中没有小助手数据库")?;
        let size = entry.size();
        if size > length || entry.compression() != CompressionMethod::Stored {
            return Err("备份中的数据库格式无效".into());
        }
        let n = io::copy(&mut entry.take(size.saturating_add(1)), &mut temp)
            .map_err(|e| e.to_string())?;
        if n != size {
            return Err("备份中的数据库大小不符".into());
        }
    }
    Ok((temp.into_temp_path(), archive))
}

fn make_draft(path: &Path, data_dir: &Path) -> Result<(ImportDraft, ImportPreview), String> {
    let staging = tempfile::tempdir_in(data_dir).map_err(|e| e.to_string())?;
    let (snapshot, mut zip) = if path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("zip"))
    {
        let (snapshot, archive) = unpack_database(path, staging.path())?;
        verify_source(&open_source(&snapshot)?)?;
        (snapshot, Some(archive))
    } else {
        let source = open_source(path)?;
        verify_source(&source)?;
        (
            database_backups::temporary_snapshot(&source, staging.path())?,
            None,
        )
    };
    let mut candidate = Connection::open(&snapshot).map_err(|e| e.to_string())?;
    candidate
        .pragma_update(None, "trusted_schema", false)
        .map_err(|e| e.to_string())?;
    initialize_schema(&mut candidate)?;
    verify_source(&candidate)?;
    let mut staged = todo_images::Writes::default();
    let images_dir = staging.path().join(todo_images::DIRECTORY);
    for (name, size) in todo_images::references(&candidate)? {
        let png = if let Some(zip) = &mut zip {
            let mut bytes = Vec::with_capacity(size);
            let entry = zip
                .by_name(&format!("{}/{name}", todo_images::DIRECTORY))
                .map_err(|_| format!("备份缺少事项图片：{name}"))?;
            entry
                .take(size as u64 + 1)
                .read_to_end(&mut bytes)
                .map_err(|e| e.to_string())?;
            if bytes.len() != size || todo_images::name_for(&bytes) != name {
                return Err(format!("备份中的事项图片校验失败：{name}"));
            }
            bytes
        } else {
            let parent = path.parent().ok_or("无法确定备份目录")?;
            todo_images::read(&parent.join(todo_images::DIRECTORY), &name, size)?
        };
        validate_png(&png)?;
        staged.save(&images_dir, &png)?;
    }
    staged.commit();
    todo_images::migrate(&mut candidate)?;
    let (todos, notes, images) = candidate.query_row(
        "SELECT (SELECT count(id) FROM todos), (SELECT count(id) FROM notes), (SELECT count(id) FROM todo_images)",
        [], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
    ).map_err(|e| e.to_string())?;
    drop(candidate);
    let token = Uuid::new_v4();
    Ok((
        ImportDraft {
            token,
            snapshot,
            staging,
        },
        ImportPreview {
            token: token.to_string(),
            todos,
            notes,
            images,
        },
    ))
}

fn stage_pending(draft: ImportDraft, data_dir: &Path) -> Result<(), String> {
    // The pending database becomes visible only after every picture is durable.
    // Its source is archived in this same backup pool on the next launch.
    let dir = database_backups::directory(data_dir)?;
    let source = open_source(&draft.snapshot)?;
    let images = todo_images::copy_referenced(
        &source,
        &draft.staging.path().join(todo_images::DIRECTORY),
        &dir.join(todo_images::DIRECTORY),
    )?;
    drop(source);
    draft
        .snapshot
        .persist_noclobber(data_dir.join(PENDING_FILE))
        .map_err(|e| e.to_string())?;
    images.commit();
    Ok(())
}

fn restore_pending(conn: &mut Connection, data_dir: &Path) -> Result<bool, String> {
    let pending = data_dir.join(PENDING_FILE);
    match pending.try_exists() {
        Ok(false) => return Ok(false),
        Err(error) => return Err(error.to_string()),
        Ok(true) => {}
    }
    let dir = database_backups::directory(data_dir)?;
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    // Move the request out of the queue before applying it. A restart cannot replay it.
    let archived = dir.join(format!(
        "import-source-{}-{}.sqlite3",
        crate::now_ms(),
        Uuid::new_v4()
    ));
    fs::rename(&pending, &archived).map_err(|e| e.to_string())?;
    let restore = (|| {
        let source = open_source(&archived)?;
        verify_source(&source)?;
        database_backups::snapshot(conn, data_dir, "before-import")?;
        let previous: Vec<_> = todo_images::references(conn)?
            .into_iter()
            .map(|(name, _)| name)
            .collect();
        let images = todo_images::copy_referenced(
            &source,
            &dir.join(todo_images::DIRECTORY),
            &data_dir.join(todo_images::DIRECTORY),
        )?;
        let backup = Backup::new(&source, conn).map_err(|e| e.to_string())?;
        if !matches!(
            backup.step(-1).map_err(|e| e.to_string())?,
            StepResult::Done
        ) {
            return Err("无法完成导入，数据库可能正在使用。".into());
        }
        drop(backup);
        images.commit();
        todo_images::remove_unused(conn, &previous);
        Ok(true)
    })();
    restore.map_err(|error: String| format!("{error}（导入副本：{}）", archived.display()))
}

impl DatabaseTransfer {
    pub(super) fn restore_on_startup(&self, conn: &mut Connection, data_dir: &Path) {
        let error = match restore_pending(conn, data_dir) {
            Ok(false) => return,
            Ok(true) => None,
            Err(error) => Some(error),
        };
        if let Ok(mut result) = self.result.lock() {
            *result = Some(ImportResult { error });
        }
    }
}

#[tauri::command]
pub(crate) async fn export_database(app: AppHandle, path: PathBuf) -> Result<(), String> {
    if !path.is_absolute()
        || !path
            .extension()
            .and_then(|suffix| suffix.to_str())
            .is_some_and(|suffix| suffix.eq_ignore_ascii_case("zip"))
    {
        return Err("导出文件必须使用 .zip 扩展名。".into());
    }
    tauri::async_runtime::spawn_blocking(move || export_zip(&crate::db(&app)?, &path))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub(crate) async fn preview_database_import(
    app: AppHandle,
    path: PathBuf,
) -> Result<ImportPreview, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let dir = profile_dir(&app)?;
        fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let (draft, preview) = make_draft(&path, &dir)?;
        *app.state::<DatabaseTransfer>()
            .draft
            .lock()
            .map_err(|e| e.to_string())? = Some(draft);
        Ok(preview)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub(crate) fn discard_database_import(app: AppHandle, token: String) -> Result<(), String> {
    let state = app.state::<DatabaseTransfer>();
    let mut draft = state.draft.lock().map_err(|e| e.to_string())?;
    if draft
        .as_ref()
        .is_some_and(|draft| Uuid::parse_str(&token) == Ok(draft.token))
    {
        *draft = None;
    }
    Ok(())
}

#[tauri::command]
pub(crate) async fn queue_database_import(app: AppHandle, token: String) -> Result<(), String> {
    let token = Uuid::parse_str(&token).map_err(|e| e.to_string())?;
    let pending = profile_dir(&app)?.join(PENDING_FILE);
    if pending.try_exists().map_err(|e| e.to_string())? {
        return Err("已有等待处理的导入，请退出后重新打开小助手。".into());
    }
    let draft = {
        let state = app.state::<DatabaseTransfer>();
        let mut slot = state.draft.lock().map_err(|e| e.to_string())?;
        if slot.as_ref().is_none_or(|draft| draft.token != token) {
            return Err("导入预览已失效，请重新选择文件。".into());
        }
        slot.take().ok_or("导入预览已失效，请重新选择文件。")?
    };
    crate::stop_for_exit(&app).await?;
    let dir = profile_dir(&app)?;
    tauri::async_runtime::spawn_blocking(move || stage_pending(draft, &dir))
        .await
        .map_err(|e| e.to_string())??;
    app.exit(0);
    Ok(())
}

#[tauri::command]
pub(crate) fn take_database_import_result(app: AppHandle) -> Result<Option<ImportResult>, String> {
    app.state::<DatabaseTransfer>()
        .result
        .lock()
        .map(|mut result| result.take())
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn new_database(path: &Path, text: &str) -> Connection {
        let mut conn = Connection::open(path).unwrap();
        initialize_schema(&mut conn).unwrap();
        conn.execute(
            "INSERT INTO todos (id,text,created_at) VALUES (1,?1,42)",
            [text],
        )
        .unwrap();
        conn
    }

    fn todo(conn: &Connection) -> String {
        conn.query_row("SELECT text FROM todos WHERE id=1", [], |row| row.get(0))
            .unwrap()
    }

    fn test_png() -> Vec<u8> {
        let mut bytes = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut bytes, 1, 1);
            encoder.set_color(png::ColorType::Rgba);
            let mut writer = encoder.write_header().unwrap();
            writer.write_image_data(&[10, 20, 30, 255]).unwrap();
            writer.finish().unwrap();
        }
        bytes
    }

    #[test]
    fn export_and_import_keep_attachments_and_original_database() {
        let sandbox = tempfile::tempdir().unwrap();
        let data_dir = sandbox.path().join("desktop");
        fs::create_dir(&data_dir).unwrap();
        let mut current = new_database(&data_dir.join("assistant.db"), "local");
        let mut source = new_database(&sandbox.path().join("source.db"), "exported");
        let png = test_png();
        source
            .execute(
                "INSERT INTO todo_images(todo_id,position,png) VALUES (1,0,?1)",
                [&png],
            )
            .unwrap();
        let legacy = sandbox.path().join("old.sqlite3");
        database_backups::write_snapshot(&source, &legacy).unwrap();
        let (old, _) = make_draft(&legacy, &data_dir).unwrap();
        assert!(old
            .staging
            .path()
            .join(todo_images::DIRECTORY)
            .join(todo_images::name_for(&png))
            .is_file());
        drop(old);
        todo_images::migrate(&mut source).unwrap();
        let exported = sandbox.path().join("export.zip");
        export_zip(&source, &exported).unwrap();
        assert!(export_zip(&current, &exported).is_err());
        fs::remove_file(
            todo_images::directory(&source)
                .unwrap()
                .join(todo_images::name_for(&png)),
        )
        .unwrap();
        assert!(!data_dir.join(todo_images::DIRECTORY).exists());

        let (draft, preview) = make_draft(&exported, &data_dir).unwrap();
        assert_eq!((preview.todos, preview.notes, preview.images), (1, 0, 1));
        assert_eq!(todo(&current), "local");
        stage_pending(draft, &data_dir).unwrap();
        assert!(restore_pending(&mut current, &data_dir).unwrap());
        assert_eq!(todo(&current), "exported");
        let (name, len): (String, i64) = current
            .query_row(
                "SELECT file_name, length(png) FROM todo_images WHERE todo_id=1",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .unwrap();
        assert_eq!(len, 0);
        let live = data_dir.join(todo_images::DIRECTORY).join(&name);
        assert_eq!(fs::read(&live).unwrap(), png);
        let local = database_backups::snapshot(&current, &data_dir, "manual").unwrap();
        fs::remove_file(&live).unwrap();
        let (copy, _) = make_draft(&local, &data_dir).unwrap();
        assert_eq!(
            fs::read(copy.staging.path().join(todo_images::DIRECTORY).join(&name)).unwrap(),
            png
        );
        let broken = sandbox.path().join("broken.zip");
        assert!(export_zip(&current, &broken).is_err());
        assert!(!broken.exists());

        let backup = fs::read_dir(database_backups::directory(&data_dir).unwrap())
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .find(|path| {
                path.file_name()
                    .unwrap()
                    .to_string_lossy()
                    .starts_with("before-import-")
            })
            .unwrap();
        assert_eq!(todo(&open_source(&backup).unwrap()), "local");
        current
            .execute("UPDATE todos SET text='after import' WHERE id=1", [])
            .unwrap();
        assert!(!restore_pending(&mut current, &data_dir).unwrap());
        assert_eq!(todo(&current), "after import");
    }

    #[test]
    fn incomplete_archives_and_external_image_paths_are_rejected_before_import() {
        let sandbox = tempfile::tempdir().unwrap();
        let dir = sandbox.path();
        let source = new_database(&dir.join("source.db"), "incoming");
        let png = test_png();
        let name = todo_images::name_for(&png);
        source.execute(
            "INSERT INTO todo_images(todo_id,position,png,file_name,byte_size) VALUES (1,0,X'',?1,?2)",
            rusqlite::params![name, png.len()],
        ).unwrap();
        let path = dir.join("invalid.zip");
        for corrupt in [false, true] {
            let mut zip = ZipWriter::new(fs::File::create(&path).unwrap());
            let options =
                SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
            zip.start_file(ZIP_DATABASE, options).unwrap();
            zip.write_all(&fs::read(dir.join("source.db")).unwrap())
                .unwrap();
            if corrupt {
                zip.start_file(format!("{}/{name}", todo_images::DIRECTORY), options)
                    .unwrap();
                zip.write_all(&vec![0; png.len()]).unwrap();
            }
            zip.finish().unwrap();
            assert!(make_draft(&path, dir).is_err());
            assert!(!dir.join(PENDING_FILE).exists());
            assert!(!dir.join(todo_images::DIRECTORY).exists());
        }
        source
            .execute("UPDATE todo_images SET file_name='../outside.png'", [])
            .unwrap();
        assert!(make_draft(&dir.join("source.db"), dir).is_err());
    }

    #[test]
    fn invalid_import_leaves_current_database_unchanged() {
        let sandbox = tempfile::tempdir().unwrap();
        let data_dir = sandbox.path().join("desktop");
        fs::create_dir(&data_dir).unwrap();
        let mut current = new_database(&data_dir.join("assistant.db"), "local");
        let foreign = sandbox.path().join("foreign.sqlite3");
        Connection::open(&foreign).unwrap().execute_batch("CREATE TABLE todos(id INTEGER); CREATE TABLE notes(id INTEGER); CREATE TABLE settings(key TEXT);").unwrap();
        assert!(make_draft(&foreign, &data_dir).is_err());
        fs::copy(foreign, data_dir.join(PENDING_FILE)).unwrap();
        assert!(restore_pending(&mut current, &data_dir).is_err());
        assert_eq!(todo(&current), "local");
        assert!(!restore_pending(&mut current, &data_dir).unwrap());
    }
}
