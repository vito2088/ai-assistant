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
        (
            "parent_id",
            "ALTER TABLE todos ADD COLUMN parent_id INTEGER REFERENCES todos(id) ON DELETE SET NULL",
        ),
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

    pub fn add_subtask(
        &self,
        parent: i64,
        text: &str,
        due: Option<&str>,
        starred: Option<bool>,
    ) -> Result<i64> {
        let tx = self.0.unchecked_transaction()?;
        let grand: Option<i64> = tx
            .query_row("SELECT parent_id FROM todos WHERE id=?", [parent], |r| {
                r.get(0)
            })
            .context("上级事项不存在")?;
        if let Some(id) = grand {
            let ancestor: Option<i64> =
                tx.query_row("SELECT parent_id FROM todos WHERE id=?", [id], |r| r.get(0))?;
            ensure!(ancestor.is_none(), "事项最多支持三级");
        }
        let id = self.save_todo(None, text, due, starred)?;
        tx.execute(
            "UPDATE todos SET parent_id=? WHERE id=?",
            params![parent, id],
        )?;
        tx.commit()?;
        Ok(id)
    }

    pub fn plan_todos(&self, ids: &[i64], due: &str) -> Result<()> {
        ensure!(
            (1..=500).contains(&ids.len())
                && ids.iter().collect::<std::collections::HashSet<_>>().len() == ids.len(),
            "请选择 1 至 500 条不同事项"
        );
        if !due.is_empty() {
            parse_day(due)?;
        }
        let tx = self.0.unchecked_transaction()?;
        {
            let mut update = tx.prepare("UPDATE todos SET due=nullif(?1,'') WHERE id=?2")?;
            for id in ids {
                ensure!(update.execute(params![due, id])? == 1, "事项已不存在");
            }
        }
        tx.commit()?;
        Ok(())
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
    fn batch_dates_are_atomic() -> Result<()> {
        let db = Store::temporary()?;
        let a = db.save_todo(None, "root", Some("2026-12-31"), Some(true))?;
        let b = db.add_subtask(a, "child", None, None)?;
        for bad in [vec![], vec![a, a], vec![a, -1], (1..=501).collect()] {
            assert!(db.plan_todos(&bad, "2027-01-01").is_err());
        }
        assert!(db.plan_todos(&[a, b], "2027-02-29").is_err());
        assert_eq!(db.list(Kind::Todo)?[0].due, Some(parse_day("2026-12-31")?));
        db.plan_todos(&[a, b], "2028-02-29")?;
        let rows = db.list(Kind::Todo)?;
        assert!(rows[0].starred && rows[1].parent == Some(a));
        let leap = parse_day("2028-02-29")?;
        assert!(rows.iter().all(|e| e.due == Some(leap)));
        db.plan_todos(&[a, b], "")?;
        assert!(db.list(Kind::Todo)?.iter().all(|e| e.due.is_none()));
        Ok(())
    }

    #[test]
    fn hierarchy_and_tags() -> Result<()> {
        let db = Store::temporary()?;
        let a = db.save_todo(None, "root #工作", None, None)?;
        let b = db.add_subtask(a, "child", None, None)?;
        let c = db.add_subtask(b, "leaf", None, None)?;
        assert!(db.add_subtask(c, "overflow", None, None).is_err());
        assert!(db.add_subtask(999, "missing", None, None).is_err());
        let rows = db.list(Kind::Todo)?;
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[2].depth, 2);
        assert_eq!(rows[0].tags(), vec!["#工作"]);
        db.remove(Kind::Todo, a)?;
        let rows = db.list(Kind::Todo)?;
        assert_eq!(rows[0].parent, None);
        assert_eq!(rows[1].depth, 1);
        Ok(())
    }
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
