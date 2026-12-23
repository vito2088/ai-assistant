use assistant_core::{Entry, Kind, Store, legacy_path};
use chrono::{DateTime, Datelike, Local, NaiveDate, Utc};
use gpui_kit::{
    assets::IconName as Glyph,
    component::{
        calendar::Date,
        date_picker::{DatePicker, DatePickerState},
    },
};
use gpui_kit::{
    component::{
        Icon, IconName,
        input::{Input, InputEvent, InputState, Textarea, TextareaState},
    },
    prelude::*,
    *,
};
use std::sync::Arc;
mod browser;
mod collaboration;
mod commands;
mod navigation;
mod planner;
mod projects;
mod provider;
mod tools;
use assistant_protocol::{Command, Page};

const INK: u32 = 0x24334c;
const MUTED: u32 = 0x64748b;
const LINE: u32 = 0xe6eaf2;
const ACCENT: u32 = 0x4c56cf;
const TINT: u32 = 0xe7eaff;
const RED: u32 = 0xb84350;

trait PageExt {
    fn kind(self) -> Kind;
    fn documents(self) -> bool;
    fn title(self) -> &'static str;
}

impl PageExt for Page {
    fn documents(self) -> bool {
        matches!(
            self,
            Self::All
                | Self::Notes
                | Self::Agenda
                | Self::Open
                | Self::Done
                | Self::Overdue
                | Self::Starred
        )
    }
    fn kind(self) -> Kind {
        if self == Self::Notes {
            Kind::Note
        } else {
            Kind::Todo
        }
    }
    fn title(self) -> &'static str {
        match self {
            Self::Ai => "AI 协作",
            Self::AiTasks => "任务总览",
            Self::AiMembers => "AI 成员",
            Self::Codex => "Codex",
            Self::Workbench => "全部项目",
            Self::Favorites => "收藏项目",
            Self::Files => "文件管理",
            Self::Terminal => "终端",
            Self::Editor => "代码编辑器",
            Self::Tools => "全部应用",
            Self::Calculator => "计算器",
            Self::All => "全部事项",
            Self::Agenda => "日程",
            Self::Starred => "星标事项",
            Self::Overdue => "已逾期",
            Self::Open => "待完成",
            Self::Done => "已完成",
            Self::Notes => "笔记",
            Self::Browser => "浏览器",
            Self::Data => "本地数据",
        }
    }
}

pub struct Workspace {
    browser: browser::Browser,
    team: collaboration::Team,
    collapsed: bool,
    expression: Entity<InputState>,
    history: Vec<(String, String)>,
    store: Store,
    todos: Vec<Entry>,
    notes: Vec<Entry>,
    page: Page,
    last_document: Page,
    last_project: Page,
    projects: Vec<assistant_core::Project>,
    search: Entity<InputState>,
    todo: Entity<InputState>,
    due: Entity<DatePickerState>,
    day: NaiveDate,
    note: Entity<TextareaState>,
    editing: Option<i64>,
    confirming: Option<i64>,
    imported: bool,
    message: Option<String>,
    error: Option<String>,
    harbor: Arc<Image>,
    logo: Arc<Image>,
}

