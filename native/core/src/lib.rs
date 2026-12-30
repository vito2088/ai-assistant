//! Local document storage shared independently of desktop runtimes.
use anyhow::{Context, Result, ensure};
use chrono::Utc;
pub mod assistant;
pub mod backup;
pub mod branch;
mod calculator;
pub mod collaboration;
pub mod legacy;
mod organize;
mod planner;
pub mod reminders;
pub use calculator::calculate;
mod projects;
pub use planner::parse_day;
pub use projects::Project;
use rusqlite::{Connection, OpenFlags, params};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Todo,
    Note,
}

#[derive(Debug)]
pub struct Entry {
    pub id: i64,
    pub body: String,
    pub done: bool,
    pub starred: bool,
    pub parent: Option<i64>,
    pub depth: u8,
    pub category: String,
    pub labels: String,
    pub image: bool,
    pub image_count: usize,
    pub due: Option<chrono::NaiveDate>,
    pub time: i64,
}

impl Entry {
    pub fn tags(&self) -> Vec<&str> {
        self.body
            .split_whitespace()
            .chain(self.labels.split_whitespace())
            .filter(|w| w.starts_with('#') && w.len() > 1 && !w.starts_with("##"))
            .collect()
    }
}

fn hierarchy(rows: Vec<Entry>) -> Vec<Entry> {
    let mut groups = std::collections::HashMap::<Option<i64>, Vec<Entry>>::new();
    let mut out = Vec::with_capacity(rows.len());
    for row in rows {
        groups.entry(row.parent).or_default().push(row);
    }
    fn append(
        groups: &mut std::collections::HashMap<Option<i64>, Vec<Entry>>,
        out: &mut Vec<Entry>,
        parent: Option<i64>,
        depth: u8,
    ) {
        for mut row in groups.remove(&parent).unwrap_or_default() {
            let id = row.id;
            row.depth = depth;
            out.push(row);
            if depth < 2 {
                append(groups, out, Some(id), depth + 1)
            }
        }
    }
    append(&mut groups, &mut out, None, 0);
    out.extend(groups.into_values().flatten());
    out
}

pub struct Store(Connection);

pub fn legacy_path() -> Option<PathBuf> {
    Some(
        dirs::data_dir()?
            .join("com.myassistant.desktop")
            .join("assistant.db"),
    )
}

impl Store {
    pub fn temporary() -> Result<Self> {
        Self::init(Connection::open_in_memory()?)
    }

    pub fn open() -> Result<Self> {
        let dir = dirs::data_dir()
            .context("无法定位应用数据目录")?
            .join("com.myassistant.native");
        std::fs::create_dir_all(&dir)?;
        Self::init(Connection::open(dir.join("assistant.db"))?)
    }

