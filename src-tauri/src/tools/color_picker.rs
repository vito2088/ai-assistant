//! Screen sampling is local; only the selected RGB value reaches the Web UI.
use serde::Serialize;
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{AppHandle, Manager};

static ACTIVE: AtomicBool = AtomicBool::new(false);
struct Active;
impl Drop for Active {
    fn drop(&mut self) {
        ACTIVE.store(false, Ordering::Release);
    }
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct PickedColor {
    pub hex: String,
    pub r: u8,
    pub g: u8,
    pub b: u8,
}
impl PickedColor {
    pub fn new(r: u8, g: u8, b: u8) -> Self {
        Self {
            hex: format!("#{r:02X}{g:02X}{b:02X}"),
            r,
            g,
            b,
        }
    }
}

#[tauri::command]
pub async fn screen_pick_color(app: AppHandle) -> Result<Option<PickedColor>, String> {
    ACTIVE
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
        .map_err(|_| "取色正在进行中".to_string())?;
    // Keep the guard inside the worker so cancelling the IPC future cannot unlock
    // a native picker that is still running.
    #[cfg(windows)]
    return tauri::async_runtime::spawn_blocking(move || {
        let _active = Active;
        let service = app.state::<super::native_capture_service::Service>();
        service
            .busy
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .map_err(|_| "请先完成当前截图或录屏".to_string())?;
        struct CaptureGuard<'a>(&'a AtomicBool);
        impl Drop for CaptureGuard<'_> {
            fn drop(&mut self) {
                self.0.store(false, Ordering::Release);
            }
        }
        let _capture = CaptureGuard(&service.busy);
        if super::tools::recording_active(&app) {
            return Err("请先结束录屏".into());
        }
        let language = super::get_setting(app.clone(), "ui_language".into())?.unwrap_or_default();
        let owner=app.get_webview_window("main").and_then(|window|window.hwnd().ok());
        super::color_picker_windows::pick(&language,owner)
    })
    .await
    .map_err(|e| e.to_string())?;
    #[cfg(target_os = "macos")]
    {
        macos::pick(app, Active).await
    }
    #[cfg(target_os = "linux")]
    {
        let _active = Active;
        let color = linux::pick().await?;
        if let Some(color) = &color {
            write_clipboard(app, color.hex.clone()).await?;
        }
        Ok(color)
    }
    #[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
    {
        let _active = Active;
        let _ = app;
        Err("当前平台请使用系统取色器".into())
    }
}

#[tauri::command]
pub async fn copy_color(app: AppHandle, hex: String) -> Result<(), String> {
    if hex.len() != 7 || !hex.starts_with('#') || !hex[1..].bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("无效色值".into());
    }
    write_clipboard(app, hex).await
}

async fn write_clipboard(app: AppHandle, hex: String) -> Result<(), String> {
    #[cfg(windows)]
    {
        let main = app.get_webview_window("main").ok_or("主窗口不可用")?;
        unsafe { super::native_capture::copy_text(main.hwnd().map_err(|e| e.to_string())?, &hex) }
    }
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    {
        let (send, receive) = tokio::sync::oneshot::channel();
        app.run_on_main_thread(move || {
            #[cfg(target_os = "macos")]
            let result = macos::copy(&hex);
            #[cfg(target_os = "linux")]
            let result = {
                use gtk::prelude::*;
                let clipboard = gtk::Clipboard::get(&gtk::gdk::SELECTION_CLIPBOARD);
                clipboard.set_text(&hex);
                clipboard.store();
                Ok(())
            };
            let _ = send.send(result);
        })
        .map_err(|e| e.to_string())?;
        receive.await.map_err(|e| e.to_string())?
    }
    #[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
    {
        let _ = app;
        Err("当前平台请使用系统取色器".into())
    }
}

