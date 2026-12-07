use crate::{db, now_ms};
use rusqlite::{params, Connection};
use serde::Serialize;
use tauri::AppHandle;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Todo {
    id: i64,
    text: String,
    completed: bool,
    created_at: i64,
}

#[tauri::command]
pub(crate) fn list_todos(app: AppHandle) -> Result<Vec<Todo>, String> {
    let conn = db(&app)?;
    let mut stmt = conn
        .prepare("SELECT id, text, completed, created_at FROM todos ORDER BY completed, created_at DESC, id DESC")
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], |r| {
            Ok(Todo {
                id: r.get(0)?,
                text: r.get(1)?,
                completed: r.get::<_, i64>(2)? != 0,
                created_at: r.get(3)?,
            })
        })
        .map_err(|e| e.to_string())?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub(crate) fn add_todo(app: AppHandle, text: String) -> Result<Todo, String> {
    let text = validate_todo_text(&text)?;
    let conn = db(&app)?;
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
    let changed = conn
        .execute("UPDATE todos SET text=?1 WHERE id=?2", params![text, id])
        .map_err(|e| e.to_string())?;
    if changed == 0 {
        return Err("这条待办已不存在".into());
    }
    Ok(text.to_string())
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

    #[test]
    fn editing_todo_preserves_creation_and_completion() {
        let mut conn = Connection::open_in_memory().unwrap();
        initialize_schema(&mut conn).unwrap();
        conn.execute("INSERT INTO todos(id,text,completed,created_at) VALUES(1,'old',1,42)", []).unwrap();

        assert_eq!(update_todo_text(&conn, 1, "  new  ").unwrap(), "new");
        assert!(update_todo_text(&conn, 1, "   ").is_err());
        assert!(update_todo_text(&conn, 2, "missing").is_err());
        let saved: (String, i64, i64) = conn
            .query_row("SELECT text,completed,created_at FROM todos WHERE id=1", [], |row| {
                Ok((row.get(0)?, row.get(1)?, row.get(2)?))
            })
            .unwrap();
        assert_eq!(saved, ("new".into(), 1, 42));
    }
}
