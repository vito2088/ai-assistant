//! One frozen virtual-desktop snapshot and an event-driven Win32 picker.
//! No hooks, global cursor replacement, polling loop or capture WebView.
use super::{
    color_picker::PickedColor,
    desktop_snapshot::{self, DesktopFrame},
};
use std::{cell::RefCell, sync::OnceLock};
use windows::{
    core::{w, HSTRING},
    Win32::{
        Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
        Graphics::{
            Dwm::{DwmSetWindowAttribute, DWMWA_TRANSITIONS_FORCEDISABLED},
            Gdi::*,
        },
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            HiDpi::{
                SetThreadDpiAwarenessContext, DPI_AWARENESS_CONTEXT,
                DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
            },
            WindowsAndMessaging::*,
        },
    },
};

static CLASS: OnceLock<Result<u16, String>> = OnceLock::new();
const PANEL_W: i32 = 232;
const PANEL_H: i32 = 188;
const PREVIEW_SIZE: i32 = 99;
const ZOOM_LEVELS: [i32; 7] = [3, 5, 7, 9, 13, 17, 25];

struct Zoom {
    level: usize,
    wheel_remainder: i32,
}
impl Default for Zoom {
    fn default() -> Self {
        Self {
            level: 3,
            wheel_remainder: 0,
        }
    }
}
impl Zoom {
    fn scale(&self) -> i32 {
        ZOOM_LEVELS[self.level]
    }
    fn scroll(&mut self, delta: i32) -> bool {
        if (self.level == 0 && delta < 0) || (self.level == ZOOM_LEVELS.len() - 1 && delta > 0) {
            self.wheel_remainder = 0;
            return false;
        }
        self.wheel_remainder += delta;
        let steps = self.wheel_remainder / WHEEL_DELTA as i32;
        self.wheel_remainder %= WHEEL_DELTA as i32;
        let previous = self.level;
        self.level = (self.level as i32 + steps).clamp(0, ZOOM_LEVELS.len() as i32 - 1) as usize;
        self.level != previous
    }
    fn radius(&self) -> i32 {
        (PREVIEW_SIZE / 2 + self.scale() / 2) / self.scale()
    }
    fn cell_bounds(&self, offset: i32) -> (i32, i32) {
        let left = PREVIEW_SIZE / 2 + offset * self.scale() - self.scale() / 2;
        (left, left + self.scale())
    }
}

struct Window(HWND);
impl Drop for Window {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.0);
        }
    }
}
struct Dpi(DPI_AWARENESS_CONTEXT);
impl Drop for Dpi {
    fn drop(&mut self) {
        unsafe {
            SetThreadDpiAwarenessContext(self.0);
        }
    }
}
struct Object(HGDIOBJ);
impl Drop for Object {
    fn drop(&mut self) {
        unsafe {
            let _ = DeleteObject(self.0);
        }
    }
}

fn sample(frame: &DesktopFrame, x: i32, y: i32) -> Option<PickedColor> {
    let x = x.checked_sub(frame.x)?;
    let y = y.checked_sub(frame.y)?;
    if x < 0 || y < 0 || x >= frame.width as i32 || y >= frame.height as i32 {
        return None;
    }
    let offset = (y as usize * frame.width as usize + x as usize) * 4;
    let p = frame.bgra.get(offset..offset + 4)?;
    Some(PickedColor::new(p[2], p[1], p[0]))
}

fn panel_position(cursor: POINT, monitor: RECT) -> RECT {
    let width = PANEL_W.min(monitor.right - monitor.left).max(1);
    let height = PANEL_H.min(monitor.bottom - monitor.top).max(1);
    let x = if cursor.x + 24 + width <= monitor.right {
        cursor.x + 24
    } else {
        cursor.x - 24 - width
    };
    let y = if cursor.y + 24 + height <= monitor.bottom {
        cursor.y + 24
    } else {
        cursor.y - 24 - height
    };
    let x = x.clamp(monitor.left, monitor.right - width);
    let y = y.clamp(monitor.top, monitor.bottom - height);
    RECT {
        left: x,
        top: y,
        right: x + width,
        bottom: y + height,
    }
}

