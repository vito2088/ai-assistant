use super::*;

pub(super) struct Pin {
    image: Arc<Image>,
    width: f32,
    height: f32,
}

impl Pin {
    pub(super) fn new(data: Vec<u8>) -> Self {
        let (width, height) =
            image::ImageReader::with_format(std::io::Cursor::new(&data), image::ImageFormat::Png)
                .into_dimensions()
                .unwrap_or((460, 350));
        Self {
            image: Arc::new(Image::from_bytes(ImageFormat::Png, data)),
            width: width.max(1) as f32,
            height: height.max(1) as f32,
        }
    }

    fn scaled(&self, factor: f32) -> Size<Pixels> {
        size(
            px((self.width * factor).max(184.)),
            px((self.height * factor).max(88.)),
        )
    }

    pub(super) fn options(&self, cx: &App) -> WindowOptions {
        let factor = (860. / self.width).min(600. / self.height).min(1.);
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                None,
                self.scaled(factor),
                cx,
            ))),
            window_min_size: Some(self.scaled(0.)),
            is_resizable: true,
            is_minimizable: false,
            titlebar: Some(component::TitleBar::title_bar_options()),
            ..Default::default()
        }
    }
}

impl Render for Pin {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let viewport = w.viewport_size();
        let scale =
            (f32::from(viewport.width) / self.width).min(f32::from(viewport.height) / self.height);
        let zoom = |label: &'static str, factor: f32, cx: &mut Context<Self>| {
            let target = self.scaled(factor);
            div()
                .id(label)
                .role(Role::Button)
                .aria_label(label)
                .cursor_pointer()
                .px_2()
                .py_1()
                .rounded_md()
                .hover(|d| d.bg(rgba(0xffffff30)))
                .child(label)
                .on_click(cx.listener(move |_, _, w, _| w.resize(target)))
        };
        div()
            .group("pin")
            .relative()
            .size_full()
            .bg(rgb(0x202329))
            .child(
                div()
                    .size_full()
                    .window_control_area(WindowControlArea::Drag)
                    .child(
                        img(self.image.clone())
                            .size_full()
                            .object_fit(ObjectFit::Contain),
                    ),
            )
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .border_1()
                    .border_color(rgba(0x00000028))
                    .opacity(0.)
                    .group_hover("pin", |d| d.opacity(1.).border_color(rgb(0x22bb83)))
                    .window_control_area(WindowControlArea::Drag),
            )
            .child(
                div()
                    .absolute()
                    .bottom(px(9.))
                    .w_full()
                    .flex()
                    .justify_center()
                    .opacity(0.)
                    .group_hover("pin", |d| d.opacity(1.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .rounded_lg()
                            .bg(rgba(0x202329ed))
                            .text_color(rgb(0xffffff))
                            .text_sm()
                            .p_1()
                            .child(zoom("−", scale / 1.2, cx))
                            .child(zoom("1:1", 1. / w.scale_factor(), cx))
                            .child(zoom("＋", (scale * 1.2).min(8.), cx))
                            .child(
                                div()
                                    .id("pin-copy")
                                    .cursor_pointer()
                                    .px_2()
                                    .py_1()
                                    .rounded_md()
                                    .hover(|d| d.bg(rgba(0xffffff30)))
                                    .child("复制")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        cx.write_to_clipboard(ClipboardItem::new_image(&this.image))
                                    })),
                            )
                            .child(
                                div()
                                    .id("pin-close")
                                    .cursor_pointer()
                                    .px_2()
                                    .py_1()
                                    .rounded_md()
                                    .hover(|d| d.bg(rgb(0xc94545)))
                                    .child("×")
                                    .on_click(cx.listener(|_, _, w, _| w.remove_window())),
                            ),
                    ),
            )
    }
}

use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows_sys::Win32::{
    Foundation::{HWND, RECT},
    UI::{
        Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
        WindowsAndMessaging::*,
    },
};

impl Pin {
    pub(super) fn install_resize(&self, w: &Window) {
        let Ok(handle) = HasWindowHandle::window_handle(w) else {
            return;
        };
        let RawWindowHandle::Win32(win) = handle.as_raw() else {
            return;
        };
        let ratio = (self.width / self.height).to_bits() as usize;
        unsafe {
            SetWindowSubclass(win.hwnd.get() as HWND, Some(pin_proc), 1, ratio);
        }
    }
}

