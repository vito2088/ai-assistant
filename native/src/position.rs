//! Main-window placement is machine-local, outside imported/synced preferences.
use gpui_kit::{
    App, Bounds, Context, Pixels, Window, WindowBounds, WindowOptions, point, px, size,
};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use serde::{Deserialize, Serialize};
use std::{cell::RefCell, path::PathBuf, rc::Rc, time::Duration};
use windows_sys::Win32::{
    Foundation::HWND,
    UI::WindowsAndMessaging::{
        GWL_EXSTYLE, GetWindowLongW, IsIconic, IsWindowVisible, IsZoomed, WS_EX_TOPMOST,
    },
};

#[derive(Serialize, Deserialize)]
struct Saved {
    device: String,
    // GPUI exposes the client area in logical pixels at the display's DPI.
    x: f32,
    y: f32,
    width: f32,
    height: f32,
}

impl Saved {
    fn capture(device: String, work: Bounds<Pixels>, rect: Bounds<Pixels>) -> Self {
        Self {
            device,
            x: (rect.origin.x - work.origin.x).into(),
            y: (rect.origin.y - work.origin.y).into(),
            width: rect.size.width.into(),
            height: rect.size.height.into(),
        }
    }

    fn restore(&self, work: Bounds<Pixels>, same: bool) -> Option<Bounds<Pixels>> {
        let w: f32 = work.size.width.into();
        let h: f32 = work.size.height.into();
        if w <= 0. || h <= 0. || self.width <= 0. || self.height <= 0. {
            return None;
        }
        let width = self.width.max(760.).min(w);
        let height = self.height.max(540.).min(h);
        let (x, y) = if same {
            (self.x.clamp(0., w - width), self.y.clamp(0., h - height))
        } else {
            ((w - width) / 2., (h - height) / 2.)
        };
        Some(Bounds {
            origin: work.origin + point(px(x), px(y)),
            size: size(px(width), px(height)),
        })
    }
}

fn capture(hwnd: HWND, window: &Window, cx: &App) -> Option<Saved> {
    if window.is_fullscreen()
        || unsafe {
            IsIconic(hwnd) != 0
                || IsZoomed(hwnd) != 0
                || IsWindowVisible(hwnd) == 0
                || GetWindowLongW(hwnd, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST != 0
        }
    {
        return None;
    }
    let display = window.display(cx)?;
    let rect = window.bounds();
    let work = display.visible_bounds();
    if !work.intersects(&rect) {
        return None;
    }
    Some(Saved::capture(display.uuid().ok()?.to_string(), work, rect))
}

fn path() -> Option<PathBuf> {
    Some(
        dirs::data_dir()?
            .join("com.myassistant.native")
            .join("window-position.json"),
    )
}

// Create directly on the target display. Moving an already scaled window there
// after creation can cause WM_DPICHANGED to scale it a second time.
pub fn restore(options: &mut WindowOptions, cx: &App) -> Option<()> {
    let saved: Saved = serde_json::from_reader(std::fs::File::open(path()?).ok()?).ok()?;
    let target = cx
        .displays()
        .into_iter()
        .find(|d| d.uuid().is_ok_and(|uuid| uuid.to_string() == saved.device));
    let same = target.is_some();
    let display = target.or_else(|| cx.primary_display())?;
    let bounds = saved.restore(display.visible_bounds(), same)?;
    options.display_id = Some(display.id());
    options.window_bounds = Some(WindowBounds::Windowed(bounds));
    Some(())
}

#[derive(Clone, Default)]
pub struct Placement(Rc<RefCell<Option<Saved>>>);

impl Placement {
    pub fn install(&self, window: &mut Window, cx: &mut Context<crate::Workspace>) {
        let Ok(handle) = window.window_handle() else {
            return;
        };
        let RawWindowHandle::Win32(win) = handle.as_raw() else {
            return;
        };
        let hwnd = win.hwnd.get() as HWND;
        let pending = self.clone();
        // Dropping the previous GPUI task cancels the outstanding debounce.
        let mut timer = None;
        cx.observe_window_bounds(window, move |_, window, cx| {
            if let Some(saved) = capture(hwnd, window, cx) {
                pending.0.replace(Some(saved));
                let pending = pending.clone();
                timer.replace(cx.spawn(async move |_, cx| {
                    cx.background_executor()
                        .timer(Duration::from_millis(350))
                        .await;
                    pending.flush();
                }));
            }
        })
        .detach();
    }

    pub fn flush(&self) {
        let Some(saved) = self.0.take() else { return };
        if let Err(error) = save(&saved) {
            eprintln!("保存主窗口位置失败 {error}");
            self.0.replace(Some(saved));
        }
    }
}

fn save(saved: &Saved) -> anyhow::Result<()> {
    let Some(path) = path() else { return Ok(()) };
    let mut file = tempfile::NamedTempFile::new_in(path.parent().unwrap())?;
    serde_json::to_writer(&mut file, saved)?;
    file.persist(path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{Bounds, Pixels, Saved, point, px, size};

    fn rect(x: f32, y: f32, w: f32, h: f32) -> Bounds<Pixels> {
        Bounds {
            origin: point(px(x), px(y)),
            size: size(px(w), px(h)),
        }
    }

    #[test]
    fn follows_display_across_rearrangement_and_dpi_changes() {
        let before = rect(-1920. / 1.25, 50. / 1.25, 1920. / 1.25, 1080. / 1.25);
        let saved = Saved::capture(
            "external".into(),
            before,
            rect(-1820. / 1.25, 100. / 1.25, 1000. / 1.25, 750. / 1.25),
        );
        let after = rect(1920. / 1.5, 60. / 1.5, 1920. / 1.5, 1080. / 1.5);
        assert_eq!(
            saved.restore(after, true),
            Some(rect(2040. / 1.5, 120. / 1.5, 800., 600.))
        );
        assert_eq!(
            saved.restore(rect(0., 40., 1920., 1080.), false),
            Some(rect(560., 280., 800., 600.))
        );
    }

    #[test]
    fn keeps_title_bar_reachable_and_respects_work_area() {
        let saved = Saved {
            device: "main".into(),
            x: 1e30,
            y: -3000.,
            width: 1.,
            height: 9999.,
        };
        assert_eq!(
            saved.restore(rect(0., 40., 1920., 1080.), true),
            Some(rect(1160., 40., 760., 1080.))
        );
        assert_eq!(
            saved.restore(rect(0., 40., 640., 360.), true),
            Some(rect(0., 40., 640., 360.))
        );
    }
}
