#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod automation;
#[cfg(windows)]
#[allow(unsafe_op_in_unsafe_fn, dead_code)]
mod capture;
#[cfg(windows)]
mod corners;
#[cfg(windows)]
mod instance;
#[path = "webview/mod.rs"]
mod panels;
#[cfg(windows)]
mod position;
mod services;
mod workspace;

use assistant_core::Store;
use gpui_kit::*;
use workspace::Workspace;

fn main() -> anyhow::Result<()> {
    let controlled = std::env::args_os().any(|arg| arg == "--control-stdio");
    let temporary = std::env::args_os().any(|arg| arg == "--temporary");
    #[cfg(windows)]
    if !controlled && !temporary && !instance::claim()? {
        return Ok(());
    }
    let (mut db, title) = if temporary {
        (
            Store::temporary()?,
            "桌面小助手 · 临时预览（使用临时数据库）",
        )
    } else {
        (Store::open()?, "桌面小助手")
    };
    let restored = db.restore_on_start();
    gpui_kit::application()
        .with_assets(assets::AllAssets)
        .run(move |cx| {
            gpui_kit::init(cx);
            workspace::appearance::init(&db, cx);
            cx.on_window_closed(|cx, _| {
                if cx.windows().is_empty() {
                    cx.quit();
                }
            })
            .detach();
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                    None,
                    size(px(1020.), px(700.)),
                    cx,
                ))),
                window_min_size: Some(size(px(760.), px(540.))),
                titlebar: Some(TitlebarOptions {
                    title: Some(title.into()),
                    ..component::TitleBar::title_bar_options()
                }),
                ..component::TitleBar::window_options()
            };
            #[cfg(windows)]
            let options = {
                let mut options = options;
                if !db.is_temporary() {
                    position::restore(&mut options, cx);
                }
                options
            };
            let open = gpui_kit::open_window(options, cx, move |window, cx| {
                window.set_window_title(title);
                #[cfg(windows)]
                let placement = (!db.is_temporary()).then(position::Placement::default);
                let view = cx.new(|cx| {
                    #[cfg(windows)]
                    if let Some(placement) = &placement {
                        placement.install(window, cx);
                    }
                    let mut view = Workspace::new(db, window, cx);
                    #[cfg(windows)]
                    {
                        view.draw_frame = corners::install(window, cx);
                    }
                    view.start_backups(restored, cx);
                    if let Some(route) = std::env::args()
                        .find_map(|arg| arg.strip_prefix("--assistant-page=").map(str::to_owned))
                    {
                        view.startup_page(&route, window, cx);
                    }
                    view
                });
                #[cfg(windows)]
                view.update(cx, |this, cx| this.install_desktop(window, cx));
                view.update(cx, |this, cx| this.start_metrics(window, cx));
                let weak = view.downgrade();
                window.on_window_should_close(cx, move |w, cx| {
                    #[cfg(windows)]
                    if let Some(placement) = &placement {
                        placement.flush();
                    }
                    weak.update(cx, |this, cx| this.allow_close(w, cx))
                        .unwrap_or(true)
                });
                view
            });
            cx.spawn(async move |cx| match open.await {
                Ok((handle, view)) if controlled => automation::serve(handle, view, cx).await,
                Ok(_) => (),
                Err(error) => {
                    eprintln!("窗口启动失败 {error:#}");
                    cx.update(|cx| cx.quit());
                }
            })
            .detach();
            if !controlled {
                cx.activate(true);
            }
        });
    Ok(())
}
