use super::todo_images;
use crate::{db, now_ms};
use base64::{engine::general_purpose::STANDARD, Engine};
use rusqlite::{params, Connection, OptionalExtension, Row, TransactionBehavior};
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    io::Cursor,
};
use tauri::AppHandle;

const MAX_IMAGES: usize = 4;
pub(super) const MAX_IMAGE_BYTES: usize = 8 * 1024 * 1024;
const MAX_TOTAL_IMAGE_BYTES: usize = 20 * 1024 * 1024;
const MAX_IMAGE_EDGE: u32 = 4096;
const MAX_IMAGE_PIXELS: u32 = 12_000_000;
const PNG_PREFIX: &str = "data:image/png;base64,";

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Todo {
    id: i64,
    text: String,
    completed: bool,
    created_at: i64,
    scheduled_at: Option<i64>,
    parent_id: Option<i64>,
    image_ids: Vec<i64>,
    tag_ids: Vec<i64>,
}

impl Todo {
    fn from_row(row: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: row.get(0)?,
            text: row.get(1)?,
            completed: row.get::<_, i64>(2)? != 0,
            created_at: row.get(3)?,
            scheduled_at: row.get(4)?,
            parent_id: row.get(5)?,
            image_ids: Vec::new(),
            tag_ids: Vec::new(),
        })
    }
}

#[derive(Serialize)]
pub(crate) struct TodoTag {
    id: i64,
    name: String,
    color: String,
}

impl TodoTag {
    fn from_row(row: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: row.get(0)?,
            name: row.get(1)?,
            color: row.get(2)?,
        })
    }
}

pub(crate) fn tag_schema_installed(conn: &Connection) -> Result<bool, String> {
    conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM pragma_table_info('todo_tags') WHERE name='color')
           AND (SELECT count(*)=4 FROM sqlite_schema
                WHERE (type='table' AND name IN ('todo_tags','todo_tag_links','todo_tag_sequence'))
                   OR (type='trigger' AND name='delete_todo_tag_links' AND tbl_name='todos'))",
        [],
        |row| row.get(0),
    )
    .map_err(|e| e.to_string())
}

pub(crate) fn initialize_tag_schema(conn: &Connection) -> Result<(), String> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS todo_tags (
             id INTEGER PRIMARY KEY,
             name TEXT NOT NULL,
             name_key TEXT NOT NULL UNIQUE,
             color TEXT NOT NULL DEFAULT 'purple'
         );
         CREATE TABLE IF NOT EXISTS todo_tag_links (
             todo_id INTEGER NOT NULL REFERENCES todos(id) ON DELETE CASCADE,
             tag_id INTEGER NOT NULL REFERENCES todo_tags(id) ON DELETE CASCADE,
             PRIMARY KEY (todo_id, tag_id)
         );
         CREATE TABLE IF NOT EXISTS todo_tag_sequence (
             singleton INTEGER PRIMARY KEY CHECK(singleton=1),
             last_id INTEGER NOT NULL
         );
         INSERT OR IGNORE INTO todo_tag_sequence(singleton, last_id)
             SELECT 1, COALESCE(MAX(id), 0) FROM todo_tags;
         CREATE TRIGGER IF NOT EXISTS delete_todo_tag_links AFTER DELETE ON todos
         BEGIN
             DELETE FROM todo_tag_links WHERE todo_id=OLD.id;
         END;",
    )
    .map_err(|e| e.to_string())?;
    let has_color: bool = conn
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM pragma_table_info('todo_tags') WHERE name='color')",
            [],
            |row| row.get(0),
        )
        .map_err(|e| e.to_string())?;
    if !has_color {
        conn.execute_batch("ALTER TABLE todo_tags ADD COLUMN color TEXT NOT NULL DEFAULT 'purple'")
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[tauri::command]
pub(crate) fn list_todo_tags(app: AppHandle) -> Result<Vec<TodoTag>, String> {
    let conn = db(&app)?;
    let mut stmt = conn
        .prepare("SELECT id, name, color FROM todo_tags ORDER BY id")
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], TodoTag::from_row)
        .map_err(|e| e.to_string())?;
    rows.collect::<Result<_, _>>().map_err(|e| e.to_string())
}

#[tauri::command]
pub(crate) fn create_todo_tag(
    app: AppHandle,
    name: String,
    color: Option<String>,
) -> Result<TodoTag, String> {
    insert_tag(&mut db(&app)?, &name, color.as_deref().unwrap_or("purple"))
}

#[tauri::command]
pub(crate) fn set_todo_tag_color(app: AppHandle, id: i64, color: String) -> Result<TodoTag, String> {
    update_tag(&db(&app)?, id, None, &color)
}

#[tauri::command]
pub(crate) fn update_todo_tag(app: AppHandle, id: i64, name: String, color: String) -> Result<TodoTag, String> {
    update_tag(&db(&app)?, id, Some(&name), &color)
}

