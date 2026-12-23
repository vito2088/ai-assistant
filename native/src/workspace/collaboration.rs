use super::*;
use anyhow::{Context as _, Result, ensure};
use assistant_core::collaboration::{Member, Thread, Turn};
use assistant_protocol::{CollaborationAction as Op, TaskFilter};
use serde_json::{Value, json};
mod commands;
mod execution;
mod members;
mod ui;

pub(super) struct Team {
    members: Vec<Member>,
    editor: members::MemberEditor,
    tasks: Vec<assistant_core::collaboration::TaskSummary>,
    focused: Option<i64>,
    threads: Vec<Thread>,
    turns: Vec<Turn>,
    selected: Option<i64>,
    previous: Option<i64>,
    input: Entity<TextareaState>,
    query: Entity<InputState>,
    task_query: Entity<InputState>,
    task_filter: TaskFilter,
    active_only: bool,
    choosing: bool,
    review: bool,
    error: Option<String>,
    requests: usize,
}
fn review_model(default: &str) -> String {
    std::env::var("ASSISTANT_AI_REVIEW_MODEL")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| default.to_owned())
}
fn running(phase: &str) -> bool {
    matches!(phase, "writing" | "reviewing")
}
fn title(t: &Thread) -> String {
    if t.title.is_empty() {
        format!("新会话 {}", t.id)
    } else {
        t.title.clone()
    }
}
impl Team {
    pub(super) fn new(store: &Store, w: &mut Window, cx: &mut Context<Workspace>) -> Self {
        let task_query =
            cx.new(|cx| InputState::new(w, cx).placeholder("搜索任务、项目、会话或成员"));
        cx.subscribe(&task_query, |_, _, _: &InputEvent, cx| cx.notify())
            .detach();
        let query = cx.new(|cx| InputState::new(w, cx).placeholder("搜索项目或会话"));
        cx.subscribe(&query, |_, _, _: &InputEvent, cx| cx.notify())
            .detach();
        let input = cx.new(|cx| {
            TextareaState::new(w, cx)
                .rows(3)
                .placeholder("写下要交给 AI 的任务…")
        });
        cx.subscribe(&input, |this, field, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change)
                && let Some(id) = this.team.selected
            {
                let text = field.read(cx).value().to_string();
                if let Some(row) = this.team.threads.iter_mut().find(|t| t.id == id)
                    && row.draft != text
                {
                    match this.store.save_draft(id, &text, this.team.review) {
                        Ok(()) => row.draft = text,
                        Err(e) => this.team.error = Some(e.to_string()),
                    }
                    cx.notify();
                }
            }
        })
        .detach();
        let mut team = Self {
            members: vec![],
            editor: members::MemberEditor::new(w, cx),
            tasks: vec![],
            focused: None,
            threads: vec![],
            turns: vec![],
            selected: None,
            previous: None,
            input,
            query,
            task_query,
            task_filter: TaskFilter::All,
            active_only: false,
            choosing: false,
            review: true,
            error: None,
            requests: 0,
        };
        let mut load = || -> Result<()> {
            store.expire_turns()?;
            team.members = store.members()?;
            team.selected = store
                .preference("ai_selected")?
                .and_then(|s| s.parse().ok());
            team.reload(store)?;
            team.restore_input(w, cx);
            Ok(())
        };
        if let Err(e) = load() {
            team.error = Some(e.to_string());
        }
        // A second window may have just closed mid-request. Recheck after the grace period.
        if team.threads.iter().any(|t| running(&t.phase)) {
            cx.spawn(async move |weak, cx| {
                cx.background_executor()
                    .timer(std::time::Duration::from_secs(91))
                    .await;
                let _ = weak.update(cx, |this, cx| {
                    if let Err(e) = this
                        .store
                        .expire_turns()
                        .and_then(|_| this.team.reload(&this.store))
                    {
                        this.team.error = Some(e.to_string());
                    }
                    cx.notify();
                });
            })
            .detach();
        }
        team
    }
    fn reload(&mut self, store: &Store) -> Result<()> {
        self.tasks = store.task_list()?;
        self.threads = store.threads()?;
        if self.current().is_none() {
            self.selected = self.threads.first().map(|s| s.id);
        }
        self.turns = if let Some(id) = self.selected {
            store.turns(id)?
        } else {
            vec![]
        };
        Ok(())
    }
    fn member(&self, id: Option<i64>) -> Option<&Member> {
        self.members.iter().find(|m| Some(m.id) == id)
    }
    fn current(&self) -> Option<&Thread> {
        self.threads.iter().find(|t| Some(t.id) == self.selected)
    }
    fn restore_input(&mut self, w: &mut Window, cx: &mut Context<Workspace>) {
        self.review = self.current().is_none_or(|t| t.review);
        let text = self.current().map(|t| t.draft.clone()).unwrap_or_default();
        self.input.update(cx, |s, cx| s.set_value(text, w, cx));
    }
}

#[cfg(test)]
mod tests {
    use super::{Store, Workspace};
    use gpui_kit::{AppContext, TestAppContext, px, size};
    #[gpui_kit::test]
    fn switch_threads_at_minimum_size(cx: &mut TestAppContext) {
        use gpui_kit::{base::Root, test::TestWindowExt};
        cx.update(gpui_kit::init);
        let handle = cx.open_window(size(px(760.), px(540.)), |w, cx| {
            let view = cx.new(|cx| Workspace::new(Store::temporary().unwrap(), w, cx));
            Root::new(view, w, cx)
        });
        cx.update_window(handle.into(), |_, w, cx| {
            w.render_frame(cx);
            w.click("AI 协作", cx);
            w.click("＋ 新会话", cx);
            w.click("□ 起草后复核", cx);
            w.click("✓ 起草后复核", cx);
            w.click("分配成员", cx);
            w.click("＋ 添加成员", cx);
            w.click("member-name", cx);
            w.input("Editor", cx);
            w.click("保存成员", cx);
            w.click("返回会话", cx);
            w.click("任务总览", cx);
            w.click("返回会话", cx);
            w.click("进行中", cx);
            w.click("全部", cx);
            w.click("＋ 新会话", cx);
            w.click("□ 起草后复核", cx);
            w.click("上一会话", cx);
            w.click("□ 起草后复核", cx);
        })
        .unwrap();
    }
}
