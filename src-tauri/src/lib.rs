#[cfg(all(test, windows, target_env = "msvc"))]
#[path = "platform/test_manifest.rs"]
mod test_manifest;
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use serde::Serialize;
use std::path::Path;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager};
use uuid::Uuid;
#[path = "ai/ai.rs"]
mod ai;
#[path = "ai/ai_agent.rs"]
mod ai_agent;
#[path = "ai/ai_bridge.rs"]
mod ai_bridge;
#[path = "ai/ai_cli.rs"]
mod ai_cli;
#[path = "ai/ai_codex.rs"]
mod ai_codex;
#[path = "ai/ai_desktop.rs"]
mod ai_desktop;
#[path = "ai/ai_files.rs"]
mod ai_files;
#[path = "ai/ai_tools.rs"]
mod ai_tools;
#[path = "ai/ai_workspace.rs"]
mod ai_workspace;
#[path = "capture/capture_workspace.rs"]
mod capture_workspace;
#[path = "tools/color_picker.rs"]
mod color_picker;
#[cfg(windows)]
#[path = "tools/color_picker_windows.rs"]
mod color_picker_windows;
#[cfg(windows)]
#[path = "capture/desktop_snapshot.rs"]
mod desktop_snapshot;
#[path = "tools/display_power.rs"]
mod display_power;
#[cfg(windows)]
#[path = "tools/disk_cleanup.rs"]
mod disk_cleanup;
#[cfg(windows)]
#[path = "capture/native_capture.rs"]
mod native_capture;
#[cfg(windows)]
#[path = "capture/native_capture_service.rs"]
mod native_capture_service;
#[cfg(windows)]
#[path = "capture/native_editor.rs"]
mod native_editor;
#[cfg(windows)]
#[path = "capture/native_icon_data.rs"]
mod native_icon_data;
#[cfg(windows)]
#[path = "capture/native_icons.rs"]
mod native_icons;
#[path = "reminders/reminders.rs"]
mod reminders;
#[path = "tools/tools.rs"]
mod tools;
mod system_apps;
#[path = "platform/system_metrics.rs"]
mod system_metrics;
#[path = "terminal/terminal.rs"]
mod terminal;
#[path = "platform/window_recovery.rs"]
mod window_recovery;
mod documents;
mod browser;
mod code_editor;
mod file_manager;
pub use ai_bridge::run_stdio_bridge;
#[path = "platform/settings_file.rs"]
mod settings_file;
#[path = "platform/database_backups.rs"]
mod database_backups;
#[path = "platform/database_transfer.rs"]
mod database_transfer;
#[path = "platform/releases.rs"]
mod releases;
#[path = "platform/workbench_projects.rs"]
mod workbench_projects;
static TRAY_RECORDING: AtomicBool = AtomicBool::new(false);
fn tray_labels(locale: &str) -> [&'static str; 4] {
    match locale {
        "en" => [
            "Show Assistant",
            "Quit",
            "Stop recording and preview",
            "Desktop Assistant",
        ],
        "es" => [
            "Mostrar asistente",
            "Salir",
            "Detener y previsualizar",
            "Asistente de escritorio",
        ],
        _ => ["显示小助手", "退出", "结束录屏并预览", "桌面小助手"],
    }
}

