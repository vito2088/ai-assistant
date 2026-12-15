use super::navigation;
use rusqlite::{params, Connection};
use serde::Serialize;
use tauri::{AppHandle, Url};

#[derive(Serialize)]
pub(crate) struct BookmarkFolder {
    id: i64,
    name: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Bookmark {
    id: i64,
    title: String,
    url: String,
    folder_id: Option<i64>,
}

#[derive(Serialize)]
pub(crate) struct BookmarkLibrary {
    folders: Vec<BookmarkFolder>,
    bookmarks: Vec<Bookmark>,
}

pub(crate) fn schema_installed(conn: &Connection) -> Result<bool, String> {
    conn.query_row(
        "SELECT COUNT(*) = 3 FROM sqlite_schema
         WHERE (type='table' AND name IN ('browser_bookmark_folders','browser_bookmarks'))
            OR (type='index' AND name='browser_bookmarks_location_url' AND tbl_name='browser_bookmarks')",
        [],
        |row| row.get(0),
    )
    .map_err(|error| error.to_string())
}

pub(crate) fn initialize_schema(conn: &Connection) -> Result<(), String> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS browser_bookmark_folders (
            id INTEGER PRIMARY KEY CHECK(id > 0),
            name TEXT COLLATE NOCASE NOT NULL UNIQUE
        );
        CREATE TABLE IF NOT EXISTS browser_bookmarks (
            id INTEGER PRIMARY KEY,
            title TEXT NOT NULL,
            url TEXT NOT NULL,
            folder_id INTEGER REFERENCES browser_bookmark_folders(id)
        );
        CREATE UNIQUE INDEX IF NOT EXISTS browser_bookmarks_location_url
            ON browser_bookmarks (COALESCE(folder_id, 0), url);",
    )
    .map_err(|error| error.to_string())
}

fn read_library(conn: &mut Connection) -> rusqlite::Result<BookmarkLibrary> {
    let tx = conn.transaction()?;
    let folders = tx
        .prepare("SELECT id, name FROM browser_bookmark_folders ORDER BY name, id")?
        .query_map([], |row| {
            Ok(BookmarkFolder {
                id: row.get(0)?,
                name: row.get(1)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let bookmarks = tx
        .prepare("SELECT id, title, url, folder_id FROM browser_bookmarks ORDER BY id DESC")?
        .query_map([], |row| {
            Ok(Bookmark {
                id: row.get(0)?,
                title: row.get(1)?,
                url: row.get(2)?,
                folder_id: row.get(3)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    tx.commit()?;
    Ok(BookmarkLibrary { folders, bookmarks })
}

fn create_folder(conn: &Connection, name: &str) -> Result<BookmarkFolder, String> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 100 {
        return Err("请输入 1 到 100 个字符的文件夹名称".into());
    }
    conn.query_row(
        "INSERT INTO browser_bookmark_folders(name) VALUES(?1)
         ON CONFLICT(name) DO UPDATE SET name=browser_bookmark_folders.name RETURNING id, name",
        [name],
        |row| {
            Ok(BookmarkFolder {
                id: row.get(0)?,
                name: row.get(1)?,
            })
        },
    )
    .map_err(|error| error.to_string())
}

fn save_bookmark(
    conn: &Connection,
    url: &str,
    title: &str,
    folder_id: Option<i64>,
    dev_origin: Option<&Url>,
) -> Result<(), String> {
    let url = Url::parse(url.trim()).map_err(|_| "无法在应用内打开此地址")?;
    if !navigation::allowed(&url, dev_origin) {
        return Err("无法在应用内打开此地址".into());
    }
    let title: String = title.trim().chars().take(500).collect();
    let title = if title.is_empty() {
        url.as_str()
    } else {
        &title
    };
    let changed = conn.execute(
        "INSERT INTO browser_bookmarks(title, url, folder_id)
         SELECT ?1, ?2, ?3 WHERE ?3 IS NULL OR EXISTS(SELECT 1 FROM browser_bookmark_folders WHERE id=?3)
         ON CONFLICT DO UPDATE SET title=excluded.title",
        params![title, url.as_str(), folder_id],
    ).map_err(|error| error.to_string())?;
    if changed == 0 {
        return Err("书签文件夹不存在".into());
    }
    Ok(())
}

#[tauri::command]
pub(crate) async fn browser_bookmarks(app: AppHandle) -> Result<BookmarkLibrary, String> {
    read_library(&mut crate::db(&app)?).map_err(|error| error.to_string())
}

#[tauri::command]
pub(crate) async fn browser_create_bookmark_folder(
    app: AppHandle,
    name: String,
) -> Result<BookmarkFolder, String> {
    create_folder(&crate::db(&app)?, &name)
}

#[tauri::command]
pub(crate) async fn browser_save_bookmark(
    app: AppHandle,
    url: String,
    title: String,
    folder_id: Option<i64>,
) -> Result<(), String> {
    save_bookmark(
        &crate::db(&app)?,
        &url,
        &title,
        folder_id,
        app.config().build.dev_url.as_ref(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn root_and_folder_bookmarks_persist_and_repeated_saves_do_not_duplicate() {
        let file = tempfile::NamedTempFile::new().unwrap();
        let mut conn = Connection::open(file.path()).unwrap();
        crate::initialize_schema(&mut conn).unwrap();
        let folder = create_folder(&conn, " Projects ").unwrap();
        assert_eq!(create_folder(&conn, "projects").unwrap().id, folder.id);
        save_bookmark(&conn, "https://example.com", "One", None, None).unwrap();
        save_bookmark(&conn, "https://example.com/", "Updated", None, None).unwrap();
        save_bookmark(
            &conn,
            "https://example.com/",
            "In folder",
            Some(folder.id),
            None,
        )
        .unwrap();
        drop(conn);

        let stored = read_library(&mut Connection::open(file.path()).unwrap()).unwrap();
        assert_eq!(stored.folders.len(), 1);
        assert_eq!(stored.folders[0].name, "Projects");
        assert_eq!(stored.bookmarks.len(), 2);
        assert_eq!(stored.bookmarks[0].folder_id, Some(folder.id));
        assert_eq!(stored.bookmarks[1].folder_id, None);
        assert_eq!(stored.bookmarks[1].title, "Updated");
    }

    #[test]
    fn saving_rejects_unavailable_folders_and_unsupported_addresses() {
        let mut conn = Connection::open_in_memory().unwrap();
        crate::initialize_schema(&mut conn).unwrap();
        assert!(save_bookmark(&conn, "https://example.com", "Page", Some(7), None).is_err());
        assert!(save_bookmark(&conn, "file:///test.html", "Page", None, None).is_err());
        assert!(create_folder(&conn, "  ").is_err());
        assert!(read_library(&mut conn).unwrap().bookmarks.is_empty());
    }
}
