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
    let builder = WebviewBuilder::new(tab_label, WebviewUrl::External(url))
        .focused(false)
        .devtools(false)
        .on_navigation(move |url| navigation::allowed(url, nav_origin.as_ref()))
        .on_new_window(move |url, _| {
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
}

#[tauri::command]
pub(crate) fn browser_present(
    app: AppHandle,
    id: Option<u32>,
    bounds: Option<Bounds>,
) -> Result<(), String> {
    let selected = id.zip(bounds).map(|(id, bounds)| (label(id), bounds));
    for (key, view) in app.webviews() {
        if !is_tab(&key) {
            continue;
        }
        if let Some((_, bounds)) = selected.as_ref().filter(|(wanted, _)| wanted == &key) {
            view.set_bounds(Rect {
                position: LogicalPosition::new(bounds.x, bounds.y).into(),
                size: LogicalSize::new(bounds.width, bounds.height).into(),
            })
            .and_then(|()| view.show())
            .map_err(|error| error.to_string())?;
        } else {
            view.hide().map_err(|error| error.to_string())?;
        }
    }
    Ok(())
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Action {
    Back,
    Forward,
    Reload,
}

#[tauri::command]
pub(crate) fn browser_action(app: AppHandle, id: u32, action: Action) -> Result<(), String> {
    let view = app.get_webview(&label(id)).ok_or("标签页已关闭")?;
    match action {
        Action::Back => view.eval("window.history.back()"),
        Action::Forward => view.eval("window.history.forward()"),
        Action::Reload => view.reload(),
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
        view.close().map_err(|error| error.to_string())?;
    }
    Ok(())
}
