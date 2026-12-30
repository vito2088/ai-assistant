use super::*;
use crate::services::codex::{self, Thread};
use crate::workspace::appearance as palette;
pub(super) struct History {
    pub(super) open: bool,
    busy: bool,
    threads: Vec<Thread>,
    list: codex::Pages,
    preview: Option<(u64, Thread, codex::Pages)>,
    generation: u64,
    query: Entity<InputState>,
}
impl History {
    pub(super) fn new(w: &mut Window, cx: &mut Context<Workspace>) -> Self {
        let query =
            cx.new(|cx| InputState::new(w, cx).placeholder(palette::tr("搜索最近会话或目录")));
        cx.subscribe(&query, |_, _, _: &InputEvent, cx| cx.notify())
            .detach();
        Self {
            open: false,
            busy: false,
            threads: vec![],
            list: Default::default(),
            preview: None,
            generation: 0,
            query,
        }
    }
}

impl Workspace {
    pub(in crate::workspace) fn codex_history_state(&self) -> Value {
        let h = &self.terminals.history;
        let preview = h
            .preview
            .as_ref()
            .filter(|(id, _, _)| self.active_panel == Some(*id) && self.page == Page::Editor);
        json!({"open":h.open && self.page==Page::Codex,"loading":h.busy,"loaded":h.threads.len(),"has_more":h.list.next.is_some(),
            "preview_page":preview.map(|(_,_,p)|p.number()),"has_older":preview.is_some_and(|(_,_,p)|p.next.is_some())})
    }
    pub(in crate::workspace) fn invalidate_history_request(&mut self) {
        let h = &mut self.terminals.history;
        h.generation += 1;
        h.busy = false;
    }
    fn read_codex(
        &mut self,
        thread: Option<Thread>,
        mut pages: codex::Pages,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let h = &mut self.terminals.history;
        if h.busy {
            return;
        }
        let from_editor = self.page == Page::Editor;
        let origin = self.active_panel;
        self.error = None;
        h.busy = true;
        h.generation += 1;
        let generation = h.generation;
        let id = thread.as_ref().map(|t| t.id.clone());
        let cursor = pages.cursor();
        cx.spawn_in(w, async move |weak, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { codex::read(id, cursor) })
                .await;
            let _ = weak.update_in(cx, |this, w, cx| {
                let h = &mut this.terminals.history;
                if generation != h.generation {
                    return;
                }
                h.busy = false;
                cx.notify();
                if from_editor {
                    if this.page != Page::Editor || this.active_panel != origin {
                        return;
                    }
                } else if this.page != Page::Codex || !h.open {
                    return;
                }
                let result = result.and_then(|data| {
                    pages.received(&data);
                    match thread {
                        None => {
                            let rows = codex::threads(data)?;
                            let h = &mut this.terminals.history;
                            if pages.number() == 1 {
                                h.threads.clear()
                            }
                            let mut seen = h
                                .threads
                                .iter()
                                .map(|t| t.id.clone())
                                .collect::<std::collections::HashSet<_>>();
                            h.threads
                                .extend(rows.into_iter().filter(|t| seen.insert(t.id.clone())));
                            h.list = pages;
                        }
                        Some(row) => {
                            let body = codex::transcript(data)?;
                            this.preview(row.title.clone(), body, w, cx);
                            if let Some(id) = this.active_panel
                                && this.error.is_none()
                                && Some(id) != origin
                            {
                                this.terminals.history.preview = Some((id, row, pages));
                            }
                        }
                    }
                    Ok(())
                });
                if let Err(e) = result {
                    this.error = Some(e.to_string())
                }
            });
        })
        .detach();
        cx.notify();
    }

    pub(in crate::workspace) fn codex_pager(&self, id: u64, cx: &mut Context<Self>) -> Option<Div> {
        let h = &self.terminals.history;
        let (_, thread, pages) = h.preview.as_ref().filter(|(tab, _, _)| *tab == id)?;
        let mut row = div()
            .flex()
            .items_center()
            .gap_2()
            .text_xs()
            .text_color(palette::ink(MUTED))
            .child(format!("第 {} 页 · 每页最多 10 轮", pages.number()));
        if h.busy {
            return Some(row.child(palette::tr("加载中…")));
        }
        for (label, older) in [("较早消息", true), ("较新消息", false)] {
            if let Some(target) = pages.step(older) {
                let t = thread.clone();
                row = row.child(action(label, ACCENT).on_click(cx.listener(
                    move |this, _, w, cx| this.read_codex(Some(t.clone()), target.clone(), w, cx),
                )));
            }
        }
        Some(row.child(
            action("返回会话列表", MUTED).on_click(cx.listener(|this, _, w, cx| {
                this.terminals.history.open = true;
                this.navigate(Page::Codex, w, cx)
            })),
        ))
    }
    pub(super) fn history_panel(&self, cx: &mut Context<Self>) -> Div {
        let state = &self.terminals.history;
        let q = state.query.read(cx).value().to_lowercase();
        div()
            .flex()
            .flex_col()
            .min_h_0()
            .flex_1()
            .gap_2()
            .child(
                div()
                    .flex()
                    .gap_2()
                    .items_center()
                    .child(
                        div()
                            .flex_1()
                            .child(Input::new(&state.query).cleanable(true)),
                    )
                    .child(
                        action(if state.busy { "加载中…" } else { "刷新" }, ACCENT).on_click(
                            cx.listener(|this, _, w, cx| {
                                this.read_codex(None, Default::default(), w, cx)
                            }),
                        ),
                    ),
            )
            .child(div().text_xs().text_color(palette::ink(MUTED)).child(format!(
                "已加载 {} 个会话 · 搜索已加载的标题和目录，续聊前请等待其他客户端的任务完成",
                state.threads.len()
            )))
            .when(state.list.next.is_some() && !state.busy, |d| {
                d.child(
                    action("加载更多会话", ACCENT).on_click(cx.listener(|this, _, w, cx| {
                        if let Some(next) = this.terminals.history.list.step(true) {
                            this.read_codex(None, next, w, cx)
                        }
                    })),
                )
            })
            .child(
                div()
                    .id("codex-threads")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .children(
                        state
                            .threads
                            .iter()
                            .filter(|t| {
                                t.title.to_lowercase().contains(&q)
                                    || t.dir.to_string_lossy().to_lowercase().contains(&q)
                            })
                            .enumerate()
                            .map(|(i, t)| {
                                let thread = t.clone();
                                let resume = t.clone();
                                let graphical = t.clone();
                                div()
                                    .id(("codex-thread", i))
                                    .flex()
                                    .items_center()
                                    .py_2()
                                    .gap_2()
                                    .border_b_1()
                                    .border_color(palette::ink(LINE))
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .child(
                                                div().truncate().text_sm().child(t.title.clone()),
                                            )
                                            .child(
                                                div()
                                                    .truncate()
                                                    .text_xs()
                                                    .text_color(palette::ink(MUTED))
                                                    .child(t.dir.to_string_lossy().into_owned()),
                                            ),
                                    )
                                    .child(action("预览", MUTED).on_click(cx.listener(
                                        move |this, _, w, cx| {
                                            this.read_codex(
                                                Some(thread.clone()),
                                                Default::default(),
                                                w,
                                                cx,
                                            )
                                        },
                                    )))
                                    .child(action("图形续聊", ACCENT).on_click(cx.listener(
                                        move |this, _, w, cx| {
                                            this.show_chat(Some(graphical.clone()), w, cx)
                                        },
                                    )))
                                    .child(action("终端续聊", ACCENT).on_click(cx.listener(
                                        move |this, _, w, cx| {
                                            this.terminals.folder = Some(resume.dir.clone());
                                            this.terminals.resume = Some(resume.id.clone());
                                            this.start_shell(Kind::Resume, w, cx);
                                        },
                                    )))
                            }),
                    ),
            )
    }
    pub(super) fn toggle_history(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.invalidate_history_request();
        let h = &mut self.terminals.history;
        h.open = !h.open;
        self.terminals.chat.open = false;
        if h.open && h.threads.is_empty() {
            self.read_codex(None, Default::default(), w, cx);
        }
        cx.notify();
    }
}