    fn init(conn: Connection) -> Result<Self> {
        conn.execute_batch(
            "PRAGMA foreign_keys=ON;
             CREATE TABLE IF NOT EXISTS todos(
                id INTEGER PRIMARY KEY AUTOINCREMENT, text TEXT NOT NULL,
                completed INTEGER NOT NULL DEFAULT 0, created_at INTEGER NOT NULL);
             CREATE TABLE IF NOT EXISTS notes(
                id INTEGER PRIMARY KEY AUTOINCREMENT, content TEXT NOT NULL,
                created_at INTEGER NOT NULL, updated_at INTEGER NOT NULL);
             CREATE TABLE IF NOT EXISTS machine_profiles(name TEXT PRIMARY KEY);
             CREATE TABLE IF NOT EXISTS machine_paths(profile TEXT NOT NULL,project_id INTEGER NOT NULL,directory TEXT NOT NULL,PRIMARY KEY(profile,project_id));
             CREATE TABLE IF NOT EXISTS project_groups(project INTEGER PRIMARY KEY, machine TEXT NOT NULL, workspace TEXT NOT NULL);
             CREATE TABLE IF NOT EXISTS projects(id INTEGER PRIMARY KEY AUTOINCREMENT, path TEXT NOT NULL UNIQUE COLLATE NOCASE, favorite INTEGER NOT NULL DEFAULT 0);
             CREATE TABLE IF NOT EXISTS project_launchers(
                profile TEXT NOT NULL, project_id INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
                display_name TEXT NOT NULL DEFAULT '', editor TEXT, last_opened INTEGER,
                PRIMARY KEY(profile, project_id));
             CREATE TRIGGER IF NOT EXISTS cleanup_machine_paths AFTER DELETE ON projects BEGIN DELETE FROM machine_paths WHERE project_id=old.id;END;
             CREATE TRIGGER IF NOT EXISTS cleanup_project_groups AFTER DELETE ON projects BEGIN DELETE FROM project_groups WHERE project=OLD.id; END;
             CREATE TABLE IF NOT EXISTS imports(source TEXT PRIMARY KEY);
             CREATE TABLE IF NOT EXISTS reminders(id INTEGER PRIMARY KEY AUTOINCREMENT,text TEXT NOT NULL, at INTEGER NOT NULL);
             CREATE TABLE IF NOT EXISTS entry_details(note INTEGER NOT NULL,record INTEGER NOT NULL,category TEXT NOT NULL DEFAULT '',labels TEXT NOT NULL DEFAULT '',picture BLOB,position INTEGER,PRIMARY KEY(note,record));
             CREATE TABLE IF NOT EXISTS entry_images(id INTEGER PRIMARY KEY AUTOINCREMENT,note INTEGER NOT NULL,record INTEGER NOT NULL,data BLOB NOT NULL);
             CREATE INDEX IF NOT EXISTS entry_images_record ON entry_images(note,record);
             CREATE TRIGGER IF NOT EXISTS clean_todo_images AFTER DELETE ON todos BEGIN DELETE FROM entry_images WHERE note=0 AND record=old.id;END;
             CREATE TRIGGER IF NOT EXISTS clean_note_images AFTER DELETE ON notes BEGIN DELETE FROM entry_images WHERE note=1 AND record=old.id;END;
             CREATE TRIGGER IF NOT EXISTS clean_todo_details AFTER DELETE ON todos BEGIN DELETE FROM entry_details WHERE note=0 AND record=old.id;END;
             CREATE TRIGGER IF NOT EXISTS clean_note_details AFTER DELETE ON notes BEGIN DELETE FROM entry_details WHERE note=1 AND record=old.id;END;
             CREATE TABLE IF NOT EXISTS preferences(key TEXT PRIMARY KEY, value TEXT NOT NULL);",
        )?;
        organize::migrate(&conn)?;
        assistant::migrate(&conn)?;
        reminders::migrate(&conn)?;
        planner::migrate(&conn)?;
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS legacy_schedule(
                todo_id INTEGER PRIMARY KEY REFERENCES todos(id) ON DELETE CASCADE,
                timestamp_ms INTEGER NOT NULL);
             CREATE TRIGGER IF NOT EXISTS clear_legacy_schedule AFTER UPDATE OF due ON todos
             WHEN OLD.due IS NOT NEW.due BEGIN
                DELETE FROM legacy_schedule WHERE todo_id=NEW.id;
             END;"
        )?;
        collaboration::migrate(&conn)?;
        Ok(Self(conn))
    }

    pub fn is_temporary(&self) -> bool {
        self.0.path().is_none_or(str::is_empty)
    }

    pub fn preference(&self, key: &str) -> Result<Option<String>> {
        use rusqlite::OptionalExtension;
        Ok(self
            .0
            .query_row("SELECT value FROM preferences WHERE key=?", [key], |row| {
                row.get(0)
            })
            .optional()?)
    }

    /// Replace a validated set of UI preferences atomically. A stale editor cannot
    /// overwrite changes made by another window or process.
    pub fn update_ui_preferences(&self, entries: &[(&str, Option<String>, String)]) -> Result<()> {
        let tx = self.0.unchecked_transaction()?;
        for (key, expected, value) in entries {
            ensure!(
                matches!(*key, "appearance" | "compact" | "sidebar_collapsed" |
                    "sidebar_metrics_visible" | "terminal_light" | "terminal_sidebar" | "todo_timeline"),
                "不支持该界面偏好"
            );
            ensure!(self.preference(key)? == *expected, "偏好已被修改，请重新读取");
            self.set_preference(key, value)?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn set_preference(&self, key: &str, value: &str) -> Result<()> {
        self.0.execute(
            "INSERT OR REPLACE INTO preferences(key,value) VALUES(?,?)",
            [key, value],
        )?;
        Ok(())
    }

    pub fn list(&self, kind: Kind) -> Result<Vec<Entry>> {
        let query = match kind {
            Kind::Todo => {
                "SELECT id,text,completed,created_at,starred,due,parent_id,coalesce(category,''),coalesce(labels,''),(picture IS NOT NULL)+(SELECT count(*) FROM entry_images i WHERE i.note=0 AND i.record=todos.id) FROM todos LEFT JOIN entry_details ON note=0 AND record=todos.id
                          ORDER BY position IS NULL,position,completed,starred DESC,due IS NULL,due,created_at DESC,id DESC"
            }
            Kind::Note => {
                "SELECT id,content,0,updated_at,0,NULL,NULL,coalesce(category,''),coalesce(labels,''),(picture IS NOT NULL)+(SELECT count(*) FROM entry_images i WHERE i.note=1 AND i.record=notes.id) FROM notes LEFT JOIN entry_details ON note=1 AND record=notes.id ORDER BY position IS NULL,position,updated_at DESC,id DESC"
            }
        };
        let mut stmt = self.0.prepare(query)?;
        let rows = stmt.query_map([], |row| {
            Ok(Entry {
                id: row.get(0)?,
                body: row.get(1)?,
                done: row.get(2)?,
                time: row.get(3)?,
                starred: row.get(4)?,
                parent: row.get(6)?,
                depth: 0,
                category: row.get(7)?,
                labels: row.get(8)?,
                image: row.get::<_, usize>(9)? > 0,
                image_count: row.get(9)?,
                due: row
                    .get::<_, Option<String>>(5)?
                    .map(|s| s.parse())
                    .transpose()
                    .map_err(|e| {
                        rusqlite::Error::FromSqlConversionFailure(
                            5,
                            rusqlite::types::Type::Text,
                            Box::new(e),
                        )
                    })?,
            })
        })?;
        let rows = rows.collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(if kind == Kind::Todo {
            hierarchy(rows)
        } else {
            rows
        })
    }

    pub fn save(&self, kind: Kind, id: Option<i64>, body: &str) -> Result<()> {
        if kind == Kind::Todo {
            return self.save_todo(id, body, None, None).map(|_| ());
        }
        let body = body.trim();
        ensure!(
            (1..=2000).contains(&body.chars().count()),
            "请输入 1 至 2000 个字符"
        );
        let now = Utc::now().timestamp_millis();
        let changed = match id {
            None => self.0.execute(
                "INSERT INTO notes(content,created_at,updated_at) VALUES(?1,?2,?2)",
                params![body, now],
            )?,
            Some(id) => self.0.execute(
                "UPDATE notes SET content=?,updated_at=? WHERE id=?",
                params![body, now, id],
            )?,
        };
        ensure!(changed == 1, "记录已不存在");
        Ok(())
    }

    pub fn set_done(&self, id: i64, done: bool) -> Result<()> {
        ensure!(
            self.0
                .execute("UPDATE todos SET completed=? WHERE id=?", params![done, id])?
                == 1,
            "事项已不存在"
        );
        Ok(())
    }

    pub fn remove(&self, kind: Kind, id: i64) -> Result<()> {
        let sql = match kind {
            Kind::Todo => "DELETE FROM todos WHERE id=?",
            Kind::Note => "DELETE FROM notes WHERE id=?",
        };
        ensure!(self.0.execute(sql, [id])? == 1, "记录已不存在");
        Ok(())
    }

    pub fn imported(&self) -> Result<bool> {
        Ok(self.0.query_row(
            "SELECT EXISTS(SELECT 1 FROM imports WHERE source='tauri-text')",
            [],
            |r| r.get(0),
        )?)
    }

    // Keep the old app's connection read-only. Never copy settings, credentials or AI history.
    pub fn import_text(&mut self, path: &Path) -> Result<(usize, usize)> {
        let mut source = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        let snapshot = source.transaction()?;
        let dest = self.0.transaction()?;
        ensure!(
            dest.execute("INSERT OR IGNORE INTO imports VALUES('tauri-text')", [])? == 1,
            "已导入过旧版数据"
        );
        let mut counts = [0, 0];
        for (index, (query, insert)) in [
            (
                "SELECT text,completed,created_at FROM todos WHERE trim(text)<>'' ORDER BY id",
                "INSERT INTO todos(text,completed,created_at) VALUES(?,?,?)",
            ),
            (
                "SELECT content,created_at,updated_at FROM notes ORDER BY id",
                "INSERT INTO notes(content,created_at,updated_at) VALUES(?,?,?)",
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let mut stmt = snapshot.prepare(query)?;
            let mut rows = stmt.query([])?;
            let mut writer = dest.prepare(insert)?;
            while let Some(row) = rows.next()? {
                counts[index] += writer.execute(params![
                    row.get::<_, String>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, i64>(2)?
                ])?;
            }
        }
        ensure!(counts != [0, 0], "没有可导入的文字记录");
        dest.commit()?;
        Ok((counts[0], counts[1]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Kind::*;

    #[test]
    fn saves_edits_and_completion_across_reopen() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("native.db");
        {
            let db = Store::init(Connection::open(&path)?)?;
            db.save(Todo, None, "  取快递  ")?;
            db.save(Note, None, "旧内容")?;
            let id = db.list(Todo)?[0].id;
            assert_eq!(db.list(Todo)?[0].body, "取快递");
            db.set_done(id, true)?;
            db.save(Todo, Some(id), "寄快递")?;
            db.save(Note, Some(db.list(Note)?[0].id), "第一行\n第二行")?;
        }
        let db = Store::init(Connection::open(&path)?)?;
        let tasks = db.list(Todo)?;
        assert_eq!(tasks[0].body, "寄快递");
        assert!(tasks[0].done);
        db.set_done(tasks[0].id, false)?;
        assert!(!db.list(Todo)?[0].done);
        db.remove(Todo, tasks[0].id)?;
        assert!(db.list(Todo)?.is_empty());
        let notes = db.list(Note)?;
        assert_eq!(notes[0].body, "第一行\n第二行");
        db.remove(Note, notes[0].id)?;
        assert!(db.list(Note)?.is_empty());
        Ok(())
    }

    #[test]
    fn validates_characters_and_missing_records() -> Result<()> {
        let db = Store::temporary()?;
        for (kind, limit) in [(Todo, 200), (Note, 2000)] {
            assert!(db.save(kind, None, "  \n ").is_err());
            assert!(db.save(kind, None, &"字".repeat(limit + 1)).is_err());
            db.save(kind, None, &"字".repeat(limit))?;
            assert!(db.save(kind, Some(404), "找不到").is_err());
            assert!(db.remove(kind, 404).is_err());
            assert_eq!(db.list(kind)?.len(), 1);
        }
        Ok(())
    }

    #[test]
    fn import_rolls_back_and_retries_preserving_both_databases() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("legacy.db");
        let mut db = Store::temporary()?;
        db.save(Todo, None, "原生版已有事项")?;
        assert!(db.import_text(&path).is_err());
        assert!(!path.exists());
        let src = Connection::open(&path)?;
        src.execute_batch("CREATE TABLE todos(id INTEGER PRIMARY KEY,text TEXT,completed INTEGER,created_at INTEGER);
            INSERT INTO todos VALUES(1,'旧版事项',1,1000),(2,'',0,2000);")?;
        // A missing notes table must roll back both the todos and the import flag.
        assert!(db.import_text(&path).is_err());
        assert!(!db.imported()?);
        assert_eq!(db.list(Todo)?.len(), 1);
        src.execute_batch("CREATE TABLE notes(id INTEGER PRIMARY KEY,content TEXT,created_at INTEGER,updated_at INTEGER);
            INSERT INTO notes VALUES(1,'旧版笔记',1000,3000);")?;
        drop(src);
        let before = std::fs::read(&path)?;
        assert_eq!(db.import_text(&path)?, (1, 1));
        assert!(db.imported()?);
        assert!(db.import_text(&path).is_err());
        let tasks = db.list(Todo)?;
        assert_eq!(tasks.len(), 2);
        assert_eq!(tasks[0].body, "原生版已有事项");
        assert_eq!(tasks[1].body, "旧版事项");
        assert!(tasks[1].done);
        assert_eq!(tasks[1].time, 1000);
        assert_eq!(db.list(Note)?[0].time, 3000);
        assert_eq!(before, std::fs::read(&path)?);
        Ok(())
    }
}
