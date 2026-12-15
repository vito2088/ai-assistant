pub(crate) mod bookmarks;
mod navigation;

use serde::{Deserialize, Serialize};
use tauri::{
    webview::{NewWindowResponse, WebviewBuilder},
    AppHandle, Emitter, EventTarget, LogicalPosition, LogicalSize, Manager, Rect, Url, WebviewUrl,
};

const PREFIX: &str = "browser-tab-";

pub(crate) fn is_tab(label: &str) -> bool {
    label.starts_with(PREFIX)
}

fn label(id: u32) -> String {
    format!("{PREFIX}{id}")
}

#[derive(Clone, Serialize)]
struct TabEvent {
    id: u32,
    url: Option<String>,
    title: Option<String>,
    loading: Option<bool>,
    popup: bool,
}

impl TabEvent {
    fn send(self, app: &AppHandle) {
        let _ = app.emit_to(EventTarget::webview("main"), "browser-tab-update", self);
    }
}

#[tauri::command]
pub(crate) async fn browser_navigate(app: AppHandle, id: u32, url: String) -> Result<(), String> {
    let url = Url::parse(&url).map_err(|error| error.to_string())?;
    let dev = app.config().build.dev_url.clone();
    if !navigation::allowed(&url, dev.as_ref()) {
        return Err("无法在应用内打开此地址".into());
    }
    let tab_label = label(id);
    if let Some(webview) = app.get_webview(&tab_label) {
        return webview.navigate(url).map_err(|error| error.to_string());
    }
    let popup_app = app.clone();
    let nav_origin = dev.clone();
    let page_origin = dev.clone();
    let locale = crate::get_setting(app.clone(), "ui_language".into()).ok().flatten();
    let language = match locale.as_deref() {
        Some("en") => "en",
        Some("es") => "es",
        _ => "zh-CN",
    };
    // A tab-private popup marker keeps remote documents outside the Tauri IPC
    // allowlist. Only these four actions can target the originating tab.
    let channel = format!("about:blank#menu-{}/", uuid::Uuid::new_v4());
    let menu = include_str!("page-menu.js");
    let builder = WebviewBuilder::new(tab_label, WebviewUrl::External(url))
        .focused(false)
        .devtools(true)
        .initialization_script_for_all_frames(format!("{menu}('{channel}', '{language}');"))
        .on_navigation(move |url| navigation::allowed(url, nav_origin.as_ref()))
        .on_new_window(move |url, _| {
            if let Some(name) = url.as_str().strip_prefix(&channel) {
                let action = match name {
                    "back" => Action::Back,
                    "forward" => Action::Forward,
                    "reload" => Action::Reload,
                    "inspect" => Action::Devtools,
                    _ => return NewWindowResponse::Deny,
                };
                let _ = browser_action(popup_app.clone(), id, action);
                return NewWindowResponse::Deny;
            }
            if navigation::allowed(&url, dev.as_ref()) {
                TabEvent {
                    id,
                    url: Some(url.to_string()),
                    title: None,
                    loading: None,
                    popup: true,
                }
                .send(&popup_app);
            }
            NewWindowResponse::Deny
        })
        .on_page_load(move |webview, event| {
            if navigation::allowed(event.url(), page_origin.as_ref()) {
                let loading = matches!(event.event(), tauri::webview::PageLoadEvent::Started);
                TabEvent {
                    id,
                    url: Some(event.url().to_string()),
                    title: None,
                    loading: Some(loading),
                    popup: false,
                }
                .send(webview.app_handle());
            }
        })
        .on_document_title_changed(move |webview, title| {
            TabEvent {
                id,
                url: None,
                title: Some(title.chars().take(500).collect()),
                loading: None,
                popup: false,
            }
            .send(webview.app_handle());
        });
    #[cfg(not(target_os = "macos"))]
    let builder = {
        let profile = app
            .path()
            .app_local_data_dir()
            .map_err(|error| error.to_string())?
            .join("browser-profile");
        std::fs::create_dir_all(&profile).map_err(|error| error.to_string())?;
        builder.data_directory(profile)
    };
    #[cfg(target_os = "macos")]
    let builder = builder.incognito(true);
    let window = app.get_window("main").ok_or("找不到主窗口")?;
    let webview = window
        .add_child(
            builder,
            LogicalPosition::new(-8.0, -8.0),
            LogicalSize::new(1.0, 1.0),
        )
        .map_err(|error| error.to_string())?;
    webview.hide().map_err(|error| error.to_string())
}

#[derive(Deserialize)]
pub(crate) struct Bounds {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    overlay: Option<Overlay>,
}