impl Workspace {
    pub fn new(store: Store, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("搜索当前列表"));
        let todo = cx.new(|cx| InputState::new(window, cx).placeholder("写下事项，按 Enter 添加"));
        let note = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder("记下想法…")
                .rows(3)
        });
        cx.subscribe_in(&todo, window, |this, _, event: &InputEvent, w, cx| {
            if matches!(event, InputEvent::PressEnter { .. })
                && this.page.kind() == Kind::Todo
                && this.page.documents()
            {
                this.save(w, cx);
            }
        })
        .detach();
        cx.subscribe(&search, |this, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                this.confirming = None;
                cx.notify();
            }
        })
        .detach();
        let expression =
            cx.new(|cx| InputState::new(window, cx).placeholder("输入算式，按 Enter 计算"));
        cx.subscribe_in(
            &expression,
            window,
            |this, input, event: &InputEvent, w, cx| {
                if this.page == Page::Calculator && matches!(event, InputEvent::PressEnter { .. }) {
                    let expression = input.read(cx).value().to_string();
                    this.invoke(Command::Calculate { expression }, w, cx);
                }
            },
        )
        .detach();
        let svg = |bytes: &[u8]| Arc::new(Image::from_bytes(ImageFormat::Svg, bytes.to_vec()));
        let mut view = Self {
            collapsed: store
                .preference("sidebar_collapsed")
                .ok()
                .flatten()
                .as_deref()
                == Some("true"),
            team: collaboration::Team::new(&store, window, cx),
            browser: browser::Browser::new(&store, window, cx),
            expression,
            history: Vec::new(),
            store,
            todos: vec![],
            notes: vec![],
            page: Page::All,
            last_document: Page::All,
            last_project: Page::Workbench,
            projects: vec![],
            search,
            todo,
            due: cx.new(|cx| DatePickerState::new(window, cx).date_format("%Y-%m-%d")),
            day: Local::now().date_naive(),
            note,
            editing: None,
            confirming: None,
            imported: false,
            message: None,
            error: None,
            harbor: svg(include_bytes!("../../src/features/documents/harbor.svg")),
            logo: svg(include_bytes!("../../src-tauri/icons/app-icon.svg")),
        };
        let projects = view.store.projects().map(|rows| view.projects = rows);
        view.refresh(projects, cx);
        view
    }

    pub(crate) fn is_browser(&self) -> bool {
        self.page == Page::Browser
    }

    fn refresh(&mut self, result: anyhow::Result<()>, cx: &mut Context<Self>) {
        self.confirming = None;
        self.error = result
            .and_then(|_| {
                self.todos = self.store.list(Kind::Todo)?;
                self.notes = self.store.list(Kind::Note)?;
                self.imported = self.store.imported()?;
                Ok(())
            })
            .err()
            .map(|e| format!("{e:#}"));
        cx.notify();
    }

    fn navigate(&mut self, page: Page, window: &mut Window, cx: &mut Context<Self>) {
        if self.editing.is_some() {
            self.error = Some("请先保存或取消正在进行的编辑".into());
        } else {
            if self.page.documents() {
                self.last_document = self.page;
            }
            if self.page == Page::Browser {
                self.browser.hide();
            }
            self.page = page;
            if matches!(page, Page::Workbench | Page::Favorites) {
                self.last_project = page;
            }
            if page == Page::Agenda {
                self.day = Local::now().date_naive();
            }
            if (page == Page::Agenda || self.todo.read(cx).value().is_empty())
                && page.kind() == Kind::Todo
                && page.documents()
            {
                self.reset_date(window, cx);
            }
            self.message = None;
            self.error = None;
            self.confirming = None;
            self.search.update(cx, |s, cx| s.set_value("", window, cx));
        }
        cx.notify();
    }

    fn draft(&self, cx: &App) -> SharedString {
        match self.page.kind() {
            Kind::Todo => self.todo.read(cx).value(),
            Kind::Note => self.note.read(cx).value(),
        }
    }

    fn write_draft(&self, text: String, w: &mut Window, cx: &mut Context<Self>) {
        match self.page.kind() {
            Kind::Todo => self.todo.update(cx, |s, cx| {
                s.set_value(text, w, cx);
                s.focus(w, cx);
            }),
            Kind::Note => self.note.update(cx, |s, cx| {
                s.set_value(text, w, cx);
                s.focus(w, cx);
            }),
        }
    }

    fn edit(&mut self, id: i64, w: &mut Window, cx: &mut Context<Self>) {
        if self.editing.is_some() || !self.draft(cx).is_empty() {
            self.error = Some("请先保存或清空输入框中的内容".into());
        } else if let Some(entry) = self.entries().iter().find(|e| e.id == id) {
            if self.page.kind() == Kind::Todo {
                self.set_date(entry.due, w, cx);
            }
            self.write_draft(entry.body.clone(), w, cx);
            self.editing = Some(id);
            self.confirming = None;
            self.error = None;
        }
        cx.notify();
    }

    fn save(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let fresh = self.editing.is_none();
        let due = self
            .due
            .read(cx)
            .date()
            .start()
            .map(|d| d.to_string())
            .unwrap_or_default();
        let result = if self.page.kind() == Kind::Todo {
            self.store
                .save_todo(
                    self.editing,
                    &self.draft(cx),
                    Some(&due),
                    (fresh && self.page == Page::Starred).then_some(true),
                )
                .map(|_| ())
        } else {
            self.store.save(Kind::Note, self.editing, &self.draft(cx))
        };
        if result.is_ok() {
            if fresh && self.page == Page::Done {
                self.page = Page::Open;
            }
            if self.page == Page::Agenda {
                if let Ok(day) = assistant_core::parse_day(&due) {
                    self.day = day;
                } else {
                    self.page = Page::Open;
                }
            }
            if self.page == Page::Overdue
                && !assistant_core::parse_day(&due).is_ok_and(|d| d < Local::now().date_naive())
            {
                self.page = Page::Open;
            }
            self.editing = None;
            if self.page.kind() == Kind::Todo {
                self.reset_date(w, cx);
            }
            self.search.update(cx, |s, cx| s.set_value("", w, cx));
            self.write_draft(String::new(), w, cx);
        }
        self.refresh(result, cx);
    }

    fn entries(&self) -> &[Entry] {
        if self.page == Page::Notes {
            &self.notes
        } else {
            &self.todos
        }
    }

    fn header(&self) -> Div {
        let day = if self.page == Page::Agenda {
            self.day
        } else {
            Local::now().date_naive()
        };
        let weekday = ["一", "二", "三", "四", "五", "六", "日"]
            [day.weekday().num_days_from_monday() as usize];
        div()
            .flex()
            .items_center()
            .justify_between()
            .flex_shrink_0()
            .h(px(88.))
            .bg(rgb(0xf1f5fc))
            .rounded_xl()
            .overflow_hidden()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .pl_5()
                    .flex_shrink_0()
                    .child(
                        div()
                            .text_2xl()
                            .font_weight(FontWeight::BOLD)
                            .child(self.page.title()),
                    )
                    .child(div().text_xs().text_color(rgb(MUTED)).child(format!(
                        "{}  ·  星期{weekday}",
                        day.format("%Y年%-m月%-d日")
                    ))),
            )
            .child(
                img(self.harbor.clone())
                    .w(px(429.))
                    .min_w_0()
                    .h(px(88.))
                    .rounded_r_xl()
                    .object_fit(ObjectFit::Cover),
            )
    }

    fn row(&self, entry: &Entry, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let (id, done, starred) = (entry.id, entry.done, entry.starred);
        let time = DateTime::<Utc>::from_timestamp_millis(entry.time)
            .map(|t| t.with_timezone(&Local).format("%m/%d  %H:%M").to_string())
            .unwrap_or_default();
        let confirming = self.confirming == Some(id);
        let is_todo = self.page.kind() == Kind::Todo;
        div()
            .id(("entry", id as u64))
            .w_full()
            .flex()
            .flex_shrink_0()
            .gap_3()
            .items_center()
            .py_3()
            .px_2()
            .border_b_1()
            .border_color(rgb(LINE))
            .hover(|s| s.bg(rgb(0xf8faff)))
            .when(self.editing == Some(id), |d| d.bg(rgb(TINT)))
            .when(is_todo, |d| {
                d.child(
                    div()
                        .id("toggle")
                        .role(Role::CheckBox)
                        .test_support()
                        .aria_label(if done {
                            "恢复为待完成"
                        } else {
                            "标记为已完成"
                        })
                        .cursor_pointer()
                        .size(px(24.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_color(rgb(if done { 0x289779 } else { MUTED }))
                        .hover(|s| s.text_color(rgb(ACCENT)))
                        .child(
                            Icon::new(if done {
                                Glyph::CircleCheck
                            } else {
                                Glyph::Circle
                            })
                            .size(px(19.)),
                        )
                        .on_click(cx.listener(move |this, _, w, cx| {
                            this.invoke(Command::SetDone { id, done: !done }, w, cx);
                        })),
                )
            })
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .text_size(px(15.))
                            .line_height(px(24.))
                            .whitespace_normal()
                            .when(done, |d| d.text_color(rgb(MUTED)).line_through())
                            .child(entry.body.clone()),
                    )
                    .when(!is_todo || entry.due.is_some(), |d| {
                        d.child(
                            div()
                                .flex()
                                .gap_2()
                                .items_center()
                                .when_some(entry.due, |d, date| {
                                    d.child(planner::due_badge(date, done))
                                })
                                .when(!is_todo, |d| {
                                    d.child(div().text_xs().text_color(rgb(MUTED)).child(time))
                                }),
                        )
                    }),
            )
            .child(div().flex().items_center().gap_1().flex_shrink_0().when(
                self.editing.is_none(),
                |d| {
                    if confirming {
                        d.child(
                            action("取消", MUTED).on_click(cx.listener(|this, _, _, cx| {
                                this.confirming = None;
                                cx.notify();
                            })),
                        )
                        .child(action("确认删除", RED).on_click(cx.listener(
                            move |this, _, _, cx| {
                                this.refresh(this.store.remove(this.page.kind(), id), cx);
                            },
                        )))
                    } else {
                        d.when(is_todo, |d| {
                            d.child(
                                icon_button(
                                    if starred {
                                        "取消星标"
                                    } else {
                                        "添加星标"
                                    },
                                    if starred {
                                        Glyph::StarFill
                                    } else {
                                        Glyph::Star
                                    },
                                    if starred { 0xe19d22 } else { 0x9ba8bd },
                                )
                                .on_click(cx.listener(
                                    move |this, _, w, cx| {
                                        this.invoke(
                                            Command::PlanTodo {
                                                id,
                                                starred: Some(!starred),
                                                due: None,
                                            },
                                            w,
                                            cx,
                                        )
                                    },
                                )),
                            )
                        })
                        .child(
                            icon_button("编辑", Glyph::Pencil, MUTED)
                                .on_click(cx.listener(move |this, _, w, cx| this.edit(id, w, cx))),
                        )
                        .child(
                            icon_button("删除", Glyph::Trash, MUTED).on_click(cx.listener(
                                move |this, _, _, cx| {
                                    this.confirming = Some(id);
                                    cx.notify();
                                },
                            )),
                        )
                    }
                },
            ))
    }

    fn list(&self, cx: &mut Context<Self>) -> Div {
        let query = self.search.read(cx).value().trim().to_lowercase();
        let visible = self.visible(cx);
        let open = self.todos.iter().filter(|e| !e.done).count();
        let summary = if !query.is_empty() {
            format!("找到 {} 条记录", visible.len())
        } else if self.page == Page::Agenda
            || self.page == Page::Starred
            || self.page == Page::Overdue
        {
            format!(
                "共 {} 项   ·   {} 项待完成",
                visible.len(),
                visible.iter().filter(|e| !e.done).count()
            )
        } else if self.page == Page::Notes {
            format!("共 {} 篇笔记", visible.len())
        } else {
            format!(
                "{} 项待完成   ·   {} 项已完成",
                open,
                self.todos.len() - open
            )
        };
        let empty = if !query.is_empty() {
            "没有匹配的记录"
        } else {
            match self.page {
                Page::Done => "完成的事项会出现在这里",
                Page::Agenda => "这一天还没有安排",
                Page::Starred => "点击事项旁的星标，把重要的事放在这里",
                Page::Overdue => "没有逾期事项",
                Page::Open if !self.todos.is_empty() => "事项都完成了",
                Page::Notes => "在上方写下第一篇笔记",
                _ => "在上方添加第一条事项",
            }
        };
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .py_3()
                    .border_b_1()
                    .border_color(rgb(LINE))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(div().text_sm().text_color(rgb(MUTED)).child(summary))
                            .when(
                                self.page == Page::All
                                    && !self.todos.is_empty()
                                    && query.is_empty(),
                                |d| {
                                    d.child(
                                        div()
                                            .h(px(4.))
                                            .w(px(164.))
                                            .rounded_full()
                                            .bg(rgb(0xe9edf6))
                                            .child(
                                                div().rounded_full().h_full().bg(rgb(0x4ab499)).w(
                                                    relative(
                                                        (self.todos.len() - open) as f32
                                                            / self.todos.len() as f32,
                                                    ),
                                                ),
                                            ),
                                    )
                                },
                            ),
                    )
                    .child(
                        div().w(px(210.)).child(
                            Input::new(&self.search)
                                .id("query")
                                .aria_label("搜索当前列表")
                                .cleanable(true)
                                .prefix(Icon::new(IconName::Search).size(px(15.))),
                        ),
                    ),
            )
            .child(
                div()
                    .id(("list", self.page as usize))
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .when(visible.is_empty(), |d| {
                        d.child(
                            div()
                                .size_full()
                                .flex()
                                .flex_col()
                                .items_center()
                                .justify_center()
                                .gap_3()
                                .text_sm()
                                .text_color(rgb(MUTED))
                                .child(
                                    Icon::new(if self.page == Page::Notes {
                                        IconName::BookOpen
                                    } else {
                                        IconName::Inbox
                                    })
                                    .size(px(32.))
                                    .text_color(rgb(0x8fa4cf)),
                                )
                                .child(empty),
                        )
                    })
                    .children(visible.into_iter().map(|e| self.row(e, cx))),
            )
    }

    fn composer(&self, cx: &mut Context<Self>) -> Div {
        let label = if self.editing.is_some() {
            "保存修改"
        } else if self.page == Page::Notes {
            "保存笔记"
        } else {
            "添加事项"
        };
        div()
            .flex()
            .items_end()
            .gap_2()
            .mt_4()
            .p_3()
            .rounded_xl()
            .bg(rgb(0xf6f8fc))
            .flex_shrink_0()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .when(self.page == Page::Notes, |d| {
                        d.child(
                            div()
                                .id("note-body")
                                .test_support()
                                .child(Textarea::new(&self.note).aria_label("笔记内容").h(px(86.))),
                        )
                    })
                    .when(self.page != Page::Notes, |d| {
                        d.child(
                            Input::new(&self.todo)
                                .id("todo-body")
                                .aria_label("事项内容")
                                .cleanable(true),
                        )
                    }),
            )
            .when(self.page.kind() == Kind::Todo, |d| {
                d.child(
                    div().w(px(152.)).flex_shrink_0().child(
                        DatePicker::new(&self.due)
                            .placeholder("计划日期")
                            .cleanable(true)
                            .accessibility_label("计划日期"),
                    ),
                )
            })
            .when(self.editing.is_some(), |d| {
                d.child(
                    action("取消", MUTED).on_click(cx.listener(|this, _, w, cx| {
                        this.editing = None;
                        if this.page.kind() == Kind::Todo {
                            this.reset_date(w, cx);
                        }
                        this.error = None;
                        this.write_draft(String::new(), w, cx);
                        cx.notify();
                    })),
                )
            })
            .child(primary(label).on_click(cx.listener(|this, _, w, cx| this.save(w, cx))))
    }

    fn data(&self, cx: &mut Context<Self>) -> Div {
        let controls = if self.imported {
            div().child(
                self.message
                    .clone()
                    .unwrap_or_else(|| "已完成一次性导入".into()),
            )
        } else if let Some(path) = legacy_path().filter(|p| p.is_file()) {
            let button = primary("导入一次").on_click(cx.listener(move |this, _, _, cx| {
                let result = this.store.import_text(&path);
                if let Ok((todos, notes)) = result {
                    this.message = Some(format!("已导入 {todos} 条事项、{notes} 篇笔记"));
                }
                this.refresh(result.map(|_| ()), cx);
            }));
            div().flex().child(button)
        } else {
            div().child("未找到当前用户的旧版数据库")
        };
        let detail = div().text_color(rgb(MUTED)).child(
            "仅复制事项和笔记的文字、时间与完成状态。子事项将平铺显示，不复制标签、附件和计划时间，纯图片事项将跳过。"
        );
        div()
            .flex()
            .flex_col()
            .gap_4()
            .pt_5()
            .text_sm()
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_base()
                    .child("从旧版导入文字"),
            )
            .child("原生版单独保存数据。导入会追加到当前列表，两个版本之间不会自动同步。")
            .child(detail)
            .child(controls)
    }
}

