use super::*;
use serde_json::{Value, json};

fn prefs(db: &Connection, key: &str, default: Value) -> Result<Value> {
    use rusqlite::OptionalExtension;
    let raw: Option<String> = db
        .query_row("SELECT value FROM preferences WHERE key=?", [key], |r| {
            r.get(0)
        })
        .optional()?;
    Ok(match raw {
        Some(s) => serde_json::from_str(&s)?,
        None => default,
    })
}
fn save(db: &Connection, key: &str, value: &Value) -> Result<()> {
    db.execute("INSERT INTO preferences(key,value) VALUES(?,?) ON CONFLICT(key) DO UPDATE SET value=excluded.value",params![key,value.to_string()])?;
    Ok(())
}
pub(super) fn merge(src: &Connection, dst: &Connection) -> Result<usize> {
    let mut count = 0;
    if has(src, "launchers", "deleted_at")? && has(src, "local_binding", "computer_id")? {
        let mut q=src.prepare("SELECT target,name,last_opened_at FROM launchers WHERE kind='project' AND deleted_at IS NULL AND computer_id=(SELECT computer_id FROM local_binding LIMIT 1) LIMIT 2000")?;
        let mut rows = q.query([])?;
        while let Some(row) = rows.next()? {
            let path: String = row.get(0)?;
            if !Path::new(&path).is_absolute()
                || path.starts_with(r"\\")
                || path.chars().any(char::is_control)
            {
                continue;
            }
            if dst.execute("INSERT OR IGNORE INTO projects(path) VALUES(?)", [&path])? == 1 {
                dst.execute("INSERT INTO project_launchers(profile,project_id,display_name,last_opened) VALUES(COALESCE((SELECT value FROM preferences WHERE key='machine_profile'),''),?,?,?)",params![dst.last_insert_rowid(),row.get::<_,String>(1)?,row.get::<_,Option<i64>>(2)?])?;
                count += 1;
            }
        }
    }
    if has(src, "browser_bookmarks", "url")? {
        let mut browser = prefs(dst, "browser", json!({}))?;
        if browser.get("bookmarks").is_none() {
            browser["bookmarks"] = json!([])
        }
        if browser.get("folders").is_none() {
            browser["folders"] = json!([])
        }
        let mut q=src.prepare("SELECT b.title,b.url,coalesce(f.name,'') FROM browser_bookmarks b LEFT JOIN browser_bookmark_folders f ON b.folder_id=f.id LIMIT 1000")?;
        let mut rows = q.query([])?;
        while let Some(row) = rows.next()? {
            let (label, url, folder): (String, String, String) =
                (row.get(0)?, row.get(1)?, row.get(2)?);
            if !(url.starts_with("https://") || url.starts_with("http://"))
                || url.len() > 4096
                || url.chars().any(char::is_control)
                || url
                    .split('/')
                    .nth(2)
                    .is_none_or(|h| h.is_empty() || h.contains('@'))
            {
                continue;
            }
            let links = browser["bookmarks"]
                .as_array_mut()
                .context("书签格式异常")?;
            if links.iter().any(|v| v["url"] == url) {
                continue;
            }
            links.push(json!({"label":label,"url":url,"folder":folder}));
            let folders = browser["folders"]
                .as_array_mut()
                .context("书签目录格式异常")?;
            if !folder.is_empty() && !folders.iter().any(|f| *f == folder) {
                folders.push(json!(folder))
            }
            count += 1;
        }
        save(dst, "browser", &browser)?;
    }
    if has(src, "terminal_profiles", "data")? {
        let key = "terminal_profiles_v1";
        let mut book = prefs(dst, key, json!({"last":0,"items":[]}))?;
        let mut last = book["last"].as_u64().context("终端编号异常")?;
        let mut q = src.prepare("SELECT data FROM terminal_profiles LIMIT 100")?;
        let mut rows = q.query([])?;
        while let Some(row) = rows.next()? {
            let Ok(v) = serde_json::from_str::<Value>(&row.get::<_, String>(0)?) else {
                continue;
            };
            if v["kind"] != "local" {
                continue;
            }
            let name = v["name"].as_str().unwrap_or("").trim();
            let kind = match v["shell"].as_str() {
                Some("cmd") => "CMD",
                Some("powershell") => "PowerShell",
                _ => continue,
            };
            let items = book["items"].as_array_mut().context("终端档案格式异常")?;
            if items.len() >= 100
                || name.is_empty()
                || name.chars().count() > 48
                || name.chars().any(char::is_control)
                || items.iter().any(|i| i["name"] == name)
            {
                continue;
            }
            let dir = v["cwd"]
                .as_str()
                .filter(|p| !p.is_empty())
                .map(PathBuf::from)
                .or_else(dirs::home_dir);
            let Some(dir) =
                dir.filter(|p| p.is_absolute() && !p.to_string_lossy().starts_with(r"\\"))
            else {
                continue;
            };
            last = last.checked_add(1).context("终端编号溢出")?;
            items.push(json!({"id":last,"name":name,"kind":kind,"target":"","directory":dir}));
            count += 1;
        }
        book["last"] = json!(last);
        save(dst, key, &book)?;
    }
    Ok(count)
}

#[test]
fn bookmarks_merge_without_overwrite() -> Result<()> {
    let src = Connection::open_in_memory()?;
    src.execute_batch("CREATE TABLE browser_bookmarks(title,url,folder_id);CREATE TABLE browser_bookmark_folders(id,name);INSERT INTO browser_bookmarks VALUES('a','https://example.org',null),('b','file:///skip',null);")?;
    let db = Store::temporary()?;
    save(&db.0, "browser", &json!({"home":"keep"}))?;
    assert_eq!(merge(&src, &db.0)?, 1);
    assert_eq!(merge(&src, &db.0)?, 0);
    assert_eq!(prefs(&db.0, "browser", Value::Null)?["home"], "keep");
    Ok(())
}