struct Picker {
    frame: DesktopFrame,
    cursor: POINT,
    panel: RECT,
    language: String,
    result: Option<PickedColor>,
    error: Option<String>,
    complete: bool,
    zoom: Zoom,
}
impl Picker {
    fn tr<'a>(&self, zh: &'a str, en: &'a str, es: &'a str) -> &'a str {
        match self.language.as_str() {
            "en" => en,
            "es" => es,
            _ => zh,
        }
    }
    unsafe fn move_to(&mut self, hwnd: HWND, cursor: POINT) {
        let old = self.panel;
        self.cursor = cursor;
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        let monitor = MonitorFromPoint(cursor, MONITOR_DEFAULTTONEAREST);
        let bounds = if GetMonitorInfoW(monitor, &mut info).as_bool() {
            info.rcMonitor
        } else {
            RECT {
                left: self.frame.x,
                top: self.frame.y,
                right: self.frame.x + self.frame.width as i32,
                bottom: self.frame.y + self.frame.height as i32,
            }
        };
        let mut panel = panel_position(cursor, bounds);
        panel.left -= self.frame.x;
        panel.right -= self.frame.x;
        panel.top -= self.frame.y;
        panel.bottom -= self.frame.y;
        self.panel = panel;
        let _ = InvalidateRect(Some(hwnd), Some(&old), false);
        let _ = InvalidateRect(Some(hwnd), Some(&panel), false);
    }
    unsafe fn finish(&mut self, hwnd: HWND, confirm: bool) {
        if self.complete {
            return;
        }
        if confirm {
            let mut cursor = POINT::default();
            if GetCursorPos(&mut cursor).is_err() {
                return;
            }
            let Some(color) = sample(&self.frame, cursor.x, cursor.y) else {
                return;
            };
            // Clipboard ownership transfers before the picker window is destroyed.
            if let Err(error) = super::native_capture::copy_text(hwnd, &color.hex) {
                self.error = Some(error);
            } else {
                self.result = Some(color);
            }
        }
        self.complete = true;
        PostQuitMessage(0);
    }
    unsafe fn paint(&self, dc: HDC) {
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: self.frame.width as i32,
                biHeight: -(self.frame.height as i32),
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        // The paint DC clips to the old/new HUD rectangles on pointer movement.
        StretchDIBits(
            dc,
            0,
            0,
            self.frame.width as i32,
            self.frame.height as i32,
            0,
            0,
            self.frame.width as i32,
            self.frame.height as i32,
            Some(self.frame.bgra.as_ptr().cast()),
            &info,
            DIB_RGB_COLORS,
            SRCCOPY,
        );
        let p = self.panel;
        let brush = Object(HGDIOBJ(CreateSolidBrush(COLORREF(0x00fbfafb)).0));
        let pen = Object(HGDIOBJ(CreatePen(PS_SOLID, 1, COLORREF(0x00eadddf)).0));
        let old_brush = SelectObject(dc, brush.0);
        let old_pen = SelectObject(dc, pen.0);
        let _ = RoundRect(dc, p.left, p.top, p.right, p.bottom, 16, 16);
        let px = p.left + 12;
        let py = p.top + 12;
        // Draw individual cells so monitor edges clamp instead of reading outside
        // the captured bitmap, and every enlarged cell is the exact sampled pixel.
        let radius = self.zoom.radius();
        let stock_brush = HBRUSH(GetStockObject(DC_BRUSH).0);
        for row in -radius..=radius {
            for col in -radius..=radius {
                let sx = (self.cursor.x - self.frame.x + col).clamp(0, self.frame.width as i32 - 1);
                let sy =
                    (self.cursor.y - self.frame.y + row).clamp(0, self.frame.height as i32 - 1);
                if let Some(color) = sample(&self.frame, sx + self.frame.x, sy + self.frame.y) {
                    SetDCBrushColor(dc, rgb(&color));
                    let (left, right) = self.zoom.cell_bounds(col);
                    let (top, bottom) = self.zoom.cell_bounds(row);
                    let r = RECT {
                        left: px + left.max(0),
                        top: py + top.max(0),
                        right: px + right.min(PREVIEW_SIZE),
                        bottom: py + bottom.min(PREVIEW_SIZE),
                    };
                    FillRect(dc, &r, stock_brush);
                }
            }
        }
        let border = Object(HGDIOBJ(CreateSolidBrush(COLORREF(0x00d76471)).0));
        let (left, right) = self.zoom.cell_bounds(0);
        let cell = RECT {
            left: px + left - 1,
            top: py + left - 1,
            right: px + right + 1,
            bottom: py + right + 1,
        };
        FrameRect(dc, &cell, HBRUSH(border.0 .0));
        let color = sample(&self.frame, self.cursor.x, self.cursor.y)
            .unwrap_or_else(|| PickedColor::new(0, 0, 0));
        let swatch = Object(HGDIOBJ(CreateSolidBrush(rgb(&color)).0));
        FillRect(
            dc,
            &RECT {
                left: px + 112,
                top: py,
                right: p.right - 12,
                bottom: py + PREVIEW_SIZE,
            },
            HBRUSH(swatch.0 .0),
        );
        SetBkMode(dc, TRANSPARENT);
        let font = Object(HGDIOBJ(
            CreateFontW(
                -15,
                0,
                0,
                0,
                500,
                0,
                0,
                0,
                DEFAULT_CHARSET,
                OUT_DEFAULT_PRECIS,
                CLIP_DEFAULT_PRECIS,
                CLEARTYPE_QUALITY,
                DEFAULT_PITCH.0 as u32,
                w!("Microsoft YaHei UI"),
            )
            .0,
        ));
        let old_font = SelectObject(dc, font.0);
        SetTextColor(dc, COLORREF(0x004b3a34));
        label(
            dc,
            &format!("{}    {}×", color.hex, self.zoom.scale()),
            px,
            py + 108,
            p.right - 12,
        );
        SetTextColor(dc, COLORREF(0x008a7771));
        label(
            dc,
            &format!("RGB  {}, {}, {}", color.r, color.g, color.b),
            px,
            py + 130,
            p.right - 12,
        );
        label(
            dc,
            self.tr(
                "左键复制 · 右键 / Esc 取消",
                "Click to copy · Esc to cancel",
                "Clic: copiar · Esc: cancelar",
            ),
            px,
            py + 152,
            p.right - 8,
        );
        SelectObject(dc, old_font);
        SelectObject(dc, old_pen);
        SelectObject(dc, old_brush);
    }
}
fn rgb(c: &PickedColor) -> COLORREF {
    COLORREF(c.r as u32 | ((c.g as u32) << 8) | ((c.b as u32) << 16))
}
unsafe fn label(dc: HDC, text: &str, x: i32, y: i32, right: i32) {
    let mut text = text.encode_utf16().collect::<Vec<_>>();
    let mut r = RECT {
        left: x,
        top: y,
        right,
        bottom: y + 21,
    };
    DrawTextW(
        dc,
        &mut text,
        &mut r,
        DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS,
    );
}

