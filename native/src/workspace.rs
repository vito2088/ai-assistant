use crate::workspace::appearance as palette;
use assistant_core::{Entry, Kind, Store};
use chrono::{DateTime, Datelike, Local, NaiveDate, Utc};
use gpui_kit::{
    assets::IconName as Glyph,
    component::{
        calendar::Date,
        date_picker::{DatePicker, DatePickerEvent, DatePickerState},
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
pub(crate) mod appearance;
mod branch_picker;
mod assistant;
mod models;
mod backups;
mod browser;
#[cfg(windows)]
mod capture;
mod collaboration;
mod commands;
#[cfg(windows)]
mod desktop;
mod details;
mod files;
mod metrics;
mod navigation;
mod planner;
mod writing;
mod preferences;
mod projects;
mod settings;
mod shortcuts;
pub(crate) mod provider;
mod reminders;
mod terminal;
mod tools;
mod updates;
use assistant_protocol::{Command, Page};

const INK: u32 = 0x202943;
const MUTED: u32 = 0x586782;
const LINE: u32 = 0xe4e9f3;
const ACCENT: u32 = 0x535de0;
const TINT: u32 = 0xe9edff;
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
            Self::Home => "工作台",
            Self::Ai => "AI 协作",
            Self::AiTasks => "任务总览",
            Self::AiMembers => "AI 成员",
            Self::Assistant => "AI",
            Self::Workbench => "全部项目",
            Self::Favorites => "收藏项目",
            Self::Files => "文件管理",
            Self::Terminal => "终端",
            Self::Editor => "代码编辑器",
            Self::Tools => "全部应用",
            Self::Reminders => "提醒",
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
    updates: updates::Updates,
    preferences: preferences::Preferences,
    models: models::Models,
    assistant: assistant::Assistant,
    backup: backups::BackupUi,
    alerts: reminders::Alerts,
    #[cfg(windows)]
    capture: capture::Capture,
    utility: tools::Utility,
    terminals: terminal::Sessions,
    file_dialog_focus: FocusHandle,
    file_focus: FocusHandle,
    files: files::Files,
    panels: Vec<crate::panels::Panel>,
    active_panel: Option<u64>,
    browser: browser::Browser,
    team: collaboration::Team,
    topmost: bool,
    external_editor: Option<String>,
    metrics: Entity<metrics::Metrics>,
    pub(crate) draw_frame: bool,
    rail: f32,
    collapsed: bool,
    expression: Entity<InputState>,
    history: Vec<(String, String)>,
    calculator_memory: Option<String>,
    showing_result: bool,
    store: Store,
    todos: Vec<Entry>,
    notes: Vec<Entry>,
    page: Page,
    last_document: Page,
    last_project: Page,
    project_pins: projects::Pins,
    project_order: assistant_protocol::ProjectOrder,
    projects: Vec<assistant_core::Project>,
    project_more: Option<i64>,
    project_options: bool,
    grouping: Option<i64>,
    project_dialog: Option<projects::Dialog>,
    profile_names: Vec<String>,
    profile: String,
    profile_input: Entity<InputState>,
    machine_field: Entity<InputState>,
    workspace_field: Entity<InputState>,
    picker: Option<branch_picker::Picker>,
    branch_input: Entity<InputState>,
    branch_request: u64,
    branches: std::collections::HashMap<i64, Option<assistant_core::branch::Branch>>,
    search: Entity<InputState>,
    title_search: Entity<InputState>,
    todo: Entity<TextareaState>,
    entry_preview: Option<writing::Preview>,
    due: Entity<DatePickerState>,
    day: NaiveDate,
    note: Entity<TextareaState>,
    editing: Option<i64>,
    subtask: Option<i64>,
    layout: navigation::Layout,
    open_group: Option<String>,
    rail_menu: Option<String>,
    rail_dismiss: Option<Task<()>>,
    rail_bounds: std::rc::Rc<std::cell::Cell<Option<Bounds<Pixels>>>>,
    visited_pages: Vec<Page>,
    show_places: bool,
    #[cfg(windows)]
    desktop: desktop::Desktop,
    details: details::Details,
    compact: bool,
    confirming: Option<i64>,
    quick_date: Option<i64>,
    manual_due: bool,
    undo_toggle: Option<(i64, bool)>,
    imported: bool,
    import_busy: bool,
    expanded_sidebar_group: Option<&'static str>,
    settings_tab: settings::Tab,
    import_mode: Option<bool>,
    import_report: Option<String>,
    message: Option<String>,
    error: Option<String>,
    harbor: Arc<Image>,
    logo: Arc<Image>,
}

impl Workspace {
    pub fn new(store: Store, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let title_search = cx.new(|cx| {
            InputState::new(window, cx).placeholder(palette::tr("搜索应用或页面"))
        });
        cx.subscribe_in(&title_search, window, |this, _, event: &InputEvent, w, cx| {
            if matches!(event, InputEvent::PressEnter { shift: false, .. }) {
                this.submit_title_search(w, cx);
            }
        }).detach();
        let search =
            cx.new(|cx| InputState::new(window, cx).placeholder(palette::tr("搜索当前列表")));
        let todo = cx.new(|cx| {
            TextareaState::new(window, cx).rows(2).submit_on_enter(true)
                .placeholder(palette::tr("写下事项，Enter 保存，Shift+Enter 换行"))
        });
        let note = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder(palette::tr("记下想法，支持 Markdown…"))
                .rows(3)
        });
        let due = cx.new(|cx| DatePickerState::new(window, cx).date_format("%Y-%m-%d"));
        cx.subscribe(&due, |this, _, _: &DatePickerEvent, _| {
            this.manual_due = true;
        }).detach();
        cx.subscribe_in(&todo, window, |this, _, event: &InputEvent, w, cx| {
            if matches!(event, InputEvent::Change) && !this.manual_due && this.editing.is_none()
                && this.page.documents() && this.page.kind() == Kind::Todo && this.page != Page::Agenda {
                let day = planner::suggested_day(&this.todo.read(cx).value(), Local::now().date_naive());
                this.set_date(day, w, cx);
            }
            if matches!(event, InputEvent::PressEnter { shift: false, .. })
                && this.entry_preview.is_none()
                && this.page.kind() == Kind::Todo
                && this.page.documents()
            {
                this.save(w, cx);
            }
        })
        .detach();
        cx.subscribe(&search, |this, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                this.files.offset = 0;
                this.utility.apps.search_changed();
                this.reconcile_selection(cx);
                this.confirming = None;
                cx.notify();
            }
        })
        .detach();
        let branch_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("搜索本地和远程分支"));
        cx.subscribe(&branch_input, |this, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                this.branch_filter_changed(cx);
            }
        })
        .detach();
        let expression = cx.new(|cx| {
            InputState::new(window, cx).placeholder(palette::tr("输入算式，按 Enter 计算"))
        });
        cx.subscribe_in(
            &expression,
            window,
            |this, input, event: &InputEvent, w, cx| {
                if matches!(event, InputEvent::Change) {
                    if this.showing_result && !this.history.first().is_some_and(|(_, v)| v.as_str() == input.read(cx).value().as_ref()) {
                        this.showing_result = false;
                    }
                    if this.page == Page::Calculator {
                        cx.notify();
                    }
                }
                if this.page == Page::Calculator && matches!(event, InputEvent::PressEnter { .. }) {
                    let expression = input.read(cx).value().to_string();
                    this.invoke(Command::Calculate { expression }, w, cx);
                }
            },
        )
        .detach();
        let svg = |bytes: &[u8]| Arc::new(Image::from_bytes(ImageFormat::Svg, bytes.to_vec()));
        let mut view = Self {
            #[cfg(windows)]
            desktop: Default::default(),
            details: details::Details::new(window, cx),
            updates: Default::default(),
            preferences: preferences::Preferences::new(window,cx),
            models: models::Models::new(&store, window, cx),
            assistant: assistant::Assistant::new(&store, window, cx),
            backup: Default::default(),
            alerts: reminders::Alerts::new(window, cx),
            #[cfg(windows)]
            capture: capture::Capture::new(&store),
            utility: Default::default(),
            terminals: terminal::Sessions::new(&store, window, cx),
            file_dialog_focus: cx.focus_handle(),
            file_focus: cx.focus_handle(),
            files: files::Files::new(&store),
            panels: Vec::new(),
            active_panel: None,
            topmost: false,
            external_editor: store
                .preference("external_editor")
                .ok()
                .flatten()
                .filter(|s| !s.is_empty()),
            metrics: cx.new(|_| {
                let mut value = metrics::Metrics::default();
                value.visible = store
                    .preference("sidebar_metrics_visible")
                    .ok()
                    .flatten()
                    .as_deref()
                    != Some("false");
                value
            }),
            draw_frame: false,
            rail: 198.,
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
            calculator_memory: None,
            showing_result: false,
            profile_names: store.profiles().unwrap_or_default(),
            profile: store
                .preference("machine_profile")
                .ok()
                .flatten()
                .unwrap_or_default(),
            profile_input: cx.new(|cx| InputState::new(window, cx).placeholder("新电脑档案")),
            layout: navigation::Layout::load(&store),
            open_group: None,
            rail_menu: None,
            rail_dismiss: None,
            rail_bounds: Default::default(),
            visited_pages: vec![Page::All],
            show_places: false,
            compact: store.preference("compact").ok().flatten().as_deref() == Some("true"),
            store,
            todos: vec![],
            notes: vec![],
            page: Page::All,
            last_document: Page::All,
            last_project: Page::Workbench,
            project_pins: Default::default(),
            project_order: Default::default(),
            projects: vec![],
            project_more: None,
            project_options: false,
            grouping: None,
            project_dialog: None,
            machine_field: cx
                .new(|cx| InputState::new(window, cx).placeholder(palette::tr("电脑名称"))),
            workspace_field: cx
                .new(|cx| InputState::new(window, cx).placeholder(palette::tr("工作区"))),
            branches: Default::default(),
            picker: None,
            branch_input,
            branch_request: 0,
            search,
            title_search,
            todo,
            entry_preview: None,
            due,
            day: Local::now().date_naive(),
            note,
            editing: None,
            subtask: None,

            confirming: None,
            quick_date: None,
            manual_due: false,
            undo_toggle: None,
            imported: false,
            import_busy: false,
            expanded_sidebar_group: None,
            settings_tab: settings::Tab::General,
            import_mode: None,
            import_report: None,
            message: None,
            error: None,
            harbor: svg(include_bytes!("../assets/harbor.svg")),
            logo: svg(include_bytes!("../assets/app-icon.svg")),
        };
        let projects = view.store.projects().map(|rows| view.projects = rows);
        view.refresh(projects, cx);
        view.reload_project_pins();
        view.details.timeline = view.store.preference("todo_timeline").ok().flatten()
            .and_then(|v|serde_json::from_str(&v).ok()).unwrap_or_default();
        view.reconcile_layout(window, cx);
        if let Err(e) = view.refresh_alerts(cx) {
            view.error = Some(e.to_string());
        }
        view
    }

    pub(crate) fn is_browser(&self) -> bool {
        self.page == Page::Browser
    }

    fn refresh(&mut self, result: anyhow::Result<()>, cx: &mut Context<Self>) {
        self.confirming = None;
        self.quick_date = None;
        self.error = result
            .and_then(|_| {
                self.todos = self.store.list(Kind::Todo)?;
                self.undo_toggle = self.undo_toggle.filter(|(id, old)| {
                    self.todos.iter().any(|e| e.id == *id && e.done != *old)
                });
                self.subtask = self
                    .subtask
                    .filter(|id| self.todos.iter().any(|row| row.id == *id));
                self.notes = self.store.list(Kind::Note)?;
                self.details.registry=[self.store.tags(Kind::Todo)?,self.store.tags(Kind::Note)?];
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
            if page != self.page {
                if self.picker.as_ref().is_some_and(|p| p.switching) {
                    return;
                }
                match self.page {
                    Page::Browser => self.browser.hide(),
                    Page::Editor => self.hide_panel(),
                    _ => {}
                }
                self.entry_preview = None;
                self.picker = None;
                self.project_dialog = None;
                self.files.drive_picker = false;
                self.grouping = None;
                self.files.clear_selection();
                self.details.active = None;
                self.details.filter=None;
                self.details.manager=false;
                self.details.images.clear();
                self.details.selected.clear();
                self.details.batch = false;
                self.utility.power = false;
                self.utility.apps.leave();
                self.utility.shortcuts = None;
                #[cfg(windows)]
                self.capture.leave();
                #[cfg(windows)]
                self.utility.cleanup.leave();
            }
            self.quick_date = None;
            self.page = page;
            self.visited_pages.retain(|p| *p != page);
            self.visited_pages.push(page);
            if page == Page::Files && !self.files.has_dialog() {
                self.file_focus.focus(window, cx);
            }
            if matches!(page, Page::Workbench | Page::Favorites) {
                self.last_project = page;
            }
            if page == Page::Agenda {
                self.day = Local::now().date_naive();
            }
            if page.documents()
                && page.kind() == Kind::Todo
                && (page == Page::Agenda || self.todo.read(cx).value().is_empty())
            {
                self.reset_date(window, cx);
            }
            self.import_mode = None;
            self.message = None;
            self.error = None;
            self.confirming = None;
            if !self.search.read(cx).value().is_empty() {
                self.search.update(cx, |s, cx| s.set_value("", window, cx));
            }
        }
        cx.notify();
    }

    fn draft(&self, cx: &App) -> SharedString {
        self.writing_input().read(cx).value()
    }

    fn write_draft(&self, text: String, w: &mut Window, cx: &mut Context<Self>) {
        self.writing_input().update(cx, |s, cx| {
            s.set_value(text, w, cx);
            s.focus(w, cx);
        });
    }

    fn edit(&mut self, id: i64, w: &mut Window, cx: &mut Context<Self>) {
        if self.editing.is_some() || self.subtask.is_some() || !self.draft(cx).is_empty() {
            self.error = Some("请先保存或清空输入框中的内容".into());
        } else if let Some(entry) = self.entries().iter().find(|e| e.id == id) {
            let (due, body) = (entry.due, entry.body.clone());
            if self.page.kind() == Kind::Todo {
                self.manual_due = true;
                self.set_date(due, w, cx);
            }
            self.write_draft(body, w, cx);
            self.editing = Some(id);
            self.confirming = None;
            self.error = None;
        }
        cx.notify();
    }

    fn save(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let fresh = self.editing.is_none();
        // Enter may arrive before the last input change has updated the picker.
        let due = if fresh && !self.manual_due && self.page.kind() == Kind::Todo && self.page != Page::Agenda {
            planner::suggested_day(&self.draft(cx), Local::now().date_naive()).map(|day| day.to_string())
        } else {
            self.due.read(cx).date().start().map(|day| day.to_string())
        }.unwrap_or_default();
        let result = if let Some(parent) = self.subtask.filter(|_| self.page.kind() == Kind::Todo) {
            self.store
                .add_subtask(
                    parent,
                    &self.draft(cx),
                    Some(&due),
                    (self.page == Page::Starred).then_some(true),
                )
                .map(|_| ())
        } else if self.page.kind() == Kind::Todo {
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
            if self.page.kind() == Kind::Todo && self.subtask.take().is_some() {
                self.page = Page::All;
            }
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
            .bg(palette::ink(0xf1f5fc))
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
                            .child(appearance::tr(if self.page.documents() { "事项与笔记" } else { self.page.title() })),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(palette::ink(MUTED))
                            .child(format!(
                                "{}  ·  星期{weekday}",
                                day.format("%Y年%-m月%-d日")
                            )),
                    ),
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
        let parent=entry.parent;
        let grand=parent.and_then(|p|self.todos.iter().find(|e|e.id==p).and_then(|e|e.parent));
        div()
            .id(("entry", id as u64))
            .group("entry-actions")
            .drag_over::<details::Drag>(|style, _, _, _| style.bg(palette::ink(TINT)))
            .on_drop(cx.listener(move |this, drag: &details::Drag, w, cx| {
                if drag.id != id && drag.kind == this.page.kind() {
                    let cmd=if is_todo {
                        Command::ReparentTodo{id:drag.id,parent,before:Some(id)}
                    } else {
                        Command::MoveEntry{id:drag.id,before:Some(id)}
                    };
                    this.invoke(cmd,w,cx)
                }
            }))
            .w_full()
            .flex()
            .flex_shrink_0()
            .gap_2()
            .when(!is_todo, |d| d.flex_col().gap_1())
            .when(is_todo && self.compact, |d| d.items_center())
            .when(is_todo && !self.compact, |d| d.items_start())
            .py(px(if self.compact { 2. } else { 12. }))
            .px_2()
            .when(self.page == Page::All, |d| {
                d.pl(px(8. + 20. * entry.depth as f32))
            })
            .border_b_1()
            .border_color(palette::ink(LINE))
            .hover(|s| s.bg(palette::ink(0xf8faff)))
            .when(self.editing == Some(id), |d| d.bg(palette::ink(TINT)))
            .when(self.details.batch, |d| {
                d.child(
                    action(
                        if self.details.selected.contains(&id) {
                            "已选"
                        } else {
                            "选择"
                        },
                        ACCENT,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if !this.details.selected.remove(&id) {
                            this.details.selected.insert(id);
                        }
                        cx.notify()
                    })),
                )
            })
            .when(is_todo && !self.details.batch, |d| {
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
                        .size(px(24.)).flex_shrink_0().when(!self.compact, |d| d.mt(px(2.)))
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_color(palette::ink(if done { 0x289779 } else { MUTED }))
                        .hover(|s| s.text_color(palette::ink(ACCENT)))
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
                    .when(is_todo, |d| d.flex_1())
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .text_size(px(15.))
                            .when(is_todo && !self.compact, |d| d.pt(px(2.)))
                            .line_height(px(24.))
                            .whitespace_normal()
                            .when(done, |d| d.text_color(palette::ink(MUTED)).line_through())
                            .child(writing::summary(entry, self.compact))
                            .id(("drag-entry", id as u64))
                            .test_support()
                            .on_drag(
                                details::Drag {
                                    agenda: self.page == Page::Agenda,
                                    id,
                                    kind: self.page.kind(),
                                },
                                |item, _, _, cx| cx.new(|_| *item),
                            ),
                    )
                    .when(
                        !entry.category.is_empty() || !entry.labels.is_empty() || entry.image,
                        |d| {
                            d.child(div().flex().flex_wrap().items_center().gap_1().text_xs().text_color(palette::ink(MUTED))
                                .when(!entry.category.is_empty(),|d|d.child(entry.category.clone()))
                                .children(entry.labels.split_whitespace().map(|token|{
                                    let name=token.trim_start_matches('#');
                                    let color=self.tag_registry().get(name).map(String::as_str).unwrap_or("#7464b5");
                                    details::tag_chip(name,color,false)
                                }))
                                .when(entry.image,|d|d.child(format!("图片 × {}",entry.image_count))))
                        },
                    )
                    .when_some(entry.due, |d, date| {
                        d.child(div().flex().child(planner::due_badge(date, done)))
                    }),
            )
            .child(div().flex().items_center().gap_1().flex_shrink_0()
                .when(!is_todo, |d| d.child(div().flex_1().min_w_0().truncate().text_xs()
                    .text_color(palette::ink(MUTED)).child(time)))
                .when(
                self.editing.is_none() && !self.details.batch,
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
                    } else if is_todo && self.quick_date == Some(id) {
                        d.child(self.quick_dates(id, cx))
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
                            div()
                                .flex()
                                .items_center()
                                .gap_1()
                                .opacity(if is_todo { 0. } else { 0.72 })
                                .group_hover("entry-actions", |d| d.opacity(1.))
                                .when(is_todo, |d| d.child(icon_button("快速改期", Glyph::Calendar, MUTED)
                                    .on_click(cx.listener(move |this,_,_,cx| {
                                        this.confirming = None;
                                        this.quick_date = Some(id);
                                        cx.notify();
                                    }))))
                                .when(!is_todo && self.layout.feature("todo"), |d| d.child(
                                    icon_button("从笔记创建事项草稿", Glyph::ListPlus, MUTED)
                                        .on_click(cx.listener(move |this,_,w,cx| {
                                            this.invoke(Command::PrepareTodoFromNote { id }, w, cx);
                                        }))))
                                .when(is_todo && entry.depth < 2, |d| {
                                    d.child(div().id(("drop-child",id as u64)).test_support().rounded_md()
                                      .drag_over::<details::Drag>(|s,_,_,_|s.bg(palette::ink(TINT)))
                                      .on_drop(cx.listener(move|this,drag:&details::Drag,w,cx|{
                                          if drag.kind==Kind::Todo{
                                              cx.stop_propagation();
                                              this.invoke(Command::ReparentTodo{id:drag.id,parent:Some(id),before:None},w,cx);
                                          }
                                      }))
                                      .child(icon_button("子项", Glyph::ListPlus, MUTED).on_click(cx.listener(
                                        move |this, _, w, cx| {
                                            if this.draft(cx).is_empty() {
                                                this.subtask = Some(id);
                                                this.todo.update(cx, |s, cx| s.focus(w, cx));
                                                this.error = None;
                                            } else {
                                                this.error = Some("请先保存当前输入".into());
                                            }
                                            cx.notify();
                                        },
                                    ))))
                                })
                                .when(is_todo && parent.is_some(),|d|d.child(icon_button("提升一级",Glyph::ArrowLeft,MUTED)
                                    .on_click(cx.listener(move|this,_,w,cx|this.invoke(Command::ReparentTodo{id,parent:grand,before:None},w,cx)))))
                                .child(icon_button("预览", Glyph::Eye, MUTED).on_click(cx.listener(
                                    move |this, _, w, cx| {
                                        this.invoke(Command::PreviewEntry { id }, w, cx)
                                    },
                                )))
                                .child(icon_button("更多", Glyph::Ellipsis, MUTED).on_click(
                                    cx.listener(move |this, _, w, cx| this.show_details(id, w, cx)),
                                ))
                                .child(icon_button("编辑", Glyph::Pencil, MUTED).on_click(
                                    cx.listener(move |this, _, w, cx| this.edit(id, w, cx)),
                                ))
                                .child(icon_button("删除", Glyph::Trash, MUTED).on_click(
                                    cx.listener(move |this, _, _, cx| {
                                        this.confirming = Some(id);
                                        cx.notify();
                                    }),
                                )),
                        )
                    }
                },
            ))
    }

    fn document_search(&self) -> Div {
        div().w(px(185.)).min_w(px(105.)).child(
            Input::new(&self.search)
                .id("query")
                .aria_label(palette::tr("搜索当前列表"))
                .cleanable(true)
                .prefix(Icon::new(IconName::Search).size(px(15.))),
        )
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
                Page::Notes => "写下并保存第一篇笔记",
                _ => "在上方添加第一条事项",
            }
        };
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .border_1().border_color(palette::ink(LINE)).rounded_xl().overflow_hidden()
            .bg(palette::ink(0xffffff))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .flex_shrink_0()
                    .px_2().h(px(48.))
                    .bg(palette::ink(0xf8faff))
                    .border_b_1()
                    .border_color(palette::ink(LINE))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w_0()
                            .gap_1()
                            .child(
                                div()
                                    .truncate()
                                    .text_sm()
                                    .text_color(palette::ink(MUTED))
                                    .child(summary),
                            )
                            .when(
                                self.page == Page::All
                                    && !self.todos.is_empty()
                                    && query.is_empty(),
                                |d| {
                                    d.child(
                                        div()
                                            .h(px(4.))
                                            .w_full().max_w(px(164.))
                                            .rounded_full()
                                            .bg(palette::ink(0xe9edf6))
                                            .child(
                                                div()
                                                    .rounded_full()
                                                    .h_full()
                                                    .bg(palette::ink(0x4ab499))
                                                    .w(relative(
                                                        (self.todos.len() - open) as f32
                                                            / self.todos.len() as f32,
                                                    )),
                                            ),
                                    )
                                },
                            ),
                    )
                    .when_some(self.undo_toggle.filter(|_| self.page.kind() == Kind::Todo), |d, (id, old)| {
                        let label = if old { "撤销恢复" } else { "撤销完成" };
                        let name = self.todos.iter().find(|e| e.id == id)
                            .map(|e| e.body.chars().take(32).collect::<String>()).unwrap_or_default();
                        d.child(action(label, ACCENT)
                            .tooltip(move |w,cx|component::tooltip::Tooltip::new(name.clone()).build(w,cx))
                            .on_click(cx.listener(move |this,_,w,cx| {
                                this.invoke(Command::UndoTodoToggle { id }, w, cx);
                            })))
                    })
                    .child(self.document_tools(cx))
                    .when(!self.details.batch && !visible.is_empty(), |d| {
                        d.child(self.regroup_bar(cx))
                    })
                    .when(self.layout.feature("todo"), |d| d.child(
                        icon_button(if self.compact { "展开" } else { "紧凑" }, if self.compact { Glyph::UnfoldVertical } else { Glyph::FoldVertical }, MUTED).on_click(
                            cx.listener(|this, _, w, cx| {
                                this.invoke(
                                    Command::SetCompact {
                                        compact: !this.compact,
                                    },
                                    w,
                                    cx,
                                );
                            }),
                        ),
                    ))
                    .when(self.page != Page::Notes, |d| d.child(self.document_search()))
            )
            .when(self.details.batch, |d| d.child(self.regroup_bar(cx)))
            .children(self.groups_bar(cx))
            .children(self.timeline_bar(cx))
            .child(
                div()
                    .id(("list", self.page as usize))
                    .track_scroll(&self.details.scroll)
                    .flex_1()
                    .min_h_0()
                    .px_1().overflow_y_scroll()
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
                                .text_color(palette::ink(MUTED))
                                .child(
                                    Icon::new(if self.page == Page::Notes {
                                        IconName::BookOpen
                                    } else {
                                        IconName::Inbox
                                    })
                                    .size(px(32.))
                                    .text_color(palette::ink(0x8fa4cf)),
                                )
                                .child(empty),
                        )
                    })
                    .children(self.timeline_rows(cx)),
            )
    }

    fn document_body(&self, split: bool, cx: &mut Context<Self>) -> Div {
        let body = div().flex().flex_1().min_h_0().mt_3().gap_3();
        if split {
            body.child(div().w(relative(0.44)).min_w_0().flex().flex_col().child(self.list(cx)))
                .child(self.composer(true, cx))
        } else {
            body.flex_col()
                .child(self.composer(false, cx))
                .children(self.details_panel(cx))
                .child(self.list(cx))
        }
    }

    fn composer(&self, split: bool, cx: &mut Context<Self>) -> Div {
        let label = if self.subtask.is_some() && self.page.kind() == Kind::Todo {
            "添加子项"
        } else if self.editing.is_some() {
            "保存修改"
        } else if self.page == Page::Notes {
            "保存笔记"
        } else {
            "添加事项"
        };
        let note = self.page == Page::Notes;
        div()
            .flex()
            .flex_col()
            .gap_2()
            .p_2()
            .when(split, |d| d.flex_1().min_w_0())
            .when(!split, |d| d.flex_shrink_0())
            .rounded_xl()
            .border_1()
            .border_color(palette::ink(LINE))
            .bg(palette::ink(0xf6f8fc))
            .when(split, |d| d.child(div().flex().items_center().justify_between().h(px(34.))
                .child(self.writing_toolbar(cx))
                .child(div().min_w_0().truncate().text_xs().text_color(palette::ink(MUTED)).pr_2()
                    .child(if cfg!(target_os = "macos") { "⌘ Enter 保存" } else { "Ctrl + Enter 保存" }))))
            .child(
                div()
                    .when(split, |d| d.flex_1().min_h_0())
                    .id(if note { "note-body" } else { "todo-body" })
                    .test_support()
                    .when(note, |d| d.capture_key_down(cx.listener(|this, event: &KeyDownEvent, w, cx| {
                        let k = &event.keystroke;
                        if (k.modifiers.control || k.modifiers.platform) && k.key == "enter" {
                            cx.stop_propagation();
                            w.prevent_default();
                            if !this.draft(cx).trim().is_empty() { this.save(w, cx); }
                        }
                    })))
                    .child(
                        Textarea::new(self.writing_input())
                            .aria_label(palette::tr(if note {
                                "笔记内容"
                            } else {
                                "事项内容"
                            }))
                            .when(split, |t| t.h_full())
                            .when(!split, |t| t.h(px(if note { 92. } else { 56. }))),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .flex_wrap()
                    .when(!split, |d| d.child(self.writing_toolbar(cx)))
                    .child(div().flex_1())
                    .when(note && !split, |d| d.child(div().text_xs().text_color(palette::ink(MUTED)).mr_2()
                        .child(if cfg!(target_os = "macos") { "⌘ Enter 保存" } else { "Ctrl + Enter 保存" })))
                    .when(!note, |d| {
                        d.child(
                            div().w(px(140.)).flex_shrink_0().child(
                                DatePicker::new(&self.due)
                                    .placeholder(palette::tr("计划日期"))
                                    .cleanable(true)
                                    .accessibility_label("计划日期"),
                            ),
                        )
                    })
                    .when(
                        self.editing.is_some()
                            || (self.subtask.is_some() && self.page.kind() == Kind::Todo),
                        |d| {
                            d.child(action("取消", MUTED).on_click(cx.listener(
                                |this, _, w, cx| {
                                    this.editing = None;
                                    if this.page.kind() == Kind::Todo {
                                        this.subtask = None;
                                    }
                                    if this.page.kind() == Kind::Todo {
                                        this.reset_date(w, cx);
                                    }
                                    this.error = None;
                                    this.write_draft(String::new(), w, cx);
                                    cx.notify();
                                },
                            )))
                        },
                    )
                    .child(primary(label).on_click(cx.listener(|this, _, w, cx| this.save(w, cx)))),
            )
    }

    fn import_legacy(&mut self, cx: &mut Context<Self>) {
        if self.imported || self.import_busy {
            return;
        }
        let Some(mode) = self.import_mode.take() else {
            return;
        };
        let Some(importer) = self.store.legacy_importer() else {
            self.error = Some("未找到旧版数据库".into());
            cx.notify();
            return;
        };
        self.import_busy = true;
        self.error = None;
        cx.notify();
        cx.spawn(async move |weak, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { importer.run(mode) })
                .await;
            let _ = weak.update(cx, |this, cx| {
                this.import_busy = false;
                match result {
                    Ok(report) => {
                        this.import_report = Some(report);
                        this.refresh(Ok(()), cx);
                    }
                    Err(e) => {
                        this.import_report = Some(format!("未导入，可重试。{e}"));
                        cx.notify();
                    }
                }
            });
        })
        .detach();
    }

    fn legacy_options(&self, cx: &mut Context<Self>) -> Div {
        let controls = if self.import_busy {
            div().child("正在导入旧版数据…")
        } else if self.imported {
            div().child(
                self.import_report
                    .clone()
                    .unwrap_or_else(|| "已完成一次性导入".into()),
            )
        } else if self.store.is_temporary() {
            div().child("临时实例不访问旧版数据库")
        } else if self.store.legacy_importer().is_none() {
            div().child(palette::tr("未找到当前用户的旧版数据库"))
        } else if let Some(mode) = self.import_mode {
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_2()
                .child(if mode {
                    "追加事项、笔记、附件、项目、书签和本地终端档案？导入后请重启。"
                } else {
                    "仅导入文字？完成后不能再次导入附件。"
                })
                .child(
                    action("取消", MUTED).on_click(cx.listener(|this, _, _, cx| {
                        this.import_mode = None;
                        cx.notify();
                    })),
                )
                .child(
                    primary("确认导入")
                        .on_click(cx.listener(|this, _, _, cx| this.import_legacy(cx))),
                )
        } else {
            div()
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap_2()
                        .child(
                            primary("完整导入").on_click(cx.listener(|this, _, _, cx| {
                                this.import_mode = Some(true);
                                cx.notify();
                            })),
                        )
                        .child(action("仅导入文字", ACCENT).on_click(cx.listener(
                            |this, _, _, cx| {
                                this.import_mode = Some(false);
                                cx.notify();
                            },
                        ))),
                )
                .when_some(self.import_report.clone(), |d, report| {
                    d.child(div().text_color(palette::ink(RED)).child(report))
                })
        };
        let detail = div().text_color(palette::ink(MUTED)).child(
            "两种方式只能选择一次。完整导入追加本机项目、网页书签和本地终端档案，保留三级层级、排期、完成状态、标签和可用 PNG 图片。仅导入文字会平铺事项，跳过纯图片事项、附件、标签和排期。"
        );
        div().flex().flex_col().gap_2()
            .child(div().font_weight(FontWeight::SEMIBOLD).text_base().child("从旧版导入数据"))
            .child(palette::tr("原生版单独保存数据。导入会追加到当前列表，两个版本之间不会自动同步。"))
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
        .rounded_lg()
        .cursor_pointer()
        .text_color(palette::ink(color))
        .hover(move |s| {
            if label == "删除" {
                s.text_color(palette::ink(RED)).bg(palette::ink(0xffeeee))
            } else {
                s.text_color(palette::ink(ACCENT)).bg(palette::ink(TINT))
            }
        })
        .child(Icon::new(icon).size(px(16.)))
}