#[tauri::command]
fn set_tray_recording(app: AppHandle, active: bool) -> Result<(), String> {
    TRAY_RECORDING.store(active, Ordering::Relaxed);
    let locale = get_setting(app.clone(), "ui_language".into())?.unwrap_or_default();
    let labels = tray_labels(&locale);
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.set_title(labels[3]);
    }
    let show = MenuItem::with_id(&app, "show", labels[0], true, None::<&str>)
        .map_err(|e| e.to_string())?;
    let quit = MenuItem::with_id(&app, "quit", labels[1], true, None::<&str>)
        .map_err(|e| e.to_string())?;
    let stop = MenuItem::with_id(&app, "stop-recording", labels[2], true, None::<&str>)
        .map_err(|e| e.to_string())?;
    let menu = if active {
        Menu::with_items(&app, &[&show, &stop, &quit])
    } else {
        Menu::with_items(&app, &[&show, &quit])
    }
    .map_err(|e| e.to_string())?;
    if let Some(tray) = app.tray_by_id("assistant") {
        tray.set_menu(Some(menu)).map_err(|e| e.to_string())?;
        tray.set_tooltip(Some(labels[3]))
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[tauri::command]
fn restore_main_position(app: AppHandle, x: Option<i32>, y: Option<i32>) -> Result<(), String> {
    window_recovery::restore_position(&app, x, y)
}

#[tauri::command]
fn persist_main_position(app: AppHandle, x: i32, y: i32) -> Result<(), String> {
    let window = app.get_webview_window("main").ok_or("小助手窗口不存在")?;
    if window.is_minimized().map_err(|e| e.to_string())?
        || !window_recovery::position_reachable(&window, x, y)?
    {
        return Ok(());
    }
    let mut conn = db(&app)?;
    let transaction = conn.transaction().map_err(|e| e.to_string())?;
    for (key, value) in [("window_x", x), ("window_y", y)] {
        transaction.execute("INSERT INTO settings(key,value) VALUES(?1,?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value", params![key,value.to_string()]).map_err(|e| e.to_string())?;
    }
    transaction.commit().map_err(|e| e.to_string())
}

// Another launch may arrive before the frontend has registered its listener.
static REQUESTED_PAGE: Mutex<Option<String>> = Mutex::new(None);

fn page_argument(args: impl IntoIterator<Item = String>) -> Option<String> {
    args.into_iter().find_map(|arg| {
        let target = arg.strip_prefix("--assistant-page=")?;
        match target {
            "ai" | "codex" | "document" | "workbench" | "terminal" | "files" | "browser"
            | "editor" | "tools" | "settings" | "tools/screenshot" | "tools/recording"
            | "tools/reminder" | "tools/colorPicker" | "tools/drawing" | "tools/diskCleanup"
            | "tools/calculator" | "tools/system" => Some(target.to_owned()),
            _ => None,
        }
    })
}

#[tauri::command]
fn take_requested_page() -> Option<String> {
    REQUESTED_PAGE.lock().ok()?.take()
}

#[test]
fn page_arguments_only_select_views() {
    for route in ["ai", "document", "tools/recording", "tools/reminder", "tools/system", "terminal"] {
        assert_eq!(page_argument([format!("--assistant-page={route}")]).as_deref(), Some(route));
    }
    for invalid in ["icon", "tools/screenOff", "tools/start-recording", "files/C:/", "terminal/run"] {
        assert!(page_argument([format!("--assistant-page={invalid}")]).is_none());
    }
}

fn show_main_window(app: &AppHandle) {
    if let Err(error) = window_recovery::show(app) {
        eprintln!("恢复小助手失败：{error}");
    }
    let _ = app.emit("assistant-show", ());
}

static DATABASE_SCHEMA_COOKIE: Mutex<Option<i64>> = Mutex::new(None);
const DATABASE_SCHEMA_VERSION: i64 = 1;
// Version 2 was written by the earlier todo preview. Later incompatible schemas must use a higher number.
const TODO_PREVIEW_SCHEMA_VERSION: i64 = 2;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Launcher {
    id: i64,
    computer_id: String,
    kind: String,
    name: String,
    target: String,
    editor: Option<String>,
    last_opened_at: Option<i64>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ComputerProfile {
    id: String,
    name: String,
    platform: String,
    is_current: bool,
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64
}

fn db(app: &AppHandle) -> Result<Connection, String> {
    let dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let mut last_schema_cookie = DATABASE_SCHEMA_COOKIE.lock().map_err(|e| e.to_string())?;
    let mut conn = Connection::open(dir.join("assistant.db")).map_err(|e| e.to_string())?;
    conn.busy_timeout(std::time::Duration::from_secs(2))
        .map_err(|e| e.to_string())?;
    let cookie = sqlite_schema_cookie(&conn)?;
    if last_schema_cookie.is_none() {
        app.state::<database_transfer::DatabaseTransfer>().restore_on_startup(&mut conn, &dir);
        prepare_database(&mut conn, &dir)?;
        *last_schema_cookie = Some(sqlite_schema_cookie(&conn)?);
    } else if *last_schema_cookie != Some(cookie) {
        // Another running copy may have restored an older database since our last command.
        let version = schema_version(&conn)?;
        if needs_schema_update(&conn, version)? {
            prepare_database(&mut conn, &dir)?;
            *last_schema_cookie = Some(sqlite_schema_cookie(&conn)?);
        } else {
            *last_schema_cookie = Some(cookie);
        }
    }
    Ok(conn)
}

fn sqlite_schema_cookie(conn: &Connection) -> Result<i64, String> {
    conn.pragma_query_value(None, "schema_version", |row| row.get(0)).map_err(|e| e.to_string())
}

fn todo_extensions_installed(conn: &Connection) -> Result<bool, String> {
    conn.query_row(
        "SELECT (SELECT count(*) FROM pragma_table_info('todos') WHERE name IN ('scheduled_at','parent_id'))=2
         AND EXISTS(SELECT 1 FROM sqlite_schema WHERE type='index' AND name='todos_parent_id' AND tbl_name='todos')
         AND EXISTS(SELECT 1 FROM sqlite_schema WHERE type='trigger' AND name='promote_todo_children' AND tbl_name='todos')",
        [],
        |row| row.get(0),
    ).map_err(|e| e.to_string())
}

fn schema_version(conn: &Connection) -> Result<i64, String> {
    let version = conn.pragma_query_value(None, "user_version", |row| row.get(0))
        .map_err(|e| e.to_string())?;
    if version > DATABASE_SCHEMA_VERSION
        && !(version == TODO_PREVIEW_SCHEMA_VERSION && todo_extensions_installed(conn)?)
    {
        return Err("数据库由更新版本的桌面小助手创建，请使用更新版本打开。".into());
    }
    Ok(version)
}

fn needs_schema_update(conn: &Connection, version: i64) -> Result<bool, String> {
    Ok(version != DATABASE_SCHEMA_VERSION
        || !todo_extensions_installed(conn)?
        || !documents::todo_images::installed(conn)?
        || !documents::todos::tag_schema_installed(conn)?
        || !browser::bookmarks::schema_installed(conn)?)
}

fn prepare_database(conn: &mut Connection, data_dir: &Path) -> Result<(), String> {
    let version = schema_version(conn)?;
    let needs_update = needs_schema_update(conn, version)?;
    let has_data: bool = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_schema WHERE type='table' AND name NOT LIKE 'sqlite_%')",
        [],
        |row| row.get(0),
    ).map_err(|e| e.to_string())?;
    if has_data {
        if needs_update {
            database_backups::snapshot(conn, data_dir, &format!("before-schema-{version}"))?;
        } else {
            match database_backups::snapshot(conn, data_dir, "startup") {
                Ok(path) => {
                    if let Some(dir) = path.parent() {
                        if let Err(e) = database_backups::prune_startup_backups(dir) {
                            eprintln!("无法整理数据库启动备份：{e}");
                        }
                    }
                }
                Err(e) => eprintln!("{e}"),
            }
        }
    }
    if needs_update {
        initialize_schema(conn)?;
    }
    documents::todo_images::migrate(conn)?;
    Ok(())
}

