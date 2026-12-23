//! Local document storage shared independently of desktop runtimes.
use anyhow::{Context, Result, ensure};
use chrono::Utc;
mod calculator;
pub mod collaboration;
mod planner;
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
    pub due: Option<chrono::NaiveDate>,
    pub time: i64,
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
            "CREATE TABLE IF NOT EXISTS todos(
                id INTEGER PRIMARY KEY AUTOINCREMENT, text TEXT NOT NULL,
                completed INTEGER NOT NULL DEFAULT 0, created_at INTEGER NOT NULL);
             CREATE TABLE IF NOT EXISTS notes(
                id INTEGER PRIMARY KEY AUTOINCREMENT, content TEXT NOT NULL,
                created_at INTEGER NOT NULL, updated_at INTEGER NOT NULL);
             CREATE TABLE IF NOT EXISTS projects(id INTEGER PRIMARY KEY AUTOINCREMENT, path TEXT NOT NULL UNIQUE COLLATE NOCASE, favorite INTEGER NOT NULL DEFAULT 0);
             CREATE TABLE IF NOT EXISTS imports(source TEXT PRIMARY KEY);
             CREATE TABLE IF NOT EXISTS preferences(key TEXT PRIMARY KEY, value TEXT NOT NULL);",
        )?;
        planner::migrate(&conn)?;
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
                "SELECT id,text,completed,created_at,starred,due FROM todos
                          ORDER BY completed,starred DESC,due IS NULL,due,created_at DESC,id DESC"
            }
            Kind::Note => {
                "SELECT id,content,0,updated_at,0,NULL FROM notes ORDER BY updated_at DESC,id DESC"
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
        Ok(rows.collect::<rusqlite::Result<_>>()?)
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
