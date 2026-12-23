use super::*;
use serde_json::{Value, json};

const NAV: u32 = 0xf1f5ff;
const NAV_TEXT: u32 = 0x4c5d7a;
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
    legacy: Option<&'static str>,
}

// Same 24px vector paths as the original sidebar in src/shared/icons.ts.
macro_rules! nav_icon {
    ($body:literal) => {
        concat!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24" height="24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">"#, $body, "</svg>").as_bytes()
    };
}

fn groups() -> [Group; 10] {
    use Page::*;
    [
        Group {
            id: "ai",
            title: "AI 协作",
            icon: nav_icon!(
                r#"<path d="M12 2.5 14.5 9.5 21.5 12 14.5 14.5 12 21.5 9.5 14.5 2.5 12 9.5 9.5Z" fill="currentColor" stroke="none"/>"#
            ),
            pages: &[Ai, AiTasks, AiMembers],
            legacy: None,
        },
        Group {
            id: "codex",
            title: "Codex",
            icon: nav_icon!(r#"<path d="m12 2 9 5v10l-9 5-9-5V7zM8 9l3 3-3 3m5 0h3"/>"#),
            pages: &[Codex],
            legacy: Some("Codex 项目与会话"),
        },
        Group {
            id: "document",
            title: "事项与笔记",
            icon: nav_icon!(
                r#"<path d="M6 3h8l5 5v13H5V4a1 1 0 0 1 1-1Zm8 0v6h5M8 12h8m-8 3h8m-8 3h5"/>"#
            ),
            pages: DOCS,
            legacy: None,
        },
        Group {
            id: "workbench",
            title: "项目管理",
            icon: nav_icon!(
                r#"<path d="M2 7a2 2 0 0 1 2-2h6l2 2h8a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2Z"/><path d="m9.5 11-2.5 2.5 2.5 2.5m5-5 2.5 2.5-2.5 2.5"/>"#
            ),
            pages: PROJECTS,
            legacy: None,
        },
        Group {
            id: "terminal",
            title: "终端",
            icon: nav_icon!(
                r#"<rect x="2.5" y="4" width="19" height="16" rx="3"/><path d="m7 9 3.5 3L7 15m6 0h4"/>"#
            ),
            pages: &[Terminal],
            legacy: Some("本地终端与 SSH"),
        },
        Group {
            id: "files",
            title: "文件管理",
            icon: nav_icon!(
                r#"<path d="M3 7a2 2 0 0 1 2-2h5l2 2h7a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2Z"/>"#
            ),
            pages: &[Files],
            legacy: Some("本机文件浏览与管理"),
        },
        Group {
            id: "browser",
            title: "浏览器",
            icon: nav_icon!(
                r#"<circle cx="12" cy="12" r="9"/><ellipse cx="12" cy="12" rx="4" ry="9"/><path d="M3 12h18"/>"#
            ),
            pages: &[Browser],
            legacy: None,
        },
        Group {
            id: "editor",
            title: "代码编辑器",
            icon: nav_icon!(r#"<path d="m8 7-5 5 5 5m8-10 5 5-5 5m-2-13-4 16"/>"#),
            pages: &[Editor],
            legacy: Some("本地项目编辑"),
        },
        Group {
            id: "tools",
            title: "应用",
            icon: nav_icon!(
                r#"<rect x="3" y="3" width="7" height="7" rx="2"/><rect x="14" y="3" width="7" height="7" rx="2"/><rect x="3" y="14" width="7" height="7" rx="2"/><rect x="14" y="14" width="7" height="7" rx="2"/>"#
            ),
            pages: &[Tools, Calculator],
            legacy: None,
        },
        Group {
            id: "settings",
            title: "设置",
            icon: nav_icon!(
                r#"<circle cx="12" cy="12" r="3"/><path d="m10 2-.7 2.4-2 .9L5 4.5 2.5 9l1.8 1.7v2.6L2.5 15 5 19.5l2.3-.8 2 .9L10 22h4l.7-2.4 2-.9 2.3.8 2.5-4.5-1.8-1.7v-2.6L21.5 9 19 4.5l-2.3.8-2-.9L14 2z"/>"#
            ),
            pages: &[Data],
            legacy: None,
        },
    ]
}

impl Workspace {
    fn group(&self) -> Group {
        groups()
            .into_iter()
            .find(|g| g.pages.contains(&self.page))
            .expect("registered page")
    }

    pub(super) fn navigation(&self) -> Value {
        json!({"active":self.group().id,"page":self.page,"groups":groups().iter().map(|g|json!({
            "id":g.id,"label":g.title,"legacy":g.legacy.is_some(),
            "pages":g.pages.iter().map(|p|json!({"page":p,"label":p.title()})).collect::<Vec<_>>()
        })).collect::<Vec<_>>()})
    }

    fn rail_width(&self) -> Pixels {
        px(if self.collapsed { 64. } else { 198. })
    }

    pub(super) fn title_bar(&self, cx: &mut Context<Self>) -> Div {
        let compact = self.collapsed;
        // Keep the toggle outside the caption hit region.
        div()
            .flex()
            .h(px(44.))
            .flex_shrink_0()
            .child(
                div()
                    .w(self.rail_width())
                    .flex_shrink_0()
                    .h_full()
                    .bg(rgb(NAV))
                    .border_r_1()
                    .border_color(rgb(LINE))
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
                                .child(img(self.logo.clone()).size(px(38.)))
                                .child(
                                    div()
                                        .text_lg()
                                        .font_weight(FontWeight::BOLD)
                                        .child("小助手"),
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
                            .border_color(rgb(LINE))
                            .pl_5()
                            .gap_2()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .h_full()
                                    .window_control_area(WindowControlArea::Drag)
                                    .text_sm()
                                    .text_color(rgb(NAV_TEXT))
                                    .child(Icon::default().data(self.group().icon).size(px(16.)))
                                    .child(self.group().title),
                            )
                            .when(!self.legacy_page(), |d| d.child(self.classic_button(cx))),
                    )
                    .child(
                        div().flex_1().min_w_0().child(
                            component::TitleBar::new()
                                .h(px(44.))
                                .pl_0()
                                .bg(rgb(0xffffff))
                                .text_color(rgb(INK))
                                .border_color(rgb(LINE))
                                .child(div().flex_1())
                                .when(self.store.is_temporary(), |bar| {
                                    bar.child(
                                        div()
                                            .mr_4()
                                            .rounded_full()
                                            .px_2()
                                            .py(px(2.))
                                            .bg(rgb(TINT))
                                            .text_color(rgb(ACCENT))
                                            .text_xs()
                                            .child("临时预览 · 关闭不保存"),
                                    )
                                }),
                        ),
                    ),
            )
    }

    fn nav_item(&self, group: Group, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let active = group.pages.contains(&self.page);
        let label = group.title;
        let target = match group.id {
            "document" => self.last_document,
            "workbench" => self.last_project,
            _ => group.pages[0],
        };
        let compact = self.collapsed;
        let count = if group.id == "document" {
            self.todos.iter().filter(|e| !e.done).count()
        } else {
            0
        };
        div()
            .id(label)
            .test_support()
            .role(Role::Button)
            .aria_label(label)
            .relative()
            .flex()
            .items_center()
            .rounded(px(9.))
            .h(px(41.))
            .w_full()
            .flex_shrink_0()
            .gap(px(11.))
            .cursor_pointer()
            .text_sm()
            .text_color(rgb(NAV_TEXT))
            .when(compact, |d| {
                d.justify_center()
                    .tooltip(move |w, cx| component::tooltip::Tooltip::new(label).build(w, cx))
            })
            .when(!compact, |d| d.px(px(13.)))
            .when(!active, |d| d.hover(|s| s.bg(rgb(0xe7edfc))))
            .when(active, |d| {
                d.bg(rgb(0xdde4ff))
                    .text_color(rgb(0x414bdb))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(
                        div()
                            .absolute()
                            .left_0()
                            .top(px(11.))
                            .w(px(3.))
                            .h(px(19.))
                            .rounded_full()
                            .bg(rgb(0x535aff)),
                    )
            })
            .child(Icon::default().data(group.icon).size(px(19.)))
            .when(!compact, |d| {
                d.child(div().flex_1().child(label)).when(count > 0, |d| {
                    d.child(
                        div()
                            .rounded_md()
                            .bg(rgb(0xf8faff))
                            .text_xs()
                            .text_color(rgb(MUTED))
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

    pub(super) fn sidebar(&self, cx: &mut Context<Self>) -> Div {
        let mut items = groups().into_iter();
        let settings = items.next_back().unwrap();
        div()
            .w(self.rail_width())
            .h_full()
            .flex_shrink_0()
            .flex()
            .flex_col()
            .bg(rgb(NAV))
            .border_r_1()
            .border_color(rgb(LINE))
            .p_3()
            .pt_4()
            .child(
                div()
                    .id("main-nav")
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .gap(px(3.))
                    .overflow_y_scroll()
                    .children(items.map(|group| self.nav_item(group, cx))),
            )
            .child(div().h(px(1.)).my_2().bg(rgb(0xdfe6f6)))
            .child(self.nav_item(settings, cx))
    }

    pub(super) fn secondary(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let group = self.group();
        div()
            .id("secondary")
            .flex()
            .items_center()
            .flex_shrink_0()
            .h(px(42.))
            .px_4()
            .gap_1()
            .border_b_1()
            .border_color(rgb(LINE))
            .overflow_x_scroll()
            .children(group.pages.iter().map(|&page| {
                let active = page == self.page;
                let title = group
                    .legacy
                    .map(|_| "旧版入口")
                    .unwrap_or_else(|| match page {
                        Page::Ai => "协作工作区",
                        Page::Starred => "星标",
                        Page::All => "全部事项",
                        _ => page.title(),
                    });
                div()
                    .id(if group.legacy.is_some() {
                        "旧版入口"
                    } else {
                        page.title()
                    })
                    .test_support()
                    .role(Role::Button)
                    .aria_label(page.title())
                    .cursor_pointer()
                    .h_full()
                    .flex_shrink_0()
                    .px_2()
                    .flex()
                    .gap_1()
                    .items_center()
                    .text_sm()
                    .text_color(rgb(MUTED))
                    .when(active, |d| {
                        d.text_color(rgb(ACCENT))
                            .font_weight(FontWeight::SEMIBOLD)
                            .border_b_2()
                            .border_color(rgb(ACCENT))
                    })
                    .when(!active, |d| d.hover(|s| s.text_color(rgb(ACCENT))))
                    .when(
                        page == Page::Overdue
                            && self.todos.iter().any(|e| {
                                !e.done
                                    && e.due.is_some_and(|date| date < Local::now().date_naive())
                            }),
                        |d| d.child(div().size(px(6.)).rounded_full().bg(rgb(RED))),
                    )
                    .child(title)
                    .on_click(cx.listener(move |this, _, w, cx| {
                        if !active {
                            this.invoke(Command::Navigate { page }, w, cx)
                        }
                    }))
            }))
    }

    pub(super) fn legacy_page(&self) -> bool {
        self.group().legacy.is_some()
    }

    /// Navigation only. Called exclusively by a user click, never a script.
    pub(super) fn open_classic(&mut self, route: &'static str, cx: &mut Context<Self>) {
        let binary = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../src-tauri/target/release/my-assistant.exe");
        self.error = if !binary.is_file() {
            Some("未找到旧版程序。可用项目根目录的 start-dev.cmd 启动旧版。".into())
        } else {
            std::process::Command::new(binary)
                .arg(format!("--assistant-page={route}"))
                .spawn()
                .err()
                .map(|e| format!("启动失败 · {e}"))
        };
        cx.notify();
    }

    pub(super) fn classic_button(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let group = self.group();
        let target = if self.page == Page::Calculator {
            "tools/calculator"
        } else {
            group.id
        };
        action("在旧版打开 ↗", MUTED)
            .on_click(cx.listener(move |this, _, _, cx| this.open_classic(target, cx)))
    }

    pub(super) fn legacy_panel(&self, cx: &mut Context<Self>) -> Div {
        let group = self.group();
        div()
            .flex()
            .flex_col()
            .gap_3()
            .pt_5()
            .text_sm()
            .child(
                div()
                    .text_xl()
                    .font_weight(FontWeight::BOLD)
                    .child(group.legacy.unwrap_or_default()),
            )
            .child(div().text_color(rgb(MUTED)).child(format!(
                "点击下方按钮在旧版中使用「{}」。两个版本的数据独立保存。",
                group.title
            )))
            .child(
                div().flex().child(
                    primary("打开旧版小助手").on_click(
                        cx.listener(move |this, _, _, cx| this.open_classic(group.id, cx)),
                    ),
                ),
            )
    }
}