fn initialize_schema(conn: &mut Connection) -> Result<(), String> {
    let tx = conn
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|e| e.to_string())?;
    let version = schema_version(&tx)?;
    if !needs_schema_update(&tx, version)? {
        return Ok(());
    }
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS todos (
            id INTEGER PRIMARY KEY,
            text TEXT NOT NULL,
            completed INTEGER NOT NULL DEFAULT 0,
            created_at INTEGER NOT NULL
        );
        CREATE TABLE IF NOT EXISTS todo_images (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            todo_id INTEGER NOT NULL REFERENCES todos(id) ON DELETE CASCADE,
            position INTEGER NOT NULL,
            png BLOB NOT NULL
        );
        CREATE INDEX IF NOT EXISTS idx_todo_images_todo ON todo_images(todo_id, position);
        CREATE TRIGGER IF NOT EXISTS delete_todo_images AFTER DELETE ON todos
        BEGIN
            DELETE FROM todo_images WHERE todo_id=OLD.id;
        END;
        CREATE TABLE IF NOT EXISTS notes (
            id INTEGER PRIMARY KEY,
            content TEXT NOT NULL,
            created_at INTEGER NOT NULL,
            updated_at INTEGER NOT NULL
        );
        CREATE TABLE IF NOT EXISTS settings (
            key TEXT PRIMARY KEY,
            value TEXT NOT NULL
        );
        CREATE TABLE IF NOT EXISTS computer_profiles (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            platform TEXT NOT NULL CHECK(platform IN ('windows','macos','linux')),
            created_at INTEGER NOT NULL,
            updated_at INTEGER NOT NULL
        );
        CREATE TABLE IF NOT EXISTS local_binding (
            singleton INTEGER PRIMARY KEY CHECK(singleton = 1),
            installation_id TEXT NOT NULL,
            computer_id TEXT NOT NULL REFERENCES computer_profiles(id)
        );",
    )
    .map_err(|e| e.to_string())?;
    let current: Option<String> = tx
        .query_row(
            "SELECT computer_id FROM local_binding WHERE singleton=1",
            [],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| e.to_string())?;
    let current_id = if let Some(id) = current {
        id
    } else {
        let id = Uuid::new_v4().to_string();
        let name = std::env::var("COMPUTERNAME")
            .or_else(|_| std::env::var("HOSTNAME"))
            .ok()
            .filter(|name| !name.trim().is_empty())
            .unwrap_or_else(|| "这台电脑".into());
        let platform = if cfg!(target_os = "windows") {
            "windows"
        } else if cfg!(target_os = "macos") {
            "macos"
        } else {
            "linux"
        };
        tx.execute("INSERT INTO computer_profiles(id,name,platform,created_at,updated_at) VALUES(?1,?2,?3,?4,?4)",
            params![id, name, platform, now_ms()]).map_err(|e| e.to_string())?;
        tx.execute(
            "INSERT INTO local_binding(singleton,installation_id,computer_id) VALUES(1,?1,?2)",
            params![Uuid::new_v4().to_string(), id],
        )
        .map_err(|e| e.to_string())?;
        id
    };
    let legacy_exists: bool = tx
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name='launchers')",
            [],
            |r| r.get(0),
        )
        .map_err(|e| e.to_string())?;
    let has_computer_id = if legacy_exists {
        let mut stmt = tx
            .prepare("PRAGMA table_info(launchers)")
            .map_err(|e| e.to_string())?;
        let columns = stmt
            .query_map([], |r| r.get::<_, String>(1))
            .map_err(|e| e.to_string())?;
        columns
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?
            .contains(&"computer_id".to_string())
    } else {
        false
    };
    if legacy_exists && !has_computer_id {
        tx.execute_batch("ALTER TABLE launchers RENAME TO launchers_legacy;")
            .map_err(|e| e.to_string())?;
    }
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS launchers (
            id INTEGER PRIMARY KEY,
            sync_id TEXT NOT NULL UNIQUE,
            computer_id TEXT NOT NULL REFERENCES computer_profiles(id),
            kind TEXT NOT NULL CHECK(kind IN ('project','app')),
            name TEXT NOT NULL,
            target TEXT NOT NULL,
            editor TEXT,
            last_opened_at INTEGER,
            created_at INTEGER NOT NULL,
            updated_at INTEGER NOT NULL,
            deleted_at INTEGER
        );
        CREATE INDEX IF NOT EXISTS idx_launchers_computer_kind ON launchers(computer_id,kind);
        CREATE UNIQUE INDEX IF NOT EXISTS idx_launchers_active_target ON launchers(computer_id,kind,target) WHERE deleted_at IS NULL;"
    ).map_err(|e| e.to_string())?;
    if legacy_exists && !has_computer_id {
        let mut stmt = tx
            .prepare("SELECT id,kind,name,target,editor,last_opened_at FROM launchers_legacy")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, Option<String>>(4)?,
                    r.get::<_, Option<i64>>(5)?,
                ))
            })
            .map_err(|e| e.to_string())?;
        let legacy = rows
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        drop(stmt);
        for (id, kind, name, target, editor, last_opened_at) in legacy {
            let kind = if kind == "software" { "app" } else { "project" };
            tx.execute("INSERT INTO launchers(id,sync_id,computer_id,kind,name,target,editor,last_opened_at,created_at,updated_at) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?9)",
                params![id, Uuid::new_v4().to_string(), current_id, kind, name, target, editor, last_opened_at, now_ms()])
                .map_err(|e| e.to_string())?;
        }
        tx.execute_batch("DROP TABLE launchers_legacy;")
            .map_err(|e| e.to_string())?;
    }
    // These fields are optional. Version 1 clients can still read and write the original columns.
    for (column, sql) in [
        ("scheduled_at", "ALTER TABLE todos ADD COLUMN scheduled_at INTEGER"),
        ("parent_id", "ALTER TABLE todos ADD COLUMN parent_id INTEGER REFERENCES todos(id) ON DELETE SET NULL"),
    ] {
        let present: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM pragma_table_info('todos') WHERE name=?1)",
            [column], |row| row.get(0),
        ).map_err(|e| e.to_string())?;
        if !present {
            tx.execute_batch(sql).map_err(|e| e.to_string())?;
        }
    }
    tx.execute_batch(
        "CREATE INDEX IF NOT EXISTS todos_parent_id ON todos(parent_id);
         CREATE TRIGGER IF NOT EXISTS promote_todo_children BEFORE DELETE ON todos
         BEGIN
             UPDATE todos SET parent_id=OLD.parent_id WHERE parent_id=OLD.id;
         END;",
    ).map_err(|e| e.to_string())?;
    documents::todo_images::initialize(&tx)?;
    documents::todos::initialize_tag_schema(&tx)?;
    browser::bookmarks::initialize_schema(&tx)?;
    tx.pragma_update(None, "user_version", DATABASE_SCHEMA_VERSION).map_err(|e| e.to_string())?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(())
}

fn current_computer_id(conn: &Connection) -> Result<String, String> {
    conn.query_row(
        "SELECT computer_id FROM local_binding WHERE singleton=1",
        [],
        |r| r.get(0),
    )
    .map_err(|e| e.to_string())
}

