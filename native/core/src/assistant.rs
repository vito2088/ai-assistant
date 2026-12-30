//! Shared local conversations for the assistant and the future desktop pet.
use super::*;

pub struct Conversation {
    pub id: i64,
    pub title: String,
    pub turns: i64,
}
pub struct Exchange {
    pub id: i64,
    pub prompt: String,
    pub answer: String,
    pub model: String,
}

pub(super) fn migrate(db: &Connection) -> Result<()> {
    db.execute_batch("CREATE TABLE IF NOT EXISTS assistant_sessions(
        id INTEGER PRIMARY KEY AUTOINCREMENT, title TEXT NOT NULL, touched INTEGER NOT NULL);
        CREATE TABLE IF NOT EXISTS assistant_exchanges(
        id INTEGER PRIMARY KEY AUTOINCREMENT, session INTEGER NOT NULL REFERENCES assistant_sessions(id) ON DELETE CASCADE,
        prompt TEXT NOT NULL,answer TEXT NOT NULL,model TEXT NOT NULL);
        CREATE INDEX IF NOT EXISTS assistant_history ON assistant_exchanges(session,id);")?;
    Ok(())
}
impl Store {
    pub fn conversations(&self) -> Result<Vec<Conversation>> {
        let mut q = self.0.prepare(
            "SELECT id,title,(SELECT count(*) FROM assistant_exchanges WHERE session=s.id)
            FROM assistant_sessions s ORDER BY touched DESC,id DESC",
        )?;
        Ok(q.query_map([], |r| {
            Ok(Conversation {
                id: r.get(0)?,
                title: r.get(1)?,
                turns: r.get(2)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?)
    }
    pub fn new_conversation(&self) -> Result<i64> {
        let tx = self.0.unchecked_transaction()?;
        tx.execute(
            "INSERT INTO assistant_sessions(title,touched) VALUES('',?)",
            [Utc::now().timestamp_millis()],
        )?;
        let id = tx.last_insert_rowid();
        self.set_preference("assistant_current", &id.to_string())?;
        tx.commit()?;
        Ok(id)
    }
    pub fn select_conversation(&self, id: i64) -> Result<()> {
        ensure!(
            self.0.query_row(
                "SELECT EXISTS(SELECT 1 FROM assistant_sessions WHERE id=?)",
                [id],
                |r| r.get::<_, bool>(0)
            )?,
            "会话不存在"
        );
        self.set_preference("assistant_current", &id.to_string())
    }
    pub fn remove_conversation(&self, id: i64) -> Result<()> {
        ensure!(
            self.0
                .execute("DELETE FROM assistant_sessions WHERE id=?", [id])?
                == 1,
            "会话不存在"
        );
        Ok(())
    }
    pub fn exchanges(&self, session: i64, before: Option<i64>) -> Result<Vec<Exchange>> {
        let mut q=self.0.prepare("SELECT id,prompt,answer,model FROM assistant_exchanges WHERE session=?1 AND (?2 IS NULL OR id<?2) ORDER BY id DESC LIMIT 20")?;
        let mut rows = q
            .query_map(params![session, before], |r| {
                Ok(Exchange {
                    id: r.get(0)?,
                    prompt: r.get(1)?,
                    answer: r.get(2)?,
                    model: r.get(3)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        rows.reverse();
        Ok(rows)
    }
    pub fn append_exchange(
        &self,
        session: i64,
        prompt: &str,
        answer: &str,
        model: &str,
    ) -> Result<()> {
        ensure!(
            !prompt.trim().is_empty()
                && prompt.len() <= 48 * 1024
                && !answer.trim().is_empty()
                && answer.len() <= 256 * 1024,
            "消息为空或超长"
        );
        let title = prompt
            .trim()
            .lines()
            .next()
            .unwrap_or_default()
            .chars()
            .take(32)
            .collect::<String>();
        let tx = self.0.unchecked_transaction()?;
        ensure!(tx.execute("UPDATE assistant_sessions SET title=CASE WHEN title='' THEN ? ELSE title END,touched=? WHERE id=?",
            params![title,Utc::now().timestamp_millis(),session])?==1,"会话已移除");
        tx.execute(
            "INSERT INTO assistant_exchanges(session,prompt,answer,model) VALUES(?,?,?,?)",
            params![session, prompt, answer, model],
        )?;
        tx.commit()?;
        Ok(())
    }
}
#[test]
fn conversation_isolation_and_paging() -> Result<()> {
    let db = Store::temporary()?;
    let a = db.new_conversation()?;
    let b = db.new_conversation()?;
    for i in 0..22 {
        db.append_exchange(a, &format!("问题{i}"), "回答", "model1")?;
    }
    let rows = db.exchanges(a, None)?;
    assert_eq!(rows.len(), 20);
    assert_eq!(db.exchanges(a, Some(rows[0].id))?.len(), 2);
    assert!(db.exchanges(b, None)?.is_empty());
    db.select_conversation(a)?;
    db.remove_conversation(a)?;
    assert!(db.exchanges(a, None)?.is_empty());
    assert!(db.append_exchange(a, "x", "y", "z").is_err());
    assert!(db.select_conversation(a).is_err());
    Ok(())
}