fn action(label: &'static str, color: u32) -> impl StatefulInteractiveElement + IntoElement + Styled {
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
        .text_color(palette::ink(color))
        .px_2()
        .h(px(32.))
        .rounded_lg()
        .hover(move |s| {
            if color == RED {
                s.text_color(palette::ink(RED)).bg(palette::ink(0xffeeee))
            } else {
                s.text_color(palette::ink(ACCENT)).bg(palette::ink(TINT))
            }
        })
        .child(appearance::tr(label))
}

fn primary(label: &'static str) -> impl StatefulInteractiveElement + IntoElement {
    confirmation_button(label, false)
}
fn confirmation_button(
    label: &'static str,
    destructive: bool,
) -> impl StatefulInteractiveElement + IntoElement {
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
        .text_color(palette::ink(0xffffff))
        .px_4()
        .h(px(34.))
        .rounded_lg()
        .bg(gpui::rgb(if destructive { 0xb43d55 } else { ACCENT }))
        .hover(move |s| s.bg(palette::ink(if destructive { 0x97324b } else { 0x354ab9 })))
        .child(appearance::tr(label))
}

impl Render for Workspace {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.rail_bounds.set(None);
        if self.details.batch && !self.details.selected.is_empty() {
            let visible: std::collections::HashSet<_> =
                self.visible(cx).into_iter().map(|e| e.id).collect();
            self.details.selected.retain(|id| visible.contains(id));
        }
        let framed = self.draw_frame && !window.is_maximized() && !window.is_fullscreen();
        #[cfg(windows)]
        let inset = px(if framed { crate::corners::INSET } else { 0. });
        #[cfg(not(windows))]
        let inset = px(0.);
        let radius = px(if framed { 14. } else { 0. });
        let width = window.viewport_size().width - inset * 2.;
        self.rail = (f32::from(width) * 0.172).clamp(176., 216.);
        let narrow = width < px(if self.collapsed { 860. } else { 990. });
        let split_notes = self.page == Page::Notes
            && width >= px(if self.collapsed { 805. } else { 940. })
            && self.details.active.is_none() && !self.details.manager && !self.details.batch;
        let content = div()
            .flex()
            .size_full()
            .when(framed, |d| {
                let shadow = |color, y, blur| BoxShadow {
                    color: rgba(color).into(),
                    offset: point(px(0.), px(y)),
                    blur_radius: px(blur),
                    spread_radius: px(0.),
                    inset: false,
                };
                // Leave room for the blur to fade inside the transparent 16 px inset.
                d.rounded(radius).shadow(vec![
                    shadow(0x10182830, 1., 5.5),
                    shadow(0x10182820, 0., 2.5),
                ])
            })
            .text_color(palette::ink(INK))
            .bg(palette::surface())
            .when(cfg!(windows), |d| d.font_family("Microsoft YaHei UI"))
            .flex_col()
            .child(self.title_bar(radius, window, cx))
            .child(self.alert_banner(cx))
            .map(|d| {
                #[cfg(windows)]
                let d = d.children(self.capture_bar(cx));
                d
            })
            .child(
                div()
                    .flex()
                    .w_full()
                    .flex_1()
                    .min_h_0()
                    .relative()
                    .child(self.sidebar(radius, cx))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .when(self.page == Page::Browser, |d| {
                                d.child(self.browser_panel(cx))
                            })
                            .when(self.page != Page::Browser, |d| {
                                d.child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .min_h_0()
                                        .flex()
                                        .flex_col()
                                        .when(
                                            !self.page.documents() && !matches!(
                                                self.page,
                                                Page::Home | Page::Terminal | Page::Files | Page::Editor | Page::Assistant | Page::Data | Page::Notes
                                            ),
                                            |d| d.child(self.secondary(cx)),
                                        )
                                        .when(self.page == Page::Data, |d| d.child(self.settings_tabs(cx)))
                                        .child(
                                            div()
                                                .flex()
                                                .flex_col()
                                                .flex_1()
                                                .min_h_0()
                                                .items_center()
                                                .when(!matches!(self.page, Page::Files | Page::Terminal | Page::Editor), |d| d.px_5().py_3())
                                                .child(
                                                    div()
                                                        .w_full()
                                                        .when(
                                                            !matches!(
                                                                self.page,
                                                                Page::Terminal
                                                                    | Page::Files
                                                                    | Page::Editor
                                                            ),
                                                            |d| d.max_w(px(980.)),
                                                        )
                                                        .h_full()
                                                        .flex()
                                                        .flex_col()
                                                        .when_some(self.entry_preview.as_ref(), |d, preview| {
                                                            d.child(self.reading_view(preview, cx))
                                                        })
                                                        .when(self.page.documents() && self.entry_preview.is_none(), |d| {
                                                            d.capture_key_down(cx.listener(|this, event: &KeyDownEvent, w, cx| {
                                                                let key = &event.keystroke;
                                                                if (key.modifiers.control || key.modifiers.platform) && key.key == "f"
                                                                    && !this.details.manager && this.details.active.is_none() {
                                                                    cx.stop_propagation();
                                                                    w.prevent_default();
                                                                    this.search.update(cx, |input, cx| input.focus(w, cx));
                                                                    w.dispatch_action(Box::new(component::input::SelectAll), cx);
                                                                }
                                                            }))
                                                            .child(self.secondary(cx))
                                                            .when_some(
                                                                self.subtask.filter(|_| {
                                                                    self.page.kind() == Kind::Todo
                                                                }),
                                                                |d, parent| {
                                                                    d.child(
                                                                        div()
                                                                            .text_sm()
                                                                            .text_color(
                                                                                palette::ink(
                                                                                    ACCENT,
                                                                                ),
                                                                            )
                                                                            .truncate()
                                                                            .child(format!(
                                                                                "上级事项 · {}",
                                                                                self.todos
                                                                                    .iter()
                                                                                    .find(|r| r.id
                                                                                        == parent)
                                                                                    .map_or(
                                                                                        "已移除",
                                                                                        |r| r
                                                                                            .body
                                                                                            .as_str(
                                                                                            )
                                                                                    )
                                                                            )),
                                                                    )
                                                                },
                                                            )
                                                            .when(self.page == Page::Agenda, |d| {
                                                                d.child(self.week(cx))
                                                            })
                                                            .child(self.document_body(split_notes, cx))
                                                        })
                                                        .when(self.page == Page::Data, |d| {
                                                            d.child(
                                                                div()
                                                                    .id((if self.settings_tab == settings::Tab::Models && self.models.editing() { "model-form-scroll" } else { "settings-scroll" }, self.settings_tab as usize))
                                                                    .flex_1()
                                                                    .min_h_0()
                                                                    .overflow_y_scroll()
                                                                    .child(self.settings_content(cx)),
                                                            )
                                                        })
                                                        .when(
                                                            matches!(
                                                                self.page,
                                                                Page::Workbench | Page::Favorites
                                                            ),
                                                            |d| d.child(self.project_list(narrow, cx)),
                                                        )
                                                        .when(self.page == Page::Home, |d| d.child(self.workspace_home(cx)))
                                                        .when(self.page == Page::Tools, |d| {
                                                            d.child(self.tool_home(width, cx))
                                                        })
                                                        .when(self.page == Page::Reminders, |d| {
                                                            d.child(self.reminders_view(cx))
                                                        })
                                                        .when(self.page == Page::Calculator, |d| {
                                                            let available = f32::from(width) - if self.collapsed { 56. } else { self.rail } - 40.;
                                                            d.when(window.viewport_size().height >= px(620.), |d| {
                                                                d.child(self.app_heading(Glyph::Calculator, "计算器", cx))
                                                            }).child(self.calculator(available < 440., cx))
                                                        })
                                                        .when(self.page == Page::Assistant, |d| {
                                                            d.child(self.assistant_view(narrow,cx))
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
                                                        .when(
                                                            matches!(
                                                                self.page,
                                                                Page::Terminal
                                                            ),
                                                            |d| {
                                                                d.child(
                                                                    self.terminal_view(narrow, cx),
                                                                )
                                                            },
                                                        )
                                                        .when(self.page == Page::Files, |d| {
                                                            d.child(self.files_view(narrow, window.scale_factor(), cx))
                                                        })
                                                        .when(self.page == Page::Editor, |d| {
                                                            d.child(self.editor_view(narrow, cx))
                                                        })
                                                        .when_some(
                                                            self.error.clone().filter(|_| {
                                                                self.page != Page::Files
                                                                    || !self.files.has_dialog()
                                                            }),
                                                            |d, e| {
                                                                d.child(
                                                                    div()
                                                                        .py_2()
                                                                        .text_sm()
                                                                        .text_color(palette::ink(
                                                                            RED,
                                                                        ))
                                                                        .child(e),
                                                                )
                                                            },
                                                        ),
                                                ),
                                        ),
                                )
                            })
                            .when(self.metrics.read(cx).visible, |d| {
                                d.child(self.metrics.clone())
                            }),
                    )
                    .children(self.branch_dialog(cx))
                    .children(self.tag_dialog(cx))
                    .children(self.project_overlay(cx))
                    .when(self.page == Page::Reminders, |d| d.children(self.reminder_dialog(cx)))
                    .when(matches!(self.page, Page::Files | Page::Editor), |d| {
                        d.children(self.file_dialog(cx))
                    }),
            );
        div().size_full().p(inset).child(content)
    }
}

