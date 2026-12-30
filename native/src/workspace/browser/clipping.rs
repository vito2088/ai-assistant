//! A WebView2 child HWND sits above GPUI. Cut out only the rectangle occupied
//! by the address menu, without changing the page's viewport or scroll position.
use gpui_kit::{Bounds, Pixels};
use std::cell::Cell;
use webview::WebView;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Cutout {
    size: [i32; 2],
    hole: [i32; 4],
}

fn overlap(page: Bounds<Pixels>, menu: Bounds<Pixels>, scale: f32) -> Option<Cutout> {
    let physical = |n: Pixels| (f32::from(n) * scale).round() as i32;
    let width = physical(page.size.width);
    let height = physical(page.size.height);
    let x = physical(page.origin.x);
    let y = physical(page.origin.y);
    let left = (physical(menu.origin.x) - x).max(0);
    let top = (physical(menu.origin.y) - y).max(0);
    let right = (physical(menu.right()) - x).min(width);
    let bottom = (physical(menu.bottom()) - y).min(height);
    (right > left && bottom > top).then_some(Cutout {
        size: [width, height],
        hole: [left, top, right, bottom],
    })
}

#[derive(Default)]
pub(super) struct Clip(Cell<Option<Cutout>>);

impl Clip {
    pub(super) fn present(
        &self,
        view: &WebView,
        page: Bounds<Pixels>,
        menu: Option<Bounds<Pixels>>,
        scale: f32,
    ) {
        let next = menu.and_then(|bounds| overlap(page, bounds, scale));
        if next != self.0.get() {
            if !apply(view, next) {
                // A hidden view retains its document. Restore it when the menu closes.
                let _ = view.set_visible(false);
                return;
            }
            self.0.set(next);
        }
        let _ = view.set_visible(true);
    }
}

#[cfg(not(windows))]
fn apply(_: &WebView, cutout: Option<Cutout>) -> bool {
    cutout.is_none()
}

#[cfg(windows)]
fn apply(view: &WebView, cutout: Option<Cutout>) -> bool {
    use webview::WebViewExtWindows;
    use windows_sys::Win32::Graphics::Gdi::{
        CombineRgn, CreateRectRgn, DeleteObject, RGN_DIFF, SetWindowRgn,
    };
    let hwnd = view.hwnd().0;
    // The WebView owns this child HWND for the duration of this call.
    unsafe {
        let Some(Cutout {
            size: [w, h],
            hole: [l, t, r, b],
        }) = cutout
        else {
            return SetWindowRgn(hwnd, std::ptr::null_mut(), 1) != 0;
        };
        let region = CreateRectRgn(0, 0, w, h);
        if region.is_null() {
            return false;
        }
        let hole = CreateRectRgn(l, t, r, b);
        let clipped = !hole.is_null() && CombineRgn(region, region, hole, RGN_DIFF) != 0;
        if !hole.is_null() {
            DeleteObject(hole);
        }
        // Windows takes ownership only on success.
        if clipped && SetWindowRgn(hwnd, region, 1) != 0 {
            return true;
        }
        DeleteObject(region);
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::{point, px, size};

    #[test]
    fn menu_clips_to_page_at_fractional_dpi() {
        let page = Bounds::new(point(px(220.), px(100.)), size(px(500.), px(400.)));
        let menu = Bounds::new(point(px(260.), px(80.)), size(px(480.), px(120.)));
        assert_eq!(
            overlap(page, menu, 1.5),
            Some(Cutout {
                size: [750, 600],
                hole: [60, 0, 750, 150]
            })
        );
        let above = Bounds::new(point(px(260.), px(80.)), size(px(480.), px(20.)));
        assert_eq!(overlap(page, above, 1.25), None);
    }
}
