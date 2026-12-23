use super::*;

pub(super) fn migrate(db: &Connection) -> Result<()> {
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS ai_members(
        id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT NOT NULL UNIQUE COLLATE NOCASE,
        model TEXT NOT NULL, instructions TEXT NOT NULL);
        CREATE TABLE IF NOT EXISTS ai_assignments(
        thread INTEGER PRIMARY KEY REFERENCES ai_threads(id),
        writer_id INTEGER REFERENCES ai_members(id), reviewer_id INTEGER REFERENCES ai_members(id));
        CREATE TABLE IF NOT EXISTS ai_turn_info(
        turn INTEGER PRIMARY KEY REFERENCES ai_turns(id),
        writer_name TEXT, reviewer_name TEXT, retry_of INTEGER, context_before INTEGER);",
    )?;
    Ok(())
}

#[derive(Clone, Debug)]
pub struct Member {
    pub id: i64,
    pub name: String,
    pub model: String,
    pub instructions: String,
}

impl Store {
    pub fn members(&self) -> Result<Vec<Member>> {
        let mut stmt = self
            .0
            .prepare("SELECT id,name,model,instructions FROM ai_members ORDER BY id")?;
        let rows = stmt.query_map([], |r| {
            Ok(Member {
                id: r.get(0)?,
                name: r.get(1)?,
                model: r.get(2)?,
                instructions: r.get(3)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
    pub fn save_member(
        &self,
        id: Option<i64>,
        name: &str,
        model: &str,
        instructions: &str,
    ) -> Result<i64> {
        let (name, model, instructions) = (name.trim(), model.trim(), instructions.trim());
        ensure!(
            (1..=32).contains(&name.chars().count()) && !name.chars().any(char::is_control),
            "成员名需为 1 到 32 个字符"
        );
        ensure!(
            model.chars().count() <= 160 && !model.chars().any(char::is_control),
            "模型 ID 最多 160 字，不能换行"
        );
        ensure!(instructions.chars().count() <= 4000, "角色说明最多 4000 字");
        if let Some(id) = id {
            let n = self.0.execute(
                "UPDATE OR IGNORE ai_members SET name=?,model=?,instructions=? WHERE id=?",
                params![name, model, instructions, id],
            )?;
            ensure!(n == 1, "成员不存在或名称重复");
            Ok(id)
        } else {
            let n = self.0.execute(
                "INSERT OR IGNORE INTO ai_members(name,model,instructions) VALUES(?,?,?)",
                params![name, model, instructions],
            )?;
            ensure!(n == 1, "已有同名成员");
            Ok(self.0.last_insert_rowid())
        }
    }
    pub fn assign_members(
        &mut self,
        thread: i64,
        writer: Option<i64>,
        reviewer: Option<i64>,
        review: bool,
    ) -> Result<()> {
        let tx = self.0.transaction()?;
        for id in [writer, reviewer].into_iter().flatten() {
            ensure!(
                tx.query_row(
                    "SELECT EXISTS(SELECT 1 FROM ai_members WHERE id=?)",
                    [id],
                    |r| r.get::<_, bool>(0)
                )?,
                "成员不存在"
            );
        }
        ensure!(
            tx.execute(
                "UPDATE ai_threads SET review=? WHERE id=?",
                params![review, thread]
            )? == 1,
            "会话不存在"
        );
        tx.execute("INSERT INTO ai_assignments(thread,writer_id,reviewer_id) VALUES(?,?,?)
            ON CONFLICT(thread) DO UPDATE SET writer_id=excluded.writer_id,reviewer_id=excluded.reviewer_id",
            params![thread,writer,reviewer])?;
        tx.commit()?;
        Ok(())
    }
}

#[test]
fn role_history_and_retry_are_isolated() -> Result<()> {
    let mut db = Store::temporary()?;
    let a = db.create_thread(None, "一")?;
    let b = db.create_thread(None, "二")?;
    let m = db.save_member(None, "QA", "model", "检查边界")?;
    assert!(db.save_member(None, "qa", "", "").is_err());
    assert!(db.save_member(None, "  ", "", "").is_err());
    assert!(db.assign_members(a, None, Some(999), true).is_err());
    db.assign_members(a, None, Some(m), true)?;
    db.save_draft(a, "任务", true)?;
    let one = db.begin_assignment(a, "author", Some("model"), Some("原作者"), Some("QA"), None)?;
    db.finish_step(one, false, Ok("草稿内容".into()))?;
    db.finish_step(one, true, Err("超时".into()))?;
    db.save_draft(a, "下一个任务", true)?;
    db.save_member(Some(m), "tester", "model-2", "检查质量")?;
    assert!(
        db.begin_assignment(b, "new", Some("model-2"), None, None, Some(one))
            .is_err()
    );
    assert!(
        db.begin_assignment(a, "new", None, None, None, Some(one))
            .is_err()
    );
    let two = db.begin_assignment(
        a,
        "new",
        Some("model-2"),
        Some("新作者"),
        Some("tester"),
        Some(one),
    )?;
    assert!(!db.finish_step(one, true, Ok("过期".into()))?);
    assert!(db.finish_step(two, true, Ok("通过".into()))?);
    let turns = db.turns(a)?;
    assert_eq!(turns[0].writer_name.as_deref(), Some("原作者"));
    assert_eq!(turns[0].author, "author");
    assert_eq!(turns[0].reviewer_name.as_deref(), Some("tester"));
    assert_eq!(turns[0].answer.as_deref(), Some("草稿内容"));
    assert_eq!(turns[0].context_before, one);
    assert_eq!(turns[1].reviewer_name.as_deref(), Some("QA"));
    assert_eq!(
        db.threads()?.iter().find(|s| s.id == a).unwrap().draft,
        "下一个任务"
    );
    assert!(
        db.begin_assignment(a, "new", Some("model-2"), None, None, Some(two))
            .is_err()
    );
    Ok(())
}