#[derive(Deserialize)]
struct Overlay {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

// Wry gives each child WebView2 its own container HWND. Cut the menu out
// of that container so both painting and pointer input reach the shell.
#[cfg(windows)]
fn clip_dropdown(view: &tauri::Webview, overlay: Option<Overlay>) -> tauri::Result<()> {
    use windows::Win32::{
        Foundation::{HWND, RECT},
        Graphics::Gdi::{
            CombineRgn, CreateRectRgn, CreateRoundRectRgn, DeleteObject, SetWindowRgn, HGDIOBJ,
            RGN_DIFF,
        },
        UI::{HiDpi::GetDpiForWindow, WindowsAndMessaging::GetClientRect},
    };
    view.with_webview(move |webview| unsafe {
        let mut hwnd = HWND::default();
        if webview.controller().ParentWindow(&mut hwnd).is_err() || hwnd.is_invalid() {
            return;
        }
        let Some(menu) = overlay else {
            SetWindowRgn(hwnd, None, true);
            return;
        };
        let mut rect = RECT::default();
        if GetClientRect(hwnd, &mut rect).is_err() {
            return;
        }
        let scale = GetDpiForWindow(hwnd) as f64 / 96.0;
        let diameter = (18.0 * scale).round() as i32;
        let hole = CreateRoundRectRgn(
            (menu.x * scale).floor() as i32,
            (menu.y * scale).floor() as i32,
            ((menu.x + menu.width) * scale).ceil() as i32 + 1,
            ((menu.y + menu.height) * scale).ceil() as i32 + 1,
            diameter,
            diameter,
        );
        if hole.is_invalid() {
            return;
        }
        let page = CreateRectRgn(0, 0, rect.right, rect.bottom);
        if !page.is_invalid() {
            // Windows owns the page region only after a successful SetWindowRgn.
            if CombineRgn(Some(page), Some(page), Some(hole), RGN_DIFF).0 == 0
                || SetWindowRgn(hwnd, Some(page), true) == 0
            {
                let _ = DeleteObject(HGDIOBJ(page.0));
            }
        }
        let _ = DeleteObject(HGDIOBJ(hole.0));
    })
}

#[tauri::command]
pub(crate) fn browser_present(
    app: AppHandle,
    id: Option<u32>,
    bounds: Option<Bounds>,
) -> Result<(), String> {
    let selected = id.zip(bounds).map(|(id, bounds)| (label(id), bounds));
    let mut error = None;
    for (key, view) in app.webviews() {
        if !is_tab(&key) || selected.as_ref().is_some_and(|(wanted, _)| *wanted == key) {
            continue;
        }
        if let Err(failure) = view.hide() {
            if app.get_webview(&key).is_some() {
                error.get_or_insert(failure);
            }
        }
    }
    if let Some((wanted, bounds)) = selected {
        if let Some(view) = app.get_webview(&wanted) {
            // Other backends cannot use a Win32 window region. As for dialogs,
            // temporarily hide the native surface without resizing its document.
            #[cfg(not(windows))]
            if bounds.overlay.is_some() {
                return view.hide().map_err(|error| error.to_string());
            }
            view.set_bounds(Rect {
                position: LogicalPosition::new(bounds.x, bounds.y).into(),
                size: LogicalSize::new(bounds.width, bounds.height).into(),
            })
            .map_err(|error| error.to_string())?;
            #[cfg(windows)]
            clip_dropdown(&view, bounds.overlay).map_err(|error| error.to_string())?;
            view.show().map_err(|error| error.to_string())?;
        }
    }
    error.map_or(Ok(()), |failure| Err(failure.to_string()))
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Action {
    Back,
    Forward,
    Reload,
    Devtools,
}

#[tauri::command]
pub(crate) fn browser_action(app: AppHandle, id: u32, action: Action) -> Result<(), String> {
    let view = app.get_webview(&label(id)).ok_or("标签页已关闭")?;
    match action {
        Action::Back => view.eval("window.history.back()"),
        Action::Forward => view.eval("window.history.forward()"),
        Action::Reload => view.reload(),
        Action::Devtools => {
            view.open_devtools();
            Ok(())
        }
    }
    .map_err(|error| error.to_string())
}

#[tauri::command]
pub(crate) fn browser_location(app: AppHandle, id: u32) -> Option<String> {
    let url = app.get_webview(&label(id))?.url().ok()?;
    navigation::allowed(&url, app.config().build.dev_url.as_ref()).then(|| url.to_string())
}

#[tauri::command]
pub(crate) fn browser_close(app: AppHandle, id: u32) -> Result<(), String> {
    if let Some(view) = app.get_webview(&label(id)) {
        let _ = view.hide();
        view.close().map_err(|error| error.to_string())?;
    }
    Ok(())
}