#[tauri::command]
pub(crate) fn delete_todo_tag(app: AppHandle, id: i64) -> Result<(), String> {
    delete_tag(&mut db(&app)?, id)
}

fn validate_tag_color(color: &str) -> Result<(), String> {
    match color {
        "purple" | "blue" | "green" | "orange" | "red" | "gray" => Ok(()),
        hex if hex.strip_prefix('#').is_some_and(|value| {
            value.len() == 6 && value.bytes().all(|byte| byte.is_ascii_hexdigit())
        }) => Ok(()),
        _ => Err("请选择可用的标签颜色".into()),
    }
}

fn validate_tag_name(name: &str) -> Result<&str, String> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 24 || name.chars().any(char::is_control) {
        return Err("标签名称需要在 1～24 个字符之间".into());
    }
    Ok(name)
}

fn insert_tag(conn: &mut Connection, name: &str, color: &str) -> Result<TodoTag, String> {
    let name = validate_tag_name(name)?;
    validate_tag_color(color)?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|e| e.to_string())?;
    // Keep IDs unique across deletion so a stale editor cannot refer to a different tag.
    let id: i64 = tx.query_row(
        "UPDATE todo_tag_sequence SET last_id=MAX(last_id, COALESCE((SELECT MAX(id) FROM todo_tags), 0))+1
         WHERE singleton=1 RETURNING last_id",
        [],
        |row| row.get(0),
    ).map_err(|e| e.to_string())?;
    let tag = tx.query_row(
            "INSERT INTO todo_tags(id, name, name_key, color) VALUES(?1, ?2, ?3, ?4) RETURNING id, name, color",
            params![id, name, name.to_lowercase(), color.to_ascii_lowercase()],
            TodoTag::from_row,
        )
        .map_err(tag_write_error)?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(tag)
}

fn tag_write_error(error: rusqlite::Error) -> String {
    match error {
        rusqlite::Error::SqliteFailure(code, _)
            if code.extended_code == rusqlite::ffi::SQLITE_CONSTRAINT_UNIQUE =>
        {
            "已存在同名标签".into()
        }
        other => other.to_string(),
    }
}

fn update_tag(conn: &Connection, id: i64, name: Option<&str>, color: &str) -> Result<TodoTag, String> {
    let name = name.map(validate_tag_name).transpose()?;
    validate_tag_color(color)?;
    conn.query_row(
        "UPDATE todo_tags
         SET name=COALESCE(?1, name), name_key=COALESCE(?2, name_key), color=?3
         WHERE id=?4 RETURNING id, name, color",
        params![name, name.map(str::to_lowercase), color.to_ascii_lowercase(), id],
        TodoTag::from_row,
    )
    .optional()
    .map_err(tag_write_error)?
    .ok_or_else(|| "所选标签已失效，请重新选择".into())
}

fn delete_tag(conn: &mut Connection, id: i64) -> Result<(), String> {
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|e| e.to_string())?;
    tx.execute("UPDATE todo_tag_sequence SET last_id=MAX(last_id, ?1) WHERE singleton=1", [id])
        .map_err(|e| e.to_string())?;
    tx.execute("DELETE FROM todo_tag_links WHERE tag_id=?1", [id])
        .map_err(|e| e.to_string())?;
    let deleted = tx.execute("DELETE FROM todo_tags WHERE id=?1", [id])
        .map_err(|e| e.to_string())?;
    if deleted == 0 {
        return Err("所选标签已失效，请重新选择".into());
    }
    tx.commit().map_err(|e| e.to_string())
}

#[tauri::command]
pub(crate) fn list_todos(app: AppHandle) -> Result<Vec<Todo>, String> {
    let mut conn = db(&app)?;
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    load_todos(&tx)
}

fn load_todos(conn: &Connection) -> Result<Vec<Todo>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT t.id, t.text, t.completed, t.created_at, t.scheduled_at, t.parent_id, i.id
             FROM todos t LEFT JOIN todo_images i ON i.todo_id=t.id
             ORDER BY t.completed, COALESCE(t.scheduled_at, t.created_at) DESC, t.id DESC, i.position, i.id",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], |row| {
            Ok((Todo::from_row(row)?, row.get::<_, Option<i64>>(6)?))
        })
        .map_err(|e| e.to_string())?;
    let mut todos: Vec<Todo> = Vec::new();
    for row in rows {
        let (mut todo, image_id) = row.map_err(|e| e.to_string())?;
        if let Some(previous) = todos.last_mut().filter(|previous| previous.id == todo.id) {
            previous.image_ids.extend(image_id);
        } else {
            todo.image_ids.extend(image_id);
            todos.push(todo);
        }
    }
    let mut links = conn
        .prepare("SELECT todo_id, tag_id FROM todo_tag_links ORDER BY todo_id, tag_id")
        .map_err(|e| e.to_string())?;
    let rows = links
        .query_map([], |row| Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?)))
        .map_err(|e| e.to_string())?;
    let mut tags_by_todo = HashMap::<i64, Vec<i64>>::new();
    for row in rows {
        let (todo_id, tag_id) = row.map_err(|e| e.to_string())?;
        tags_by_todo.entry(todo_id).or_default().push(tag_id);
    }
    for todo in &mut todos {
        todo.tag_ids = tags_by_todo.remove(&todo.id).unwrap_or_default();
    }
    Ok(todos)
}

