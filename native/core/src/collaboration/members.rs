use super::*;

pub(super) fn migrate(db: &Connection) -> Result<()> {
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS ai_members(
        id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT NOT NULL UNIQUE COLLATE NOCASE,
        model TEXT NOT NULL, instructions TEXT NOT NULL);
        CREATE TABLE IF NOT EXISTS ai_roster(
            thread INTEGER NOT NULL REFERENCES ai_threads(id),member INTEGER NOT NULL REFERENCES ai_members(id),
            PRIMARY KEY(thread,member));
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
    pub fn create_room(&mut self, members: &[i64], title: &str) -> Result<i64> {
        ensure!(
            (1..=16).contains(&members.len()),
            "请选择 1 至 16 个不同成员"
        );
        ensure!(title.trim().chars().count() <= 65, "名称最多 65 字");
        let tx = self.0.transaction()?;
        let mut names = Vec::new();
        for (i, id) in members.iter().enumerate() {
            ensure!(!members[..i].contains(id), "成员重复");
            names.push(
                tx.query_row("SELECT name FROM ai_members WHERE id=?", [id], |r| {
                    r.get::<_, String>(0)
                })
                .context("成员不存在")?,
            );
        }
        let group = members.len() > 1;
        let label = if group {
            format!(
                "群组 · {}",
                if title.trim().is_empty() {
                    names.join("、").chars().take(65).collect::<String>()
                } else {
                    title.trim().into()
                }
            )
        } else {
            format!("私聊 · {}", names[0])
        };
        tx.execute(
            "INSERT INTO ai_threads(title,touched,review) VALUES(?,?,?)",
            params![label, Utc::now().timestamp_millis(), group],
        )?;
        let thread = tx.last_insert_rowid();
        for member in members {
            tx.execute(
                "INSERT INTO ai_roster(thread,member) VALUES(?,?)",
                params![thread, member],
            )?;
        }
        tx.execute(
            "INSERT INTO ai_assignments(thread,writer_id,reviewer_id) VALUES(?,?,?)",
            params![thread, members[0], members.get(1)],
        )?;
        tx.commit()?;
        Ok(thread)
    }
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
        ensure!(
            !model.starts_with("cli:") || model == "cli:claude",
            "请选择可用的 CLI 成员模型"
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
        let roster = tx
            .prepare("SELECT member FROM ai_roster WHERE thread=?")?
            .query_map([thread], |r| r.get::<_, i64>(0))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        if !roster.is_empty() {
            ensure!(
                writer.is_some_and(|id| roster.contains(&id)),
                "仅可由会话成员起草"
            );
            ensure!(
                reviewer.is_none_or(|id| roster.contains(&id) && Some(id) != writer),
                "复核者必须为另一位会话成员"
            );
            ensure!(!review || reviewer.is_some(), "请指定会话内的复核者");
        }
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