fn icon_button(
    label: &'static str,
    icon: Glyph,
    color: u32,
) -> impl StatefulInteractiveElement + IntoElement {
    div()
        .id(label)
        .role(Role::Button)
        .test_support()
        .aria_label(label)
        .tooltip(move |w, cx| component::tooltip::Tooltip::new(label).build(w, cx))
        .flex()
        .items_center()
        .justify_center()
        .size(px(29.))
        .flex_shrink_0()
        .rounded_md()
        .cursor_pointer()
        .text_color(rgb(color))
        .hover(move |s| {
            if label == "删除" {
                s.text_color(rgb(RED)).bg(rgb(0xffeeee))
            } else {
                s.text_color(rgb(ACCENT)).bg(rgb(TINT))
            }
        })
        .child(Icon::new(icon).size(px(16.)))
}

fn action(label: &'static str, color: u32) -> impl StatefulInteractiveElement + IntoElement {
    div()
        .id(label)
        .role(Role::Button)
        .test_support()
        .aria_label(label)
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .text_sm()
        .text_color(rgb(color))
        .px_2()
        .h(px(32.))
        .rounded_md()
        .hover(move |s| {
            if color == RED {
                s.text_color(rgb(RED)).bg(rgb(0xffeeee))
            } else {
                s.text_color(rgb(ACCENT)).bg(rgb(TINT))
            }
        })
        .child(label)
}