#[tauri::command]
pub(crate) fn add_todo(app: AppHandle, text: String) -> Result<Todo, String> {
    let text = validate_todo_text(&text)?;
    insert_todo(&db(&app)?, text)
}

fn insert_todo(conn: &Connection, text: &str) -> Result<Todo, String> {
    let created_at = now_ms();
    conn.execute(
        "INSERT INTO todos(text, created_at) VALUES(?1, ?2)",
        params![text, created_at],
    )
    .map_err(|e| e.to_string())?;
    Ok(Todo {
        id: conn.last_insert_rowid(),
        text: text.to_string(),
        completed: false,
        created_at,
        scheduled_at: None,
        parent_id: None,
        image_ids: Vec::new(),
        tag_ids: Vec::new(),
    })
}

fn validate_todo_text(text: &str) -> Result<&str, String> {
    let text = text.trim();
    if text.is_empty() || text.chars().count() > 200 {
        return Err("事项内容需要在 1～200 个字符之间".into());
    }
    Ok(text)
}

#[tauri::command]
pub(crate) fn update_todo(app: AppHandle, id: i64, text: String) -> Result<String, String> {
    update_todo_text(&db(&app)?, id, &text)
}

fn update_todo_text(conn: &Connection, id: i64, text: &str) -> Result<String, String> {
    let text = validate_todo_text(text)?;
    update_text(conn, id, text)?;
    Ok(text.to_string())
}