#[cfg(test)]
mod tests {
    use super::{Store, Workspace};
    use gpui_kit::{AppContext, Focusable, Keystroke, TestAppContext, base::Root, px, size, test::TestWindowExt};

    #[gpui_kit::test]
    fn keyboard_branch_switch(cx: &mut TestAppContext) {
        use std::process::Command;
        if Command::new("git").arg("--version").output().is_err() {
            return;
        }
        let tmp = tempfile::tempdir().unwrap();
        let git = |args: &[&str]| {
            let result = Command::new("git")
                .arg("-C")
                .arg(tmp.path())
                .args([
                    "-c",
                    "user.name=Test",
                    "-c",
                    "user.email=test@example.invalid",
                    "-c",
                    "commit.gpgsign=false",
                    "-c",
                    "core.hooksPath=.no-hooks",
                ])
                .args(args)
                .output()
                .unwrap();
            assert!(result.status.success());
            String::from_utf8(result.stdout).unwrap()
        };
        git(&["init", "-q", "-b", "main"]);
        git(&["commit", "-qm", "base", "--allow-empty"]);
        git(&["branch", "release"]);
        git(&["commit", "-qm", "update", "--allow-empty"]);
        git(&["remote", "add", "origin", "."]);
        git(&["config", "branch.release.remote", "origin"]);
        git(&["config", "branch.release.merge", "refs/heads/main"]);
        cx.update(gpui_kit::init);
        let mut workspace = None;
        let handle = cx.open_window(size(px(820.), px(620.)), |w, cx| {
            let store = Store::temporary().unwrap();
            store.add_project(tmp.path().to_str().unwrap()).unwrap();
            let view = cx.new(|cx| Workspace::new(store, w, cx));
            workspace = Some(view.clone());
            Root::new(view, w, cx)
        });
        let view = workspace.unwrap();
        cx.update_window(handle.into(), |_, w, cx| {
            w.render_frame(cx);
            w.click("项目", cx);
            w.click("查看分支", cx);
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(handle.into(), |_, w, cx| {
            w.render_frame(cx);
            w.press("down", cx);
            assert!(w.try_find("切换分支").is_some());
            w.press("enter", cx);
        })
        .unwrap();
        cx.run_until_parked();
        assert_eq!(git(&["branch", "--show-current"]).trim(), "release");
        cx.update(|cx| assert!(view.read(cx).picker.is_none()));
        let old = git(&["rev-parse", "HEAD"]);
        for label in ["查看分支", "获取远程更新", "快进更新"] {
            cx.update_window(handle.into(), |_, w, cx| {
                w.render_frame(cx);
                w.click(label, cx);
            })
            .unwrap();
            cx.run_until_parked();
            if label == "获取远程更新" {
                assert_eq!(git(&["rev-parse", "HEAD"]), old);
                assert_eq!(
                    git(&["rev-parse", "origin/main"]),
                    git(&["rev-parse", "main"])
                );
            }
        }
        assert_eq!(git(&["rev-parse", "HEAD"]), git(&["rev-parse", "main"]));
        assert_eq!(git(&["branch", "--show-current"]).trim(), "release");
    }
    #[gpui_kit::test]
    fn project_branch_refresh_and_unlink(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        let mut workspace = None;
        let handle = cx.open_window(size(px(760.), px(540.)), |w, cx| {
            let store = Store::temporary().unwrap();
            store.add_project(env!("CARGO_MANIFEST_DIR")).unwrap();
            let view = cx.new(|cx| Workspace::new(store, w, cx));
            workspace = Some(view.clone());
            Root::new(view, w, cx)
        });
        let view = workspace.unwrap();
        cx.update_window(handle.into(), |_, w, cx| {
            w.render_frame(cx);
            w.click("项目", cx);
            w.click("查看分支", cx);
            assert!(view.read(cx).picker.is_some());
            w.click("取消", cx);
            assert!(view.read(cx).picker.is_none());
            let id = view.read(cx).projects[0].id;
            for _ in 0..2 {
                view.update(cx, |this, cx| {
                    this.dispatch(super::Command::RefreshProjectBranch { id }, w, cx)
                })
                .unwrap();
            }
            assert_eq!(view.read(cx).branches.len(), 1);
            w.click("更多操作", cx);
            w.click("移出列表", cx);
            assert!(view.read(cx).projects.is_empty());
        })
        .unwrap();
        cx.run_until_parked();
        cx.update(|cx| assert!(view.read(cx).branches.is_empty()));
    }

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
            w.click("笔记", cx);
            assert_eq!(view.read(cx).page, super::Page::Notes);
            w.click("事项", cx);
            assert_eq!(view.read(cx).page, super::Page::Agenda);
            assert_eq!(view.read(cx).day, today + chrono::Duration::days(7));
            w.click("项目", cx);
            w.click("收藏项目", cx);
            w.click("事项与笔记", cx);
            assert_eq!(view.read(cx).day, today + chrono::Duration::days(7));
            w.click("项目", cx);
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
            w.click("下一周", cx);
            let counts = view.read(cx).week_counts();
            let target = counts.iter().position(|d| d.pending == 0).unwrap();
            let id = view.read(cx).todos[0].id;
            w.drag_to(("drag-entry", id as u64), ("weekday", target), cx);
            assert_eq!(view.read(cx).todos[0].due, Some(counts[target].date));
            assert_eq!(view.read(cx).week_counts()[target].pending, 1);
            assert_eq!(view.read(cx).day, today + chrono::Duration::days(7));
            w.click("展开侧栏", cx);
            assert!(!view.read(cx).collapsed);
        })
        .unwrap();
    }

    #[gpui_kit::test]
    fn reminder_from_task_at_minimum_size(cx: &mut TestAppContext) {
        let day = (chrono::Local::now().date_naive() + chrono::Duration::days(2)).to_string();
        cx.update(gpui_kit::init);
        let mut workspace = None;
        let handle = cx.open_window(size(px(760.), px(540.)), |w, cx| {
            let store = Store::temporary().unwrap();
            store.save_todo(None, "检查早班交接", Some(&day), None).unwrap();
            let view = cx.new(|cx| Workspace::new(store, w, cx));
            workspace = Some(view.clone());
            Root::new(view, w, cx)
        });
        let view = workspace.unwrap();
        cx.update_window(handle.into(), |_, w, cx| {
            w.render_frame(cx);
            w.click("更多", cx);
            w.click("设置提醒", cx);
            assert_eq!(view.read(cx).page, super::Page::Reminders);
            assert_eq!(w.find("reminder-text").value(), Some("检查早班交接"));
            assert_eq!(view.read(cx).reminder_draft(cx)["date"], day);
            assert!(view.read(cx).store.reminders().unwrap().is_empty());
            w.click("取消", cx);
            assert_eq!(view.read(cx).reminder_draft(cx)["has_text"], false);
            w.click("事项与笔记", cx);
            w.click("更多", cx);
            w.click("设置提醒", cx);
            w.click("添加提醒", cx);
            let saved = view.read(cx).store.reminders().unwrap();
            assert_eq!(saved.len(), 1);
            assert_eq!(saved[0].text, "检查早班交接");
        })
        .unwrap();
    }

    #[gpui_kit::test]
    fn batch_schedule_at_minimum_size(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        let mut workspace = None;
        let handle = cx.open_window(size(px(760.), px(540.)), |w, cx| {
            let store = Store::temporary().unwrap();
            for name in ["早班", "晚班"] {
                store.save_todo(None, name, Some("2027-02-10"), None).unwrap();
            }
            let view = cx.new(|cx| Workspace::new(store, w, cx));
            workspace = Some(view.clone());
            Root::new(view, w, cx)
        });
        let view = workspace.unwrap();
        cx.update_window(handle.into(), |_, w, cx| {
            w.render_frame(cx);
            w.click("批量整理", cx);
            w.click("全选", cx);
            assert_eq!(view.read(cx).details.selected.len(), 2);
            w.click("排期", cx);
            w.click("确认排期", cx);
            assert!(view.read(cx).error.is_some());
            assert!(view.read(cx).todos.iter().all(|e| e.due.is_some()));
            w.click("清除日期", cx);
            assert!(view.read(cx).todos.iter().all(|e| e.due.is_none()));
            assert!(view.read(cx).details.selected.is_empty());
            w.click("结束整理", cx);
            assert!(!view.read(cx).details.batch);
        })
        .unwrap();
    }

    #[gpui_kit::test]
    fn inferred_due_and_undo_from_filtered_list(cx: &mut TestAppContext) {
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
            w.click("待完成", cx);
            w.click("todo-body", cx);
            w.input("明天整理周报", cx);
            w.click("添加事项", cx);
            assert_eq!(view.read(cx).todos[0].due, chrono::Local::now().date_naive().succ_opt());
            w.click("toggle", cx);
            assert!(view.read(cx).todos[0].done);
            w.click("撤销完成", cx);
            assert!(!view.read(cx).todos[0].done);
            assert!(view.read(cx).undo_toggle.is_none());
            let manual = chrono::Local::now().date_naive();
            view.update(cx, |this, cx| {
                this.set_date(Some(manual), w, cx);
                this.manual_due = true;
            });
            w.click("todo-body", cx);
            w.input("后天安排出差", cx);
            w.click("添加事项", cx);
            assert!(view.read(cx).todos.iter().any(|e| e.body == "后天安排出差" && e.due == Some(manual)));
        }).unwrap();
    }

    #[gpui_kit::test]
    fn wide_note_edit_and_cancel(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        let mut workspace = None;
        let handle = cx.open_window(size(px(1100.), px(700.)), |w, cx| {
            let view = cx.new(|cx| Workspace::new(Store::temporary().unwrap(), w, cx));
            workspace = Some(view.clone());
            Root::new(view, w, cx)
        });
        let view = workspace.unwrap();
        cx.update_window(handle.into(), |_, w, cx| {
            w.render_frame(cx);
            w.click("笔记", cx);
            w.click("note-body", cx);
            w.input("复核合同", cx);
            w.click("保存笔记", cx);
            w.click("编辑", cx);
            assert_eq!(view.read(cx).draft(cx).as_ref(), "复核合同");
            w.click("取消", cx);
            assert!(view.read(cx).draft(cx).is_empty());
            assert_eq!(view.read(cx).notes[0].body, "复核合同");
        }).unwrap();
    }

    #[gpui_kit::test]
    fn quick_plan_and_note_draft(cx: &mut TestAppContext) {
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
            w.click("笔记", cx);
            w.click("note-body", cx);
            w.input("复核合同", cx);
            w.click("保存笔记", cx);
            w.click("从笔记创建事项草稿", cx);
            assert_eq!(view.read(cx).draft(cx).as_ref(), "复核合同");
            assert!(view.read(cx).todos.is_empty());
            w.click("添加事项", cx);
            assert_eq!(view.read(cx).notes[0].body, "复核合同");
            w.click("添加星标", cx);
            w.click("快速改期", cx);
            w.click("明天", cx);
            assert_eq!(view.read(cx).todos[0].due, chrono::Local::now().date_naive().succ_opt());
            w.click("快速改期", cx);
            w.click("清除日期", cx);
            assert!(view.read(cx).todos[0].due.is_none());
            assert!(view.read(cx).todos[0].starred);
        }).unwrap();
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
            w.press("shift-enter", cx);
            w.input("- **投影仪**", cx);
            assert_eq!(view.read(cx).draft(cx).as_ref(), "预约会议室\n- **投影仪**");
            w.press("enter", cx);
        })
        .unwrap();
        // GPUI dispatches subscriptions after the enclosing window update.
        cx.run_until_parked();
        cx.update_window(handle.into(), |_, w, cx| {
            w.render_frame(cx);
            assert_eq!(view.read(cx).todos.len(), 1);
            assert_eq!(view.read(cx).todos[0].body, "预约会议室\n- **投影仪**");
            w.click("预览", cx);
            assert!(view.read(cx).entry_preview.is_some());
            w.click("返回列表", cx);
            w.click("toggle", cx);
            assert!(view.read(cx).todos[0].done);
            w.click("待完成", cx);
            assert!(w.try_find("toggle").is_none());
            w.click("已完成", cx);
            w.click("编辑", cx);
            assert_eq!(view.read(cx).draft(cx).as_ref(), "预约会议室\n- **投影仪**");
            w.click("取消", cx);
            w.click("删除", cx);
            assert_eq!(view.read(cx).todos.len(), 1);
            w.click("确认删除", cx);
            assert!(view.read(cx).todos.is_empty());
            w.click("笔记", cx);
            w.click("note-body", cx);
            w.input("开会记录", cx);
            w.click("标题", cx);
            w.click("预览草稿", cx);
            assert!(view.read(cx).entry_preview.is_some());
            w.click("继续编辑", cx);
            assert_eq!(view.read(cx).draft(cx).as_ref(), "## 开会记录");
            w.click("note-body", cx);
            w.dispatch_keystroke(Keystroke::parse("ctrl-enter").unwrap(), cx);
            assert_eq!(view.read(cx).notes[0].body, "## 开会记录");
            for _ in 0..3 {
                w.click("预览", cx);
                assert_eq!(view.read(cx).page, super::Page::Notes);
                assert!(view.read(cx).panels.is_empty());
                w.click("返回列表", cx);
            }
            w.render_frame(cx);
            assert!(view.read(cx).search.read(cx).focus_handle(cx).is_focused(w));
            w.click("note-body", cx);
            w.dispatch_keystroke(Keystroke::parse("ctrl-f").unwrap(), cx);
            assert!(view.read(cx).search.read(cx).focus_handle(cx).is_focused(w));
            w.render_frame(cx);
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
