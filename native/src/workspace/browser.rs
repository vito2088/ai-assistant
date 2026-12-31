use crate::workspace::appearance as palette;
mod assistant;
mod clipping;
mod commands;
mod history;
#[cfg(test)]
mod tests;
mod ui;

use super::{Page, Workspace};
use anyhow::{Result, ensure};
use assistant::{Plan, Snapshot};
use assistant_core::Store;
use gpui_kit::{
    component::input::{InputEvent, InputState},
    *,
};
use serde::{Deserialize, Serialize};
use std::rc::Rc;
use url::Url;
use webview::{NewWindowResponse, WebContext, WebView, WebViewBuilder};

#[derive(Clone, Deserialize, Serialize)]
struct Link {
    #[serde(default)]
    folder: String,
    label: String,
    url: String,
}

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default)]
struct Prefs {
    home: String,
    bookmarks: Vec<Link>,
    folders: Vec<String>,
    sidebar_bookmarks: bool,
    vertical: bool,
    hide_bookmarks: bool,
    compact: bool,
    engine: usize,
    zoom: Option<u16>,
}

const ENGINES: [(&str, &str); 3] = [
    ("必应", "https://www.bing.com/search"),
    ("Google", "https://www.google.com/search"),
    ("DuckDuckGo", "https://duckduckgo.com/"),
];

pub(super) fn allowed(input: &str) -> bool {
    Url::parse(input).is_ok_and(|u| {
        matches!(u.scheme(), "http" | "https")
            && u.host().is_some()
            && u.username().is_empty()
            && u.password().is_none()
    })
}

fn target(input: &str, engine: usize) -> Result<String> {
    let s = input.trim();
    ensure!(!s.is_empty(), "请输入网址或搜索词");
    let host = s.split(['/', '?', '#']).next().unwrap_or_default();
    let name = host.split(':').next().unwrap_or_default();
    let local = name == "localhost" || name == "127.0.0.1" || host.starts_with("[::1]");
    let address = if s.contains("://") {
        Url::parse(s)?
    } else if !s.contains(char::is_whitespace) && (local || name.contains('.')) {
        Url::parse(&format!("{}://{}", if local { "http" } else { "https" }, s))?
    } else {
        ensure!(Url::parse(s).is_err(), "只支持 HTTP 和 HTTPS");
        let mut url = Url::parse(ENGINES[engine % ENGINES.len()].1)?;
        url.query_pairs_mut().append_pair("q", s);
        url
    };
    ensure!(
        allowed(address.as_str()),
        "只支持不带账号密码的 HTTP 和 HTTPS 地址"
    );
    Ok(address.into())
}

struct Tab {
    clip: Rc<clipping::Clip>,
    id: usize,
    title: String,
    url: String,
    view: Option<Rc<WebView>>,
    loading: bool,
    typed: String,
}

impl Tab {
    fn blank(id: usize) -> Self {
        Self {
            clip: Default::default(),
            id,
            title: "新标签页".into(),
            url: String::new(),
            view: None,
            loading: false,
            typed: String::new(),
        }
    }
    fn hide(&self) {
        if let Some(v) = &self.view {
            let _ = v.set_visible(false);
        }
    }
}

enum Event {
    Create(usize),
    Popup(usize, String),
    Url(usize, String, bool),
    Title(usize, String),
    Snapshot(u64, String),
    Reply(u64, Result<Plan>),
}

#[derive(PartialEq, Clone, Copy)]
enum Panel {
    None,
    Settings,
    History,
    Assistant,
}

pub(super) struct Browser {
    tabs: Vec<Tab>,
    active: usize,
    next: usize,
    prefs: Prefs,
    address: Entity<InputState>,
    start_search: Entity<InputState>,
    visits: history::History,
    bookmark_title: Entity<InputState>,
    folder: Entity<InputState>,
    active_folder: Option<String>,
    home: Entity<InputState>,
    prompt: Entity<InputState>,
    pub(super) provider: assistant::Provider,
    base_url: Entity<InputState>,
    model: Entity<InputState>,
    key: Entity<InputState>,
    panel: Panel,
    tx: async_channel::Sender<Event>,
    epoch: u64,
    snapshot: Option<Snapshot>,
    plan: Option<Plan>,
    status: String,
}