unsafe extern "system" fn procedure(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if msg == WM_NCCREATE {
        let create = &*(lp.0 as *const CREATESTRUCTW);
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, create.lpCreateParams as isize);
    }
    let state = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const RefCell<Picker>;
    if !state.is_null() {
        match msg {
            WM_MOUSEMOVE => {
                let mut cursor = POINT::default();
                if GetCursorPos(&mut cursor).is_ok() {
                    (&*state).borrow_mut().move_to(hwnd, cursor);
                }
                return LRESULT(0);
            }
            WM_MOUSEWHEEL => {
                let delta = ((wp.0 >> 16) as u16 as i16) as i32;
                let mut picker = (&*state).borrow_mut();
                if picker.zoom.scroll(delta) {
                    let _ = InvalidateRect(Some(hwnd), Some(&picker.panel), false);
                }
                return LRESULT(0);
            }
            WM_LBUTTONUP => {
                (&*state).borrow_mut().finish(hwnd, true);
                return LRESULT(0);
            }
            WM_RBUTTONUP | WM_CLOSE => {
                (&*state).borrow_mut().finish(hwnd, false);
                return LRESULT(0);
            }
            WM_KEYDOWN if wp.0 == 27 => {
                (&*state).borrow_mut().finish(hwnd, false);
                return LRESULT(0);
            }
            WM_ACTIVATE if wp.0 & 0xffff == WA_INACTIVE as usize => {
                (&*state).borrow_mut().finish(hwnd, false);
                return LRESULT(0);
            }
            WM_SETCURSOR => {
                SetCursor(LoadCursorW(None, IDC_CROSS).ok());
                return LRESULT(1);
            }
            WM_ERASEBKGND => return LRESULT(1),
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                let dc = BeginPaint(hwnd, &mut ps);
                (&*state).borrow().paint(dc);
                let _ = EndPaint(hwnd, &ps);
                return LRESULT(0);
            }
            WM_NCDESTROY => {
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            }
            _ => {}
        }
    }
    DefWindowProcW(hwnd, msg, wp, lp)
}

