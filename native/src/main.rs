#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod automation;
mod workspace;

use assistant_core::Store;
use gpui_kit::{
    component::{Theme, ThemeMode},
    *,
};
use workspace::Workspace;

fn main() -> anyhow::Result<()> {
    let controlled = std::env::args_os().any(|arg| arg == "--control-stdio");
    let (db, title) = if std::env::args_os().any(|arg| arg == "--temporary") {
        (Store::temporary()?, "桌面小助手 · 临时预览（关闭后不保存）")
    } else {
        (Store::open()?, "桌面小助手 · 原生预览")
    };
    gpui_kit::application()
        .with_assets(assets::AllAssets)
        .run(move |cx| {
            gpui_kit::init(cx);
            component::set_locale("zh-CN");
            Theme::change(ThemeMode::Light, None, cx);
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
            let open = gpui_kit::open_window(options, cx, move |window, cx| {
                window.set_window_title(title);
                cx.new(|cx| Workspace::new(db, window, cx))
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
