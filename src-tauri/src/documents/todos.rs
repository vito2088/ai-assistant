use crate::{db, now_ms};
use base64::{engine::general_purpose::STANDARD, Engine};
use rusqlite::{params, Connection, Row, TransactionBehavior};
use serde::{Deserialize, Serialize};
use std::{collections::HashSet, io::Cursor};
use tauri::AppHandle;

const MAX_IMAGES: usize = 4;
const MAX_IMAGE_BYTES: usize = 8 * 1024 * 1024;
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
    image_ids: Vec<i64>,
}

impl Todo {
    fn from_row(row: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: row.get(0)?,
            text: row.get(1)?,
            completed: row.get::<_, i64>(2)? != 0,
            created_at: row.get(3)?,
            image_ids: Vec::new(),
        })
    }
}

#[tauri::command]
pub(crate) fn list_todos(app: AppHandle) -> Result<Vec<Todo>, String> {
    load_todos(&db(&app)?)
}

fn load_todos(conn: &Connection) -> Result<Vec<Todo>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT t.id, t.text, t.completed, t.created_at, i.id
             FROM todos t LEFT JOIN todo_images i ON i.todo_id=t.id
             ORDER BY t.completed, t.created_at DESC, t.id DESC, i.position, i.id",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], |row| {
            Ok((Todo::from_row(row)?, row.get::<_, Option<i64>>(4)?))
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
        image_ids: Vec::new(),
    })
}

