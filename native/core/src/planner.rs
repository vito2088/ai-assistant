use super::*;
use chrono::{Datelike, NaiveDate};

pub fn parse_day(raw: &str) -> Result<NaiveDate> {
    let date: NaiveDate = raw.parse().context("日期格式应为 YYYY-MM-DD")?;
    ensure!(
        (1900..=9999).contains(&date.year()) && date.to_string() == raw,
        "请输入 1900 至 9999 年的日期，格式为 YYYY-MM-DD"
    );
    Ok(date)
}

pub(super) fn migrate(conn: &Connection) -> Result<()> {
    let tx = conn.unchecked_transaction()?;
    for (column, ddl) in [
        (
            "starred",
            "ALTER TABLE todos ADD COLUMN starred INTEGER NOT NULL DEFAULT 0",
        ),
        ("due", "ALTER TABLE todos ADD COLUMN due TEXT"),
    ] {
        let exists: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM pragma_table_info('todos') WHERE name=?)",
            [column],
            |row| row.get(0),
        )?;
        if !exists {
            tx.execute(ddl, [])?;
        }
    }
    tx.commit()?;
    Ok(())
}

impl Store {
    // None preserves the stored field on edit. An explicit empty date clears it.
    pub fn save_todo(
        &self,
        id: Option<i64>,
        text: &str,
        due: Option<&str>,
        starred: Option<bool>,
    ) -> Result<i64> {
        let text = text.trim();
        ensure!(
            (1..=200).contains(&text.chars().count()),
            "请输入 1 至 200 个字符"
        );
        if let Some(id) = id {
            self.update_todo(id, Some(text), due, starred)?;
            Ok(id)
        } else {
            let due = due.filter(|s| !s.is_empty());
            if let Some(s) = due {
                parse_day(s)?;
            }
            self.0.execute(
                "INSERT INTO todos(text,created_at,due,starred) VALUES(?,?,?,?)",
                params![
                    text,
                    Utc::now().timestamp_millis(),
                    due,
                    starred.unwrap_or(false)
                ],
            )?;
            Ok(self.0.last_insert_rowid())
        }
    }

    pub fn plan_todo(&self, id: i64, due: Option<&str>, starred: Option<bool>) -> Result<()> {
        ensure!(due.is_some() || starred.is_some(), "请提供日期或星标状态");
        self.update_todo(id, None, due, starred)
    }

    fn update_todo(
        &self,
        id: i64,
        text: Option<&str>,
        due: Option<&str>,
        starred: Option<bool>,
    ) -> Result<()> {
        if let Some(s) = due.filter(|s| !s.is_empty()) {
            parse_day(s)?;
        }
        let changed = self.0.execute(
            "UPDATE todos SET text=coalesce(?,text),
            due=nullif(coalesce(?,due),''), starred=coalesce(?,starred) WHERE id=?",
            params![text, due, starred, id],
        )?;
        ensure!(changed == 1, "事项已不存在");
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn upgrade_and_reschedule() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("old.db");
        let conn = Connection::open(&path)?;
        conn.execute_batch("CREATE TABLE todos(id INTEGER PRIMARY KEY AUTOINCREMENT, text TEXT NOT NULL, completed INTEGER NOT NULL DEFAULT 0, created_at INTEGER NOT NULL);
            INSERT INTO todos VALUES(7,'升级前',0,123);")?;
        let db = Store::init(conn)?;
        let id = db.save_todo(None, "新事项", Some("2028-02-29"), None)?;
        db.plan_todo(7, Some("2029-01-01"), Some(true))?;
        db.save(Kind::Todo, Some(7), "改名")?;
        for invalid in ["2027-02-29", "2026-2-01", "2026-13-01", "昨天"] {
            assert!(
                db.save_todo(Some(7), "不应保存", Some(invalid), Some(false))
                    .is_err()
            );
        }
        assert!(db.plan_todo(999, None, Some(true)).is_err());
        assert!(db.plan_todo(id, None, None).is_err());
        drop(db);
        let db = Store::init(Connection::open(path)?)?;
        let rows = db.list(Kind::Todo)?;
        assert_eq!(rows[0].body, "改名");
        assert_eq!(rows[0].due, Some(parse_day("2029-01-01")?));
        assert!(rows[0].starred);
        db.plan_todo(7, Some(""), Some(false))?;
        let rows = db.list(Kind::Todo)?;
        assert_eq!(rows[0].id, id);
        assert_eq!(rows[1].due, None);
        assert!(!rows[1].starred);
        Ok(())
    }
}
