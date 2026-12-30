use super::*;
use anyhow::{Result, bail, ensure};
use assistant_protocol::SystemAppAction as Action;
use serde_json::{Value, json};

#[cfg(windows)]
mod icons;
#[cfg(windows)]
mod platform {
    // Keep registry matching, protected entries and registered uninstallers in sync.
    include!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/src/windows/system_apps/windows.rs"
    ));
}

const PAGE_SIZE: usize = 10;

#[derive(Clone, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct SystemApp {
    id: String,
    name: String,
    publisher: String,
    version: String,
    can_open: bool,
    uninstall: String,
    #[serde(default)]
    icon_path: String,
    #[serde(skip)]
    icon: Option<Arc<Image>>,
}

impl SystemApp {
    fn matches(&self, q: &str) -> bool {
        q.is_empty()
            || [&self.name, &self.publisher, &self.version]
                .iter()
                .any(|s| s.to_lowercase().contains(q))
    }
    fn allows(&self, action: Action) -> bool {
        match action {
            Action::Open => self.can_open,
            Action::Uninstall => self.uninstall == "registered",
            _ => false,
        }
    }
}

#[derive(Default)]
pub(in crate::workspace) struct Apps {
    open: bool,
    loaded: bool,
    loading: bool,
    acting: bool,
    failed: bool,
    notice: Option<&'static str>,
    items: Vec<SystemApp>,
    generation: u32,
    page: usize,
    review: Option<(Action, Option<u64>)>,
}

impl Apps {
    pub(in crate::workspace) fn search_changed(&mut self) {
        self.page = 0;
        self.review = None;
    }
    pub(in crate::workspace) fn leave(&mut self) {
        self.open = false;
        self.search_changed();
    }
    fn results(&self, query: &str) -> Vec<(u64, &SystemApp)> {
        let q = query.trim().to_lowercase();
        self.items
            .iter()
            .enumerate()
            .filter(|(_, app)| app.matches(&q))
            .map(|(i, app)| (((self.generation as u64) << 32) | (i as u64 + 1), app))
            .collect()
    }
    fn resolve(&self, query: &str, action: Action, id: Option<u64>) -> Result<Option<&SystemApp>> {
        if action == Action::Settings {
            ensure!(id.is_none(), "系统设置无需应用编号");
            return Ok(None);
        }
        let row = self
            .results(query)
            .into_iter()
            .skip(self.page * PAGE_SIZE)
            .take(PAGE_SIZE)
            .find(|(key, app)| Some(*key) == id && app.allows(action));
        let Some((_, app)) = row else {
            bail!("应用已失效或不支持该操作")
        };
        Ok(Some(app))
    }
}