fn update_text(conn: &Connection, id: i64, text: &str) -> Result<(), String> {
    let changed = conn
        .execute("UPDATE todos SET text=?1 WHERE id=?2", params![text, id])
        .map_err(|e| e.to_string())?;
    if changed == 0 {
        return Err("此事项已不存在".into());
    }
    Ok(())
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub(crate) enum ImageInput {
    Existing {
        id: i64,
    },
    Pasted {
        #[serde(rename = "dataUrl")]
        data_url: String,
    },
}

enum PreparedImage {
    Existing(i64),
    Png(Vec<u8>),
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TodoTime {
    scheduled_at: Option<i64>,
}

#[tauri::command]
pub(crate) async fn save_todo_with_images(
    app: AppHandle,
    id: Option<i64>,
    parent_id: Option<i64>,
    text: String,
    images: Vec<ImageInput>,
    time: Option<TodoTime>,
    tag_ids: Option<Vec<i64>>,
) -> Result<Todo, String> {
    tauri::async_runtime::spawn_blocking(move || {
        save_with_images(&mut db(&app)?, id, parent_id, &text, images, time, tag_ids)
    })
    .await
    .map_err(|error| error.to_string())?
}

fn save_with_images(
    conn: &mut Connection,
    id: Option<i64>,
    parent_id: Option<i64>,
    text: &str,
    images: Vec<ImageInput>,
    time: Option<TodoTime>,
    tag_ids: Option<Vec<i64>>,
) -> Result<Todo, String> {
    let text = text.trim();
    if text.chars().count() > 200 || (text.is_empty() && images.is_empty()) {
        return Err("请输入事项内容或粘贴图片，文字最多 200 个字符".into());
    }
    if images.len() > MAX_IMAGES {
        return Err("每个事项最多保存 4 张图片".into());
    }
    let mut retained = HashSet::new();
    let mut new_bytes = 0;
    let mut prepared = Vec::with_capacity(images.len());
    for image in images {
        match image {
            ImageInput::Existing { id: image_id } if id.is_some() && retained.insert(image_id) => {
                prepared.push(PreparedImage::Existing(image_id));
            }
            ImageInput::Existing { .. } => return Err("事项图片已失效，请重新打开事项".into()),
            ImageInput::Pasted { data_url } => {
                let png = decode_pasted_png(&data_url)?;
                new_bytes += png.len();
                check_total_bytes(new_bytes)?;
                prepared.push(PreparedImage::Png(png));
            }
        }
    }

    let tx = conn
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|e| e.to_string())?;
    let mut todo = if let Some(id) = id {
        update_text(&tx, id, text)?;
        tx.query_row(
            "SELECT id,text,completed,created_at,scheduled_at,parent_id FROM todos WHERE id=?1",
            [id],
            Todo::from_row,
        )
        .map_err(|e| e.to_string())?
    } else {
        let mut created = insert_todo(&tx, text)?;
        if parent_id.is_some() {
            set_todo_parent(&tx, created.id, parent_id)?;
            created.parent_id = parent_id;
        }
        created
    };
    if let Some(time) = time {
        tx.execute(
            "UPDATE todos SET scheduled_at=?1 WHERE id=?2",
            params![time.scheduled_at, todo.id],
        )
        .map_err(|e| e.to_string())?;
        todo.scheduled_at = time.scheduled_at;
    }
    let mut writes = todo_images::Writes::default();
    let mut removed = Vec::new();
    let mut remaining = retained;
    let mut bytes = new_bytes;
    let existing = {
        let mut stmt = tx
            .prepare("SELECT id, COALESCE(byte_size,length(png)), file_name FROM todo_images WHERE todo_id=?1")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([todo.id], |row| {
                Ok((row.get::<_, i64>(0)?, row.get::<_, usize>(1)?, row.get::<_, Option<String>>(2)?))
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?
    };
    for (image_id, length, file_name) in existing {
        if remaining.remove(&image_id) {
            bytes = bytes.checked_add(length).ok_or("事项图片大小无效")?;
            check_total_bytes(bytes)?;
        } else {
            removed.extend(file_name);
            tx.execute(
                "DELETE FROM todo_images WHERE id=?1 AND todo_id=?2",
                params![image_id, todo.id],
            )
            .map_err(|e| e.to_string())?;
        }
    }
    if !remaining.is_empty() {
        return Err("事项图片已失效，请重新打开事项".into());
    }
    for (position, image) in prepared.into_iter().enumerate() {
        match image {
            PreparedImage::Png(png) => {
                let file_name = writes.save(&todo_images::directory(&tx)?, &png)?;
                tx.execute(
                    "INSERT INTO todo_images(todo_id, position, png, file_name, byte_size) VALUES(?1, ?2, X'', ?3, ?4)",
                    params![todo.id, position, file_name, png.len()],
                )
                .map_err(|e| e.to_string())?;
                todo.image_ids.push(tx.last_insert_rowid());
            }
            PreparedImage::Existing(image_id) => {
                tx.execute(
                    "UPDATE todo_images SET position=?1 WHERE id=?2 AND todo_id=?3",
                    params![position, image_id, todo.id],
                )
                .map_err(|e| e.to_string())?;
                todo.image_ids.push(image_id);
            }
        }
    }
    if let Some(mut tag_ids) = tag_ids {
        tag_ids.sort_unstable();
        tag_ids.dedup();
        tx.execute("DELETE FROM todo_tag_links WHERE todo_id=?1", [todo.id])
            .map_err(|e| e.to_string())?;
        for tag_id in &tag_ids {
            let changed = tx
                .execute(
                    "INSERT INTO todo_tag_links(todo_id, tag_id)
                     SELECT ?1, id FROM todo_tags WHERE id=?2",
                    params![todo.id, tag_id],
                )
                .map_err(|e| e.to_string())?;
            if changed == 0 {
                return Err("所选标签已失效，请重新选择".into());
            }
        }
        todo.tag_ids = tag_ids;
    } else if id.is_some() {
        let mut stmt = tx
            .prepare("SELECT tag_id FROM todo_tag_links WHERE todo_id=?1 ORDER BY tag_id")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([todo.id], |row| row.get(0))
            .map_err(|e| e.to_string())?;
        todo.tag_ids = rows.collect::<Result<_, _>>().map_err(|e| e.to_string())?;
    }
    tx.commit().map_err(|e| e.to_string())?;
    writes.commit();
    todo_images::remove_unused(conn, &removed);
    Ok(todo)
}

fn check_total_bytes(bytes: usize) -> Result<(), String> {
    if bytes > MAX_TOTAL_IMAGE_BYTES {
        return Err("每个事项的图片总大小不能超过 20 MB".into());
    }
    Ok(())
}

fn decode_pasted_png(data_url: &str) -> Result<Vec<u8>, String> {
    const INVALID: &str = "无法读取剪贴板图片";
    let encoded = data_url.strip_prefix(PNG_PREFIX).ok_or(INVALID)?;
    if encoded.len() > MAX_IMAGE_BYTES.div_ceil(3) * 4 {
        return Err("单张事项图片不能超过 8 MB".into());
    }
    let bytes = STANDARD.decode(encoded).map_err(|_| INVALID)?;
    if bytes.len() > MAX_IMAGE_BYTES {
        return Err("单张事项图片不能超过 8 MB".into());
    }
    validate_png(&bytes)?;
    Ok(bytes)
}

pub(crate) fn validate_png(bytes: &[u8]) -> Result<(), String> {
    const INVALID: &str = "事项图片不是有效的 PNG";
    let decoder = png::Decoder::new_with_limits(
        Cursor::new(bytes),
        png::Limits {
            bytes: 64 * 1024 * 1024,
        },
    );
    let mut reader = decoder.read_info().map_err(|_| INVALID)?;
    let info = reader.info();
    if info.width > MAX_IMAGE_EDGE
        || info.height > MAX_IMAGE_EDGE
        || info.width.saturating_mul(info.height) > MAX_IMAGE_PIXELS
        || info.animation_control.is_some()
    {
        return Err(INVALID.into());
    }
    let output_size = reader
        .output_buffer_size()
        .filter(|size| *size <= MAX_IMAGE_PIXELS as usize * 4)
        .ok_or(INVALID)?;
    let mut pixels = vec![0; output_size];
    reader.next_frame(&mut pixels).map_err(|_| INVALID)?;
    reader.finish().map_err(|_| INVALID)?;
    Ok(())
}

#[tauri::command]
pub(crate) async fn read_todo_image(
    app: AppHandle,
    todo_id: i64,
    image_id: i64,
) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || image_url(&db(&app)?, todo_id, image_id))
        .await
        .map_err(|error| error.to_string())?
}

fn image_url(conn: &Connection, todo_id: i64, image_id: i64) -> Result<String, String> {
    let (name, size, legacy): (Option<String>, usize, Vec<u8>) = conn
        .query_row(
            "SELECT file_name,COALESCE(byte_size,length(png)),png FROM todo_images WHERE todo_id=?1 AND id=?2",
            params![todo_id, image_id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .map_err(|error| match error {
            rusqlite::Error::QueryReturnedNoRows => "这张事项图片已不存在".into(),
            error => error.to_string(),
        })?;
    let blob = match name {
        Some(name) => todo_images::read(&todo_images::directory(conn)?, &name, size)?,
        None => legacy,
    };
    Ok(format!("{PNG_PREFIX}{}", STANDARD.encode(blob)))
}

#[tauri::command]
pub(crate) fn set_todo_completed(app: AppHandle, id: i64, completed: bool) -> Result<(), String> {
    db(&app)?
        .execute(
            "UPDATE todos SET completed=?1 WHERE id=?2",
            params![completed as i64, id],
        )
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub(crate) fn move_todo(app: AppHandle, id: i64, parent_id: Option<i64>) -> Result<(), String> {
    move_todo_to(&mut db(&app)?, id, parent_id)
}

fn move_todo_to(conn: &mut Connection, id: i64, parent_id: Option<i64>) -> Result<(), String> {
    let tx = conn
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|e| e.to_string())?;
    set_todo_parent(&tx, id, parent_id)?;
    tx.commit().map_err(|e| e.to_string())
}

fn set_todo_parent(tx: &Connection, id: i64, parent_id: Option<i64>) -> Result<(), String> {
    if let Some(parent_id) = parent_id {
        let (depth, cycle): (i64, bool) = tx.query_row(
            "WITH RECURSIVE ancestors(id, parent_id, depth) AS (
                 SELECT id, parent_id, 1 FROM todos WHERE id=?1
                 UNION ALL
                 SELECT t.id, t.parent_id, a.depth+1 FROM todos t JOIN ancestors a ON t.id=a.parent_id WHERE a.depth<4
             )
             SELECT COALESCE(max(depth), 0), count(CASE WHEN id=?2 THEN 1 END)>0 FROM ancestors",
            params![parent_id, id], |row| Ok((row.get(0)?, row.get(1)?)),
        ).map_err(|e| e.to_string())?;
        if depth == 0 {
            return Err("目标事项已不存在".into());
        }
        if cycle {
            return Err("不能移动到自身或自己的子事项下".into());
        }
        let subtree_height: i64 = tx.query_row(
            "WITH RECURSIVE subtree(id, depth) AS (
                 SELECT id, 1 FROM todos WHERE id=?1
                 UNION ALL
                 SELECT t.id, s.depth+1 FROM todos t JOIN subtree s ON t.parent_id=s.id WHERE s.depth<4
             )
             SELECT COALESCE(max(depth), 0) FROM subtree",
            [id], |row| row.get(0),
        ).map_err(|e| e.to_string())?;
        if depth + subtree_height > 3 {
            return Err("事项最多支持三级".into());
        }
    }
    let changed = tx
        .execute(
            "UPDATE todos SET parent_id=?1 WHERE id=?2",
            params![parent_id, id],
        )
        .map_err(|e| e.to_string())?;
    if changed == 0 {
        return Err("此事项已不存在".into());
    }
    Ok(())
}

#[tauri::command]
pub(crate) fn delete_todo(app: AppHandle, id: i64) -> Result<(), String> {
    delete_with_images(&mut db(&app)?, id)
}

fn delete_with_images(conn: &mut Connection, id: i64) -> Result<(), String> {
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate).map_err(|e| e.to_string())?;
    let removed = {
        let mut stmt = tx.prepare("SELECT file_name FROM todo_images WHERE todo_id=?1 AND file_name IS NOT NULL")
            .map_err(|e| e.to_string())?;
        let rows = stmt.query_map([id], |row| row.get(0)).map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<String>, _>>().map_err(|e| e.to_string())?
    };
    tx.execute("DELETE FROM todos WHERE id=?1", params![id]).map_err(|e| e.to_string())?;
    tx.commit().map_err(|e| e.to_string())?;
    todo_images::remove_unused(conn, &removed);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::initialize_schema;

    fn example_png() -> String {
        let mut bytes = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut bytes, 1, 1);
            encoder.set_color(png::ColorType::Rgba);
            let mut writer = encoder.write_header().unwrap();
            writer.write_image_data(&[255, 248, 0, 255]).unwrap();
            writer.finish().unwrap();
        }
        format!("{PNG_PREFIX}{}", STANDARD.encode(bytes))
    }

    #[test]
    fn editing_todo_preserves_creation_and_completion() {
        let mut conn = Connection::open_in_memory().unwrap();
        initialize_schema(&mut conn).unwrap();
        conn.execute(
            "INSERT INTO todos(id,text,completed,created_at) VALUES(1,'old',1,42)",
            [],
        )
        .unwrap();

        assert_eq!(update_todo_text(&conn, 1, "  new  ").unwrap(), "new");
        assert!(update_todo_text(&conn, 1, "   ").is_err());
        assert!(update_todo_text(&conn, 2, "missing").is_err());
        let saved: (String, i64, i64) = conn
            .query_row(
                "SELECT text,completed,created_at FROM todos WHERE id=1",
                [],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .unwrap();
        assert_eq!(saved, ("new".into(), 1, 42));
    }

    #[test]
    fn paste_only_todos_and_image_edits_survive_database_reopen() {
        let sandbox = tempfile::tempdir().unwrap();
        let path = sandbox.path().join("todo.db");
        let mut conn = Connection::open(&path).unwrap();
        initialize_schema(&mut conn).unwrap();
        let old = insert_todo(&conn, "Existing text").unwrap();
        let url = example_png();
        let pasted = || ImageInput::Pasted {
            data_url: url.clone(),
        };
        let work = insert_tag(&mut conn, " Work ", "blue").unwrap();
        let urgent = insert_tag(&mut conn, "紧急", "orange").unwrap();
        assert_eq!(work.name, "Work");
        assert!(insert_tag(&mut conn, "work", "purple").is_err());
        let task = save_with_images(
            &mut conn,
            None,
            None,
            "",
            vec![pasted(), pasted()],
            None,
            Some(vec![urgent.id, work.id, urgent.id]),
        )
        .unwrap();
        let first = task.image_ids[0];
        let second = task.image_ids[1];
        let dir = todo_images::directory(&conn).unwrap();
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        let bytes: usize = conn.query_row("SELECT SUM(length(png)) FROM todo_images", [], |r| r.get(0)).unwrap();
        assert_eq!(bytes, 0);
        assert!(image_url(&conn, old.id, first).is_err());
        conn.execute("UPDATE todos SET completed=1 WHERE id=?1", [task.id])
            .unwrap();
        drop(conn);

        let mut conn = Connection::open(&path).unwrap();
        let listed = load_todos(&conn).unwrap();
        assert!(listed[0].image_ids.is_empty());
        assert!(listed[0].tag_ids.is_empty());
        assert_eq!(listed[1].image_ids, [first, second]);
        assert_eq!(listed[1].tag_ids, [work.id, urgent.id]);
        assert_eq!(image_url(&conn, task.id, second).unwrap(), url);
        let edited = save_with_images(
            &mut conn,
            Some(task.id),
            None,
            "  Screenshot  ",
            vec![ImageInput::Existing { id: second }, pasted()],
            Some(TodoTime {
                scheduled_at: Some(1_000),
            }),
            None,
        )
        .unwrap();
        assert_eq!(edited.text, "Screenshot");
        assert_eq!(edited.created_at, task.created_at);
        assert_eq!(edited.scheduled_at, Some(1_000));
        assert!(edited.completed);
        assert_eq!(edited.image_ids[0], second);
        assert_eq!(edited.tag_ids, [work.id, urgent.id]);
        assert!(image_url(&conn, task.id, first).is_err());
        assert!(image_url(&conn, task.id, edited.image_ids[1]).is_ok());

        conn.pragma_update(None, "foreign_keys", false).unwrap();
        delete_with_images(&mut conn, task.id).unwrap();
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);
        assert_eq!(
            conn.query_row("SELECT count(*) FROM todo_images", [], |r| r
                .get::<_, i64>(0))
                .unwrap(),
            0
        );
        assert_eq!(
            conn.query_row("SELECT count(*) FROM todo_tag_links", [], |row| row.get::<_, i64>(0))
                .unwrap(),
            0
        );
        assert_eq!(
            conn.query_row("SELECT count(*) FROM todo_tags", [], |row| row.get::<_, i64>(0))
                .unwrap(),
            2
        );
    }

    #[test]
    fn failed_save_rolls_back_files_and_migration_is_recoverable() {
        let sandbox = tempfile::tempdir().unwrap();
        let mut conn = Connection::open(sandbox.path().join("todo.db")).unwrap();
        initialize_schema(&mut conn).unwrap();
        let pasted = || ImageInput::Pasted { data_url: example_png() };
        assert!(save_with_images(&mut conn,None,None,"",vec![pasted()],None,Some(vec![999])).is_err());
        let dir = todo_images::directory(&conn).unwrap();
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(),0);
        let saved = insert_todo(&conn, "old").unwrap();
        let png = decode_pasted_png(&example_png()).unwrap();
        conn.execute("INSERT INTO todo_images(todo_id,position,png) VALUES (?1,0,?2)",params![saved.id,png]).unwrap();
        std::fs::remove_dir(&dir).unwrap();
        std::fs::write(&dir,b"occupied").unwrap();
        assert!(todo_images::migrate(&mut conn).is_err());
        assert_eq!(image_url(&conn,saved.id,1).unwrap(),example_png());
        std::fs::remove_file(&dir).unwrap();
        todo_images::migrate(&mut conn).unwrap();
        assert_eq!(image_url(&conn,saved.id,1).unwrap(),example_png());
        let other = save_with_images(&mut conn,None,None,"",vec![pasted()],None,None).unwrap();
        delete_with_images(&mut conn,saved.id).unwrap();
        assert_eq!(image_url(&conn,other.id,other.image_ids[0]).unwrap(),example_png());
        delete_with_images(&mut conn,other.id).unwrap();
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(),0);
    }

    #[test]
    fn rejected_attachments_leave_saved_text_and_images_unchanged() {
        let sandbox = tempfile::tempdir().unwrap();
        let mut conn = Connection::open(sandbox.path().join("todo.db")).unwrap();
        initialize_schema(&mut conn).unwrap();
        let task = save_with_images(
            &mut conn,
            None,
            None,
            "Original",
            vec![ImageInput::Pasted {
                data_url: example_png(),
            }],
            None,
            None,
        )
        .unwrap();
        let another = insert_todo(&conn, "Other task").unwrap();
        for input in [
            ImageInput::Existing { id: i64::MAX },
            ImageInput::Pasted {
                data_url: "data:image/svg+xml;base64,PHN2Zz4=".into(),
            },
            ImageInput::Pasted {
                data_url: format!("{PNG_PREFIX}AAAA"),
            },
        ] {
            assert!(
                save_with_images(&mut conn, Some(task.id), None, "Discarded", vec![input], None, None).is_err()
            );
        }
        assert!(save_with_images(
            &mut conn,
            Some(another.id),
            None,
            "Wrong owner",
            vec![ImageInput::Existing {
                id: task.image_ids[0]
            }],
            None,
            None,
        )
        .is_err());
        assert!(save_with_images(&mut conn, Some(task.id), None, " ", vec![], None, None).is_err());
        let listed = load_todos(&conn).unwrap();
        let retained = listed.iter().find(|saved| saved.id == task.id).unwrap();
        assert_eq!(retained.text, "Original");
        assert_eq!(retained.image_ids, task.image_ids);
        assert!(image_url(&conn, task.id, task.image_ids[0]).is_ok());
    }

    #[test]
    fn invalid_tags_roll_back_the_task_and_empty_selection_removes_links() {
        let mut conn = Connection::open_in_memory().unwrap();
        initialize_schema(&mut conn).unwrap();
        let tag = insert_tag(&mut conn, "Personal", "purple").unwrap();
        let task = save_with_images(&mut conn, None, None, "Original", vec![], None, Some(vec![tag.id])).unwrap();
        let failed = save_with_images(&mut conn, Some(task.id), None, "Discarded", vec![], None, Some(vec![i64::MAX]));
        assert!(failed.is_err());
        let tasks = load_todos(&conn).unwrap();
        assert_eq!(tasks[0].text, "Original");
        assert_eq!(tasks[0].tag_ids, [tag.id]);
        let edited = save_with_images(&mut conn, Some(task.id), None, "Updated", vec![], None, Some(vec![])).unwrap();
        assert!(edited.tag_ids.is_empty());
        assert!(load_todos(&conn).unwrap()[0].tag_ids.is_empty());
    }

    #[test]
    fn migrated_tags_can_be_renamed_recolored_and_deleted_without_replacing_their_tasks() {
        let mut conn = Connection::open_in_memory().unwrap();
        initialize_schema(&mut conn).unwrap();
        let tag = insert_tag(&mut conn, "Work", "purple").unwrap();
        let task = save_with_images(
            &mut conn, None, None, "Plan", vec![], None, Some(vec![tag.id]),
        ).unwrap();
        conn.execute_batch("ALTER TABLE todo_tags DROP COLUMN color; DROP TABLE todo_tag_sequence").unwrap();
        assert!(!tag_schema_installed(&conn).unwrap());
        initialize_schema(&mut conn).unwrap();
        assert!(tag_schema_installed(&conn).unwrap());
        let load_tag = |conn: &Connection| conn.query_row(
            "SELECT id, name, color FROM todo_tags WHERE id=?1", [tag.id], TodoTag::from_row,
        ).unwrap();
        assert_eq!(load_tag(&conn).color, "purple");
        let edited = update_tag(&conn, tag.id, Some(" Projects "), "#91AF02").unwrap();
        assert_eq!(edited.id, tag.id);
        assert_eq!(edited.name, "Projects");
        assert_eq!(edited.color, "#91af02");
        let another = insert_tag(&mut conn, "Personal", "#516ab2").unwrap();
        assert!(update_tag(&conn, tag.id, Some("Personal"), "blue").is_err());
        assert!(update_tag(&conn, tag.id, None, "#12x456").is_err());
        assert_eq!(load_tag(&conn).color, "#91af02");
        assert_eq!(load_todos(&conn).unwrap()[0].tag_ids, task.tag_ids);

        conn.pragma_update(None, "foreign_keys", false).unwrap();
        delete_tag(&mut conn, another.id).unwrap();
        delete_tag(&mut conn, tag.id).unwrap();
        let replacement = insert_tag(&mut conn, "Projects", "green").unwrap();
        assert!(replacement.id > another.id);
        assert_eq!(
            conn.query_row("SELECT count(*) FROM todo_tag_links", [], |row| row.get::<_, i64>(0)).unwrap(),
            0
        );
        let tasks = load_todos(&conn).unwrap();
        assert_eq!(tasks[0].id, task.id);
        assert!(tasks[0].tag_ids.is_empty());
    }

    #[test]
    fn creating_subitems_saves_the_parent_and_rejects_invalid_trees_atomically() {
        let mut conn = Connection::open_in_memory().unwrap();
        initialize_schema(&mut conn).unwrap();
        let root = insert_todo(&conn, "root").unwrap().id;
        let add = |conn: &mut Connection, parent| {
            save_with_images(conn, None, Some(parent), "child", vec![], None, None)
        };
        let child = add(&mut conn, root).unwrap();
        let leaf = add(&mut conn, child.id).unwrap();
        assert_eq!(child.parent_id, Some(root));
        assert_eq!(leaf.parent_id, Some(child.id));
        assert!(add(&mut conn, leaf.id).is_err());
        assert!(add(&mut conn, 9999).is_err());
        let rows = load_todos(&conn).unwrap();
        assert_eq!(rows.len(), 3);
        assert_eq!(rows.iter().find(|row| row.id == leaf.id).unwrap().parent_id, Some(child.id));
    }

    #[test]
    fn rejects_a_fourth_level_and_cycles_and_preserves_children_on_delete() {
        let mut conn = Connection::open_in_memory().unwrap();
        initialize_schema(&mut conn).unwrap();
        let root = insert_todo(&conn, "root").unwrap().id;
        let middle = insert_todo(&conn, "middle").unwrap().id;
        let leaf = insert_todo(&conn, "leaf").unwrap().id;
        let other = insert_todo(&conn, "other").unwrap().id;
        move_todo_to(&mut conn, middle, Some(root)).unwrap();
        move_todo_to(&mut conn, leaf, Some(middle)).unwrap();
        assert!(move_todo_to(&mut conn, other, Some(leaf)).is_err());
        assert!(move_todo_to(&mut conn, root, Some(other)).is_err());
        assert!(move_todo_to(&mut conn, root, Some(leaf)).is_err());
        let parent = |conn: &Connection, id| {
            load_todos(conn)
                .unwrap()
                .into_iter()
                .find(|todo| todo.id == id)
                .unwrap()
                .parent_id
        };
        assert_eq!(parent(&conn, leaf), Some(middle));
        conn.execute("DELETE FROM todos WHERE id=?1", [middle])
            .unwrap();
        assert_eq!(parent(&conn, leaf), Some(root));
        move_todo_to(&mut conn, leaf, None).unwrap();
        assert_eq!(parent(&conn, leaf), None);
    }
}
