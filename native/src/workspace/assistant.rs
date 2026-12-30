//! One conversation controller shared by the AI page and pet integration.
use super::*;
use anyhow::{Context as _, Result, ensure};
use assistant_core::assistant::{Conversation, Exchange};
use serde_json::{Value, json};
use std::collections::HashMap;
mod stream;
mod ui;

struct Pending {
    prompt: String,
    answer: String,
    model: String,
    receiver: async_channel::Receiver<stream::Event>,
}
pub(super) struct Assistant {
    sessions: Vec<Conversation>,
    current: i64,
    rows: Vec<Exchange>,
    input: Entity<TextareaState>,
    search: Entity<InputState>,
    drafts: HashMap<i64, String>,
    pending: Option<Pending>,
    retry: Option<String>,
    generation: u64,
    error: Option<String>,
    scroll: ScrollHandle,
    history: bool,
    confirming: bool,
    picking: bool,
}
impl Assistant {
    pub(super) fn rail_sessions(&self) -> impl Iterator<Item = (i64, &str, bool)> {
        self.sessions.iter().filter(|s| s.id == self.current || self.drafts.contains_key(&s.id))
            .map(|s| (s.id, s.title.as_str(), self.current == s.id))
    }
    pub(super) fn new(store: &Store, w: &mut Window, cx: &mut Context<Workspace>) -> Self {
        let search = cx.new(|cx| InputState::new(w, cx).placeholder("搜索会话"));
        cx.subscribe(&search, |_, _, _: &InputEvent, cx| cx.notify())
            .detach();
        let sessions = store.conversations().unwrap_or_default();
        let current = store
            .preference("assistant_current")
            .ok()
            .flatten()
            .and_then(|v| v.parse().ok())
            .filter(|id| sessions.iter().any(|s| s.id == *id))
            .or_else(|| sessions.first().map(|s| s.id))
            .unwrap_or(0);
        let rows = store.exchanges(current, None).unwrap_or_default();
        Self {
            sessions,
            current,
            rows,
            search,
            input: cx.new(|cx| {
                TextareaState::new(w, cx)
                    .rows(3)
                    .placeholder("输入消息，Ctrl + Enter 发送")
            }),
            drafts: HashMap::new(),
            pending: None,
            retry: None,
            generation: 0,
            error: None,
            scroll: ScrollHandle::new(),
            history: false,
            confirming: false,
            picking: false,
        }
    }
    fn switch(
        &mut self,
        store: &Store,
        id: i64,
        w: &mut Window,
        cx: &mut Context<Workspace>,
    ) -> Result<()> {
        ensure!(self.pending.is_none(), "请先停止当前回复");
        let rows = store.exchanges(id, None)?;
        if id != 0 {
            store.select_conversation(id)?;
        }
        let text = self.input.read(cx).value().to_string();
        if !text.is_empty() {
            if self.current == 0 {
                self.current = store.new_conversation()?;
                if id != 0 {
                    store.select_conversation(id)?;
                }
            }
            self.drafts.insert(self.current, text);
        }
        self.current = id;
        self.sessions = store.conversations()?;
        self.rows = rows;
        self.input.update(cx, |s, cx| {
            s.set_value(self.drafts.remove(&id).unwrap_or_default(), w, cx)
        });
        self.retry = None;
        self.confirming = false;
        self.history = false;
        self.picking = false;
        self.error = None;
        self.scroll.scroll_to_bottom();
        Ok(())
    }
    fn stop(&mut self) {
        if let Some(p) = self.pending.take() {
            p.receiver.close();
            self.retry = Some(p.prompt);
            self.error = Some("已停止生成".into());
            self.generation += 1;
        }
    }
}
impl Drop for Assistant {
    fn drop(&mut self) {
        if let Some(p) = self.pending.take() {
            p.receiver.close();
        }
    }
}
impl Workspace {
    pub(super) fn prepare_assistant_draft(
        &mut self,
        text: String,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<()> {
        ensure!(
            self.editing.is_none() && self.layout.available(Page::Assistant),
            "请先完成编辑并启用 AI 页面"
        );
        ensure!(
            !text.trim().is_empty() && text.len() <= 48 * 1024,
            "草稿为空或超过 48 KiB"
        );
        ensure!(
            self.assistant.input.read(cx).value().is_empty(),
            "当前会话已有草稿，请先处理"
        );
        self.navigate(Page::Assistant, w, cx);
        self.assistant
            .input
            .update(cx, |s, cx| s.set_value(text, w, cx));
        self.assistant.history = false;
        self.assistant.confirming = false;
        self.assistant.picking = false;
        cx.notify();
        Ok(())
    }
    fn assistant_state(&self, cx: &App) -> Value {
        let a = &self.assistant;
        json!({"version":1,"has_draft":!a.input.read(cx).value().is_empty(),"session":a.current,"model":self.models.selected(),
            "models":self.models.choices().into_iter().map(|(id,label)|json!({"id":id,"label":label})).collect::<Vec<_>>(),
            "sessions":a.sessions.iter().map(|s|json!({"id":s.id,"turns":s.turns})).collect::<Vec<_>>(),
            "running":a.pending.is_some(),"generation":a.generation,"failed":a.error.is_some()})
    }
    pub(super) fn assistant_command(
        &mut self,
        cmd: Command,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<Value> {
        use Command::*;
        match cmd {
            AssistantState {} => {}
            AssistantDraft { session, text } => {
                ensure!(session == self.assistant.current, "会话已切换");
                self.prepare_assistant_draft(text, w, cx)?;
            }
            AssistantSelectModel { id } => {
                ensure!(self.assistant.pending.is_none(), "请先停止当前回复");
                self.models.select(&id, &self.store)?;
                self.assistant.picking = false;
            }
            AssistantNew {} => {
                ensure!(self.assistant.pending.is_none(), "请先停止当前回复");
                let id = self.store.new_conversation()?;
                self.assistant.switch(&self.store, id, w, cx)?;
            }
            AssistantSelect { session } => {
                ensure!(session > 0, "请选择已有会话");
                self.assistant.switch(&self.store, session, w, cx)?;
            }
            AssistantMessages { session, before } => {
                ensure!(
                    session > 0 && self.assistant.sessions.iter().any(|s| s.id == session),
                    "会话不存在"
                );
                let rows = self.store.exchanges(session, before)?;
                return Ok(
                    json!({"session":session,"turns":rows.iter().map(|r|json!({"id":r.id,"user":r.prompt,"assistant":r.answer,"model":r.model})).collect::<Vec<_>>(),
                    "partial":self.assistant.pending.as_ref().filter(|_|session==self.assistant.current && before.is_none()).map(|p|&p.answer)}),
                );
            }
            AssistantSend {
                session,
                text,
                model,
            } => {
                ensure!(
                    session == self.assistant.current
                        && self.models.selected().as_deref() == Some(&model),
                    "会话或模型已切换，请刷新"
                );
                self.send_assistant(text, cx)?;
            }
            AssistantStop { session } => {
                ensure!(
                    session == self.assistant.current && self.assistant.pending.is_some(),
                    "该会话没有正在生成的回复"
                );
                self.assistant.stop();
            }
            _ => anyhow::bail!("未知 AI 操作"),
        }
        cx.notify();
        Ok(self.assistant_state(cx))
    }
    fn send_assistant(&mut self, text: String, cx: &mut Context<Self>) -> Result<()> {
        let prompt = text.trim().to_owned();
        ensure!(
            !prompt.is_empty() && prompt.len() <= 48 * 1024,
            "请输入消息，最多 48 KiB"
        );
        let a = &mut self.assistant;
        ensure!(a.pending.is_none(), "当前会话正在生成回复");
        let provider = self.models.provider()?;
        provider.endpoint()?;
        if a.current == 0 {
            a.current = self.store.new_conversation()?;
            a.sessions = self.store.conversations()?;
        }
        let mut messages = Vec::new();
        let mut size = prompt.len();
        for row in a.rows.iter().rev().take(20) {
            size += row.prompt.len() + row.answer.len();
            if size > 96 * 1024 {
                break;
            }
            messages.push(json!({"role":"assistant","content":row.answer}));
            messages.push(json!({"role":"user","content":row.prompt}));
        }
        messages.reverse();
        messages.push(json!({"role":"user","content":prompt}));
        let (tx, rx) = async_channel::bounded(64);
        let model = provider.model.clone();
        std::thread::Builder::new()
            .name("assistant-response".into())
            .spawn(move || {
                let result = stream::run(provider, Value::Array(messages), &tx);
                let _ = tx.send_blocking(stream::Event::Finished(result));
            })?;
        a.pending = Some(Pending {
            prompt,
            model,
            answer: String::new(),
            receiver: rx.clone(),
        });
        a.retry = None;
        a.confirming = false;
        a.error = None;
        a.generation += 1;
        let generation = a.generation;
        a.scroll.scroll_to_bottom();
        cx.notify();
        cx.spawn(async move |weak, cx| {
            loop {
                let event = rx.recv().await.unwrap_or_else(|_| {
                    stream::Event::Finished(Err(anyhow::anyhow!("回复连接已关闭")))
                });
                let mut delta = String::new();
                let mut done = None;
                for e in
                    std::iter::once(event).chain(std::iter::from_fn(|| rx.try_recv().ok()).take(63))
                {
                    match e {
                        stream::Event::Delta(text) => delta.push_str(&text),
                        stream::Event::Finished(result) => {
                            done = Some(result);
                            break;
                        }
                    }
                }
                let finished = done.is_some();
                if weak
                    .update(cx, |this, cx| {
                        let a = &mut this.assistant;
                        if generation != a.generation {
                            return false;
                        }
                        let Some(p) = a.pending.as_mut() else {
                            return false;
                        };
                        p.answer.push_str(&delta);
                        if let Some(result) = done {
                            let p = a.pending.take().unwrap();
                            let result = result.and_then(|_| {
                                this.store
                                    .append_exchange(a.current, &p.prompt, &p.answer, &p.model)
                            });
                            if let Err(e) = result {
                                a.retry = Some(p.prompt);
                                a.error = Some(e.to_string());
                            } else {
                                if let Ok(sessions) = this.store.conversations() {
                                    a.sessions = sessions;
                                }
                                if let Ok(rows) = this.store.exchanges(a.current, None) {
                                    a.rows = rows;
                                }
                            }
                        }
                        a.scroll.scroll_to_bottom();
                        cx.notify();
                        true
                    })
                    .ok()
                    != Some(true)
                    || finished
                {
                    break;
                }
            }
        })
        .detach();
        Ok(())
    }
}