impl Workspace {
    pub(in crate::workspace) fn system_apps_visible(&self) -> bool {
        self.page == Page::Tools && self.utility.apps.open && self.layout.feature("systemApps")
    }
    pub(in crate::workspace) fn system_apps_state(&self, cx: &App) -> Value {
        if !self.system_apps_visible() {
            return json!({"open":false});
        }
        let s = &self.utility.apps;
        let results = s.results(&self.search.read(cx).value());
        let rows: Vec<_> = results.iter().skip(s.page * PAGE_SIZE).take(PAGE_SIZE)
            .map(|(key, item)| json!({"id":key,"can_open":item.can_open,"uninstall":item.uninstall,"icon":item.icon.is_some()})).collect();
        json!({"open":true,"supported":cfg!(windows),"loading":s.loading,"acting":s.acting,"failed":s.failed,
            "total":results.len(),"page":s.page+1,"pages":results.len().div_ceil(PAGE_SIZE).max(1),
            "pending":s.review.map(|(a,_)|a),"selected":s.review.and_then(|(_,id)|id),"rows":rows})
    }
    pub(in crate::workspace) fn system_apps_command(
        &mut self,
        command: Command,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<Value> {
        if matches!(command, Command::SystemAppsState {}) {
            return Ok(self.system_apps_state(cx));
        }
        ensure!(
            self.page == Page::Tools && self.layout.feature("systemApps"),
            "请先打开应用并启用系统应用"
        );
        let s = &mut self.utility.apps;
        ensure!(
            s.open || matches!(command, Command::SystemAppsList { .. }),
            "请先打开系统应用"
        );
        match command {
            Command::SystemAppsList { refresh } => {
                if !s.open {
                    self.search
                        .update(cx, |input, cx| input.set_value("", w, cx));
                    self.utility.power = false;
                    s.open = true;
                    s.search_changed();
                }
                if !s.loading && !s.acting && (refresh || !s.loaded) {
                    self.load_system_apps(cx);
                }
            }
            Command::SystemAppsPage { page } => {
                let total = s.results(&self.search.read(cx).value()).len();
                ensure!(
                    !s.loading && (1..=total.div_ceil(PAGE_SIZE).max(1)).contains(&page),
                    "应用页码无效"
                );
                s.page = page - 1;
                s.review = None;
            }
            Command::SystemAppsAction {
                action: Action::Cancel | Action::Back,
                id: Some(_),
            } => bail!("此操作无需应用编号"),
            Command::SystemAppsAction {
                action: Action::Back,
                ..
            } => {
                s.leave();
                self.search
                    .update(cx, |input, cx| input.set_value("", w, cx));
            }
            Command::SystemAppsAction {
                action: Action::Cancel,
                ..
            } => s.review = None,
            Command::SystemAppsAction { action, id } => {
                ensure!(
                    cfg!(windows) && !s.loading && !s.acting && s.review.is_none(),
                    "当前无法操作系统应用"
                );
                s.resolve(&self.search.read(cx).value(), action, id)?;
                s.review = Some((action, id));
                s.notice = None;
            }
            _ => bail!("无效的系统应用操作"),
        }
        cx.notify();
        Ok(self.system_apps_state(cx))
    }

    fn load_system_apps(&mut self, cx: &mut Context<Self>) {
        let s = &mut self.utility.apps;
        s.search_changed();
        s.generation = s.generation.wrapping_add(1);
        s.failed = false;
        s.notice = None;
        s.items.clear();
        #[cfg(not(windows))]
        {
            let _ = cx;
            s.notice = Some("系统应用管理仅支持 Windows");
        }
        #[cfg(windows)]
        {
            let generation = s.generation;
            s.loading = true;
            cx.spawn(async move |weak, cx| {
                let result = cx
                    .background_executor()
                    .spawn(async { platform::list() })
                    .await;
                let mut sources = Vec::new();
                let _ = weak.update(cx, |this, cx| {
                    let s = &mut this.utility.apps;
                    if s.generation != generation {
                        return;
                    }
                    s.loading = false;
                    match result {
                        Ok(items) => {
                            s.loaded = true;
                            s.items = items;
                            sources = s
                                .items
                                .iter()
                                .enumerate()
                                .map(|(i, app)| (i, app.id.clone(), app.icon_path.clone()))
                                .collect();
                        }
                        Err(_) => {
                            s.loaded = false;
                            s.failed = true;
                            s.notice = Some("无法读取系统应用，请刷新后重试");
                        }
                    }
                    cx.notify();
                });
                for batch in sources.chunks(12) {
                    let batch = batch.to_vec();
                    let icons = cx
                        .background_executor()
                        .spawn(async move { icons::load(batch) })
                        .await;
                    if weak
                        .update(cx, |this, cx| {
                            let s = &mut this.utility.apps;
                            if s.generation != generation {
                                return false;
                            }
                            for (i, bytes) in icons {
                                s.items[i].icon =
                                    Some(Arc::new(Image::from_bytes(ImageFormat::Png, bytes)));
                            }
                            if s.open {
                                cx.notify();
                            }
                            true
                        })
                        .ok()
                        != Some(true)
                    {
                        break;
                    }
                }
            })
            .detach();
        }
    }

    #[cfg(windows)]
    fn confirm_system_app(&mut self, expected: (Action, Option<u64>), cx: &mut Context<Self>) {
        if !self.system_apps_visible() {
            return;
        }
        let s = &mut self.utility.apps;
        if s.loading || s.acting || s.review != Some(expected) {
            return;
        }
        let (action, id) = expected;
        let Ok(row) = s.resolve(&self.search.read(cx).value(), action, id) else {
            return;
        };
        let row = row.cloned();
        s.review = None;
        s.acting = true;
        s.failed = false;
        cx.notify();
        cx.spawn(async move |weak, cx| {
            let ok = cx
                .background_executor()
                .spawn(async move {
                    if let Some(app) = row {
                        // The OS inventory may have changed since the review was opened.
                        let Ok(live) = platform::list() else {
                            return false;
                        };
                        let mut matching = live.iter().filter(|item| item.id == app.id);
                        let Some(item) = matching.next() else {
                            return false;
                        };
                        if matching.next().is_some()
                            || !item.allows(action)
                            || item.name != app.name
                            || item.version != app.version
                            || item.publisher != app.publisher
                        {
                            return false;
                        }
                        let mode = if action == Action::Uninstall {
                            "uninstall"
                        } else {
                            "open"
                        };
                        platform::action(&app.id, mode).is_ok()
                    } else {
                        action == Action::Settings && platform::action("", "settings").is_ok()
                    }
                })
                .await;
            let _ = weak.update(cx, |this, cx| {
                let s = &mut this.utility.apps;
                s.acting = false;
                s.failed = !ok;
                s.notice = Some(if !ok {
                    "未能启动，请刷新应用列表后重试"
                } else if action == Action::Uninstall {
                    "已请求启动卸载程序，完成后请刷新列表"
                } else {
                    "已发送打开请求"
                });
                cx.notify();
            });
        })
        .detach();
    }
}

impl Workspace {
    pub(super) fn system_apps_panel(&self, cx: &mut Context<Self>) -> Div {
        let s = &self.utility.apps;
        let q = self.search.read(cx).value();
        let results = s.results(&q);
        let pages = results.len().div_ceil(PAGE_SIZE).max(1);
        let page = s.page + 1;
        let enabled = !s.loading && !s.acting && s.review.is_none() && cfg!(windows);
        let mut content = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .gap_2()
            .child(detail_bar().child(self.apps_header(true, cx).flex_1().min_w_0()))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .text_sm()
                    .child(
                        div()
                            .flex_1()
                            .text_color(palette::ink(MUTED))
                            .child(format!("{} · {}", palette::tr("系统应用"), results.len())),
                    )
                    .flex_wrap()
                    .when(enabled, |d| {
                        d.child(
                            action("刷新", ACCENT).on_click(cx.listener(|this, _, w, cx| {
                                this.invoke(Command::SystemAppsList { refresh: true }, w, cx)
                            })),
                        )
                        .child(
                            action("Windows 应用设置", ACCENT).on_click(cx.listener(
                                |this, _, w, cx| {
                                    this.invoke(
                                        Command::SystemAppsAction {
                                            action: Action::Settings,
                                            id: None,
                                        },
                                        w,
                                        cx,
                                    )
                                },
                            )),
                        )
                    })
                    .when(s.loading, |d| d.child("正在读取系统应用…"))
                    .when(s.acting, |d| d.child("正在核对系统应用…"))
                    .when_some(s.notice, |d, text| {
                        d.child(
                            div()
                                .text_xs()
                                .text_color(palette::ink(if s.failed { RED } else { MUTED }))
                                .child(text),
                        )
                    }),
            );
        if let Some(expected @ (op, id)) = s.review {
            let app = s.resolve(&q, op, id).ok().flatten();
            let label = match op {
                Action::Open => "确认打开",
                Action::Uninstall => "启动卸载程序",
                _ => "打开系统设置",
            };
            let panel =
                div()
                    .p_4()
                    .rounded_lg()
                    .bg(palette::ink(0xf6f8fc))
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(
                        app.map_or_else(|| "Windows 应用设置".into(), |item| item.name.clone()),
                    ))
                    .when_some(app, |d, app| {
                        d.child(
                            div()
                                .text_sm()
                                .text_color(palette::ink(MUTED))
                                .child(format!("{}  {}", app.publisher, app.version)),
                        )
                    })
                    .child(div().text_sm().child(match op {
                        Action::Uninstall => {
                            "将运行此应用登记的卸载程序，可能删除程序及其数据。确认继续？"
                        }
                        Action::Open => "将从 Windows 开始菜单启动此应用。",
                        _ => "将打开 Windows 设置中的已安装应用列表。",
                    }))
                    .child(
                        div()
                            .flex()
                            .justify_end()
                            .gap_2()
                            .child(action("取消", INK).on_click(cx.listener(|this, _, w, cx| {
                                this.invoke(
                                    Command::SystemAppsAction {
                                        action: Action::Cancel,
                                        id: None,
                                    },
                                    w,
                                    cx,
                                )
                            })))
                            .map(|d| {
                                #[cfg(windows)]
                                let d = d.child(
                                    confirmation_button(label, op == Action::Uninstall).on_click(
                                        cx.listener(move |this, _, _, cx| {
                                            this.confirm_system_app(expected, cx)
                                        }),
                                    ),
                                );
                                d
                            }),
                    );
            return content.child(panel);
        }
        let mut list = div()
            .id(("system-app-list", s.page))
            .flex_1()
            .min_h_0()
            .overflow_y_scroll();
        if s.loaded && results.is_empty() && !s.loading {
            list = list.child(
                div()
                    .py_5()
                    .text_sm()
                    .text_color(palette::ink(MUTED))
                    .child("没有符合条件的应用"),
            );
        }
        for (id, app) in results.into_iter().skip(s.page * PAGE_SIZE).take(PAGE_SIZE) {
            let info = [&app.publisher, &app.version]
                .into_iter()
                .filter(|s| !s.is_empty())
                .cloned()
                .collect::<Vec<_>>()
                .join(" · ");
            let mut row = div()
                .id(("system-app", id))
                .flex()
                .items_center()
                .gap_2()
                .py_2()
                .px_2()
                .mb_1()
                .rounded_lg()
                .border_1()
                .bg(palette::surface())
                .border_color(palette::ink(LINE))
                .text_sm()
                .child(
                    div()
                        .size(px(38.))
                        .flex_shrink_0()
                        .rounded_md()
                        .bg(palette::ink(TINT))
                        .text_color(palette::ink(ACCENT))
                        .flex()
                        .items_center()
                        .justify_center()
                        .when_some(app.icon.clone(), |d, icon| d.child(img(icon).size(px(34.))))
                        .when(app.icon.is_none(), |d| {
                            d.child(app.name.chars().next().unwrap_or('•').to_string())
                        }),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(
                            div()
                                .font_weight(FontWeight::SEMIBOLD)
                                .truncate()
                                .child(app.name.clone()),
                        )
                        .when(!info.is_empty(), |d| {
                            d.child(
                                div()
                                    .truncate()
                                    .text_xs()
                                    .text_color(palette::ink(MUTED))
                                    .child(info),
                            )
                        }),
                );
            if enabled {
                for (op, label) in [
                    (Action::Open, "打开"),
                    (Action::Uninstall, "卸载"),
                    (Action::Settings, "系统设置"),
                ] {
                    let settings = op == Action::Settings && app.uninstall == "settings";
                    if !settings && !app.allows(op) {
                        continue;
                    }
                    row = row.child(
                        action(label, if op == Action::Uninstall { RED } else { ACCENT }).on_click(
                            cx.listener(move |this, _, w, cx| {
                                this.invoke(
                                    Command::SystemAppsAction {
                                        action: op,
                                        id: (!settings).then_some(id),
                                    },
                                    w,
                                    cx,
                                )
                            }),
                        ),
                    );
                }
            }
            if app.uninstall == "protected" {
                row = row.child(
                    div()
                        .text_xs()
                        .text_color(palette::ink(MUTED))
                        .child("受保护"),
                );
            }
            list = list.child(row);
        }
        content = content.child(list);
        content.when(pages > 1, |d| {
            d.child(
                div()
                    .flex()
                    .flex_shrink_0()
                    .justify_end()
                    .items_center()
                    .text_xs()
                    .gap_2()
                    .when(page > 1, |d| {
                        d.child(action("上一页", ACCENT).on_click(cx.listener(
                            move |this, _, w, cx| {
                                this.invoke(Command::SystemAppsPage { page: page - 1 }, w, cx)
                            },
                        )))
                    })
                    .child(format!("{page} / {pages}"))
                    .when(page < pages, |d| {
                        d.child(action("下一页", ACCENT).on_click(cx.listener(
                            move |this, _, w, cx| {
                                this.invoke(Command::SystemAppsPage { page: page + 1 }, w, cx)
                            },
                        )))
                    }),
            )
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{Action, Apps, Command, Page, SystemApp, Workspace};
    use assistant_core::Store;
    use gpui_kit::{AppContext, TestAppContext, base::Root, px, size, test::TestWindowExt};

    fn sample() -> Apps {
        Apps {
            generation: 3,
            loaded: true,
            items: (0..12)
                .map(|i| SystemApp {
                    id: format!("registry:private-{i}"),
                    name: format!("App {i}"),
                    publisher: "Demo Vendor".into(),
                    version: format!("1.0.{i}"),
                    can_open: i == 0,
                    uninstall: match i {
                        0 => "registered",
                        1 => "protected",
                        _ => "settings",
                    }
                    .into(),
                    icon_path: "C:/private/icon.exe".into(),
                    icon: None,
                })
                .collect(),
            ..Default::default()
        }
    }

    #[test]
    fn system_app_review_checks_permissions_filter_and_generation() {
        let mut s = sample();
        let first = s.results("")[0].0;
        assert_eq!(s.results("vendor").len(), 12);
        assert_eq!(s.results("1.0.11").len(), 1);
        assert!(s.resolve("", Action::Uninstall, Some(first)).is_ok());
        assert!(s.resolve("", Action::Uninstall, Some(first + 1)).is_err());
        assert!(s.resolve("", Action::Uninstall, Some(first + 2)).is_err());
        assert!(s.resolve("", Action::Open, Some(first + 1)).is_err());
        assert!(s.resolve("absent", Action::Open, Some(first)).is_err());
        assert!(s.resolve("", Action::Settings, Some(first)).is_err());
        s.page = 1;
        assert!(s.resolve("", Action::Open, Some(first)).is_err());
        s.page = 0;
        s.generation += 1;
        assert!(s.resolve("", Action::Open, Some(first)).is_err());
    }

    #[cfg(windows)]
    #[gpui_kit::test]
    fn system_apps_only_review_and_cancel(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        let mut workspace = None;
        let handle = cx.open_window(size(px(760.), px(540.)), |w, cx| {
            let view = cx.new(|cx| Workspace::new(Store::temporary().unwrap(), w, cx));
            workspace = Some(view.clone());
            Root::new(view, w, cx)
        });
        let view = workspace.unwrap();
        cx.update_window(handle.into(), |_, w, cx| {
            view.update(cx, |this, cx| {
                this.navigate(Page::Tools, w, cx);
                this.utility.apps = sample();
                let response = this
                    .system_apps_command(Command::SystemAppsList { refresh: false }, w, cx)
                    .unwrap();
                assert_eq!(response["rows"].as_array().unwrap().len(), 10);
                assert!(!response.to_string().contains("private"));
                let id = response["rows"][0]["id"].as_u64();
                let result = this
                    .system_apps_command(
                        Command::SystemAppsAction {
                            action: Action::Uninstall,
                            id,
                        },
                        w,
                        cx,
                    )
                    .unwrap();
                assert_eq!(result["pending"], "uninstall");
                assert_eq!(result["acting"], false);
                assert!(
                    this.system_apps_command(
                        Command::SystemAppsAction {
                            action: Action::Open,
                            id
                        },
                        w,
                        cx
                    )
                    .is_err()
                );
            });
            w.render_frame(cx);
            assert!(w.try_find("启动卸载程序").is_some());
            w.click("取消", cx);
            w.render_frame(cx);
            assert!(view.read(cx).utility.apps.review.is_none());
            w.click("下一页", cx);
            assert_eq!(view.read(cx).utility.apps.page, 1);
            w.click("返回内置应用", cx);
            assert!(!view.read(cx).utility.apps.open);
        })
        .unwrap();
    }
}