unsafe extern "system" fn pin_proc(
    hwnd: HWND,
    msg: u32,
    key: usize,
    lp: isize,
    id: usize,
    ratio: usize,
) -> isize {
    unsafe {
        if msg == WM_NCHITTEST
            && let Some(hit) = crate::corners::resize_hit_at(hwnd, lp, 6.)
        {
            return hit;
        }
        if msg == WM_SIZING && lp != 0 {
            let mut outer = RECT::default();
            let mut inner = RECT::default();
            if GetWindowRect(hwnd, &mut outer) != 0 && GetClientRect(hwnd, &mut inner) != 0 {
                let dx = outer.right - outer.left - inner.right;
                let dy = outer.bottom - outer.top - inner.bottom;
                // Windows owns the proposed rectangle for the duration of WM_SIZING.
                let rect = &mut *(lp as *mut RECT);
                let ratio = f32::from_bits(ratio as u32).clamp(0.25, 6.0);
                let edge = key as u32;
                if matches!(edge, WMSZ_TOP | WMSZ_BOTTOM) {
                    rect.right = rect.left
                        + dx
                        + ((rect.bottom - rect.top - dy) as f32 * ratio).round() as i32;
                } else {
                    let height = dy + ((rect.right - rect.left - dx) as f32 / ratio).round() as i32;
                    if matches!(edge, WMSZ_TOPLEFT | WMSZ_TOPRIGHT) {
                        rect.top = rect.bottom - height;
                    } else {
                        rect.bottom = rect.top + height;
                    }
                }
                return 1;
            }
        }
        if msg == WM_NCDESTROY {
            RemoveWindowSubclass(hwnd, Some(pin_proc), id);
        }
        DefSubclassProc(hwnd, msg, key, lp)
    }
}

#[::core::prelude::v1::test]
#[ignore = "requires a Windows desktop"]
fn pin_resize_edges() {
    use std::sync::atomic::{AtomicBool, Ordering};
    use windows_sys::Win32::{Foundation::POINT, Graphics::Gdi::ClientToScreen};
    let passed = Arc::new(AtomicBool::new(false));
    let result = passed.clone();
    gpui_kit::application()
        .with_assets(assets::AllAssets)
        .run(move |cx| {
            gpui_kit::init(cx);
            let mut bytes = std::io::Cursor::new(Vec::new());
            image::RgbaImage::new(400, 250)
                .write_to(&mut bytes, image::ImageFormat::Png)
                .unwrap();
            let view = Pin::new(bytes.into_inner());
            let mut options = view.options(cx);
            options.show = false;
            options.focus = false;
            let app = cx.open_window(options, move |w, cx| {
                view.install_resize(w);
                cx.new(|_| view)
            });
            cx.spawn(async move |cx| {
                let handle = app.await.unwrap();
                handle
                    .update(cx, |_, w, _| {
                        let raw = HasWindowHandle::window_handle(w).unwrap();
                        let RawWindowHandle::Win32(win) = raw.as_raw() else {
                            unreachable!()
                        };
                        let hwnd = win.hwnd.get() as HWND;
                        let mut rect = RECT::default();
                        unsafe {
                            assert_ne!(GetClientRect(hwnd, &mut rect), 0);
                            let (x, y) = (rect.right - 2, rect.bottom - 2);
                            for (a, b, hit) in [
                                (1, 1, HTTOPLEFT),
                                (x, 1, HTTOPRIGHT),
                                (1, y, HTBOTTOMLEFT),
                                (x, y, HTBOTTOMRIGHT),
                                (x / 2, 1, HTTOP),
                                (x / 2, y, HTBOTTOM),
                                (1, y / 2, HTLEFT),
                                (x, y / 2, HTRIGHT),
                            ] {
                                let mut p = POINT { x: a, y: b };
                                assert_ne!(ClientToScreen(hwnd, &mut p), 0);
                                let pos = ((p.y as isize) << 16) | (p.x as isize & 0xffff);
                                assert_eq!(SendMessageW(hwnd, WM_NCHITTEST, 0, pos), hit as isize);
                            }
                        }
                        result.store(true, Ordering::SeqCst);
                        w.remove_window();
                    })
                    .unwrap();
                cx.update(|cx| cx.quit());
            })
            .detach();
        });
    assert!(passed.load(Ordering::SeqCst));
}