fn validate_todo_text(text: &str) -> Result<&str, String> {
    let text = text.trim();
    if text.is_empty() || text.chars().count() > 200 {
        return Err("待办内容需要在 1～200 个字符之间".into());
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
        return Err("这条待办已不存在".into());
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

#[tauri::command]
pub(crate) async fn save_todo_with_images(
    app: AppHandle,
    id: Option<i64>,
    text: String,
    images: Vec<ImageInput>,
) -> Result<Todo, String> {
    tauri::async_runtime::spawn_blocking(move || {
        save_with_images(&mut db(&app)?, id, &text, images)
    })
    .await
    .map_err(|error| error.to_string())?
}

fn save_with_images(
    conn: &mut Connection,
    id: Option<i64>,
    text: &str,
    images: Vec<ImageInput>,
) -> Result<Todo, String> {
    let text = text.trim();
    if text.chars().count() > 200 || (text.is_empty() && images.is_empty()) {
        return Err("请输入待办内容或粘贴图片，文字最多 200 个字符".into());
    }
    if images.len() > MAX_IMAGES {
        return Err("每条待办最多保存 4 张图片".into());
    }
    let mut retained = HashSet::new();
    let mut new_bytes = 0;
    let mut prepared = Vec::with_capacity(images.len());
    for image in images {
        match image {
            ImageInput::Existing { id: image_id } if id.is_some() && retained.insert(image_id) => {
                prepared.push(PreparedImage::Existing(image_id));
            }
            ImageInput::Existing { .. } => return Err("待办图片已失效，请重新打开待办".into()),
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
            "SELECT id,text,completed,created_at FROM todos WHERE id=?1",
            [id],
            Todo::from_row,
        )
        .map_err(|e| e.to_string())?
    } else {
        insert_todo(&tx, text)?
    };
    let mut remaining = retained;
    let mut bytes = new_bytes;
    let existing = {
        let mut stmt = tx
            .prepare("SELECT id, length(png) FROM todo_images WHERE todo_id=?1")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([todo.id], |row| {
                Ok((row.get::<_, i64>(0)?, row.get::<_, usize>(1)?))
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?
    };
    for (image_id, length) in existing {
        if remaining.remove(&image_id) {
            bytes += length;
            check_total_bytes(bytes)?;
        } else {
            tx.execute(
                "DELETE FROM todo_images WHERE id=?1 AND todo_id=?2",
                params![image_id, todo.id],
            )
            .map_err(|e| e.to_string())?;
        }
    }
    if !remaining.is_empty() {
        return Err("待办图片已失效，请重新打开待办".into());
    }
    for (position, image) in prepared.into_iter().enumerate() {
        match image {
            PreparedImage::Png(png) => {
                tx.execute(
                    "INSERT INTO todo_images(todo_id, position, png) VALUES(?1, ?2, ?3)",
                    params![todo.id, position, png],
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
    tx.commit().map_err(|e| e.to_string())?;
    Ok(todo)
}

fn check_total_bytes(bytes: usize) -> Result<(), String> {
    if bytes > MAX_TOTAL_IMAGE_BYTES {
        return Err("每条待办的图片总大小不能超过 20 MB".into());
    }
    Ok(())
}

fn decode_pasted_png(data_url: &str) -> Result<Vec<u8>, String> {
    const INVALID: &str = "无法读取剪贴板图片";
    let encoded = data_url.strip_prefix(PNG_PREFIX).ok_or(INVALID)?;
    if encoded.len() > MAX_IMAGE_BYTES.div_ceil(3) * 4 {
        return Err("单张待办图片不能超过 8 MB".into());
    }
    let bytes = STANDARD.decode(encoded).map_err(|_| INVALID)?;
    if bytes.len() > MAX_IMAGE_BYTES {
        return Err("单张待办图片不能超过 8 MB".into());
    }
    let decoder = png::Decoder::new_with_limits(
        Cursor::new(&bytes),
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
    Ok(bytes)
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
    let blob: Vec<u8> = conn
        .query_row(
            "SELECT png FROM todo_images WHERE todo_id=?1 AND id=?2",
            params![todo_id, image_id],
            |row| row.get(0),
        )
        .map_err(|error| match error {
            rusqlite::Error::QueryReturnedNoRows => "这张待办图片已不存在".into(),
            error => error.to_string(),
        })?;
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
pub(crate) fn delete_todo(app: AppHandle, id: i64) -> Result<(), String> {
    db(&app)?
        .execute("DELETE FROM todos WHERE id=?1", params![id])
        .map_err(|e| e.to_string())?;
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
        let task = save_with_images(&mut conn, None, "", vec![pasted(), pasted()]).unwrap();
        let first = task.image_ids[0];
        let second = task.image_ids[1];
        assert!(image_url(&conn, old.id, first).is_err());
        conn.execute("UPDATE todos SET completed=1 WHERE id=?1", [task.id])
            .unwrap();
        drop(conn);

        let mut conn = Connection::open(&path).unwrap();
        let listed = load_todos(&conn).unwrap();
        assert!(listed[0].image_ids.is_empty());
        assert_eq!(listed[1].image_ids, [first, second]);
        assert_eq!(image_url(&conn, task.id, second).unwrap(), url);
        let edited = save_with_images(
            &mut conn,
            Some(task.id),
            "  Screenshot  ",
            vec![ImageInput::Existing { id: second }, pasted()],
        )
        .unwrap();
        assert_eq!(edited.text, "Screenshot");
        assert_eq!(edited.created_at, task.created_at);
        assert!(edited.completed);
        assert_eq!(edited.image_ids[0], second);
        assert!(image_url(&conn, task.id, first).is_err());
        assert!(image_url(&conn, task.id, edited.image_ids[1]).is_ok());

        conn.pragma_update(None, "foreign_keys", false).unwrap();
        conn.execute("DELETE FROM todos WHERE id=?1", [task.id])
            .unwrap();
        assert_eq!(
            conn.query_row("SELECT count(*) FROM todo_images", [], |r| r
                .get::<_, i64>(0))
                .unwrap(),
            0
        );
    }

    #[test]
    fn rejected_attachments_leave_saved_text_and_images_unchanged() {
        let mut conn = Connection::open_in_memory().unwrap();
        initialize_schema(&mut conn).unwrap();
        let task = save_with_images(
            &mut conn,
            None,
            "Original",
            vec![ImageInput::Pasted {
                data_url: example_png(),
            }],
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
            assert!(save_with_images(&mut conn, Some(task.id), "Discarded", vec![input]).is_err());
        }
        assert!(save_with_images(
            &mut conn,
            Some(another.id),
            "Wrong owner",
            vec![ImageInput::Existing {
                id: task.image_ids[0]
            }],
        )
        .is_err());
        assert!(save_with_images(&mut conn, Some(task.id), " ", vec![]).is_err());
        let listed = load_todos(&conn).unwrap();
        let retained = listed.iter().find(|saved| saved.id == task.id).unwrap();
        assert_eq!(retained.text, "Original");
        assert_eq!(retained.image_ids, task.image_ids);
        assert!(image_url(&conn, task.id, task.image_ids[0]).is_ok());
    }
}