#[tauri::command]
fn list_computers(app: AppHandle) -> Result<Vec<ComputerProfile>, String> {
    let conn = db(&app)?;
    let current_id = current_computer_id(&conn)?;
    let mut stmt = conn.prepare("SELECT id,name,platform FROM computer_profiles ORDER BY CASE WHEN id=?1 THEN 0 ELSE 1 END, created_at, name")
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([&current_id], |r| {
            let id: String = r.get(0)?;
            Ok(ComputerProfile {
                is_current: id == current_id,
                id,
                name: r.get(1)?,
                platform: r.get(2)?,
            })
        })
        .map_err(|e| e.to_string())?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn add_computer(app: AppHandle, name: String, platform: String) -> Result<ComputerProfile, String> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 80 {
        return Err("电脑名称需要在 1～80 个字符之间".into());
    }
    if !["windows", "macos", "linux"].contains(&platform.as_str()) {
        return Err("请选择电脑系统".into());
    }
    let conn = db(&app)?;
    let id = Uuid::new_v4().to_string();
    conn.execute("INSERT INTO computer_profiles(id,name,platform,created_at,updated_at) VALUES(?1,?2,?3,?4,?4)",
        params![id, name, platform, now_ms()]).map_err(|e| e.to_string())?;
    Ok(ComputerProfile {
        id,
        name: name.into(),
        platform,
        is_current: false,
    })
}

#[tauri::command]
fn rename_computer(app: AppHandle, id: String, name: String) -> Result<(), String> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 80 {
        return Err("电脑名称需要在 1～80 个字符之间".into());
    }
    let changed = db(&app)?
        .execute(
            "UPDATE computer_profiles SET name=?1,updated_at=?2 WHERE id=?3",
            params![name, now_ms(), id],
        )
        .map_err(|e| e.to_string())?;
    if changed == 0 {
        return Err("电脑档案不存在".into());
    }
    Ok(())
}

