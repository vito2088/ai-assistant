use crate::{database_backups, initialize_schema, schema_version};
use rusqlite::{
    backup::{Backup, StepResult},
    Connection, OpenFlags,
};
use serde::Serialize;
use std::{
    fs,
    path::{Path, PathBuf},
    sync::Mutex,
    time::Duration,
};
use tauri::{AppHandle, Manager};
use tempfile::TempPath;
use uuid::Uuid;

const PENDING_FILE: &str = "assistant.pending-import.sqlite3";

#[derive(Default)]
pub(crate) struct DatabaseTransfer {
    draft: Mutex<Option<ImportDraft>>,
    result: Mutex<Option<ImportResult>>,
}

struct ImportDraft {
    token: Uuid,
    snapshot: TempPath,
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

fn make_draft(path: &Path, data_dir: &Path) -> Result<(ImportDraft, ImportPreview), String> {
    let source = open_source(path)?;
    verify_source(&source)?;
    let snapshot = database_backups::temporary_snapshot(&source, data_dir)?;
    let mut candidate = Connection::open(&snapshot).map_err(|e| e.to_string())?;
    candidate
        .pragma_update(None, "trusted_schema", false)
        .map_err(|e| e.to_string())?;
    initialize_schema(&mut candidate)?;
    verify_source(&candidate)?;
    let (todos, notes, images) = candidate.query_row(
        "SELECT (SELECT count(id) FROM todos), (SELECT count(id) FROM notes), (SELECT count(id) FROM todo_images)",
        [], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
    ).map_err(|e| e.to_string())?;
    drop(candidate);
    let token = Uuid::new_v4();
    Ok((
        ImportDraft { token, snapshot },
        ImportPreview {
            token: token.to_string(),
            todos,
            notes,
            images,
        },
    ))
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
        let backup = Backup::new(&source, conn).map_err(|e| e.to_string())?;
        match backup.step(-1).map_err(|e| e.to_string())? {
            StepResult::Done => Ok(true),
            _ => Err("无法完成导入，数据库可能正在使用。".into()),
        }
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
            .is_some_and(|suffix| suffix.eq_ignore_ascii_case("sqlite3"))
    {
        return Err("导出文件必须使用 .sqlite3 扩展名。".into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        database_backups::write_snapshot(&crate::db(&app)?, &path)
    })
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
    draft
        .snapshot
        .persist_noclobber(pending)
        .map_err(|e| e.to_string())?;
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

    #[test]
    fn export_and_import_keep_attachments_and_original_database() {
        let sandbox = tempfile::tempdir().unwrap();
        let data_dir = sandbox.path().join("desktop");
        fs::create_dir(&data_dir).unwrap();
        let mut current = new_database(&data_dir.join("assistant.db"), "local");
        let source = new_database(&sandbox.path().join("source.db"), "exported");
        source
            .execute(
                "INSERT INTO todo_images(todo_id,position,png) VALUES (1,0,X'010203')",
                [],
            )
            .unwrap();
        let exported = sandbox.path().join("export.sqlite3");
        database_backups::write_snapshot(&source, &exported).unwrap();
        assert!(database_backups::write_snapshot(&current, &exported).is_err());

        let (draft, preview) = make_draft(&exported, &data_dir).unwrap();
        assert_eq!((preview.todos, preview.notes, preview.images), (1, 0, 1));
        assert_eq!(todo(&current), "local");
        draft
            .snapshot
            .persist_noclobber(data_dir.join(PENDING_FILE))
            .unwrap();
        assert!(restore_pending(&mut current, &data_dir).unwrap());
        assert_eq!(todo(&current), "exported");
        let png: Vec<u8> = current
            .query_row("SELECT png FROM todo_images WHERE todo_id=1", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(png, [1, 2, 3]);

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