#[cfg(target_os = "macos")]
mod macos {
    use super::*;
    use objc2_app_kit::{
        NSColor, NSColorSampler, NSColorSpace, NSPasteboard, NSPasteboardTypeString,
    };
    use objc2_foundation::NSString;
    pub fn copy(hex: &str) -> Result<(), String> {
        let board = NSPasteboard::generalPasteboard();
        board.clearContents();
        if board.setString_forType(&NSString::from_str(hex), unsafe { NSPasteboardTypeString }) {
            Ok(())
        } else {
            Err("无法写入剪贴板".into())
        }
    }
    pub async fn pick(app: AppHandle, active: Active) -> Result<Option<PickedColor>, String> {
        let (send, receive) = tokio::sync::oneshot::channel();
        app.run_on_main_thread(move || {
            let send = std::sync::Mutex::new(Some(send));
            let block = block2::RcBlock::new(move |color: *mut NSColor| {
                let _ = &active; // Retained by the OS until the sampling session finishes.
                let result = (|| {
                    let Some(color) = (unsafe { color.as_ref() }) else {
                        return Ok(None);
                    };
                    let color = color
                        .colorUsingColorSpace(&NSColorSpace::sRGBColorSpace())
                        .ok_or("无法转换屏幕颜色")?;
                    let byte = |v: f64| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
                    let color = PickedColor::new(
                        byte(color.redComponent()),
                        byte(color.greenComponent()),
                        byte(color.blueComponent()),
                    );
                    copy(&color.hex)?;
                    Ok(Some(color))
                })();
                if let Some(send) = send.lock().unwrap_or_else(|e| e.into_inner()).take() {
                    let _ = send.send(result);
                }
            });
            unsafe {
                NSColorSampler::new().showSamplerWithSelectionHandler(&block);
            }
        })
        .map_err(|e| e.to_string())?;
        receive.await.map_err(|e| e.to_string())?
    }
}

#[cfg(target_os = "linux")]
mod linux {
    use super::*;
    use futures_util::StreamExt;
    use std::collections::HashMap;
    use zbus::{
        zvariant::{OwnedObjectPath, OwnedValue, Value},
        Proxy,
    };
    pub async fn pick() -> Result<Option<PickedColor>, String> {
        let connection = zbus::Connection::session()
            .await
            .map_err(|e| e.to_string())?;
        let sender = connection
            .unique_name()
            .ok_or("桌面门户连接不可用")?
            .as_str()
            .trim_start_matches(':')
            .replace('.', "_");
        let token = format!("color_{}", uuid::Uuid::new_v4().simple());
        let path = format!("/org/freedesktop/portal/desktop/request/{sender}/{token}");
        let request = Proxy::new(
            &connection,
            "org.freedesktop.portal.Desktop",
            path.as_str(),
            "org.freedesktop.portal.Request",
        )
        .await
        .map_err(|e| e.to_string())?;
        // Subscribe before opening the picker so an immediate cancel cannot race us.
        let mut responses = request
            .receive_signal("Response")
            .await
            .map_err(|e| e.to_string())?;
        let screenshot = Proxy::new(
            &connection,
            "org.freedesktop.portal.Desktop",
            "/org/freedesktop/portal/desktop",
            "org.freedesktop.portal.Screenshot",
        )
        .await
        .map_err(|e| e.to_string())?;
        let options = HashMap::from([("handle_token", Value::from(token.as_str()))]);
        let handle: OwnedObjectPath = screenshot
            .call("PickColor", &("", options))
            .await
            .map_err(|e| format!("系统桌面门户不支持取色：{e}"))?;
        if handle.as_str() != path {
            return Err("桌面门户返回了意外的取色请求".into());
        }
        let response = responses.next().await.ok_or("取色请求已断开")?;
        let (code, mut results): (u32, HashMap<String, OwnedValue>) =
            response.body().deserialize().map_err(|e| e.to_string())?;
        if code == 1 {
            return Ok(None);
        }
        if code != 0 {
            return Err("系统取色已失败，请检查桌面门户权限".into());
        }
        let value = results.remove("color").ok_or("系统未返回色值")?;
        let (r, g, b): (f64, f64, f64) = value
            .try_into()
            .map_err(|e: zbus::zvariant::Error| e.to_string())?;
        let byte = |v: f64| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
        Ok(Some(PickedColor::new(byte(r), byte(g), byte(b))))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rgb_uses_two_uppercase_hex_digits_per_channel() {
        assert_eq!(PickedColor::new(0, 15, 255).hex, "#000FFF");
        assert_eq!(PickedColor::new(255, 0, 0).hex, "#FF0000");
        assert_eq!(PickedColor::new(0, 0, 0).hex, "#000000");
        assert_eq!(PickedColor::new(255, 255, 255).hex, "#FFFFFF");
    }
}