fn primary(label: &'static str) -> impl StatefulInteractiveElement + IntoElement {
    div()
        .id(label)
        .role(Role::Button)
        .test_support()
        .aria_label(label)
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .text_sm()
        .text_color(rgb(0xffffff))
        .px_4()
        .h(px(34.))
        .rounded_lg()
        .bg(rgb(ACCENT))
        .hover(|s| s.bg(rgb(0x354ab9)))
        .child(label)
}

impl Render for Workspace {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .size_full()
            .text_color(rgb(INK))
            .bg(rgb(0xffffff))
            .when(cfg!(windows), |d| d.font_family("Microsoft YaHei UI"))
            .flex_col()
            .child(self.title_bar(cx))
            .child(
                div()
                    .flex()
                    .w_full()
                    .flex_1()
                    .min_h_0()
                    .child(self.sidebar(cx))
                    .when(self.page == Page::Browser, |d| {
                        d.child(self.browser_panel(cx))
                    })
                    .when(self.page != Page::Browser, |d| {
                        d.child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .h_full()
                                .flex()
                                .flex_col()
                                .child(self.secondary(cx))
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .flex_1()
                                        .min_h_0()
                                        .items_center()
                                        .px_5()
                                        .py_3()
                                        .child(
                                            div()
                                                .w_full()
                                                .max_w(px(980.))
                                                .h_full()
                                                .flex()
                                                .flex_col()
                                                .when(self.page.documents(), |d| {
                                                    d.child(self.header())
                                                        .when(self.page == Page::Agenda, |d| {
                                                            d.child(self.week(cx))
                                                        })
                                                        .child(self.composer(cx))
                                                        .child(self.list(cx))
                                                })
                                                .when(self.page == Page::Data, |d| {
                                                    d.child(self.data(cx))
                                                })
                                                .when(
                                                    matches!(
                                                        self.page,
                                                        Page::Workbench | Page::Favorites
                                                    ),
                                                    |d| d.child(self.project_list(cx)),
                                                )
                                                .when(self.page == Page::Tools, |d| {
                                                    d.child(self.tool_home(cx))
                                                })
                                                .when(self.page == Page::Calculator, |d| {
                                                    d.child(self.calculator(cx))
                                                })
                                                .when(self.page == Page::Ai, |d| {
                                                    d.child(self.collaboration_view(cx))
                                                })
                                                .when(self.page == Page::AiMembers, |d| {
                                                    d.child(self.member_view(cx))
                                                })
                                                .when(self.page == Page::AiTasks, |d| {
                                                    d.child(self.task_board(cx))
                                                })
                                                .when(self.legacy_page(), |d| {
                                                    d.child(self.legacy_panel(cx))
                                                })
                                                .when_some(self.error.clone(), |d, e| {
                                                    d.child(
                                                        div()
                                                            .py_2()
                                                            .text_sm()
                                                            .text_color(rgb(RED))
                                                            .child(e),
                                                    )
                                                }),
                                        ),
                                ),
                        )
                    }),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::{Store, Workspace};
    use gpui_kit::{AppContext, TestAppContext, base::Root, px, size, test::TestWindowExt};

    #[gpui_kit::test]
    fn agenda_workflow_at_minimum_size(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        let mut workspace = None;
        let handle = cx.open_window(size(px(760.), px(540.)), |w, cx| {
            let view = cx.new(|cx| Workspace::new(Store::temporary().unwrap(), w, cx));
            workspace = Some(view.clone());
            Root::new(view, w, cx)
        });
        let view = workspace.unwrap();
        cx.update_window(handle.into(), |_, w, cx| {
            w.render_frame(cx);
            w.click("日程", cx);
            let today = view.read(cx).day;
            w.click("下一周", cx);
            assert_eq!(view.read(cx).day, today + chrono::Duration::days(7));
            w.click("todo-body", cx);
            w.input("复核排期", cx);
            w.click("添加事项", cx);
            let item = &view.read(cx).todos[0];
            assert_eq!(item.due, Some(view.read(cx).day));
            w.click("项目管理", cx);
            w.click("收藏项目", cx);
            w.click("事项与笔记", cx);
            assert_eq!(view.read(cx).day, today + chrono::Duration::days(7));
            w.click("项目管理", cx);
            assert_eq!(view.read(cx).page, super::Page::Favorites);
            w.click("事项与笔记", cx);
            w.click("添加星标", cx);
            w.click("星标事项", cx);
            assert!(view.read(cx).todos[0].starred);
            w.click("编辑", cx);
            w.click("日程", cx);
            assert_eq!(view.read(cx).page, super::Page::Starred);
            w.click("取消", cx);
            w.click("取消星标", cx);
            assert!(w.try_find("toggle").is_none());
            w.click("收起侧栏", cx);
            assert!(view.read(cx).collapsed);
            w.click("日程", cx);
            assert_eq!(view.read(cx).day, today);
            w.click("展开侧栏", cx);
            assert!(!view.read(cx).collapsed);
        })
        .unwrap();
    }

    #[gpui_kit::test]
    fn document_workflow(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        let mut workspace = None;
        let handle = cx.open_window(size(px(900.), px(630.)), |w, cx| {
            let view = cx.new(|cx| Workspace::new(Store::temporary().unwrap(), w, cx));
            workspace = Some(view.clone());
            Root::new(view, w, cx)
        });
        let view = workspace.unwrap();
        cx.update_window(handle.into(), |_, w, cx| {
            w.render_frame(cx);
            w.click("todo-body", cx);
            w.input("预约会议室", cx);
            assert_eq!(w.find("todo-body").value(), Some("预约会议室"));
            w.press("enter", cx);
        })
        .unwrap();
        // GPUI dispatches subscriptions after the enclosing window update.
        cx.run_until_parked();
        cx.update_window(handle.into(), |_, w, cx| {
            w.render_frame(cx);
            assert_eq!(view.read(cx).todos.len(), 1);
            assert_eq!(view.read(cx).todos[0].body, "预约会议室");
            w.click("toggle", cx);
            assert!(view.read(cx).todos[0].done);
            w.click("待完成", cx);
            assert!(w.try_find("toggle").is_none());
            w.click("已完成", cx);
            w.click("编辑", cx);
            assert_eq!(w.find("todo-body").value(), Some("预约会议室"));
            w.click("取消", cx);
            w.click("删除", cx);
            assert_eq!(view.read(cx).todos.len(), 1);
            w.click("确认删除", cx);
            assert!(view.read(cx).todos.is_empty());
            w.click("笔记", cx);
            w.click("note-body", cx);
            w.input("开会记录", cx);
            w.click("保存笔记", cx);
            assert_eq!(view.read(cx).notes[0].body, "开会记录");
            w.click("query", cx);
            w.input("其他", cx);
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(handle.into(), |_, w, cx| {
            w.render_frame(cx);
            assert!(w.try_find("编辑").is_none());
        })
        .unwrap();
    }
}