impl Browser {
    pub(super) fn rail_tabs(&self) -> impl Iterator<Item = (usize, &str, bool)> {
        self.tabs.iter().enumerate().map(|(i,t)| (t.id, t.title.as_str(), self.active == i))
    }
    pub(super) fn new(store: &Store, window: &mut Window, cx: &mut Context<Workspace>) -> Self {
        let prefs = store
            .preference("browser")
            .ok()
            .flatten()
            .and_then(|raw| serde_json::from_str::<Prefs>(&raw).ok())
            .unwrap_or_default();
        let address =
            cx.new(|cx| InputState::new(window, cx).placeholder(palette::tr("搜索或输入网址")));
        let start_search = cx
            .new(|cx| InputState::new(window, cx).placeholder(palette::tr("输入网址或搜索关键词")));
        cx.subscribe_in(
            &start_search,
            window,
            |this, input, event: &InputEvent, w, cx| {
                if matches!(event, InputEvent::PressEnter { .. })
                    && this.page == Page::Browser
                    && this.browser.tab().view.is_none()
                {
                    let address = input.read(cx).value().to_string();
                    this.search_start_page(address, w, cx);
                }
            },
        )
        .detach();
        let home =
            cx.new(|cx| InputState::new(window, cx).placeholder(palette::tr("留空使用书签主页")));
        let provider = assistant::Provider::from_env();
        let base_url = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(palette::tr("服务地址，例如 http://localhost:11434/v1"))
        });
        let model = cx.new(|cx| InputState::new(window, cx).placeholder(palette::tr("模型名称")));
        let key = cx.new(|cx| {
            InputState::new(window, cx)
                .masked(true)
                .placeholder(palette::tr("API 密钥（可选，仅本次运行）"))
        });
        base_url.update(cx, |s, cx| s.set_value(provider.root.clone(), window, cx));
        model.update(cx, |s, cx| s.set_value(provider.model.clone(), window, cx));
        home.update(cx, |s, cx| s.set_value(prefs.home.clone(), window, cx));
        let prompt = cx.new(|cx| {
            InputState::new(window, cx).placeholder(palette::tr("总结这一页，或打开某个链接"))
        });
        cx.subscribe_in(&address, window, |this, _, event: &InputEvent, w, cx| {
            if this.page != Page::Browser {
                return;
            }
            let b = &mut this.browser;
            match event {
                InputEvent::PressEnter { .. } => b.go(w, cx),
                InputEvent::Change | InputEvent::Focus => {
                    let input = b.address.read(cx);
                    b.visits.suggesting = b.panel == Panel::None
                        && input.focus_handle(cx).is_focused(w)
                        && (input.value().is_empty() || input.value().as_ref() != b.tab().url);
                    b.visits.selected = None;
                    cx.notify();
                }
                InputEvent::Blur => {
                    b.visits.dismiss();
                    cx.notify();
                }
            }
        })
        .detach();
        let (tx, rx) = async_channel::unbounded();
        cx.spawn_in(window, async move |weak, cx| {
            let mut context = None;
            while let Ok(event) = rx.recv().await {
                if let Event::Create(id) = event {
                    // WebView2 pumps Windows messages during setup. Release GPUI's
                    // App borrow first so cursor timers and other UI tasks can run.
                    let Ok(Ok(Some((parent, tx)))) = cx.update(|w, cx| {
                        weak.update(cx, |this, _| {
                            this.browser.tabs.iter().find(|t| t.id == id)?;
                            let parent = raw_window_handle::HasWindowHandle::window_handle(w)
                                .map(|handle| handle.as_raw());
                            Some((parent, this.browser.tx.clone()))
                        })
                    }) else {
                        continue;
                    };
                    let result = parent.map_err(anyhow::Error::from).and_then(|raw| {
                        // SAFETY: obtained from the live parent on this UI thread
                        // immediately above, without yielding. Wry takes the handle
                        // synchronously to create its child window.
                        let parent = unsafe { raw_window_handle::WindowHandle::borrow_raw(raw) };
                        Self::create(id, tx, &mut context, &parent)
                    });
                    let _ = cx.update(|_, cx| weak.update(cx, |this, cx| {
                        let b = &mut this.browser;
                        let Some(tab) = b.tabs.iter_mut().find(|t| t.id == id) else {
                            return;
                        };
                        // The user may have submitted another URL during setup.
                        match result.and_then(|view| {
                            view.zoom(f64::from(b.prefs.zoom.unwrap_or(100).clamp(50, 200)) / 100.)?;
                            view.load_url(&tab.url)?;
                            Ok(view)
                        }) {
                            Ok(view) => tab.view = Some(Rc::new(view)),
                            Err(e) => {
                                tab.loading = false;
                                if b.tab().id == id {
                                    b.status = format!("无法加载网页 · {e}");
                                }
                            }
                        }
                        cx.notify();
                    }));
                    continue;
                }
                if !matches!(
                    cx.update(|w, cx| weak.update(cx, |this, cx| {
                        if this.page == Page::Browser || !matches!(event, Event::Popup(..)) {
                            this.browser.receive(event, &this.store, w, cx)
                        }
                    })),
                    Ok(Ok(()))
                ) {
                    break;
                }
            }
        })
        .detach();
        Self {
            tabs: vec![Tab::blank(1)],
            active: 0,
            next: 2,
            prefs,
            address,
            start_search,
            visits: history::History::new(store, window, cx),
            bookmark_title: cx
                .new(|cx| InputState::new(window, cx).placeholder("输入新的书签名称")),
            folder: cx.new(|cx| {
                InputState::new(window, cx).placeholder(palette::tr("文件夹名称，留空移回未分类"))
            }),
            active_folder: None,
            home,
            prompt,
            provider,
            base_url,
            model,
            key,
            panel: Panel::None,
            tx,
            epoch: 0,
            snapshot: None,
            plan: None,
            status: String::new(),
        }
    }
    pub(super) fn hide(&mut self) {
        self.visits.dismiss();
        self.tab().hide();
    }
    fn tab(&self) -> &Tab {
        &self.tabs[self.active]
    }
    fn invalidate(&mut self) {
        self.epoch += 1;
        self.plan = None;
        self.snapshot = None;
        self.status.clear();
    }
    fn receive(
        &mut self,
        event: Event,
        store: &Store,
        w: &mut Window,
        cx: &mut Context<Workspace>,
    ) {
        match event {
            Event::Popup(id, url) => {
                if self.tab().id != id
                    || self.panel != Panel::None
                    || self.tab().view.is_none()
                    || !allowed(&url)
                {
                    return;
                }
                self.add_tab_with_url(url, w, cx);
            }
            Event::Title(id, title) => {
                if let Some(tab) = self.tabs.iter_mut().find(|t| t.id == id) {
                    tab.title = title.chars().take(120).collect();
                    if !tab.loading {
                        self.visits.title(store, &tab.url, &tab.title);
                    }
                }
            }
            Event::Url(id, url, loading) if allowed(&url) => {
                if let Some(i) = self.tabs.iter().position(|t| t.id == id) {
                    self.tabs[i].loading = loading;
                    if !loading {
                        let tab = &mut self.tabs[i];
                        self.visits
                            .record(store, &url, &tab.title, std::mem::take(&mut tab.typed));
                    }
                    let old = std::mem::replace(&mut self.tabs[i].url, url.clone());
                    if i == self.active {
                        self.invalidate();
                        if !loading && self.panel == Panel::Assistant {
                            self.status = "页面已加载，点击重新读取更新预览".into();
                        }
                        if self.address.read(cx).value().as_ref() == old
                            || !self.address.read(cx).focus_handle(cx).is_focused(w)
                        {
                            self.address.update(cx, |s, cx| s.set_value(url, w, cx));
                        }
                    }
                }
            }
            Event::Snapshot(epoch, raw) if epoch == self.epoch => {
                match Snapshot::parse(&raw, &self.tab().url) {
                    Ok(s) => {
                        self.snapshot = Some(s);
                        self.status.clear();
                    }
                    Err(e) => self.status = e.to_string(),
                }
            }
            Event::Reply(epoch, reply) if epoch == self.epoch => {
                self.status.clear();
                match reply {
                    Ok(Plan::Answer { text }) => self.status = text,
                    Ok(p) => self.plan = Some(p),
                    Err(e) => self.status = e.to_string(),
                }
            }
            _ => return,
        }
        cx.notify();
    }

    fn create(
        id: usize,
        tx: async_channel::Sender<Event>,
        context: &mut Option<WebContext>,
        w: &raw_window_handle::WindowHandle<'_>,
    ) -> Result<WebView> {
        let popup = tx.clone();
        let load = tx.clone();
        let title = tx;
        let ctx = context.get_or_insert_with(|| {
            WebContext::new(
                dirs::data_local_dir().map(|d| d.join("com.myassistant.native").join("webview")),
            )
        });
        let v = WebViewBuilder::new_with_web_context(ctx)
            .with_initialization_script(include_str!("browser/menu.js"))
            .with_visible(false)
            .with_focused(false)
            .with_incognito(cfg!(test) || std::env::args_os().any(|a| a == "--temporary"))
            .with_navigation_handler(|url| allowed(&url))
            .with_new_window_req_handler(move |url, _| {
                // Handle the request as a tab inside the workspace.
                if url.len() <= 8192 && allowed(&url) {
                    let _ = popup.try_send(Event::Popup(id, url));
                }
                NewWindowResponse::Deny
            })
            .with_on_page_load_handler(move |event, url| {
                let _ = load.try_send(Event::Url(
                    id,
                    url,
                    matches!(event, webview::PageLoadEvent::Started),
                ));
            })
            .with_document_title_changed_handler(move |value| {
                let _ = title.try_send(Event::Title(id, value));
            })
            .build_as_child(w)?;
        Ok(v)
    }
    fn go(&mut self, w: &mut Window, cx: &mut Context<Workspace>) {
        let typed = self.address.read(cx).value().to_string();
        match target(&typed, self.prefs.engine) {
            Ok(url) => {
                self.open(url, w, cx);
                if self.status.is_empty() {
                    self.tabs[self.active].typed = typed;
                }
            }
            Err(e) => {
                self.status = e.to_string();
                cx.notify();
            }
        }
    }
    fn open(&mut self, url: String, w: &mut Window, cx: &mut Context<Workspace>) {
        self.invalidate();
        self.visits.dismiss();
        self.panel = Panel::None;
        if url.is_empty() {
            self.tabs[self.active] = Tab::blank(self.next);
            self.next += 1;
        } else if !allowed(&url) {
            self.status = "无法打开这个地址".into();
        } else {
            let result = if let Some(v) = &self.tab().view {
                v.load_url(&url).map_err(anyhow::Error::from)
            } else if self.tab().loading {
                Ok(())
            } else {
                self.tx.try_send(Event::Create(self.tab().id))
                    .map_err(|_| anyhow::anyhow!("浏览器已关闭"))
            };
            match result {
                Ok(()) => {
                    let tab = &mut self.tabs[self.active];
                    tab.title = Url::parse(&url)
                        .ok()
                        .and_then(|u| u.host_str().map(str::to_owned))
                        .unwrap_or_default();
                    tab.url = url.clone();
                    tab.loading = true;
                    tab.typed.clear();
                }
                Err(e) => self.status = format!("无法加载网页 · {e}"),
            }
        }
        self.address.update(cx, |s, cx| s.set_value(url, w, cx));
        cx.notify();
    }
    fn select(&mut self, index: usize, w: &mut Window, cx: &mut Context<Workspace>) {
        self.hide();
        self.active = index;
        self.start_search.update(cx, |s, cx| s.set_value("", w, cx));
        self.invalidate();
        self.visits.dismiss();
        self.panel = Panel::None;
        self.address
            .update(cx, |s, cx| s.set_value(self.tab().url.clone(), w, cx));
        cx.notify();
    }
    fn add_tab_with_url(&mut self, url: String, w: &mut Window, cx: &mut Context<Workspace>) {
        self.tabs.push(Tab::blank(self.next));
        self.next += 1;
        self.select(self.tabs.len() - 1, w, cx);
        if !url.is_empty() {
            self.open(url, w, cx);
        } else {
            self.start_search.update(cx, |s, cx| s.focus(w, cx));
        }
    }
    fn add_tab(&mut self, w: &mut Window, cx: &mut Context<Workspace>) {
        self.add_tab_with_url(self.prefs.home.clone(), w, cx);
    }
    fn close(&mut self, index: usize, w: &mut Window, cx: &mut Context<Workspace>) {
        self.hide();
        self.tabs.remove(index);
        if self.tabs.is_empty() {
            self.tabs.push(Tab::blank(self.next));
            self.next += 1;
        }
        self.active = self
            .active
            .saturating_sub(usize::from(index < self.active))
            .min(self.tabs.len() - 1);
        self.select(self.active, w, cx);
    }
    fn capture(&mut self) {
        self.invalidate();
        self.panel = Panel::Assistant;
        if self.tab().loading {
            self.status = "页面正在加载，请在加载完成后点击重新读取".into();
            return;
        }
        let Some(v) = self.tab().view.clone() else {
            self.status = "请先打开网页".into();
            return;
        };
        let tx = self.tx.clone();
        let epoch = self.epoch;
        self.status = "正在读取页面…".into();
        if let Ok(url) = v.url() {
            self.tabs[self.active].url = url;
        }
        if let Err(e) =
            v.evaluate_script_with_callback(include_str!("browser/page.js"), move |raw| {
                let _ = tx.try_send(Event::Snapshot(epoch, raw));
            })
        {
            self.status = e.to_string();
        }
    }
    pub(super) fn show_settings(&mut self) {
        self.hide();
        self.invalidate();
        self.panel = Panel::Settings;
    }
    fn ask(&mut self, cx: &App) {
        let Some(snapshot) = self.snapshot.clone() else {
            return;
        };
        let task = self.prompt.read(cx).value().trim().to_owned();
        if task.is_empty() {
            self.status = "请输入问题或操作要求".into();
            return;
        }
        if self.tab().view.as_ref().and_then(|v| v.url().ok()).as_ref() != Some(&snapshot.url) {
            self.invalidate();
            self.status = "网页已变化，请重新读取".into();
            return;
        }
        self.epoch += 1;
        let epoch = self.epoch;
        self.plan = None;
        self.status = "等待模型回复…".into();
        let tx = self.tx.clone();
        let provider = self.provider.clone();
        std::thread::spawn(move || {
            let _ = tx.try_send(Event::Reply(
                epoch,
                assistant::ask(provider, snapshot, task),
            ));
        });
    }
    fn execute(&mut self, w: &mut Window, cx: &mut Context<Workspace>) {
        let Some(plan) = self.plan.take() else {
            return;
        };
        let (Some(page), Some(view)) = (&self.snapshot, &self.tab().view) else {
            return;
        };
        if view.url().ok().as_ref() != Some(&page.url) {
            self.invalidate();
            self.status = "网页已变化，请重新读取".into();
            return;
        }
        match plan {
            Plan::Open { index } => self.open(page.links[index - 1].url.clone(), w, cx),
            Plan::Down {} | Plan::Up {} => {
                let js = if matches!(plan, Plan::Down {}) {
                    "window.scrollBy(0,innerHeight*.8)"
                } else {
                    "window.scrollBy(0,-innerHeight*.8)"
                };
                self.status = match view.evaluate_script(js) {
                    Ok(()) => "已执行翻页".into(),
                    Err(e) => e.to_string(),
                };
            }
            _ => {}
        }
    }
}

impl Workspace {
    fn save_browser(&mut self, cx: &mut Context<Self>) {
        let result = serde_json::to_string(&self.browser.prefs)
            .map_err(anyhow::Error::from)
            .and_then(|value| self.store.set_preference("browser", &value));
        if let Err(e) = result {
            self.browser.status = e.to_string();
        }
        cx.notify();
    }
}
