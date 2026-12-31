use super::*;
use crate::workspace::appearance as palette;
use serde_json::{Value, json};

mod features;
mod opened;

fn window_buttons(window: &Window) -> Div {
    use WindowControlArea::{Close, Max, Min};
    let maximize = if window.is_maximized() {
        ("restore", "还原", Max, IconName::WindowRestore)
    } else {
        ("maximize", "最大化", Max, IconName::WindowMaximize)
    };
    let buttons = [
        ("minimize", "最小化", Min, IconName::WindowMinimize),
        maximize,
        ("close", "关闭", Close, IconName::WindowClose),
    ];
    div()
        .flex()
        .h_full()
        .ml_2()
        .flex_shrink_0()
        .children(buttons.into_iter().map(|(id, label, area, icon)| {
            let (bg, fg) = if id == "close" {
                (rgb(0xc42b1c), rgb(0xffffff))
            } else {
                (palette::ink(TINT), palette::ink(ACCENT))
            };
            // Include the trailing space in Close so the screen corner still works.
            let end = if id == "close" {
                crate::corners::CAPTION_END_PADDING
            } else {
                0.
            };
            div()
                .id(id)
                .group(id)
                .active(|s| s.opacity(0.8))
                .role(Role::Button)
                .aria_label(palette::tr(label))
                .window_control_area(area)
                .w(px(crate::corners::BUTTON_WIDTH + end))
                .pr(px(end))
                .h_full()
                .flex()
                .items_center()
                .justify_center()
                .text_color(palette::ink(NAV_TEXT))
                .child(
                    div()
                        .w(px(36.))
                        .h(px(32.))
                        .rounded(px(8.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .group_hover(id, |s| s.bg(bg).text_color(fg))
                        .child(Icon::new(icon).size(px(16.))),
                )
        }))
}

const NAV: u32 = 0xfafaff;
const NAV_TEXT: u32 = 0x394362;
const DOCS: &[Page] = &[
    Page::All,
    Page::Agenda,
    Page::Starred,
    Page::Open,
    Page::Done,
    Page::Overdue,
    Page::Notes,
];
const PROJECTS: &[Page] = &[Page::Workbench, Page::Favorites];

struct Group {
    id: &'static str,
    title: &'static str,
    icon: &'static [u8],
    pages: &'static [Page],
}

// Same 24px vector paths as the original sidebar in src/shared/icons.ts.
macro_rules! nav_icon {
    ($body:literal) => {
        concat!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24" height="24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">"#, $body, "</svg>").as_bytes()
    };
}

fn groups() -> [Group; 11] {
    use Page::*;
    [
        Group {
            id: "assistant",
            title: "AI",
            icon: nav_icon!(
                r#"<path d="M4 4h16a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H10l-6 4v-4a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2Z"/><path d="M8 11h.1m3.9 0h.1m3.9 0h.1" stroke-width="3"/>"#
            ),
            pages: &[Assistant],
        },
        Group {
            id: "files",
            title: "文件管理",
            icon: nav_icon!(
                r#"<path d="M3 7a2 2 0 0 1 2-2h5l2 2h7a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2Z"/>"#
            ),
            pages: &[Files],
        },
        Group {
            id: "workbench",
            title: "项目管理",
            icon: nav_icon!(
                r#"<path d="M2 7a2 2 0 0 1 2-2h6l2 2h8a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2Z"/><path d="m9.5 11-2.5 2.5 2.5 2.5m5-5 2.5 2.5-2.5 2.5"/>"#
            ),
            pages: PROJECTS,
        },
        Group {
            id: "document",
            title: "事项与笔记",
            icon: nav_icon!(
                r#"<path d="M6 3h8l5 5v13H5V4a1 1 0 0 1 1-1Zm8 0v6h5M8 12h8m-8 3h8m-8 3h5"/>"#
            ),
            pages: DOCS,
        },
        Group {
            id: "browser",
            title: "浏览器",
            icon: nav_icon!(
                r#"<circle cx="12" cy="12" r="9"/><ellipse cx="12" cy="12" rx="4" ry="9"/><path d="M3 12h18"/>"#
            ),
            pages: &[Browser],
        },
        Group {
            id: "terminal",
            title: "终端",
            icon: nav_icon!(
                r#"<rect x="2.5" y="4" width="19" height="16" rx="3"/><path d="m7 9 3.5 3L7 15m6 0h4"/>"#
            ),
            pages: &[Terminal],
        },
        Group {
            id: "editor",
            title: "代码编辑器",
            icon: nav_icon!(r#"<path d="m8 7-5 5 5 5m8-10 5 5-5 5m-2-13-4 16"/>"#),
            pages: &[Editor],
        },
        Group {
            id: "ai",
            title: "AI 协作",
            icon: nav_icon!(
                r#"<path d="M12 2.5 14.5 9.5 21.5 12 14.5 14.5 12 21.5 9.5 14.5 2.5 12 9.5 9.5Z" fill="currentColor" stroke="none"/>"#
            ),
            pages: &[Ai, AiTasks, AiMembers],
        },
        Group {
            id: "tools",
            title: "应用",
            icon: nav_icon!(
                r#"<rect x="3" y="3" width="7" height="7" rx="2"/><rect x="14" y="3" width="7" height="7" rx="2"/><rect x="3" y="14" width="7" height="7" rx="2"/><rect x="14" y="14" width="7" height="7" rx="2"/>"#
            ),
            pages: &[Tools, Calculator, Reminders],
        },
        Group {
            id: "home",
            title: "工作台",
            icon: nav_icon!(r#"<path d="m3 10 9-7 9 7v10H3zM9 20v-7h6v7"/>"#),
            pages: &[Home],
        },
        Group {
            id: "settings",
            title: "设置",
            icon: nav_icon!(
                r#"<circle cx="12" cy="12" r="3"/><path d="m10 2-.7 2.4-2 .9L5 4.5 2.5 9l1.8 1.7v2.6L2.5 15 5 19.5l2.3-.8 2 .9L10 22h4l.7-2.4 2-.9 2.3.8 2.5-4.5-1.8-1.7v-2.6L21.5 9 19 4.5l-2.3.8-2-.9L14 2z"/>"#
            ),
            pages: &[Data],
        },
    ]
}

#[derive(Default, Clone, serde::Serialize, serde::Deserialize)]
pub(super) struct Layout {
    order: Vec<String>,
    hidden: Vec<String>,
    #[serde(default)]
    shortcuts: Option<Vec<String>>,
    #[serde(default)]
    disabled: Vec<String>,
    #[serde(default)]
    children: std::collections::BTreeMap<String, Vec<String>>,
}
impl Layout {
    pub(super) fn load(store: &Store) -> Self {
        let mut layout: Self = store
            .preference("nav_layout")
            .ok()
            .flatten()
            .and_then(|raw| serde_json::from_str(&raw).ok())
            .unwrap_or_default();
        for id in &mut layout.order {
            if id == "codex" {
                *id = "assistant".into();
            }
        }
        let ids: Vec<_> = groups().into_iter().take(10).map(|g| g.id).collect();
        let mut order = Vec::new();
        for id in layout
            .order
            .iter()
            .map(String::as_str)
            .chain(ids.iter().copied())
        {
            if ids.contains(&id) && !order.contains(&id) {
                order.push(id);
            }
        }
        layout.order = order.into_iter().map(String::from).collect();
        layout.hidden.retain(|id| ids.contains(&id.as_str()));
        layout.normalize_children();
        layout
    }
    pub(super) fn configure(
        &mut self,
        store: &Store,
        group: String,
        visible: Option<bool>,
        position: Option<usize>,
    ) -> anyhow::Result<()> {
        let mut next = self.clone();
        let Some(old) = next.order.iter().position(|id| id == &group) else {
            anyhow::bail!("栏目不存在或固定")
        };
        if let Some(index) = position {
            anyhow::ensure!(index < next.order.len(), "位置超出范围");
            next.order.remove(old);
            next.order.insert(index, group.clone());
        }
        if let Some(show) = visible {
            next.set_children(&group, show);
            next.hidden.retain(|id| id != &group);
            if !show {
                next.hidden.push(group);
            }
        }
        store.set_preference("nav_layout", &serde_json::to_string(&next)?)?;
        *self = next;
        Ok(())
    }
    pub(in crate::workspace) fn pinned(&self, id: &str) -> bool {
        self.shortcuts
            .as_ref()
            .map_or(id == "browser", |items| items.iter().any(|x| x == id))
    }
    pub(in crate::workspace) fn pin_application(
        &mut self,
        store: &Store,
        id: &str,
        pinned: bool,
    ) -> anyhow::Result<()> {
        anyhow::ensure!(
            matches!(id, "browser" | "ai" | "terminal" | "editor") && self.visible(id),
            "不支持固定这个应用"
        );
        let mut next = self.clone();
        let items = next.shortcuts.get_or_insert_with(|| vec!["browser".into()]);
        items.retain(|v| v != id);
        if pinned {
            items.push(id.to_string());
        }
        store.set_preference("nav_layout", &serde_json::to_string(&next)?)?;
        *self = next;
        Ok(())
    }
    fn groups(&self) -> [Group; 11] {
        let mut ordered = groups();
        ordered.sort_by_key(|g| {
            self.order
                .iter()
                .position(|id| id == g.id)
                .unwrap_or(usize::MAX)
        });
        ordered
    }
    fn visible(&self, id: &str) -> bool {
        !self.hidden.iter().any(|item| item == id)
    }
}
impl Workspace {
    pub(super) fn layout_settings(&self, cx: &mut Context<Self>) -> Div {
        let metrics = self.metrics.read(cx).visible;
        let header = div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap_2()
            .child(settings::heading(Glyph::PanelLeft, "侧栏显示与顺序"))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .text_sm()
                    .pr_3()
                    .child(palette::tr("系统状态"))
                    .child(
                        settings::toggle(
                            if metrics {
                                "隐藏系统状态"
                            } else {
                                "显示系统状态"
                            },
                            metrics,
                        )
                        .on_click(cx.listener(move |this, _, w, cx| {
                            this.invoke(Command::SetSystemMetrics { visible: !metrics }, w, cx)
                        })),
                    ),
            );
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(header)
            .child(
                div()
                    .text_xs()
                    .text_color(palette::ink(MUTED))
                    .child("拖动左侧手柄或点击上下箭头排序。展开栏目可单独设置子项。"),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .rounded_lg()
                    .overflow_hidden()
                    .border_1()
                    .border_color(palette::ink(LINE))
                    .children(
                        self.layout
                            .groups()
                            .into_iter()
                            .take(self.layout.order.len())
                            .enumerate()
                            .map(|(i, g)| {
                                let leaves = self.layout.leaves(g.id);
                                let n = leaves.iter().filter(|v| self.layout.feature(v.0)).count();
                                let shown = self.layout.visible(g.id);
                                let item = features::OrderItem {
                                    parent: None,
                                    id: g.id,
                                    label: g.title,
                                    index: i,
                                    count: self.layout.order.len(),
                                };
                                let group = g.id;
                                let expanded = self.expanded_sidebar_group == Some(group);
                                let label = div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .flex_1()
                                    .min_w_0()
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .size(px(30.))
                                            .rounded_lg()
                                            .bg(palette::ink(if shown { TINT } else { 0xf6f8fc }))
                                            .text_color(palette::ink(if shown {
                                                ACCENT
                                            } else {
                                                MUTED
                                            }))
                                            .child(Icon::default().data(g.icon).size(px(17.))),
                                    )
                                    .child(
                                        div()
                                            .min_w_0()
                                            .truncate()
                                            .text_color(palette::ink(if shown {
                                                INK
                                            } else {
                                                MUTED
                                            }))
                                            .child(palette::tr(g.title)),
                                    );
                                let row = item
                                    .row(cx)
                                    .px_3()
                                    .h(px(52.))
                                    .gap_2()
                                    .hover(|s| s.bg(palette::ink(0xf6f8fc)))
                                    .when(i > 0, |d| {
                                        d.border_t_1().border_color(palette::ink(LINE))
                                    })
                                    .child(if leaves.len() > 1 {
                                        label
                                            .id(if group == "document" {
                                                "expand-document"
                                            } else {
                                                "expand-tools"
                                            })
                                            .role(Role::Button)
                                            .test_support()
                                            .aria_label(g.title)
                                            .cursor_pointer()
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(palette::ink(MUTED))
                                                    .child(format!("{n}/{}", leaves.len())),
                                            )
                                            .child(
                                                Icon::new(if expanded {
                                                    Glyph::ChevronDown
                                                } else {
                                                    Glyph::ChevronRight
                                                })
                                                .size(px(15.))
                                                .text_color(palette::ink(MUTED)),
                                            )
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.expanded_sidebar_group =
                                                    (!expanded).then_some(group);
                                                cx.notify();
                                            }))
                                            .into_any_element()
                                    } else {
                                        label.into_any_element()
                                    })
                                    .when(n > 0 && n < leaves.len(), |d| {
                                        d.child(action("全选", ACCENT).on_click(cx.listener(
                                            move |this, _, w, cx| {
                                                this.invoke(
                                                    Command::ConfigureGroup {
                                                        group: group.into(),
                                                        visible: Some(true),
                                                        position: None,
                                                    },
                                                    w,
                                                    cx,
                                                )
                                            },
                                        )))
                                    })
                                    .child(item.controls(shown, cx));
                                div()
                                    .flex()
                                    .flex_col()
                                    .flex_shrink_0()
                                    .child(row)
                                    .when(expanded, |d| d.children(self.feature_rows(group, cx)))
                            }),
                    ),
            )
    }
    fn group(&self) -> Group {
        groups()
            .into_iter()
            .find(|g| g.pages.contains(&self.page))
            .expect("registered page")
    }

    pub(crate) fn startup_page(&mut self, route: &str, w: &mut Window, cx: &mut Context<Self>) {
        let (page, query) = match route {
            "tools/reminder" => (Page::Reminders, None),
            "tools/calculator" => (Page::Calculator, None),
            "tools/screenshot" | "tools/recording" | "tools/colorPicker" | "tools/drawing"
            | "tools/diskCleanup" | "tools/system" => (Page::Tools, Some(route)),
            _ => {
                let Some(group) = groups().into_iter().find(|g| g.id == route) else {
                    return;
                };
                let Some(page) = self.layout.pages(&group).first().copied() else {
                    return;
                };
                (page, None)
            }
        };
        if self.layout.available(page) {
            self.navigate(page, w, cx);
            if let Some(route) = query
                && let Some((name, _, _)) =
                    self.filtered_tools(cx).into_iter().find(|v| v.2 == route)
            {
                self.search.update(cx, |s, cx| s.set_value(name, w, cx));
            }
        }
    }

    pub(super) fn navigation(&self) -> Value {
        json!({"opened":self.opened_state(),"file_places":self.show_places,"active":self.group().id,"page":self.page,"groups":self.layout.groups().iter().map(|g|json!({
            "id":g.id,"pinned":self.layout.pinned(g.id),"visible":self.layout.visible(g.id),"label":g.title,
            "features":self.layout.leaves(g.id).into_iter().map(|(id,label)|json!({"id":id,"label":label,"visible":self.layout.feature(id)})).collect::<Vec<_>>(),
            "pages":self.layout.pages(g).iter().map(|p|json!({"page":p,"label":p.title()})).collect::<Vec<_>>()
        })).collect::<Vec<_>>()})
    }

    fn rail_width(&self) -> Pixels {
        px(if self.collapsed { 56. } else { self.rail })
    }

    pub(super) fn submit_title_search(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let text = self.title_search.read(cx).value().trim().to_owned();
        if text.is_empty() {
            return;
        }
        let matches = |label: &'static str| {
            label == text || palette::tr(label).eq_ignore_ascii_case(&text)
        };
        let target = self.layout.groups().iter().find_map(|group| {
            let pages = self.layout.pages(group);
            pages.iter().copied().find(|p| matches(p.title())).or_else(|| {
                pages.first().copied().filter(|_| matches(group.title))
            })
        });
        let page = target.unwrap_or(Page::Tools);
        self.invoke(Command::Navigate { page }, w, cx);
        if self.page != page || self.error.is_some() {
            return;
        }
        if page == Page::Tools {
            self.utility.apps.leave();
            self.utility.shortcuts = None;
            #[cfg(windows)]
            {
                self.capture.leave();
                self.utility.cleanup.leave();
            }
            if target.is_none() {
                self.invoke(Command::Search { text }, w, cx);
            }
        }
        self.title_search.update(cx, |input, cx| input.set_value("", w, cx));
    }

    pub(super) fn title_bar(&self, radius: Pixels, window: &Window, cx: &mut Context<Self>) -> Div {
        let compact = self.collapsed;
        let width = f32::from(window.viewport_size().width - self.rail_width()) - 32.;
        let short = width < 720.;
        let search_width = (width * 0.33).clamp(120., 360.);
        let left = ((width - search_width) / 2.).min(width - search_width - if short { 290. } else { 350. });
        // Keep the toggle outside the caption hit region.
        div()
            .flex()
            .h(px(crate::corners::TITLE_HEIGHT))
            .flex_shrink_0()
            .child(
                div()
                    .w(self.rail_width())
                    .flex_shrink_0()
                    .h_full()
                    .rounded_tl(radius)
                    .bg(palette::ink(NAV))
                    .border_r_1()
                    .border_color(palette::ink(LINE))
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap_1()
                    .when(!compact, |d| {
                        d.pl_3().pr_2().child(
                            div()
                                .flex()
                                .flex_1()
                                .h_full()
                                .items_center()
                                .gap_1()
                                .window_control_area(WindowControlArea::Drag)
                                .child(img(self.logo.clone()).size(px(32.)))
                                .child(
                                    div()
                                        .text_lg()
                                        .font_weight(FontWeight::BOLD)
                                        .child(palette::tr("小助手")),
                                ),
                        )
                    })
                    .child(
                        icon_button(
                            if compact {
                                "展开侧栏"
                            } else {
                                "收起侧栏"
                            },
                            if compact {
                                Glyph::PanelLeftOpen
                            } else {
                                Glyph::PanelLeft
                            },
                            NAV_TEXT,
                        )
                        .on_click(cx.listener(move |this, _, w, cx| {
                            this.invoke(
                                Command::SetSidebar {
                                    collapsed: !compact,
                                },
                                w,
                                cx,
                            )
                        })),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .child(
                        div()
                            .flex_shrink_0()
                            .flex()
                            .items_center()
                            .border_b_1()
                            .border_color(palette::ink(LINE))
                            .w(px(left.max(52.)))
                            .overflow_hidden()
                            .pl_4()
                            .gap_2()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .h_full()
                                    .window_control_area(WindowControlArea::Drag)
                                    .flex_1()
                                    .min_w_0()
                                    .text_sm()
                                    .text_color(palette::ink(NAV_TEXT))
                                    .child(Icon::default().data(self.group().icon).size(px(16.)))
                                    .when(left >= 100., |d| d.child(div().truncate().child(palette::tr(self.group().title)))),
                            ),
                    )
                    .when(width >= 510., |d| d.child(
                        div().w(px(search_width)).flex_shrink_0().flex().items_center()
                            .border_b_1().border_color(palette::ink(LINE))
                            .child(Input::new(&self.title_search)
                                .id("title-search")
                                .aria_label(palette::tr("搜索应用或页面"))
                                .prefix(Icon::new(Glyph::Search).size(px(15.)))
                                .cleanable(true))
                    ))
                    .child(
                        div().flex_1().min_w_0().child(
                            component::TitleBar::new()
                                .window_controls(!cfg!(windows))
                                .h(px(crate::corners::TITLE_HEIGHT))
                                .pl_0()
                                .bg(transparent_black())
                                .text_color(palette::ink(INK))
                                .border_color(palette::ink(LINE))
                                .child(div().flex_1())
                                .when(
                                    self.layout.available(Page::Assistant)
                                        && self.page != Page::Assistant,
                                    |bar| {
                                        bar.child(action("AI 助手", ACCENT).occlude().on_click(
                                            cx.listener(|this, _, w, cx| {
                                                this.invoke(
                                                    Command::Navigate {
                                                        page: Page::Assistant,
                                                    },
                                                    w,
                                                    cx,
                                                )
                                            }),
                                        ))
                                    },
                                )
                                .when(self.store.is_temporary(), |bar| {
                                    bar.child(
                                        div()
                                            .mr_1()
                                            .rounded_full()
                                            .px_2()
                                            .py(px(2.))
                                            .bg(palette::ink(TINT))
                                            .text_color(palette::ink(ACCENT))
                                            .text_xs()
                                            .child(palette::tr(if short { "临时预览" } else { "临时预览 · 临时数据库" })),
                                    )
                                })
                                .when(cfg!(windows), |bar| bar.child(window_buttons(window))),
                        ),
                    ),
            )
    }

    fn nav_item(&self, group: Group, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let active = group.pages.contains(&self.page);
        let label = super::appearance::tr(group.title);
        let target = match group.id {
            "document" if group.pages.contains(&self.last_document) => self.last_document,
            "workbench" => self.last_project,
            _ => group.pages[0],
        };
        // The sidebar already filters hidden groups. Only sort subpages for a fallback.
        let target = if self.layout.page_enabled(target) {
            target
        } else {
            self.layout
                .pages(&group)
                .first()
                .copied()
                .unwrap_or(Page::Data)
        };
        let footer = group.id == "settings";
        let compact = self.collapsed || footer;
        let count = if group.id == "document" && self.layout.feature("todo") {
            self.todos.iter().filter(|e| !e.done).count()
        } else {
            0
        };
        div()
            .id(if group.id == "assistant" {
                "nav-assistant"
            } else {
                label
            })
            .test_support()
            .role(Role::Button)
            .aria_label(label)
            .relative()
            .flex()
            .items_center()
            .rounded_lg()
            .h(px(32.))
            .when(footer, |d| d.w(px(if self.collapsed { 24. } else { 36. })))
            .when(!footer, |d| d.w_full())
            .flex_shrink_0()
            .gap(px(11.))
            .cursor_pointer()
            .text_sm()
            .text_color(palette::ink(NAV_TEXT))
            .when(compact, |d| {
                d.justify_center()
                    .tooltip(move |w, cx| component::tooltip::Tooltip::new(label).build(w, cx))
            })
            .when(!compact, |d| d.px(px(13.)))
            .when(!active, |d| d.hover(|s| s.bg(palette::ink(0xe7edfc))))
            .when(active, |d| {
                d.bg(palette::ink(0xdde4ff))
                    .text_color(palette::ink(0x414bdb))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(
                        div()
                            .absolute()
                            .left_0()
                            .top(px(7.))
                            .w(px(3.))
                            .h(px(18.))
                            .rounded_full()
                            .bg(palette::ink(0x535aff)),
                    )
            })
            .child(Icon::default().data(group.icon).size(px(19.)))
            .when(!compact, |d| {
                d.child(div().flex_1().truncate().child(label))
                    .when(count > 0, |d| {
                        d.child(
                            div()
                                .rounded_md()
                                .bg(palette::ink(0xf8faff))
                                .text_xs()
                                .text_color(palette::ink(MUTED))
                                .px_2()
                                .py(px(2.))
                                .child(count.to_string()),
                        )
                    })
            })
            .on_click(cx.listener(move |this, _, w, cx| {
                if !active {
                    if target == Page::Agenda {
                        this.invoke(
                            Command::SelectDay {
                                date: this.day.to_string(),
                            },
                            w,
                            cx,
                        );
                    } else {
                        this.invoke(Command::Navigate { page: target }, w, cx)
                    }
                }
            }))
    }

    pub(super) fn sidebar(&self, radius: Pixels, cx: &mut Context<Self>) -> Div {
        let get = |id: &str| groups().into_iter().find(|g| g.id == id).unwrap();
        let heading = |label: &'static str| {
            div()
                .px_2()
                .pt_2()
                .pb_1()
                .text_xs()
                .text_color(palette::ink(MUTED))
                .child(palette::tr(label))
        };
        let mut stack = div()
            .id("main-nav")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .gap(px(2.))
            .overflow_y_scroll()
            .when(!self.collapsed, |d| d.child(heading("工作区")));
        if self.layout.available(Page::Assistant) {
            stack = stack.child(self.nav_item(
                Group {
                    title: "AI 助手",
                    ..get("assistant")
                },
                cx,
            ));
        }
        if self.layout.visible("home") {
            stack = stack.child(self.nav_item(get("home"), cx));
        }
        for group in self.layout.groups() {
            if !self.layout.visible(group.id) {
                continue;
            }
            match group.id {
                "files" => {
                    stack = stack.child(self.nav_item(
                        Group {
                            title: "文件",
                            ..group
                        },
                        cx,
                    ))
                }
                "workbench" => {
                    stack = stack.child(self.nav_item(
                        Group {
                            title: "项目",
                            ..group
                        },
                        cx,
                    ))
                }
                "document" => stack = stack.child(self.nav_item(group, cx)),
                _ => {}
            }
        }
        if !self.collapsed {
            stack = stack.child(heading("快捷应用"));
        }
        for group in self.layout.groups() {
            if !self.layout.visible(group.id) {
                continue;
            }
            match group.id {
                "tools" => {
                    stack = stack.child(self.nav_item(
                        Group {
                            title: "全部应用",
                            ..group
                        },
                        cx,
                    ))
                }
                "browser" | "terminal" | "editor" | "ai"
                    if self.layout.pinned(group.id) || !self.layout.visible("tools") =>
                {
                    stack = stack.child(self.nav_item(group, cx))
                }
                _ => {}
            }
        }
        stack = stack
            .child(
                div()
                    .flex_shrink_0()
                    .h(px(1.))
                    .mt_1()
                    .bg(palette::ink(LINE)),
            )
            .when(!self.collapsed, |d| d.child(heading("已打开")))
            .child(self.opened_list(cx));
        let settings = get("settings");
        div()
            .w(self.rail_width())
            .h_full()
            .flex_shrink_0()
            .flex()
            .flex_col()
            .rounded_bl(radius)
            .bg(palette::ink(NAV))
            .border_r_1()
            .border_color(palette::ink(LINE))
            .p_2()
            .pt_2()
            .child(stack)
            .child(div().flex_shrink_0().h(px(1.)).my_1().bg(palette::ink(LINE)))
            .child(div().flex().items_center().flex_shrink_0().justify_between()
            .when(self.collapsed, |d| d.mx(px(-4.)))
            .when(cfg!(windows), |d| d.child(
                div().id("rail-pet").flex().items_center().justify_center().rounded_lg().h(px(32.)).w(px(if self.collapsed { 24. } else { 36. })).cursor_pointer()
                    .role(Role::Button).aria_label(palette::tr("桌宠"))
                    .tooltip(|w,cx|component::tooltip::Tooltip::new(palette::tr("桌宠")).build(w,cx))
                    .hover(|s|s.bg(palette::ink(TINT)))
                    .text_sm().text_color(palette::ink(NAV_TEXT))
                    .child(Icon::default().data(nav_icon!(r#"<path d="M4 10V3l6 4h4l6-4v7a9 9 0 1 1-16 0ZM8 12v1m8-1v1m-6 3q2 2 4 0"/>"#)).size(px(19.)))
                    .on_click(cx.listener(|this,_,w,cx|this.invoke(Command::SetPetMode{enabled:true},w,cx)))
            ))
            .child(self.nav_item(settings, cx)))
    }

    fn document_switch(&self, cx: &mut Context<Self>) -> Div {
        let todo = self
            .visited_pages
            .iter()
            .rev()
            .copied()
            .find(|p| DOCS.contains(p) && *p != Page::Notes)
            .unwrap_or(Page::All);
        div()
            .flex()
            .items_center()
            .flex_shrink_0()
            .gap(px(2.))
            .p(px(3.))
            .rounded_lg()
            .bg(palette::ink(0xe9edf6))
            .children(
                self.layout
                    .pages(&self.group())
                    .into_iter()
                    .filter(|p| matches!(p, Page::All | Page::Notes))
                    .map(|p| {
                        let note = p == Page::Notes;
                        let active = note == (self.page == Page::Notes);
                        let label = if note { "笔记" } else { "事项" };
                        let target = if note { Page::Notes } else { todo };
                        let count = if note {
                            self.notes.len()
                        } else {
                            self.todos.iter().filter(|e| !e.done).count()
                        };
                        div()
                            .id(label)
                            .test_support()
                            .role(Role::Button)
                            .aria_label(label)
                            .flex()
                            .items_center()
                            .gap_1()
                            .px_2()
                            .h(px(26.))
                            .rounded_md()
                            .cursor_pointer()
                            .text_sm()
                            .text_color(palette::ink(NAV_TEXT))
                            .when(active, |d| {
                                d.bg(palette::ink(0xffffff))
                                    .text_color(palette::ink(ACCENT))
                                    .font_weight(FontWeight::SEMIBOLD)
                            })
                            .when(!active, |d| d.hover(|s| s.text_color(palette::ink(ACCENT))))
                            .child(palette::tr(label))
                            .when(count > 0, |d| {
                                d.child(div().text_xs().child(count.to_string()))
                            })
                            .on_click(cx.listener(move |this, _, w, cx| {
                                if !active {
                                    let command = if target == Page::Agenda {
                                        Command::SelectDay {
                                            date: this.day.to_string(),
                                        }
                                    } else {
                                        Command::Navigate { page: target }
                                    };
                                    this.invoke(command, w, cx);
                                }
                            }))
                    }),
            )
    }

    pub(super) fn secondary(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let group = self.group();
        div()
            .id("secondary")
            .flex()
            .items_center()
            .flex_shrink_0()
            .h(px(42.))
            .when(!self.page.documents(), |d| d.px_4())
            .when(self.page.documents(), |d| {
                d.h(px(46.))
                    .child(self.document_switch(cx))
                    .child(div().flex_1().min_w(px(6.)))
            })
            .when(self.page == Page::Notes, |d| {
                d.child(self.document_search())
            })
            .gap_1()
            .border_b_1()
            .border_color(palette::ink(LINE))
            .overflow_x_scroll()
            .children(
                self.layout
                    .pages(&group)
                    .into_iter()
                    .filter(|p| self.page != Page::Notes && *p != Page::Notes)
                    .map(|page| {
                        let active = page == self.page;
                        let title = match page {
                            Page::Ai => "协作工作区",
                            Page::Starred => "星标",
                            Page::All => "全部",
                            _ => page.title(),
                        };
                        div()
                            .id(if page == Page::Tools {
                                "应用首页"
                            } else {
                                page.title()
                            })
                            .test_support()
                            .role(Role::Button)
                            .aria_label(page.title())
                            .cursor_pointer()
                            .h_full()
                            .flex_shrink_0()
                            .px(px(if self.page.documents() { 5. } else { 8. }))
                            .flex()
                            .gap_1()
                            .items_center()
                            .text_sm()
                            .text_color(palette::ink(MUTED))
                            .when(active, |d| {
                                d.text_color(palette::ink(ACCENT))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .border_b_2()
                                    .border_color(palette::ink(ACCENT))
                            })
                            .when(!active, |d| d.hover(|s| s.text_color(palette::ink(ACCENT))))
                            .when(
                                page == Page::Overdue
                                    && self.todos.iter().any(|e| {
                                        !e.done
                                            && e.due.is_some_and(|date| {
                                                date < Local::now().date_naive()
                                            })
                                    }),
                                |d| {
                                    d.child(div().size(px(6.)).rounded_full().bg(palette::ink(RED)))
                                },
                            )
                            .child(super::appearance::tr(title))
                            .on_click(cx.listener(move |this, _, w, cx| {
                                if !active {
                                    this.invoke(Command::Navigate { page }, w, cx)
                                }
                            }))
                    }),
            )
    }
}
