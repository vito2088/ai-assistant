use super::*;
use rusqlite::OptionalExtension;
mod members;
pub use members::Member;

pub(super) fn migrate(db: &Connection) -> Result<()> {
    db.execute_batch("CREATE TABLE IF NOT EXISTS ai_threads(
        id INTEGER PRIMARY KEY AUTOINCREMENT, project INTEGER, title TEXT NOT NULL,
        draft TEXT NOT NULL DEFAULT '', review INTEGER NOT NULL DEFAULT 0, touched INTEGER NOT NULL);
        CREATE TABLE IF NOT EXISTS ai_turns(
        id INTEGER PRIMARY KEY AUTOINCREMENT, thread INTEGER NOT NULL REFERENCES ai_threads(id),
        prompt TEXT NOT NULL, author TEXT NOT NULL, reviewer TEXT, answer TEXT, feedback TEXT,
        phase TEXT NOT NULL, error TEXT, changed INTEGER NOT NULL);
        CREATE INDEX IF NOT EXISTS ai_thread_turns ON ai_turns(thread,id);
        CREATE UNIQUE INDEX IF NOT EXISTS ai_one_active ON ai_turns(thread) WHERE phase IN ('writing','reviewing');")?;
    members::migrate(db)
}

#[derive(Clone, Debug)]
pub struct Thread {
    pub id: i64,
    pub title: String,
    pub project: Option<i64>,
    pub draft: String,
    pub roster: Vec<i64>,
    pub writer_id: Option<i64>,
    pub reviewer_id: Option<i64>,
    pub review: bool,
    pub latest: Option<i64>,
    pub phase: String,
    pub completed: u8,
    pub steps: u8,
}
#[derive(Clone, Debug)]
pub struct Turn {
    pub id: i64,
    pub prompt: String,
    pub author: String,
    pub writer_name: Option<String>,
    pub reviewer_name: Option<String>,
    pub retry_of: Option<i64>,
    pub context_before: i64,
    pub reviewer: Option<String>,
    pub answer: Option<String>,
    pub feedback: Option<String>,
    pub phase: String,
    pub error: Option<String>,
}

