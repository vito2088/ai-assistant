use super::*;
use chrono::{Local, NaiveTime};

pub enum Schedule {
    Countdown(u32),
    Local { date: String, time: String },
}

#[derive(Clone)]
pub struct Reminder {
    pub id: i64,
    pub text: String,
    pub at: i64,
    pub paused_seconds: Option<i64>,
    pub scheduled: bool,
    pub screen: bool,
    pub acknowledged: bool,
}

impl Reminder {
    pub fn due(&self, now: i64) -> bool {
        !self.acknowledged && self.paused_seconds.is_none() && self.at <= now
    }
}

pub(super) fn migrate(conn: &Connection) -> Result<()> {
    let tx = conn.unchecked_transaction()?;
    for (column, ddl) in [
        (
            "paused_seconds",
            "ALTER TABLE reminders ADD COLUMN paused_seconds INTEGER CHECK(paused_seconds > 0)",
        ),
        (
            "scheduled",
            "ALTER TABLE reminders ADD COLUMN scheduled INTEGER NOT NULL DEFAULT 0 CHECK(scheduled IN (0,1))",
        ),
        (
            "screen",
            "ALTER TABLE reminders ADD COLUMN screen INTEGER NOT NULL DEFAULT 1 CHECK(screen IN (0,1))",
        ),
        (
            "acknowledged",
            "ALTER TABLE reminders ADD COLUMN acknowledged INTEGER NOT NULL DEFAULT 0 CHECK(acknowledged IN (0,1))",
        ),
    ] {
        let exists: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM pragma_table_info('reminders') WHERE name=?)",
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
    pub fn reminders(&self) -> Result<Vec<Reminder>> {
        let mut statement = self
            .0
            .prepare("SELECT id,text,at,paused_seconds,scheduled,screen,acknowledged FROM reminders ORDER BY acknowledged,paused_seconds IS NOT NULL,at,id")?;
        let rows = statement.query_map([], |r| {
            Ok(Reminder {
                id: r.get(0)?,
                text: r.get(1)?,
                at: r.get(2)?,
                paused_seconds: r.get(3)?,
                scheduled: r.get(4)?,
                screen: r.get(5)?,
                acknowledged: r.get(6)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }
    pub fn remind(&self, text: &str, minutes: u32) -> Result<i64> {
        ensure!(
            (1..=525600).contains(&minutes),
            "分钟数应在 1 到 525600 之间"
        );
        self.save_reminder(None, text, true, Some(Schedule::Countdown(minutes * 60)))
    }
    pub fn remind_at(&self, text: &str, date: &str, time: &str) -> Result<i64> {
        self.save_reminder(
            None,
            text,
            true,
            Some(Schedule::Local {
                date: date.into(),
                time: time.into(),
            }),
        )
    }
    pub fn save_reminder(
        &self,
        id: Option<i64>,
        text: &str,
        screen: bool,
        schedule: Option<Schedule>,
    ) -> Result<i64> {
        let text = text.trim();
        ensure!(
            !text.is_empty() && text.chars().count() <= 200,
            "请输入 1 到 200 个字符"
        );
        // A metadata-only update must not overwrite a pause, snooze or acknowledgement.
        let Some(schedule) = schedule else {
            let id = id.context("新增提醒需要指定时间或倒计时长度")?;
            ensure!(
                self.0.execute(
                    "UPDATE reminders SET text=?,screen=? WHERE id=?",
                    params![text, screen, id]
                )? == 1,
                "提醒已移除"
            );
            return Ok(id);
        };
        let now = Utc::now().timestamp();
        let (at, scheduled) = match schedule {
            Schedule::Countdown(seconds) => {
                ensure!(
                    (1..=31_536_000).contains(&seconds),
                    "倒计时须在 1 秒到 365 天之间"
                );
                (now + i64::from(seconds), false)
            }
            Schedule::Local { date, time } => {
                let day = parse_day(&date)?;
                let format = if time.len() == 8 { "%H:%M:%S" } else { "%H:%M" };
                let clock = NaiveTime::parse_from_str(&time, format)
                    .context("请输入时间 HH:MM 或 HH:MM:SS")?;
                ensure!(
                    clock.format(format).to_string() == time && !time.ends_with(":60"),
                    "时间无效"
                );
                let at = day
                    .and_time(clock)
                    .and_local_timezone(Local)
                    .single()
                    .context("该本地时间不存在或有歧义，请选择其他时间")?
                    .timestamp();
                ensure!(
                    at > now && at <= now + 315_360_000,
                    "请选择未来十年内的提醒时间"
                );
                (at, true)
            }
        };
        if let Some(id) = id {
            ensure!(
                self.0.execute(
                    "UPDATE reminders SET text=?2,screen=?3,at=?4,scheduled=?5,acknowledged=0,
                 paused_seconds=CASE WHEN paused_seconds IS NOT NULL AND ?5=0 THEN ?4-?6 END
                 WHERE id=?1",
                    params![id, text, screen, at, scheduled, now]
                )? == 1,
                "提醒已移除"
            );
            Ok(id)
        } else {
            self.0.execute(
                "INSERT INTO reminders(text,at,scheduled,screen) VALUES(?,?,?,?)",
                params![text, at, scheduled, screen],
            )?;
            Ok(self.0.last_insert_rowid())
        }
    }
    pub fn acknowledge_reminder(&self, id: i64) -> Result<()> {
        self.acknowledge_at(id, Utc::now().timestamp())
    }
    fn acknowledge_at(&self, id: i64, now: i64) -> Result<()> {
        ensure!(self.0.execute("UPDATE reminders SET acknowledged=1 WHERE id=? AND paused_seconds IS NULL AND acknowledged=0 AND at<=?", [id,now])? == 1, "只能确认尚未处理的到期提醒");
        Ok(())
    }
    pub fn set_reminder_screen(&self, id: i64, screen: bool) -> Result<()> {
        ensure!(
            self.0.execute(
                "UPDATE reminders SET screen=? WHERE id=? AND acknowledged=0",
                params![screen, id],
            )? == 1,
            "提醒不存在或已处理"
        );
        Ok(())
    }

    pub fn acknowledge_reminders(&self, ids: &[i64]) -> Result<()> {
        self.update_reminders(ids, |id, now| self.acknowledge_at(id, now))
    }

    pub fn snooze_reminders(&self, ids: &[i64], minutes: u32) -> Result<()> {
        self.update_reminders(ids, |id, now| self.snooze_at(id, now, minutes))
    }

    pub fn set_countdowns_paused(&self, ids: &[i64], paused: bool) -> Result<()> {
        self.update_reminders(ids, |id, now| self.set_paused_at(id, paused, now))
    }

    fn update_reminders(&self, ids: &[i64], update: impl Fn(i64, i64) -> Result<()>) -> Result<()> {
        ensure!((1..=500).contains(&ids.len()), "请选择 1 到 500 个提醒");
        let tx = self.0.unchecked_transaction()?;
        let now = Utc::now().timestamp();
        for &id in ids {
            update(id, now)?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn set_reminder_paused(&self, id: i64, paused: bool) -> Result<()> {
        self.set_paused_at(id, paused, Utc::now().timestamp())
    }
    fn set_paused_at(&self, id: i64, paused: bool, now: i64) -> Result<()> {
        let sql = if paused {
            "UPDATE reminders SET paused_seconds=at-?2 WHERE id=?1 AND acknowledged=0 AND scheduled=0 AND paused_seconds IS NULL AND at>?2"
        } else {
            "UPDATE reminders SET at=?2+paused_seconds,paused_seconds=NULL WHERE id=?1 AND acknowledged=0 AND scheduled=0 AND paused_seconds IS NOT NULL"
        };
        ensure!(
            self.0.execute(sql, [id, now])? == 1,
            "提醒不存在或当前状态不支持此操作"
        );
        Ok(())
    }
    pub fn snooze_reminder(&self, id: i64, minutes: u32) -> Result<()> {
        self.snooze_at(id, Utc::now().timestamp(), minutes)
    }
    fn snooze_at(&self, id: i64, now: i64, minutes: u32) -> Result<()> {
        ensure!(matches!(minutes, 5 | 15 | 30), "只能延后 5、15 或 30 分钟");
        ensure!(
            self.0.execute(
                "UPDATE reminders SET at=?2+?3 WHERE id=?1 AND acknowledged=0 AND paused_seconds IS NULL AND at<=?2",
                [id, now, i64::from(minutes) * 60],
            )? == 1,
            "只能延后已到期的提醒"
        );
        Ok(())
    }
    pub fn dismiss_reminder(&self, id: i64) -> Result<()> {
        ensure!(
            self.0.execute("DELETE FROM reminders WHERE id=?", [id])? == 1,
            "提醒已移除"
        );
        Ok(())
    }
}

#[test]
fn countdown_batches_are_atomic_and_screen_changes_preserve_time() -> Result<()> {
    let store = Store::temporary()?;
    let a = store.remind("a", 10)?;
    let b = store.remind("b", 15)?;
    for ids in [vec![], vec![a, a], vec![b, -1], vec![a; 501]] {
        assert!(store.set_countdowns_paused(&ids, true).is_err());
        assert!(
            store
                .reminders()?
                .iter()
                .all(|r| r.paused_seconds.is_none())
        );
    }
    store.set_countdowns_paused(&[a, b], true)?;
    let before = store.reminders()?;
    store.set_reminder_screen(a, false)?;
    let after = store.reminders()?;
    assert!(!after[0].screen && after[1].screen);
    assert_eq!(before[0].paused_seconds, after[0].paused_seconds);
    assert!(after.iter().all(|r| r.paused_seconds.is_some()));
    assert!(store.set_countdowns_paused(&[a, a], false).is_err());
    store.set_countdowns_paused(&[a, b], false)?;
    assert!(
        store
            .reminders()?
            .iter()
            .all(|r| r.paused_seconds.is_none())
    );
    Ok(())
}

#[test]
fn local_time_is_strict_and_scheduled_reminders_cannot_pause() -> Result<()> {
    let store = Store::temporary()?;
    for (date, time) in [
        ("2000-01-01", "10:00"),
        ("2099-02-29", "10:00"),
        ("2099-02-28", "24:00"),
        ("2099-02-28", "9:00"),
        ("2099-02-28", "10:00:00"),
    ] {
        assert!(store.remind_at("test", date, time).is_err());
    }
    let day = (Local::now().date_naive() + chrono::Duration::days(7)).to_string();
    assert!(store.remind_at(&"长".repeat(201), &day, "10:00").is_err());
    let id = store.remind_at("review", &day, "10:00")?;
    let store = Store::init(store.0)?;
    let items = store.reminders()?;
    assert_eq!(items.len(), 1);
    assert!(items[0].scheduled);
    let at = items[0].at;
    assert_eq!(
        chrono::DateTime::from_timestamp(at, 0)
            .unwrap()
            .with_timezone(&Local)
            .format("%F %R")
            .to_string(),
        format!("{day} 10:00")
    );
    assert!(store.set_paused_at(id, true, at - 1).is_err());
    store.snooze_at(id, at, 5)?;
    let item = store.reminders()?.remove(0);
    assert!(item.scheduled);
    assert_eq!(item.at, at + 300);
    Ok(())
}

#[test]
fn paused_countdown_survives_reopening_and_ignores_old_deadline() -> Result<()> {
    let store = Store::temporary()?;
    let id = store.remind("paused", 1)?;
    let deadline = store.reminders()?[0].at;
    assert!(store.set_paused_at(id, false, deadline - 20).is_err());
    store.set_paused_at(id, true, deadline - 17)?;
    assert!(store.set_paused_at(id, true, deadline - 5).is_err());
    let other = store.remind("running", 2)?;
    let store = Store::init(store.0)?;
    let items = store.reminders()?;
    assert_eq!(items[0].id, other);
    assert_eq!(items[1].paused_seconds, Some(17));
    assert!(!items[1].due(deadline + 600));
    store.set_paused_at(id, false, deadline + 600)?;
    let items = store.reminders()?;
    assert!(!items[1].due(deadline + 616));
    assert!(items[1].due(deadline + 617));
    assert!(store.set_paused_at(id, true, deadline + 617).is_err());
    store.dismiss_reminder(id)?;
    assert!(store.set_paused_at(id, false, deadline + 618).is_err());
    Ok(())
}

#[test]
fn due_batches_are_atomic_and_share_one_deadline() -> Result<()> {
    let db = Store::temporary()?;
    let a = db.remind("第一项", 10)?;
    let b = db.remind("第二项", 10)?;
    let future = db.remind("未到期", 60)?;
    db.0.execute(
        "UPDATE reminders SET at=1, scheduled=(id=?1) WHERE id<>?2",
        [b, future],
    )?;
    for ids in [
        vec![],
        vec![a, a],
        vec![a, -1],
        vec![a, future],
        vec![a; 501],
    ] {
        assert!(db.snooze_reminders(&ids, 5).is_err());
        assert!(db.acknowledge_reminders(&ids).is_err());
        assert_eq!(db.reminders()?.iter().filter(|r| r.due(1)).count(), 2);
    }
    assert!(db.snooze_reminders(&[a, b], 10).is_err());
    db.snooze_reminders(&[a, b], 15)?;
    let items = db.reminders()?;
    assert_eq!(items[0].at, items[1].at);
    assert!(items.iter().any(|r| r.id == b && r.scheduled));
    assert!(db.acknowledge_reminders(&[a, b]).is_err());
    db.0.execute("UPDATE reminders SET at=1 WHERE id<>?", [future])?;
    db.acknowledge_reminders(&[b, a])?;
    assert_eq!(db.reminders()?.iter().filter(|r| r.acknowledged).count(), 2);
    assert!(db.snooze_reminders(&[a, b], 30).is_err());
    Ok(())
}

#[test]
fn snooze_only_due_reminders_without_losing_other_alerts() -> Result<()> {
    let store = Store::temporary()?;
    let first = store.remind("first", 1)?;
    let second = store.remind("second", 2)?;
    let paused = store.remind("paused", 3)?;
    let deadline = store.reminders()?[0].at;
    store.set_paused_at(paused, true, deadline)?;
    assert!(store.snooze_at(first, deadline - 1, 5).is_err());
    let now = deadline + 3600;
    assert!(store.snooze_at(paused, now, 5).is_err());
    store.snooze_at(first, now, 5)?;
    assert!(store.snooze_at(first, now, 5).is_err());
    let store = Store::init(store.0)?;
    let items = store.reminders()?;
    assert_eq!(items.len(), 3);
    assert_eq!(items[0].id, second);
    assert!(items[0].due(now));
    assert_eq!(items[1].id, first);
    assert_eq!(items[1].at, now + 300);
    assert!(!items[1].due(now + 299));
    assert!(items[1].due(now + 300));
    store.snooze_at(first, now + 300, 5)?;
    store.dismiss_reminder(first)?;
    assert!(store.snooze_at(first, now + 600, 5).is_err());
    Ok(())
}

#[test]
fn editing_preserves_paused_or_handled_state_unless_rescheduled() -> Result<()> {
    let db = Store::temporary()?;
    let id = db.remind("准备交接", 5)?;
    let at = db.reminders()?[0].at;
    db.set_paused_at(id, true, at - 73)?;
    db.save_reminder(Some(id), "早班", false, None)?;
    let edited = db.reminders()?.remove(0);
    assert_eq!(edited.paused_seconds, Some(73));
    assert!(!edited.screen);
    db.save_reminder(Some(id), "早班", true, Some(Schedule::Countdown(43)))?;
    assert_eq!(db.reminders()?[0].paused_seconds, Some(43));
    db.set_paused_at(id, false, at)?;
    assert!(db.acknowledge_at(id, at + 42).is_err());
    db.acknowledge_at(id, at + 43)?;
    db.save_reminder(Some(id), "已交接", false, None)?;
    let db = Store::init(db.0)?;
    let handled = db.reminders()?.remove(0);
    assert!(handled.acknowledged);
    assert!(!handled.due(at + 44));
    assert!(db.snooze_at(id, at + 45, 5).is_err());
    db.save_reminder(Some(id), "晚班", true, Some(Schedule::Countdown(60)))?;
    let items = db.reminders()?;
    assert_eq!(items.len(), 1);
    assert!(!items[0].acknowledged);
    assert!(db.save_reminder(Some(-1), "删除", true, None).is_err());
    assert!(
        db.save_reminder(None, "错误", true, Some(Schedule::Countdown(0)))
            .is_err()
    );
    Ok(())
}

#[test]
fn reminder_order_and_validation() -> Result<()> {
    let store = Store::temporary()?;
    assert!(store.remind("test", 0).is_err());
    assert!(store.remind(" ", 1).is_err());
    store.remind("later", 10)?;
    let id = store.remind("first", 1)?;
    assert_eq!(store.reminders()?[0].id, id);
    store.dismiss_reminder(id)?;
    assert!(store.dismiss_reminder(id).is_err());
    assert_eq!(store.reminders()?[0].text, "later");
    Ok(())
}
