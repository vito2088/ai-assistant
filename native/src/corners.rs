use gpui_kit::{
    Context, Styled, Window, WindowBackgroundAppearance, base::Root, transparent_black,
};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows_sys::Win32::Foundation::{HWND, POINT, RECT};
use windows_sys::Win32::Graphics::Dwm::{
    DWMNCRP_DISABLED, DWMWA_NCRENDERING_POLICY, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
    DwmSetWindowAttribute,
};
use windows_sys::Win32::Graphics::Gdi::ScreenToClient;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

pub const INSET: f32 = 16.;
pub const BUTTON_WIDTH: f32 = 46.;
pub const CAPTION_END_PADDING: f32 = 8.;
pub const TITLE_HEIGHT: f32 = 44.;

// WM_NCHITTEST supplies screen coordinates. GPUI's last hover target can
// still be the draggable parent when the user presses a caption button.
pub fn caption_hit(hwnd: HWND, position: isize, framed: bool) -> Option<isize> {
    let mut point = POINT {
        x: position as i16 as i32,
        y: (position >> 16) as i16 as i32,
    };
    let mut bounds = RECT::default();
    unsafe {
        if GetClientRect(hwnd, &mut bounds) == 0 || ScreenToClient(hwnd, &mut point) == 0 {
            return None;
        }
        let maximized = IsZoomed(hwnd) != 0;
        let inset = if framed && !maximized { INSET } else { 0. };
        let dpi = windows::Win32::UI::HiDpi::GetDpiForWindow(windows::Win32::Foundation::HWND(hwnd));
        let px = |value: f32| (value * dpi as f32 / 96.).round() as i32;
        let top = if maximized { 0 } else { px(inset + 6.) };
        if dpi == 0 || point.y < top || point.y >= px(inset + TITLE_HEIGHT) {
            return None;
        }
        let right = bounds.right - px(inset);
        if point.x >= right { return None; }
        for (index, hit) in [HTCLOSE, HTMAXBUTTON, HTMINBUTTON].into_iter().enumerate() {
            if point.x >= right - px(CAPTION_END_PADDING + BUTTON_WIDTH * (index + 1) as f32) {
                return Some(hit as isize);
            }
        }
    }
    None
}

// The transparent shadow lies inside the client area. Keep resizing available
// at the visible edges, including across monitors with different scales.
pub fn resize_hit(hwnd: HWND, position: isize) -> Option<isize> {
    resize_hit_at(hwnd, position, INSET + 2.)
}

pub fn resize_hit_at(hwnd: HWND, position: isize, margin: f32) -> Option<isize> {
    let mut p = POINT {
        x: position as i16 as i32,
        y: (position >> 16) as i16 as i32,
    };
    let mut rect = RECT::default();
    unsafe {
        if IsZoomed(hwnd) != 0
            || GetWindowLongW(hwnd, GWL_STYLE) as u32 & WS_THICKFRAME == 0
            || GetClientRect(hwnd, &mut rect) == 0
            || ScreenToClient(hwnd, &mut p) == 0
        {
            return None;
        }
        let dpi =
            windows::Win32::UI::HiDpi::GetDpiForWindow(windows::Win32::Foundation::HWND(hwnd));
        let edge = (margin * dpi as f32 / 96.).round() as i32;
        let hit = match (
            p.x < edge,
            p.x >= rect.right - edge,
            p.y < edge,
            p.y >= rect.bottom - edge,
        ) {
            (true, _, true, _) => HTTOPLEFT,
            (_, true, true, _) => HTTOPRIGHT,
            (true, _, _, true) => HTBOTTOMLEFT,
            (_, true, _, true) => HTBOTTOMRIGHT,
            (true, _, _, _) => HTLEFT,
            (_, true, _, _) => HTRIGHT,
            (_, _, true, _) => HTTOP,
            (_, _, _, true) => HTBOTTOM,
            _ => return None,
        };
        Some(hit as isize)
    }
}

pub fn install(window: &mut Window, cx: &mut Context<crate::Workspace>) -> bool {
    let Ok(handle) = window.window_handle() else {
        return false;
    };
    let RawWindowHandle::Win32(win) = handle.as_raw() else {
        return false;
    };
    let preference = DWMWCP_ROUND;
    if unsafe {
        DwmSetWindowAttribute(
            win.hwnd.get() as _,
            DWMWA_WINDOW_CORNER_PREFERENCE as u32,
            std::ptr::from_ref(&preference).cast(),
            size_of_val(&preference) as u32,
        )
    } >= 0
    {
        return false;
    }

    // Win32 regions have binary coverage. Let GPUI blend the edges instead.
    // Kit creates its opaque Root after the view.
    window.set_background_appearance(WindowBackgroundAppearance::Transparent);
    // Otherwise Windows 10 draws a square one-pixel frame outside the shadow.
    let policy = DWMNCRP_DISABLED;
    unsafe {
        DwmSetWindowAttribute(
            win.hwnd.get() as _,
            DWMWA_NCRENDERING_POLICY as u32,
            std::ptr::from_ref(&policy).cast(),
            size_of_val(&policy) as u32,
        );
    }
    window.defer(cx, |window, cx| {
        if let Some(Some(root)) = window.root::<Root>() {
            root.update(cx, |root, cx| {
                root.style().background = Some(transparent_black().into());
                cx.notify();
            });
        }
    });
    true
}

pub fn set_topmost(window: &Window, enabled: bool) -> anyhow::Result<()> {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        HWND_NOTOPMOST, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetWindowPos,
    };
    let RawWindowHandle::Win32(handle) = HasWindowHandle::window_handle(window)
        .map_err(|_| anyhow::anyhow!("无法获取当前窗口"))?
        .as_raw()
    else {
        anyhow::bail!("窗口类型不支持置顶")
    };
    let z = if enabled {
        HWND_TOPMOST
    } else {
        HWND_NOTOPMOST
    };
    if unsafe {
        SetWindowPos(
            handle.hwnd.get() as _,
            z,
            0,
            0,
            0,
            0,
            SWP_NOSIZE | SWP_NOMOVE | SWP_NOACTIVATE,
        )
    } == 0
    {
        return Err(std::io::Error::last_os_error().into());
    }
    Ok(())
}
