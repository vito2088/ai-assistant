use super::*;
use assistant_protocol::BrowserAction;
use gpui_kit::base::ElementExt as _;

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
    fn displayed_group(&self) -> Option<&str> {
        if self.collapsed {
            self.rail_menu.as_deref()
        } else {
            self.open_group.as_deref()
        }
    }

    fn hover_group(&mut self, id: &'static str, inside: bool, cx: &mut Context<Self>) {
        if inside {
            self.rail_dismiss = None;
            if self.displayed_group() != Some(id) {
                self.rail_menu = Some(id.into());
                cx.notify();
            }
        } else if self.rail_menu.as_deref() == Some(id) {
            // Leave enough time to cross the gap between icon and panel.
            self.rail_dismiss = Some(cx.spawn(async move |weak, cx| {
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(200))
                    .await;
                let _ = weak.update(cx, |this, cx| {
                    this.rail_menu = None;
                    cx.notify();
                });
            }));
        }
    }

    pub(super) fn opened_state(&self) -> Value {
        Value::Array(self.live_sections().into_iter().map(|s|json!({
            "group":s.id,"count":s.items.len(),"expanded":self.displayed_group()==Some(s.id)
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
        if self.collapsed {
            self.rail_dismiss = None;
            self.rail_menu = group;
        } else {
            self.open_group = group;
        }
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
        let expanded = self.displayed_group() == Some(id);
        let short = self.collapsed;
        let label = palette::tr(name);
        let icon = groups().into_iter().find(|g| g.id == id).unwrap().icon;
        let current = items.iter().any(|i| i.active);
        let mut rows = div().flex().flex_col().flex_shrink_0().gap(px(1.)).child(
            div()
                .id(format!("opened-group-{id}"))
                .role(Role::Button)
                .aria_label(format!("已打开 · {label} ({})", items.len()))
                .flex()
                .items_center()
                .h(px(29.))
                .rounded_md()
                .gap(px(4.))
                .cursor_pointer()
                .when(short, |d| {
                    d.relative()
                        .justify_center()
                        .on_hover(cx.listener(move |this, inside: &bool, _, cx| {
                            this.hover_group(id, *inside, cx)
                        }))
                        .when(expanded, |d| d.bg(palette::ink(TINT)))
                        .child(
                            div()
                                .absolute()
                                .top(px(0.))
                                .right(px(0.))
                                .flex()
                                .items_center()
                                .justify_center()
                                .rounded_full()
                                .min_w(px(14.))
                                .h(px(14.))
                                .px(px(3.))
                                .bg(palette::ink(ACCENT))
                                .text_color(rgb(0xffffff))
                                .text_size(px(10.))
                                .line_height(px(14.))
                                .child(items.len().to_string()),
                        )
                })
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
                .when(!short, |d| {
                    d.tooltip(move |w, cx| component::tooltip::Tooltip::new(label).build(w, cx))
                })
                .on_click(cx.listener(move |this, _, w, cx| {
                    this.invoke(
                        Command::SetOpenGroup {
                            group: (!expanded || short).then(|| id.to_string()),
                        },
                        w,
                        cx,
                    )
                })),
        );
        if expanded {
            let mut entries = div().flex().flex_col().gap(px(1.));
            let count = items.len();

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
                entries = entries.child(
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
                        .on_click(cx.listener(move |this, _, w, cx| {
                            this.rail_menu = None;
                            this.activate_item(target, w, cx);
                            cx.notify();
                        })),
                );
            }
            if short {
                let bounds = self.rail_bounds.clone();
                let panel = div()
                    .id(format!("rail-menu-{id}"))
                    .occlude()
                    .w(px(244.))
                    .p_1()
                    .rounded_lg()
                    .shadow_lg()
                    .bg(palette::ink(0xffffff))
                    .border_1()
                    .border_color(palette::ink(LINE))
                    .on_hover(cx.listener(move |this, inside: &bool, _, cx| {
                        this.hover_group(id, *inside, cx)
                    }))
                    .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                        this.rail_menu = None;
                        cx.notify();
                    }))
                    .child(
                        div()
                            .px_2()
                            .py_1()
                            .text_xs()
                            .text_color(palette::ink(MUTED))
                            .child(format!("{label} · {count}")),
                    )
                    .child(
                        div()
                            .id(format!("rail-scroll-{id}"))
                            .max_h(px(270.))
                            .overflow_y_scroll()
                            .child(entries),
                    );
                rows =
                    rows.relative().child(deferred(
                        anchored()
                            .snap_to_window_with_margin(px(6.))
                            .offset(point(px(51.), px(0.)))
                            .child(panel.on_prepaint(move |rect, _, _| {
                                bounds.set(Some(rect.dilate(px(1.))))
                            })),
                    ));
            } else {
                rows = rows.child(entries);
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
        let content = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .gap_3()
            .child(self.header());
        let mut links = div().flex().flex_wrap().gap_2();
        for (page, name) in [
            (Page::Assistant, "AI 助手"),
            (Page::Files, "文件"),
            (Page::Workbench, "项目"),
            (Page::Agenda, "日程"),
            (Page::Notes, "笔记"),
            (Page::Tools, "全部应用"),
        ] {
            if self.layout.available(page)
                && let Some(group) = groups().into_iter().find(|g| g.pages.contains(&page))
            {
                links = links.child(
                    div()
                        .id(name)
                        .role(Role::Button)
                        .aria_label(name)
                        .flex()
                        .flex_1()
                        .min_w(px(106.))
                        .h(px(52.))
                        .items_center()
                        .justify_center()
                        .gap_2()
                        .rounded_lg()
                        .border_1()
                        .border_color(palette::ink(LINE))
                        .text_sm()
                        .text_color(palette::ink(NAV_TEXT))
                        .cursor_pointer()
                        .hover(|d| d.bg(palette::ink(TINT)).border_color(palette::ink(ACCENT)))
                        .child(div().text_color(palette::ink(ACCENT)).child(
                            if page == Page::Agenda {
                                Icon::new(Glyph::Calendar).size(px(18.))
                            } else {
                                Icon::default().data(group.icon).size(px(18.))
                            },
                        ))
                        .child(palette::tr(name))
                        .on_click(cx.listener(move |this, _, w, cx| {
                            this.invoke(Command::Navigate { page }, w, cx)
                        })),
                );
            }
        }
        let card = |title: &'static str, count: usize| {
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w(px(260.))
                .rounded_xl()
                .border_1()
                .border_color(palette::ink(LINE))
                .p_3()
                .gap_1()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .px_2()
                        .pb_2()
                        .border_b_1()
                        .border_color(palette::ink(LINE))
                        .child(
                            div()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(palette::tr(title)),
                        )
                        .child(
                            div()
                                .text_xs()
                                .rounded_md()
                                .px_2()
                                .bg(palette::ink(TINT))
                                .text_color(palette::ink(ACCENT))
                                .child(count.to_string()),
                        ),
                )
        };
        let mut cards = div().flex().flex_wrap().items_start().gap_3().mt_3();
        if self.layout.feature("todo") {
            let count = self.todos.iter().filter(|e| !e.done).count();
            let mut body = card("待完成事项", count).when(count == 0, |d| {
                d.child(
                    div()
                        .p_2()
                        .text_sm()
                        .text_color(palette::ink(MUTED))
                        .child(palette::tr("暂无待办事项")),
                )
            });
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
            cards = cards.child(body);
        }
        for section in self.live_sections() {
            let mut body = card(section.name, section.items.len());
            for (idx, item) in section.items.into_iter().enumerate() {
                let target = item.target;
                body = body.child(
                    div()
                        .id((section.id, idx))
                        .rounded_md()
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
            cards = cards.child(body);
        }
        content.child(
            div()
                .id("home-activity")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .child(links)
                .child(cards),
        )
    }
}
