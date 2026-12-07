use crate::{db, now_ms};
use rusqlite::params;
use serde::Serialize;
use tauri::AppHandle;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Note {
    id: i64,
    content: String,
    created_at: i64,
    updated_at: i64,
}

#[tauri::command]
pub(crate) fn list_notes(app: AppHandle) -> Result<Vec<Note>, String> {
    let conn = db(&app)?;
    let mut stmt = conn
        .prepare("SELECT id, content, created_at, updated_at FROM notes ORDER BY updated_at DESC, id DESC")
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], |r| {
            Ok(Note {
                id: r.get(0)?,
                content: r.get(1)?,
                created_at: r.get(2)?,
                updated_at: r.get(3)?,
            })
        })
        .map_err(|e| e.to_string())?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub(crate) fn save_note(app: AppHandle, id: Option<i64>, content: String) -> Result<Note, String> {
    let content = content.trim();
    if content.is_empty() || content.chars().count() > 2000 {
        return Err("速记内容需要在 1～2000 个字符之间".into());
    }
    let conn = db(&app)?;
    let updated_at = now_ms();
    let note_id = if let Some(id) = id {
        let changed = conn
            .execute(
                "UPDATE notes SET content=?1, updated_at=?2 WHERE id=?3",
                params![content, updated_at, id],
            )
            .map_err(|e| e.to_string())?;
        if changed == 0 {
            return Err("速记不存在或已被删除".into());
        }
        id
    } else {
        conn.execute(
            "INSERT INTO notes(content, created_at, updated_at) VALUES(?1, ?2, ?2)",
            params![content, updated_at],
        )
        .map_err(|e| e.to_string())?;
        conn.last_insert_rowid()
    };
    conn.query_row(
        "SELECT id, content, created_at, updated_at FROM notes WHERE id=?1",
        [note_id],
        |r| {
            Ok(Note {
                id: r.get(0)?,
                content: r.get(1)?,
                created_at: r.get(2)?,
                updated_at: r.get(3)?,
            })
        },
    )
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub(crate) fn delete_note(app: AppHandle, id: i64) -> Result<(), String> {
    db(&app)?
        .execute("DELETE FROM notes WHERE id=?1", params![id])
        .map_err(|e| e.to_string())?;
    Ok(())
}