pub fn pick(language: &str, owner: Option<HWND>) -> Result<Option<PickedColor>, String> {
    unsafe {
        let _dpi = Dpi(SetThreadDpiAwarenessContext(
            DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
        ));
        let mut stale = MSG::default();
        while PeekMessageW(&mut stale, None, WM_QUIT, WM_QUIT, PM_REMOVE).as_bool() {}
        let previous = GetForegroundWindow();
        let frame = desktop_snapshot::capture_region(
            GetSystemMetrics(SM_XVIRTUALSCREEN),
            GetSystemMetrics(SM_YVIRTUALSCREEN),
            GetSystemMetrics(SM_CXVIRTUALSCREEN),
            GetSystemMetrics(SM_CYVIRTUALSCREEN),
        )?;
        let instance = HINSTANCE(GetModuleHandleW(None).map_err(|e| e.to_string())?.0);
        CLASS
            .get_or_init(|| {
                let atom = RegisterClassW(&WNDCLASSW {
                    lpfnWndProc: Some(procedure),
                    hInstance: instance,
                    hCursor: LoadCursorW(None, IDC_CROSS).unwrap_or_default(),
                    lpszClassName: w!("MyAssistantColorPicker"),
                    ..Default::default()
                });
                if atom == 0 {
                    Err(windows::core::Error::from_thread().to_string())
                } else {
                    Ok(atom)
                }
            })
            .as_ref()
            .map_err(Clone::clone)?;
        let mut state = Box::new(RefCell::new(Picker {
            frame,
            cursor: POINT::default(),
            panel: RECT::default(),
            language: language.into(),
            result: None,
            error: None,
            complete: false,
            zoom: Zoom::default(),
        }));
        let f = &state.get_mut().frame;
        let window = Window(
            CreateWindowExW(
                WS_EX_TOPMOST,
                w!("MyAssistantColorPicker"),
                &HSTRING::from("小助手 · 取色"),
                WS_POPUP,
                f.x,
                f.y,
                f.width as i32,
                f.height as i32,
                owner,
                None,
                Some(instance),
                Some((&*state as *const RefCell<Picker>).cast()),
            )
            .map_err(|e| e.to_string())?,
        );
        let disabled = 1i32;
        let _ = DwmSetWindowAttribute(
            window.0,
            DWMWA_TRANSITIONS_FORCEDISABLED,
            (&disabled as *const i32).cast(),
            4,
        );
        let mut cursor = POINT::default();
        GetCursorPos(&mut cursor).map_err(|e| e.to_string())?;
        state.borrow_mut().move_to(window.0, cursor);
        let _ = ShowWindow(window.0, SW_SHOWNORMAL);
        let _ = SetForegroundWindow(window.0);
        let _ = InvalidateRect(Some(window.0), None, false);
        let _ = UpdateWindow(window.0);
        let mut msg = MSG::default();
        loop {
            let status = GetMessageW(&mut msg, None, 0, 0).0;
            if status < 0 {
                return Err(windows::core::Error::from_thread().to_string());
            }
            if status == 0 {
                break;
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        let result = state.get_mut().result.take();
        let error = state.get_mut().error.take();
        let restore_focus = GetForegroundWindow() == window.0;
        drop(window);
        if restore_focus && !previous.0.is_null() && IsWindow(Some(previous)).as_bool() {
            let _ = SetForegroundWindow(previous);
        }
        if let Some(error) = error {
            Err(error)
        } else {
            Ok(result)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wheel_zooms_both_directions_accumulates_trackpad_deltas_and_clamps() {
        let mut zoom = Zoom::default();
        assert_eq!(zoom.scale(), 9);
        for _ in 0..3 {
            assert!(!zoom.scroll(30));
        }
        assert!(zoom.scroll(30));
        assert_eq!(zoom.scale(), 13);
        assert!(zoom.scroll(-120));
        assert_eq!(zoom.scale(), 9);
        assert!(zoom.scroll(120 * 100));
        assert_eq!(zoom.scale(), 25);
        assert!(!zoom.scroll(60));
        assert!(zoom.scroll(-120));
        assert_eq!(zoom.scale(), 17);
        assert!(zoom.scroll(-120 * 100));
        assert_eq!(zoom.scale(), 3);
        assert!(!zoom.scroll(-60));
        assert!(zoom.scroll(120));
        assert_eq!(zoom.scale(), 5);
    }
    #[test]
    fn every_zoom_fills_the_fixed_preview_with_the_selected_pixel_at_its_center() {
        for level in 0..ZOOM_LEVELS.len() {
            let zoom = Zoom {
                level,
                wheel_remainder: 0,
            };
            for pixel in 0..PREVIEW_SIZE {
                let cells = (-zoom.radius()..=zoom.radius())
                    .filter(|&offset| {
                        let (left, right) = zoom.cell_bounds(offset);
                        (left..right).contains(&pixel)
                    })
                    .collect::<Vec<_>>();
                assert_eq!(cells.len(), 1, "zoom {}, pixel {pixel}", zoom.scale());
                if pixel == PREVIEW_SIZE / 2 {
                    assert_eq!(cells, [0]);
                }
            }
            let (left, right) = zoom.cell_bounds(0);
            assert_eq!(left + right - 1, PREVIEW_SIZE - 1);
            assert_eq!(right - left, zoom.scale());
        }
    }
    #[test]
    fn negative_monitor_origin_and_bgra_channels_are_exact() {
        let frame = DesktopFrame {
            x: -1920,
            y: -100,
            width: 2,
            height: 1,
            bgra: vec![3, 2, 1, 0, 255, 15, 0, 255],
        };
        assert_eq!(sample(&frame, -1920, -100).unwrap().hex, "#010203");
        assert_eq!(sample(&frame, -1919, -100).unwrap().hex, "#000FFF");
        assert!(sample(&frame, -1921, -100).is_none());
        assert!(sample(&frame, -1920, -99).is_none());
    }
    #[test]
    fn preview_stays_on_target_monitor_and_away_from_pointer() {
        let m = RECT {
            left: -1920,
            top: -100,
            right: 0,
            bottom: 980,
        };
        for cursor in [
            POINT { x: -1920, y: -100 },
            POINT { x: -1, y: 979 },
            POINT { x: -900, y: 500 },
        ] {
            let p = panel_position(cursor, m);
            assert!(
                p.left >= m.left && p.top >= m.top && p.right <= m.right && p.bottom <= m.bottom
            );
            assert!(
                !((p.left..p.right).contains(&cursor.x) && (p.top..p.bottom).contains(&cursor.y))
            );
        }
    }
}