#[tauri::command]
fn delete_computer(app: AppHandle, id: String) -> Result<(), String> {
    let mut conn = db(&app)?;
    if current_computer_id(&conn)? == id {
        return Err("不能删除当前电脑，请先在这台电脑上解绑".into());
    }
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    tx.execute("DELETE FROM launchers WHERE computer_id=?1", [&id])
        .map_err(|e| e.to_string())?;
    let changed = tx
        .execute("DELETE FROM computer_profiles WHERE id=?1", [&id])
        .map_err(|e| e.to_string())?;
    if changed == 0 {
        return Err("电脑档案不存在".into());
    }
    tx.commit().map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
fn list_launchers(
    app: AppHandle,
    kind: String,
    computer_id: String,
) -> Result<Vec<Launcher>, String> {
    if kind != "project" && kind != "app" {
        return Err("未知的入口类型".into());
    }
    let conn = db(&app)?;
    let mut stmt = conn
        .prepare("SELECT id, computer_id, kind, name, target, editor, last_opened_at FROM launchers WHERE kind=?1 AND computer_id=?2 AND deleted_at IS NULL ORDER BY last_opened_at DESC NULLS LAST, name")
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map(params![kind, computer_id], |r| {
            Ok(Launcher {
                id: r.get(0)?,
                computer_id: r.get(1)?,
                kind: r.get(2)?,
                name: r.get(3)?,
                target: r.get(4)?,
                editor: r.get(5)?,
                last_opened_at: r.get(6)?,
            })
        })
        .map_err(|e| e.to_string())?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn save_launcher(
    app: AppHandle,
    id: Option<i64>,
    computer_id: String,
    kind: String,
    name: String,
    target: String,
    editor: Option<String>,
) -> Result<(), String> {
    if kind != "project" && kind != "app" {
        return Err("未知的入口类型".into());
    }
    let name = name.trim();
    let target = target.trim();
    if name.is_empty() || target.is_empty() || name.chars().count() > 100 {
        return Err("请填写有效名称和路径".into());
    }
    let path = Path::new(target);
    if (kind == "project" && !path.is_dir()) || (kind == "app" && !path.is_file() && !path.is_dir())
    {
        return Err("所选项目或软件地址不存在".into());
    }
    let editor = configured_editor(editor.as_deref());
    if kind == "project" && editor.is_some_and(|editor| !Path::new(editor).exists()) {
        return Err("请选择可用的编辑器".into());
    }
    let conn = db(&app)?;
    if current_computer_id(&conn)? != computer_id {
        return Err("只能编辑当前电脑的入口".into());
    }
    let result = if let Some(id) = id {
        conn.execute(
            "UPDATE launchers SET name=?1, target=?2, editor=?3,updated_at=?4 WHERE id=?5 AND kind=?6 AND computer_id=?7 AND deleted_at IS NULL",
            params![name, target, editor, now_ms(), id, kind, computer_id],
        )
    } else {
        conn.execute(
            "INSERT INTO launchers(sync_id,computer_id,kind,name,target,editor,created_at,updated_at) VALUES(?1,?2,?3,?4,?5,?6,?7,?7)",
            params![Uuid::new_v4().to_string(), computer_id, kind, name, target, editor, now_ms()],
        )
    };
    let changed = result.map_err(|e| {
        if e.to_string().contains("UNIQUE") {
            "这个地址已经添加过了".to_string()
        } else {
            e.to_string()
        }
    })?;
    if changed == 0 {
        return Err("入口不存在或不属于当前电脑".into());
    }
    Ok(())
}

#[tauri::command]
fn delete_launcher(app: AppHandle, id: i64) -> Result<(), String> {
    let conn = db(&app)?;
    let current_id = current_computer_id(&conn)?;
    let changed = conn.execute("UPDATE launchers SET deleted_at=?1,updated_at=?1 WHERE id=?2 AND computer_id=?3 AND deleted_at IS NULL", params![now_ms(), id, current_id])
        .map_err(|e| e.to_string())?;
    if changed == 0 {
        return Err("入口不存在或不属于当前电脑".into());
    }
    Ok(())
}

#[tauri::command]
fn launch_entry(app: AppHandle, id: i64) -> Result<(), String> {
    launch_target(app, id, false)
}

#[tauri::command]
fn launch_configured_project_editor(app: AppHandle, id: i64) -> Result<(), String> {
    launch_target(app, id, true)
}

fn launch_target(app: AppHandle, id: i64, configured_only: bool) -> Result<(), String> {
    let conn = db(&app)?;
    let (computer_id, kind, target, editor): (String, String, String, Option<String>) = conn
        .query_row(
            "SELECT computer_id,kind,target,editor FROM launchers WHERE id=?1 AND deleted_at IS NULL",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .optional()
        .map_err(|e| e.to_string())?
        .ok_or("入口不存在")?;
    if current_computer_id(&conn)? != computer_id {
        return Err("只能在所属电脑上打开此入口".into());
    }
    if configured_only && (kind != "project" || configured_editor(editor.as_deref()).is_none()) {
        return Err("请先配置外部编辑器".into());
    }
    let (mut command, error) = launcher_command(&kind, Path::new(&target), editor.as_deref())?;
    command.spawn().map_err(|e| format!("{error}：{e}"))?;
    mark_launcher_opened(&conn, id)
}

fn mark_launcher_opened(conn: &Connection, id: i64) -> Result<(), String> {
    conn.execute(
        "UPDATE launchers SET last_opened_at=?1 WHERE id=?2",
        params![now_ms(), id],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

fn configured_editor(editor: Option<&str>) -> Option<&str> {
    editor.map(str::trim).filter(|path| !path.is_empty())
}

fn launcher_command(kind: &str, target: &Path, editor: Option<&str>) -> Result<(Command, &'static str), String> {
    if !target.exists() || (kind == "project" && !target.is_dir()) {
        return Err("地址已失效，请编辑后重试".into());
    }
    if kind == "project" {
        let Some(editor) = configured_editor(editor) else {
            return Ok((workbench_projects::folder_command(target), "打开文件夹失败"));
        };
        if !Path::new(editor).exists() {
            return Err("编辑器地址已失效，请编辑后重试".into());
        }
        #[cfg(target_os = "macos")]
        let command = {
            let mut c = Command::new("open");
            c.arg("-a").arg(editor).arg(target);
            c
        };
        #[cfg(not(target_os = "macos"))]
        let command = {
            let mut c = Command::new(editor);
            c.arg(target);
            c
        };
        Ok((command, "编辑器启动失败"))
    } else {
        #[cfg(target_os = "macos")]
        let command = {
            let mut c = Command::new("open");
            c.arg(target);
            c
        };
        #[cfg(not(target_os = "macos"))]
        let command = Command::new(target);
        Ok((command, "应用启动失败"))
    }
}

#[tauri::command]
fn get_setting(app: AppHandle, key: String) -> Result<Option<String>, String> {
    settings_file::read(&db(&app)?, &key)
}

#[tauri::command]
fn set_setting(app: AppHandle, key: String, value: String) -> Result<(), String> {
    validate_public_setting(&key, &value)?;
    store_setting(&db(&app)?, &key, &value)?;
    if key == "ui_language" {
        let _ = set_tray_recording(app, TRAY_RECORDING.load(Ordering::Relaxed));
    }
    Ok(())
}

fn validate_public_setting(key: &str, value: &str) -> Result<(), String> {
    if ![
        "ui_language",
        "todo_date_display",
        "todo_grouping",
        "feature_order",
        "feature_visibility",
        "capture_preferences",
        "capture_shortcuts",
        "autostart",
        "start_maximized",
        "mode",
        "page",
        "document_section",
        "workbench_section",
        "selected_computer_id",
        "pinned",
        "window_x",
        "window_y",
    ]
    .contains(&key)
    {
        return Err(format!("设置项「{key}」不支持通过通用设置接口保存"));
    }
    if key == "ui_language" && !["zh-CN", "en", "es"].contains(&value) {
        return Err("Unsupported interface language".into());
    }
    Ok(())
}

// Internal writers call this only after their domain-specific validation.
// It is not an IPC command; protected settings stay inaccessible to set_setting.
fn store_setting(conn: &Connection, key: &str, value: &str) -> Result<(), String> {
    settings_file::store(conn, key, value)
}

async fn stop_for_exit(app: &AppHandle) -> Result<(), String> {
    let handle = app.clone();
    tauri::async_runtime::spawn_blocking(move || tools::stop_recording(&handle))
        .await
        .map_err(|e| e.to_string())??;
    ai_workspace::stop_all().await;
    terminal::stop_all().await;
    Ok(())
}

#[tauri::command]
async fn quit_app(app: AppHandle) -> Result<(), String> {
    stop_for_exit(&app).await?;
    app.exit(0);
    Ok(())
}

pub fn run() {
    // The devtools feature is for browser tabs. Keep app windows debug-only.
    let mut context = tauri::generate_context!();
    for window in &mut context.config_mut().app.windows {
        window.devtools = Some(cfg!(debug_assertions));
    }
    if let Ok(mut target) = REQUESTED_PAGE.lock() {
        *target = page_argument(std::env::args().skip(1));
    }
    tauri::Builder::default()
        // Claim the desktop instance before initializing shortcuts, the tray or
        // any background services. The stdio bridge exits before this builder.
        .plugin(tauri_plugin_single_instance::init(|app, argv, _| {
            if let Some(page) = page_argument(argv) {
                if let Ok(mut target) = REQUESTED_PAGE.lock() {
                    *target = Some(page);
                }
                let _ = app.emit("assistant-navigate", ());
            }
            show_main_window(app);
        }))
        .manage(tools::ToolState::default())
        .manage(database_transfer::DatabaseTransfer::default())
        .manage(releases::Updater::default())
        .plugin(tauri_plugin_dialog::init())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, key, event| {
                    #[cfg(windows)]
                    native_capture_service::shortcut(app, key, event);
                    #[cfg(not(windows))]
                    let _ = (app, key, event);
                })
                .build(),
        )
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            None,
        ))
        .setup(|app| {
            #[cfg(windows)]
            app.manage(native_capture_service::Service::default());
            #[cfg(windows)]
            app.manage(disk_cleanup::DiskCleanup::default());
            reminders::start(app.handle().clone()).map_err(std::io::Error::other)?;
            #[cfg(windows)]
            native_capture_service::sync_shortcuts(app.handle()).map_err(std::io::Error::other)?;
            let show = MenuItem::with_id(app, "show", "显示小助手", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "退出", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show, &quit])?;
            let mut tray = TrayIconBuilder::with_id("assistant")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .tooltip("桌面小助手");
            if let Some(icon) = app.default_window_icon() {
                tray = tray.icon(icon.clone());
            }
            tray.on_tray_icon_event(|tray, event| {
                if matches!(
                    event,
                    TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } | TrayIconEvent::DoubleClick {
                        button: MouseButton::Left,
                        ..
                    }
                ) {
                    show_main_window(tray.app_handle());
                }
            })
            .on_menu_event(|app, event| match event.id.as_ref() {
                "show" => {
                    show_main_window(app);
                }
                "stop-recording" => {
                    let _ = app.emit("tools-stop-recording", ());
                }
                "quit" => {
                    let _ = app.emit("tools-request-quit", ());
                }
                _ => {}
            })
            .build(app)?;
            set_tray_recording(app.handle().clone(), false).map_err(std::io::Error::other)?;
            Ok(())
        })
        .on_window_event(|window, event| {
            #[cfg(windows)]
            if window.label() == "main" && matches!(event, tauri::WindowEvent::Focused(false)) {
                native_capture_service::edit_shortcut(window.app_handle(), None);
            }
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                if window.label().starts_with("capture-pin-") {
                    return;
                }
                api.prevent_close();
                if window.label() == "reminder-alert" {
                    let _ = window.emit("reminder-dismiss", ());
                    return;
                }
                if window.label() == "system-capture" {
                    capture_workspace::cancel_on_close(window.app_handle());
                    return;
                }
                let _ = window.hide();
            }
        })
        .invoke_handler({
        let handle_command: fn(tauri::ipc::Invoke<tauri::Wry>) -> bool = tauri::generate_handler![
            take_requested_page,
            system_metrics::system_metrics,
            browser::browser_navigate,
            browser::browser_present,
            browser::browser_action,
            browser::browser_location,
            browser::browser_close,
            browser::bookmarks::browser_bookmarks,
            browser::bookmarks::browser_create_bookmark_folder,
            browser::bookmarks::browser_save_bookmark,
            file_manager::files_list,
            file_manager::files_locations,
            #[cfg(windows)]
            file_manager::recycle_bin::files_recycle_bin,
            #[cfg(windows)]
            file_manager::recycle_bin::files_restore_recycled_item,
            #[cfg(windows)]
            file_manager::recycle_bin::files_empty_recycle_bin,
            file_manager::files_create_folder,
            file_manager::files_create_file,
            file_manager::files_rename,
            file_manager::files_open,
            file_manager::preview::files_preview_data,
            file_manager::preview::files_preview_workbook,
            file_manager::preview::files_preview_document,
            file_manager::files_validate_selection,
            file_manager::files_validate_save,
            file_manager::files_paste_preview,
            file_manager::files_paste,
            file_manager::files_recycle,
            file_manager::files_archive,
            system_apps::system_apps_list,
            system_apps::system_apps_action,
            code_editor::code_editor_open_folder,
            code_editor::code_editor_list,
            code_editor::code_editor_read,
            code_editor::code_editor_create,
            code_editor::code_editor_save,
            terminal::terminal_load,
            terminal::terminal_save_profile,
            terminal::terminal_delete_profile,
            terminal::terminal_forget_secret,
            terminal::terminal_save_preferences,
            terminal::terminal_open,
            terminal::terminal_git_status,
            terminal::terminal_git_branches,
            terminal::terminal_write,
            terminal::terminal_resize,
            terminal::terminal_ack,
            terminal::terminal_close,
            terminal::ssh::terminal_probe_host,
            terminal::ssh::terminal_trust_host,
            terminal::files::terminal_file_action,
            terminal::files::terminal_transfer,
            terminal::files::terminal_cancel_transfer,
            terminal::ai::terminal_ai_run,
            terminal::ai::terminal_ai_cancel,
            terminal::ai::terminal_ai_approve,
            reminders::timed_tasks,
            reminders::add_timed_task,
            reminders::update_timed_task,
            reminders::change_timed_task,
            reminders::close_reminder_alert,
            reminders::animate_reminder_alert,
            settings_file::read_settings_file,
            database_backups::backup_database_now,
            database_backups::open_database_backups,
            database_backups::open_todo_images_folder,
            database_transfer::export_database,
            database_transfer::preview_database_import,
            database_transfer::discard_database_import,
            database_transfer::queue_database_import,
            database_transfer::take_database_import_result,
            settings_file::validate_settings_json,
            settings_file::save_settings_json,
            settings_file::reveal_settings_file,
            settings_file::open_settings_external,
            ai::ai_settings,
            ai::ai_list_models,
            ai::connection::ai_test_connection,
            ai::ai_save_settings,
            ai::ai_select_model,
            ai::ai_delete_model,
            ai::ai_generate,
            ai_workspace::ai_workspace_load,
            ai_workspace::ai_workspace_save_contact,
            ai_workspace::ai_workspace_save_conversation,
            ai_workspace::ai_workspace_delete,
            ai_workspace::ai_workspace_run,
            ai_workspace::ai_workspace_cancel,
            ai_workspace::ai_workspace_approve,
            ai_cli::ai_cli_detect,
            ai_codex::ai_codex_threads,
            ai_codex::chat::ai_codex_history,
            ai_codex::chat::ai_codex_run,
            ai_codex::chat::ai_codex_control,
            ai_codex::ai_codex_desktop,
            ai_cli::ai_cli_install,
            ai_cli::ai_cli_open,
            ai::ai_cancel,
            ai::ai_sessions,
            ai::ai_save_session,
            ai::ai_delete_session,
            ai::ai_image,
            ai::ai_replace_note,
            ai::ai_add_todos,
            documents::todos::list_todos,
            documents::todos::list_todo_tags,
            documents::todos::create_todo_tag,
            documents::todos::set_todo_tag_color,
            documents::todos::update_todo_tag,
            documents::todos::delete_todo_tag,
            documents::todos::add_todo,
            documents::todos::update_todo,
            documents::todos::save_todo_with_images,
            documents::todos::read_todo_image,
            documents::todos::set_todo_completed,
            documents::todos::move_todo,
            documents::todos::delete_todo,
            documents::notes::list_notes,
            documents::notes::save_note,
            documents::notes::delete_note,
            list_computers,
            add_computer,
            rename_computer,
            delete_computer,
            list_launchers,
            save_launcher,
            delete_launcher,
            launch_entry,
            launch_configured_project_editor,
            workbench_projects::open_workbench_project,
            workbench_projects::open_project_folder,
            workbench_projects::project_git_heads,
            workbench_projects::project_git_branches,
            workbench_projects::switch_project_branch,
            workbench_projects::project_git_status,
            workbench_projects::project_git_update,
            workbench_projects::project_git_summary_input,
            workbench_projects::project_git_commit,
            releases::open_project_repository,
            releases::open_latest_release,
            releases::check_for_update,
            releases::download_update,
            releases::install_update,
            releases::take_update_result,
            get_setting,
            set_setting,
            set_tray_recording,
            restore_main_position,
            persist_main_position,
            tools::tool_displays,
            display_power::turn_off_display,
            #[cfg(windows)]
            disk_cleanup::disk_cleanup_drives,
            #[cfg(windows)]
            disk_cleanup::disk_cleanup_scan,
            #[cfg(windows)]
            disk_cleanup::disk_cleanup_cancel,
            #[cfg(windows)]
            disk_cleanup::disk_cleanup_remove,
            #[cfg(windows)]
            disk_cleanup::disk_cleanup_open_system,
            color_picker::screen_pick_color,
            color_picker::copy_color,
            tools::native_capture_available,
            tools::start_native_capture,
            tools::configure_native_capture,
            tools::native_capture_status,
            tools::native_capture_runtime,
            tools::sync_native_capture_shortcuts,
            tools::register_native_capture_shortcut,
            tools::unregister_native_capture_shortcut,
            tools::edit_native_capture_shortcut,
            tools::control_native_capture,
            tools::native_capture_ocr_result,
            tools::native_capture_pending_ocr,
            tools::start_screen_recording,
            tools::stop_screen_recording,
            tools::screen_recording_status,
            tools::begin_tool_export,
            tools::append_tool_export,
            tools::finish_tool_export,
            tools::reveal_tool_output,
            tools::pause_screen_recording,
            capture_workspace::new_capture_draft,
            capture_workspace::read_capture_draft,
            capture_workspace::save_capture_draft,
            capture_workspace::delete_capture_draft,
            capture_workspace::list_capture_drafts,
            capture_workspace::open_system_capture_editor,
            capture_workspace::capture_window_ready,
            capture_workspace::close_system_capture_editor,
            capture_workspace::pin_capture,
            capture_workspace::close_pinned_capture,
            quit_app
        ];
        move |invoke: tauri::ipc::Invoke<tauri::Wry>| {
            if browser::is_tab(invoke.message.webview_ref().label()) {
                return false;
            }
            handle_command(invoke)
        }
        })
        .run(context)
        .expect("failed to run desktop assistant");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backup_captures_existing_todos_before_migration() {
        let profile = tempfile::tempdir().unwrap();
        let data_dir = profile.path().join("desktop");
        std::fs::create_dir(&data_dir).unwrap();
        let mut conn = Connection::open(data_dir.join("assistant.db")).unwrap();
        conn.query_row("PRAGMA journal_mode = WAL", [], |row| row.get::<_, String>(0)).unwrap();
        conn.execute_batch("CREATE TABLE todos (id INTEGER PRIMARY KEY, text TEXT NOT NULL, completed INTEGER NOT NULL DEFAULT 0, created_at INTEGER NOT NULL);
            INSERT INTO todos VALUES (12, 'existing task', 1, 42);").unwrap();

        prepare_database(&mut conn, &data_dir).unwrap();
        assert_eq!(schema_version(&conn).unwrap(), DATABASE_SCHEMA_VERSION);
        let path = std::fs::read_dir(profile.path().join("desktop-backups")).unwrap().next().unwrap().unwrap().path();
        let backup = Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
        assert_eq!(schema_version(&backup).unwrap(), 0);
        for database in [&backup, &conn] {
            let task = database.query_row("SELECT id, text, completed, created_at FROM todos", [], |row| {
                Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?, row.get::<_, i64>(2)?, row.get::<_, i64>(3)?))
            }).unwrap();
            assert_eq!(task, (12, "existing task".into(), 1, 42));
        }
    }

    #[test]
    fn backup_failure_leaves_the_legacy_schema_untouched() {
        let profile = tempfile::tempdir().unwrap();
        let data_dir = profile.path().join("desktop");
        std::fs::create_dir(&data_dir).unwrap();
        std::fs::write(profile.path().join("desktop-backups"), "blocks backup directory").unwrap();
        let mut conn = Connection::open(data_dir.join("assistant.db")).unwrap();
        conn.execute_batch("CREATE TABLE todos (id INTEGER PRIMARY KEY, text TEXT NOT NULL);
            INSERT INTO todos VALUES (12, 'existing task');").unwrap();

        assert!(prepare_database(&mut conn, &data_dir).is_err());
        assert_eq!(schema_version(&conn).unwrap(), 0);
        let tables: i64 = conn.query_row("SELECT count(*) FROM sqlite_schema WHERE type = 'table'", [], |row| row.get(0)).unwrap();
        assert_eq!(tables, 1);
        let count: i64 = conn.query_row("SELECT count(*) FROM todos", [], |row| row.get(0)).unwrap();
        assert_eq!(count, 1);
    }

    #[test]
    fn shared_database_extends_a_version_one_file_and_keeps_legacy_writes_compatible() {
        let profile = tempfile::tempdir().unwrap();
        let data_dir = profile.path().join("desktop");
        std::fs::create_dir(&data_dir).unwrap();
        let path = data_dir.join("assistant.db");
        let mut current = Connection::open(&path).unwrap();
        current.execute_batch(
            "CREATE TABLE todos(id INTEGER PRIMARY KEY, text TEXT NOT NULL,
                completed INTEGER NOT NULL DEFAULT 0, created_at INTEGER NOT NULL);
             INSERT INTO todos VALUES(12,'Saved before upgrading',0,42);
             PRAGMA user_version=1;",
        ).unwrap();
        prepare_database(&mut current, &data_dir).unwrap();
        assert!(todo_extensions_installed(&current).unwrap());
        initialize_schema(&mut current).unwrap();
        current.execute("UPDATE todos SET scheduled_at=120 WHERE id=12", []).unwrap();

        let legacy = Connection::open(&path).unwrap();
        let version: i64 = legacy.pragma_query_value(None, "user_version", |row| row.get(0)).unwrap();
        assert_eq!(version, 1);
        let before: (String, i64) = legacy.query_row(
            "SELECT text,created_at FROM todos WHERE id=12", [], |row| Ok((row.get(0)?, row.get(1)?)),
        ).unwrap();
        assert_eq!(before, ("Saved before upgrading".into(), 42));
        legacy.execute("UPDATE todos SET text=?1,completed=?2 WHERE id=?3", params!["Edited in v1", 1, 12]).unwrap();
        legacy.execute("INSERT INTO todos(text,created_at) VALUES(?1,?2)", params!["Added in v1", 43]).unwrap();
        let updated: (String, i64, i64) = current.query_row(
            "SELECT text,completed,scheduled_at FROM todos WHERE id=12", [], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        ).unwrap();
        assert_eq!(updated, ("Edited in v1".into(), 1, 120));
        let added: Option<i64> = current.query_row(
            "SELECT scheduled_at FROM todos WHERE text='Added in v1'", [], |row| row.get(0),
        ).unwrap();
        assert_eq!(added, None);
    }

    #[test]
    fn recognizes_the_todo_preview_without_accepting_unknown_future_schemas() {
        let mut conn = Connection::open_in_memory().unwrap();
        conn.pragma_update(None, "user_version", TODO_PREVIEW_SCHEMA_VERSION).unwrap();
        assert!(initialize_schema(&mut conn).is_err());
        conn.pragma_update(None, "user_version", 0).unwrap();
        initialize_schema(&mut conn).unwrap();
        conn.execute(
            "INSERT INTO todos(id,text,created_at,scheduled_at) VALUES(5,'Preview task',20,30)", [],
        ).unwrap();
        conn.pragma_update(None, "user_version", TODO_PREVIEW_SCHEMA_VERSION).unwrap();
        initialize_schema(&mut conn).unwrap();
        assert_eq!(schema_version(&conn).unwrap(), 1);
        let scheduled: i64 = conn.query_row("SELECT scheduled_at FROM todos WHERE id=5", [], |row| row.get(0)).unwrap();
        assert_eq!(scheduled, 30);
        conn.pragma_update(None, "user_version", TODO_PREVIEW_SCHEMA_VERSION + 1).unwrap();
        assert!(initialize_schema(&mut conn).is_err());
    }

    #[test]
    fn adds_tag_tables_to_a_database_that_already_has_the_todo_extensions() {
        let mut conn = Connection::open_in_memory().unwrap();
        initialize_schema(&mut conn).unwrap();
        conn.execute_batch(
            "DROP TRIGGER delete_todo_tag_links;
             DROP TABLE todo_tag_links;
             DROP TABLE todo_tags;
             INSERT INTO todos(id,text,created_at,scheduled_at) VALUES(5,'Existing task',20,30);",
        ).unwrap();

        assert!(todo_extensions_installed(&conn).unwrap());
        assert!(needs_schema_update(&conn, DATABASE_SCHEMA_VERSION).unwrap());
        initialize_schema(&mut conn).unwrap();
        assert!(!needs_schema_update(&conn, DATABASE_SCHEMA_VERSION).unwrap());
        let scheduled: i64 = conn.query_row("SELECT scheduled_at FROM todos WHERE id=5", [], |row| row.get(0)).unwrap();
        assert_eq!(scheduled, 30);
    }

    #[test]
    fn capture_shortcuts_can_be_saved_and_read_back() {
        let mut conn = Connection::open_in_memory().unwrap();
        initialize_schema(&mut conn).unwrap();
        for value in [
            r#"{"screenshot":"Ctrl+Shift+KeyS","recording":"Ctrl+Alt+KeyR"}"#,
            r#"{"screenshot":"","recording":""}"#,
        ] {
            validate_public_setting("capture_shortcuts", value).unwrap();
            store_setting(&conn, "capture_shortcuts", value).unwrap();
            let saved: String = conn
                .query_row(
                    "SELECT value FROM settings WHERE key='capture_shortcuts'",
                    [],
                    |r| r.get(0),
                )
                .unwrap();
            assert_eq!(saved, value);
        }
        assert!(validate_public_setting("ai_config_v2", "{}").is_err());
    }

    #[test]
    fn migrates_legacy_launchers_into_current_computer_once() {
        let mut conn = Connection::open_in_memory().unwrap();
        conn.execute_batch("CREATE TABLE launchers (id INTEGER PRIMARY KEY, kind TEXT NOT NULL CHECK(kind IN ('project','software')), name TEXT NOT NULL, target TEXT NOT NULL, editor TEXT, last_opened_at INTEGER, UNIQUE(kind,target));
            INSERT INTO launchers(id,kind,name,target,editor,last_opened_at) VALUES(7,'project','旧项目','C:/old-project','C:/editor.exe',123);
            INSERT INTO launchers(id,kind,name,target,editor,last_opened_at) VALUES(8,'software','旧软件','C:/old-app.exe',NULL,456);").unwrap();
        initialize_schema(&mut conn).unwrap();
        initialize_schema(&mut conn).unwrap();
        let current = current_computer_id(&conn).unwrap();
        let rows: Vec<(i64, String, String, String, Option<String>, Option<i64>)> = {
            let mut stmt = conn.prepare("SELECT id,computer_id,kind,target,editor,last_opened_at FROM launchers ORDER BY id").unwrap();
            stmt.query_map([], |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                ))
            })
            .unwrap()
            .collect::<Result<Vec<_>, _>>()
            .unwrap()
        };
        assert_eq!(rows.len(), 2);
        assert_eq!(
            rows[0],
            (
                7,
                current.clone(),
                "project".into(),
                "C:/old-project".into(),
                Some("C:/editor.exe".into()),
                Some(123)
            )
        );
        assert_eq!(
            rows[1],
            (
                8,
                current,
                "app".into(),
                "C:/old-app.exe".into(),
                None,
                Some(456)
            )
        );
        conn.execute("UPDATE launchers SET deleted_at=1 WHERE id=8", [])
            .unwrap();
        conn.execute("INSERT INTO launchers(sync_id,computer_id,kind,name,target,created_at,updated_at) VALUES(?1,?2,'app','新应用','C:/old-app.exe',2,2)",
            params![Uuid::new_v4().to_string(), rows[1].1]).unwrap();
    }

    #[test]
    fn projects_without_an_editor_use_the_folder_command() {
        let directory = tempfile::tempdir().unwrap();
        for editor in [None, Some(""), Some("   ")] {
            assert!(configured_editor(editor).is_none());
            let (command, error) = launcher_command("project", directory.path(), editor).unwrap();
            assert_eq!(error, "打开文件夹失败");
            assert_eq!(command.get_program(), workbench_projects::folder_command(directory.path()).get_program());
            assert_eq!(command.get_args().collect::<Vec<_>>(), vec![directory.path().as_os_str()]);
        }
        let editor = std::env::current_exe().unwrap();
        let (command, error) = launcher_command("project", directory.path(), editor.to_str()).unwrap();
        assert_eq!(error, "编辑器启动失败");
        assert_eq!(command.get_args().last(), Some(directory.path().as_os_str()));
        #[cfg(not(target_os = "macos"))]
        assert_eq!(command.get_program(), editor.as_os_str());
    }
}
