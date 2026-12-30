use super::*;
use assistant_protocol::BrowserAction;

#[derive(Clone, Copy)]
enum Target {
    Page(Page),
    Folder(u64),
    Document(u64),
    Web(usize),
    Shell(u64),
    Chat(i64),
}
struct Item {
    label: String,
    active: bool,
    target: Target,
}
struct Section {
    id: &'static str,
    name: &'static str,
    items: Vec<Item>,
}

impl Workspace {
    fn live_sections(&self) -> Vec<Section> {
        let mut result = Vec::new();
        let mut add = |id, name, items: Vec<Item>| {
            if !items.is_empty() {
                result.push(Section { id, name, items })
            }
        };
        let seen =
            |p| self.layout.available(p) && (self.page == p || self.visited_pages.contains(&p));
        let mut files = Vec::new();
        let mut project_tabs = Vec::new();
        if seen(Page::Files) {
            for (id, path, current) in self.files.rail_tabs() {
                let project = self.files.project_for_tab(id).filter(|root| {
                    self.layout.available(Page::Workbench)
                        && self
                            .projects
                            .iter()
                            .any(|pr| std::path::Path::new(&pr.path) == *root)
                });
                let item = Item {
                    target: Target::Folder(id),
                    active: current && self.page == Page::Files,
                    label: project
                        .or(path)
                        .map(|p| p.display().to_string())
                        .unwrap_or_else(|| "此电脑".into()),
                };
                if project.is_some() {
                    project_tabs.push(item);
                } else {
                    files.push(item);
                }
            }
        }
        if self.layout.available(Page::Editor) {
            files.extend(self.panels.iter().map(|p| Item {
                target: Target::Document(p.id),
                active: self.page == Page::Editor && self.active_panel == Some(p.id),
                label: format!("{}{}", if p.dirty { "● " } else { "" }, p.doc.name),
            }));
        }
        add("files", "文件", files);
        add("workbench", "项目", project_tabs);
        if seen(Page::Browser) {
            add(
                "browser",
                "浏览器",
                self.browser
                    .rail_tabs()
                    .map(|(id, title, current)| Item {
                        target: Target::Web(id),
                        active: current && self.page == Page::Browser,
                        label: if title.is_empty() {
                            "新标签页".into()
                        } else {
                            title.to_owned()
                        },
                    })
                    .collect(),
            );
        }
        if self.layout.available(Page::Terminal) {
            add(
                "terminal",
                "终端",
                self.terminals
                    .rail_tabs()
                    .map(|(id, title, current)| Item {
                        target: Target::Shell(id),
                        active: current && self.page == Page::Terminal,
                        label: title.to_owned(),
                    })
                    .collect(),
            );
        }
        if seen(Page::Assistant) {
            add(
                "assistant",
                "AI 助手",
                self.assistant
                    .rail_sessions()
                    .map(|(id, title, current)| Item {
                        target: Target::Chat(id),
                        active: current && self.page == Page::Assistant,
                        label: if title.is_empty() {
                            "新会话".into()
                        } else {
                            title.to_owned()
                        },
                    })
                    .collect(),
            );
        }
        for g in self.layout.groups() {
            // Document filters are views of one list, not independently opened tabs.
            if !matches!(g.id, "ai" | "tools") {
                continue;
            }
            let items = self
                .layout
                .pages(&g)
                .into_iter()
                .filter(|p| seen(*p))
                .map(|p| Item {
                    target: Target::Page(p),
                    active: p == self.page,
                    label: palette::tr(p.title()).to_string(),
                })
                .collect();
            add(g.id, g.title, items);
        }
        result
    }
    pub(super) fn opened_state(&self) -> Value {
        Value::Array(self.live_sections().into_iter().map(|s|json!({
            "group":s.id,"count":s.items.len(),"expanded":self.open_group.as_deref()==Some(s.id)
        })).collect())
    }
    pub(in crate::workspace) fn set_open_group(
        &mut self,
        group: Option<String>,
    ) -> anyhow::Result<()> {
        if let Some(id) = &group {
            anyhow::ensure!(
                self.live_sections().iter().any(|s| s.id == id),
                "没有此窗口组"
            );
        }
        self.open_group = group;
        Ok(())
    }
    fn activate_item(&mut self, target: Target, w: &mut Window, cx: &mut Context<Self>) {
        let (page, command) = match target {
            Target::Page(p) => (p, None),
            Target::Folder(id) => (Page::Files, Some(Command::SelectFileTab { id })),
            Target::Document(id) => (Page::Editor, Some(Command::SelectEditorTab { id })),
            Target::Web(id) => (
                Page::Browser,
                Some(Command::Browser {
                    action: BrowserAction::Select { id },
                }),
            ),
            Target::Shell(id) => (Page::Terminal, Some(Command::SelectTerminal { id })),
            Target::Chat(session) => (Page::Assistant, Some(Command::AssistantSelect { session })),
        };
        if self.page != page && !matches!(target, Target::Document(_) | Target::Shell(_)) {
            self.invoke(Command::Navigate { page }, w, cx);
            if self.page != page {
                return;
            }
        }
        if let Some(cmd) = command {
            self.invoke(cmd, w, cx);
        }
    }
    fn close_rail_item(&mut self, target: Target, w: &mut Window, cx: &mut Context<Self>) {
        let page = match target {
            Target::Folder(_) => Page::Files,
            Target::Web(_) => Page::Browser,
            Target::Shell(_) => Page::Terminal,
            Target::Document(_) => Page::Editor,
            _ => return,
        };
        if self.page != page {
            self.invoke(Command::Navigate { page }, w, cx);
            if self.page != page {
                return;
            }
        }
        match target {
            Target::Folder(id) => self.invoke(Command::CloseFileTab { id }, w, cx),
            Target::Web(id) => self.invoke(
                Command::Browser {
                    action: BrowserAction::Close { id },
                },
                w,
                cx,
            ),
            Target::Shell(id) => self.close_shell(id, w, cx),
            Target::Document(id) => self.close_tab_by_id(id, w, cx),
            _ => {}
        }
    }
    fn group_rows(&self, section: Section, cx: &mut Context<Self>) -> Div {
        let Section { id, name, items } = section;
        let expanded = self.open_group.as_deref() == Some(id);
        let short = self.collapsed;
        let label = palette::tr(name);
        let icon = groups().into_iter().find(|g| g.id == id).unwrap().icon;
        let current = items.iter().any(|i| i.active);
        let mut rows = div().flex().flex_col().flex_shrink_0().gap(px(1.)).child(
            div()
                .id(format!("opened-group-{id}"))
                .role(Role::Button)
                .aria_label(format!("已打开 · {label}"))
                .flex()
                .items_center()
                .h(px(29.))
                .rounded_md()
                .gap(px(4.))
                .cursor_pointer()
                .when(short, |d| d.justify_center())
                .when(!short, |d| d.px_2())
                .when(current && (!expanded || short), |d| {
                    d.bg(palette::ink(TINT))
                })
                .text_sm()
                .text_color(palette::ink(if current && (!expanded || short) {
                    ACCENT
                } else {
                    NAV_TEXT
                }))
                .hover(|s| s.bg(palette::ink(0xe7edfc)))
                .child(Icon::default().data(icon).size(px(16.)))
                .when(!short, |d| {
                    d.child(div().flex_1().truncate().child(label))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_center()
                                .min_w(px(20.))
                                .h(px(17.))
                                .px_1()
                                .rounded_md()
                                .bg(palette::ink(0xe7edfc))
                                .text_xs()
                                .text_color(palette::ink(MUTED))
                                .child(items.len().to_string()),
                        )
                        .child(
                            Icon::new(if expanded {
                                Glyph::ChevronDown
                            } else {
                                Glyph::ChevronRight
                            })
                            .size(px(14.))
                            .text_color(palette::ink(MUTED)),
                        )
                })
                .tooltip(move |w, cx| component::tooltip::Tooltip::new(label).build(w, cx))
                .on_click(cx.listener(move |this, _, w, cx| {
                    if short {
                        this.invoke(Command::SetSidebar { collapsed: false }, w, cx)
                    }
                    this.invoke(
                        Command::SetOpenGroup {
                            group: (!expanded || short).then(|| id.to_string()),
                        },
                        w,
                        cx,
                    )
                })),
        );
        if expanded && !short {
            for (index, item) in items.into_iter().enumerate() {
                let target = item.target;
                let hint = item.label;
                let shown = if matches!(target, Target::Folder(_)) {
                    std::path::Path::new(&hint)
                        .file_name()
                        .and_then(|v| v.to_str())
                        .unwrap_or(&hint)
                        .to_owned()
                } else {
                    hint.clone()
                };
                rows = rows.child(
                    div()
                        .id((id, index))
                        .pl(px(15.))
                        .pr_1()
                        .h(px(26.))
                        .text_xs()
                        .text_color(palette::ink(if item.active { ACCENT } else { NAV_TEXT }))
                        .flex()
                        .gap_1()
                        .items_center()
                        .rounded_md()
                        .cursor_pointer()
                        .when(item.active, |d| {
                            d.bg(palette::ink(TINT)).font_weight(FontWeight::SEMIBOLD)
                        })
                        .when(!item.active, |d| d.hover(|s| s.bg(palette::ink(0xe7edfc))))
                        .child(
                            div()
                                .w(px(2.))
                                .h(px(14.))
                                .rounded_full()
                                .mr_2()
                                .bg(palette::ink(if item.active { ACCENT } else { LINE })),
                        )
                        .child(div().min_w_0().flex_1().truncate().child(shown))
                        .when(!matches!(target, Target::Page(_) | Target::Chat(_)), |d| {
                            d.child(
                                div()
                                    .id(("close-open-item", index))
                                    .role(Role::Button)
                                    .aria_label("关闭")
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .size(px(20.))
                                    .text_color(palette::ink(MUTED))
                                    .cursor_pointer()
                                    .rounded_md()
                                    .hover(|s| s.text_color(palette::ink(RED)))
                                    .child(Icon::new(Glyph::X).size(px(13.)))
                                    .on_click(cx.listener(move |this, _, w, cx| {
                                        cx.stop_propagation();
                                        this.close_rail_item(target, w, cx)
                                    })),
                            )
                        })
                        .tooltip(move |w, cx| {
                            component::tooltip::Tooltip::new(hint.clone()).build(w, cx)
                        })
                        .on_click(
                            cx.listener(move |this, _, w, cx| this.activate_item(target, w, cx)),
                        ),
                );
            }
        }
        rows
    }
    pub(super) fn opened_list(&self, cx: &mut Context<Self>) -> Div {
        let mut list = div().flex().flex_col().flex_shrink_0().gap(px(1.));
        for section in self.live_sections() {
            list = list.child(self.group_rows(section, cx));
        }
        list
    }
    pub(in crate::workspace) fn workspace_home(&self, cx: &mut Context<Self>) -> Div {
        let mut content = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .gap_3()
            .child(self.header());
        let mut links = div()
            .flex()
            .flex_wrap()
            .gap_2()
            .flex_shrink_0()
            .bg(palette::ink(0xf6f8fc))
            .rounded_lg()
            .p_2();
        for (page, name) in [
            (Page::Assistant, "AI 助手"),
            (Page::Files, "文件"),
            (Page::Workbench, "项目"),
            (Page::Agenda, "日程"),
            (Page::Notes, "笔记"),
            (Page::Tools, "全部应用"),
        ] {
            if self.layout.available(page) {
                links = links.child(action(name, ACCENT).on_click(cx.listener(
                    move |this, _, w, cx| this.invoke(Command::Navigate { page }, w, cx),
                )));
            }
        }
        content = content.child(links);
        let mut body = div()
            .id("home-activity")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll();
        if self.layout.feature("todo") {
            body = body.child(
                div()
                    .py_2()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(format!(
                        "待完成事项　{}",
                        self.todos.iter().filter(|e| !e.done).count()
                    )),
            );
            for e in self.todos.iter().filter(|e| !e.done).take(4) {
                let id = e.id;
                body = body.child(
                    div()
                        .id(("home-todo", id as u64))
                        .p_2()
                        .rounded_md()
                        .truncate()
                        .cursor_pointer()
                        .text_sm()
                        .hover(|s| s.bg(palette::ink(TINT)))
                        .child(e.body.lines().next().unwrap_or_default().to_owned())
                        .on_click(cx.listener(move |this, _, w, cx| {
                            this.invoke(Command::Navigate { page: Page::All }, w, cx);
                            if this.page == Page::All {
                                this.invoke(Command::PreviewEntry { id }, w, cx)
                            }
                        })),
                );
            }
        }
        for section in self.live_sections() {
            body = body.child(
                div()
                    .mt_3()
                    .py_2()
                    .border_b_1()
                    .border_color(palette::ink(LINE))
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(palette::tr(section.name)),
            );
            for (idx, item) in section.items.into_iter().enumerate() {
                let target = item.target;
                body = body.child(
                    div()
                        .id((section.id, idx))
                        .truncate()
                        .p_2()
                        .text_sm()
                        .cursor_pointer()
                        .hover(|s| s.bg(palette::ink(TINT)))
                        .child(item.label)
                        .on_click(
                            cx.listener(move |this, _, w, cx| this.activate_item(target, w, cx)),
                        ),
                );
            }
        }
        content.child(body)
    }
}