pub struct TaskSummary {
    pub id: i64,
    pub thread: i64,
    pub phase: String,
    pub model: String,
    pub member: Option<String>,
    pub retry_of: Option<i64>,
    pub preview: String,
    pub changed: i64,
    pub writer_name: Option<String>,
    pub reviewer_name: Option<String>,
    pub completed: u8,
    pub steps: u8,
}
impl Store {
    pub fn task_list(&self) -> Result<Vec<TaskSummary>> {
        let mut stmt = self.0.prepare(
            "SELECT t.id,thread,phase,
            CASE WHEN answer IS NULL THEN author ELSE coalesce(reviewer,author) END,
            substr(prompt,1,90),(answer IS NOT NULL)+(feedback IS NOT NULL),1+(reviewer IS NOT NULL),
            CASE WHEN answer IS NULL OR reviewer IS NULL THEN writer_name ELSE reviewer_name END, retry_of,changed,writer_name,reviewer_name
            FROM ai_turns t LEFT JOIN ai_turn_info i ON i.turn=t.id
            ORDER BY phase IN ('writing','reviewing') DESC,t.id DESC",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(TaskSummary {
                id: r.get(0)?,
                thread: r.get(1)?,
                phase: r.get(2)?,
                model: r.get(3)?,
                preview: r.get(4)?,
                completed: r.get(5)?,
                steps: r.get(6)?,
                member: r.get(7)?,
                retry_of: r.get(8)?,
                changed: r.get(9)?,
                writer_name: r.get(10)?,
                reviewer_name: r.get(11)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn threads(&self) -> Result<Vec<Thread>> {
        let mut stmt=self.0.prepare("SELECT s.id,s.title,s.project,s.draft,s.review,t.id,coalesce(t.phase,'idle'),
        (t.answer IS NOT NULL)+(t.feedback IS NOT NULL),(t.id IS NOT NULL)+(t.reviewer IS NOT NULL),a.writer_id,a.reviewer_id,coalesce((SELECT group_concat(member) FROM ai_roster WHERE thread=s.id),'')
        FROM ai_threads s LEFT JOIN ai_assignments a ON a.thread=s.id LEFT JOIN ai_turns t ON t.id=(SELECT max(id) FROM ai_turns WHERE thread=s.id)
        ORDER BY s.touched DESC,s.id DESC")?;
        let rows = stmt.query_map([], |r| {
            Ok(Thread {
                id: r.get(0)?,
                title: r.get(1)?,
                project: r.get(2)?,
                draft: r.get(3)?,
                review: r.get(4)?,
                latest: r.get(5)?,
                phase: r.get(6)?,
                completed: r.get(7)?,
                steps: r.get(8)?,
                roster: r
                    .get::<_, String>(11)?
                    .split(',')
                    .filter_map(|s| s.parse().ok())
                    .collect(),
                writer_id: r.get(9)?,
                reviewer_id: r.get(10)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
    pub fn create_thread(&self, project: Option<i64>, title: &str) -> Result<i64> {
        let title = title.trim();
        ensure!(title.chars().count() <= 80, "会话名称最多 80 字");
        ensure!(self.0.execute("INSERT INTO ai_threads(project,title,touched) SELECT ?1,?2,?3 WHERE ?1 IS NULL OR EXISTS(SELECT 1 FROM projects WHERE id=?1)",params![project,title,Utc::now().timestamp_millis()])?==1,"项目不存在");
        Ok(self.0.last_insert_rowid())
    }
    pub fn save_draft(&self, id: i64, text: &str, review: bool) -> Result<()> {
        if review {
            ensure!(!self.0.query_row("SELECT EXISTS(SELECT 1 FROM ai_roster WHERE thread=?1) AND NOT EXISTS(SELECT 1 FROM ai_assignments WHERE thread=?1 AND reviewer_id IS NOT NULL)",[id],|r|r.get::<_,bool>(0))?,"当前会话未指定复核者");
        }
        ensure!(text.chars().count() <= 16000, "任务最多 16000 字");
        ensure!(
            self.0.execute(
                "UPDATE ai_threads SET draft=?,review=? WHERE id=?",
                params![text, review, id]
            )? == 1,
            "会话不存在"
        );
        Ok(())
    }
    pub fn turns(&self, thread: i64) -> Result<Vec<Turn>> {
        let mut stmt=self.0.prepare("SELECT t.id,prompt,author,reviewer,answer,feedback,phase,error,
            writer_name,reviewer_name,retry_of,coalesce(context_before,t.id)
            FROM ai_turns t LEFT JOIN ai_turn_info i ON i.turn=t.id WHERE thread=? ORDER BY t.id DESC")?;
        let rows = stmt.query_map([thread], |r| {
            Ok(Turn {
                id: r.get(0)?,
                prompt: r.get(1)?,
                author: r.get(2)?,
                reviewer: r.get(3)?,
                answer: r.get(4)?,
                feedback: r.get(5)?,
                phase: r.get(6)?,
                error: r.get(7)?,
                writer_name: r.get(8)?,
                reviewer_name: r.get(9)?,
                retry_of: r.get(10)?,
                context_before: r.get(11)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
    pub fn begin_turn(&mut self, thread: i64, author: &str, reviewer: Option<&str>) -> Result<i64> {
        self.begin_assignment(thread, author, reviewer, None, None, None)
    }

    /// Retry creates a distinct attempt. The pending draft belongs to the next user message.
    pub fn begin_assignment(
        &mut self,
        thread: i64,
        author: &str,
        reviewer: Option<&str>,
        writer_name: Option<&str>,
        reviewer_name: Option<&str>,
        retry: Option<i64>,
    ) -> Result<i64> {
        let tx = self.0.transaction()?;
        let now = Utc::now().timestamp_millis();
        let id = if let Some(source) = retry {
            let changed = tx.execute(
                "INSERT OR IGNORE INTO ai_turns(thread,prompt,author,reviewer,answer,phase,changed)
                 SELECT thread,prompt,CASE WHEN answer IS NULL THEN ?1 ELSE author END,
                        ?2,answer,CASE WHEN answer IS NULL THEN 'writing' ELSE 'reviewing' END,?3
                 FROM ai_turns WHERE id=?4 AND thread=?5 AND phase IN ('failed','stopped')
                    AND (answer IS NULL OR ?2 IS NOT NULL)",
                params![author, reviewer, now, source, thread],
            )?;
            ensure!(changed == 1, "无法重试，请检查原任务、当前分工和会话状态");
            let id = tx.last_insert_rowid();
            tx.execute(
                "INSERT INTO ai_turn_info(turn,writer_name,reviewer_name,retry_of,context_before)
                SELECT ?1,CASE WHEN t.answer IS NULL THEN ?2 ELSE i.writer_name END,
                    ?3,t.id,coalesce(i.context_before,t.id)
                FROM ai_turns t LEFT JOIN ai_turn_info i ON i.turn=t.id WHERE t.id=?4",
                params![id, writer_name, reviewer_name, source],
            )?;
            tx.execute(
                "UPDATE ai_threads SET touched=? WHERE id=?",
                params![now, thread],
            )?;
            id
        } else {
            let text: String = tx
                .query_row("SELECT draft FROM ai_threads WHERE id=?", [thread], |r| {
                    r.get(0)
                })
                .optional()?
                .context("会话不存在")?;
            let text = text.trim();
            ensure!(!text.is_empty(), "先写下任务");
            let changed = tx.execute(
                "INSERT OR IGNORE INTO ai_turns(thread,prompt,author,reviewer,phase,changed)
                VALUES(?,?,?,?,'writing',?)",
                params![thread, text, author, reviewer, now],
            )?;
            ensure!(changed == 1, "这个会话还有任务在进行");
            let id = tx.last_insert_rowid();
            tx.execute(
                "INSERT INTO ai_turn_info(turn,writer_name,reviewer_name) VALUES(?,?,?)",
                params![id, writer_name, reviewer_name],
            )?;
            let title = text
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .chars()
                .take(32)
                .collect::<String>();
            tx.execute(
                "UPDATE ai_threads SET title=CASE WHEN title='' THEN ? ELSE title END,
                        draft='',touched=? WHERE id=?",
                params![title, now, thread],
            )?;
            id
        };
        tx.commit()?;
        Ok(id)
    }
    // A late response may only advance its own turn, from its expected phase.
    pub fn finish_step(
        &self,
        id: i64,
        review: bool,
        reply: Result<String, String>,
    ) -> Result<bool> {
        let now = Utc::now().timestamp_millis();
        let phase = if review { "reviewing" } else { "writing" };
        let changed=match reply{
            Err(error)=>self.0.execute("UPDATE ai_turns SET phase='failed',error=?,changed=? WHERE id=? AND phase=?",params![error,now,id,phase])?,
            Ok(text) if review=>self.0.execute("UPDATE ai_turns SET phase='done',feedback=?,changed=? WHERE id=? AND phase='reviewing'",params![text,now,id])?,
            Ok(text)=>self.0.execute("UPDATE ai_turns SET phase=CASE WHEN reviewer IS NULL THEN 'done' ELSE 'reviewing' END,answer=?,changed=? WHERE id=? AND phase='writing'",params![text,now,id])?
        };
        Ok(changed == 1)
    }
    pub fn stop_turn(&self, thread: i64, id: i64) -> Result<()> {
        ensure!(self.0.execute("UPDATE ai_turns SET phase='stopped',changed=? WHERE id=? AND thread=? AND phase IN ('writing','reviewing')",params![Utc::now().timestamp_millis(),id,thread])?==1,"任务不存在或已结束");
        Ok(())
    }
    pub fn touch_worker(&self, id: i64) -> Result<()> {
        self.0.execute(
            "UPDATE ai_turns SET changed=? WHERE id=? AND phase IN ('writing','reviewing')",
            params![Utc::now().timestamp_millis(), id],
        )?;
        Ok(())
    }
    pub fn expire_turns(&self) -> Result<()> {
        // Requests have a 45s timeout. Leave recent turns from other instances alone.
        self.0.execute("UPDATE ai_turns SET phase='failed',error='执行中断，请核对后重试' WHERE phase IN ('writing','reviewing') AND changed<?",[Utc::now().timestamp_millis()-90000])?;
        Ok(())
    }
}

#[test]
fn concurrent_threads_and_late_responses() -> Result<()> {
    let mut db = Store::temporary()?;
    assert!(db.create_thread(Some(9), "").is_err());
    let a = db.create_thread(None, "")?;
    let b = db.create_thread(None, "B")?;
    assert!(db.begin_turn(a, "one", None).is_err());
    db.save_draft(a, "任务一", true)?;
    db.save_draft(b, "任务二", false)?;
    let first = db.begin_turn(a, "one", Some("two"))?;
    db.save_draft(a, "下一轮", false)?;
    assert!(db.begin_turn(a, "one", None).is_err());
    let second = db.begin_turn(b, "two", None)?;
    assert!(!db.finish_step(first, true, Ok("early".into()))?);
    assert!(db.finish_step(first, false, Ok("正文".into()))?);
    assert_eq!(db.turns(a)?[0].phase, "reviewing");
    assert!(db.stop_turn(b, first).is_err());
    db.stop_turn(a, first)?;
    assert!(!db.finish_step(first, true, Ok("late".into()))?);
    assert!(db.finish_step(second, false, Err("失败".into()))?);
    let rows = db.threads()?;
    let a = rows.iter().find(|t| t.id == a).unwrap();
    assert_eq!(
        (&a.draft[..], &a.title[..], a.completed, a.steps),
        ("下一轮", "任务一", 1, 2)
    );
    assert_eq!(db.turns(b)?[0].phase, "failed");
    Ok(())
}

#[test]
fn reopen_preserves_drafts_and_marks_expired_work() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("test.db");
    let mut db = Store::init(Connection::open(&path)?)?;
    let id = db.create_thread(None, "测试")?;
    db.save_draft(id, "第一轮", true)?;
    let first = db.begin_turn(id, "writer", Some("reviewer"))?;
    db.finish_step(first, false, Ok("起草内容".into()))?;
    db.finish_step(first, true, Ok("复核建议".into()))?;
    db.save_draft(id, "第二轮", false)?;
    let second = db.begin_turn(id, "writer", None)?;
    db.save_draft(id, "第三轮草稿", true)?;
    db.0.execute("UPDATE ai_turns SET changed=0 WHERE id=?", [second])?;
    drop(db);
    let db = Store::init(Connection::open(&path)?)?;
    db.expire_turns()?;
    let rows = db.threads()?;
    assert_eq!(rows[0].draft, "第三轮草稿");
    assert!(rows[0].review);
    assert_eq!(rows[0].phase, "failed");
    assert_eq!(db.turns(id)?[1].feedback.as_deref(), Some("复核建议"));
    assert!(!db.finish_step(second, false, Ok("过期".into()))?);
    Ok(())
}
