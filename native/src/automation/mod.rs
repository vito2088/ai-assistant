//! Optional stdin/stdout driver. No network listener and no page-accessible bridge.
#[cfg(windows)]
mod screenshot;
use crate::Workspace;
use assistant_protocol::{Command, Request};
use gpui_kit::{AnyWindowHandle, AsyncApp, Entity};
use serde_json::{Value, json};
use std::io::{BufRead, Read, Write};

pub async fn serve(handle: AnyWindowHandle, view: Entity<Workspace>, cx: &mut AsyncApp) {
    let (tx, rx) = async_channel::bounded::<Request>(1);
    let (answers, replies) = async_channel::bounded::<Value>(1);
    std::thread::spawn(move || {
        let mut input = std::io::stdin().lock();
        let mut out = std::io::stdout().lock();
        loop {
            let mut line = Vec::new();
            let Ok(n) = input.by_ref().take(65537).read_until(b'\n', &mut line) else {
                break;
            };
            if n == 0 || n > 65536 {
                break;
            }
            let answer = match serde_json::from_slice::<Request>(&line) {
                Ok(req) => {
                    if tx.send_blocking(req).is_err() {
                        break;
                    }
                    let Ok(reply) = replies.recv_blocking() else {
                        break;
                    };
                    reply
                }
                Err(e) => json!({"id":null,"ok":false,"error":e.to_string()}),
            };
            if writeln!(out, "{answer}").and_then(|_| out.flush()).is_err() {
                break;
            }
        }
    });
    let mut first_capture = true;
    while let Ok(Request { id, command }) = rx.recv().await {
        let result = if matches!(command, Command::Screenshot {}) {
            #[cfg(windows)]
            {
                // SVG decoding and WebView2's first paint after a resize can
                // outlast the GPUI frame. Page loads still require an explicit wait.
                let webview = cx.update(|cx| view.read(cx).is_browser());
                let settle_ms = if first_capture || webview { 850 } else { 140 };
                first_capture = false;
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(settle_ms))
                    .await;
                let raw = handle
                    .update(cx, |_, w, _| screenshot::own_handle(w))
                    .and_then(|r| r);
                cx.background_executor()
                    .spawn(async move { screenshot::capture(raw?) })
                    .await
            }
            #[cfg(not(windows))]
            {
                Err(anyhow::anyhow!("当前平台暂不支持应用截图"))
            }
        } else {
            handle
                .update(cx, |_, w, cx| {
                    view.update(cx, |v, cx| v.dispatch(command, w, cx))
                })
                .and_then(|r| r)
        };
        let reply = match result {
            Ok(value) => json!({"id":id,"ok":true,"result":value}),
            Err(error) => json!({"id":id,"ok":false,"error":error.to_string()}),
        };
        if answers.send(reply).await.is_err() {
            break;
        }
    }
    cx.update(|cx| cx.quit());
}

#[cfg(all(test, windows))]
pub(crate) async fn test_window_capture(raw: isize, cx: &mut gpui_kit::AsyncApp) {
    cx.background_executor()
        .timer(std::time::Duration::from_millis(420))
        .await;
    let result = cx
        .background_executor()
        .spawn(async move { screenshot::capture(raw) })
        .await
        .unwrap();
    eprintln!("editor screenshot {result}");
}
#[cfg(all(test, windows))]
pub(crate) fn test_window_handle(w: &gpui_kit::Window) -> isize {
    screenshot::own_handle(w).unwrap()
}
