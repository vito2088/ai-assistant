//! Only the foreground application's client area. Never fall back to a desktop copy.
use super::*;
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};
use windows::{
    Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap},
    Media::Ocr::OcrEngine,
    Storage::Streams::DataWriter,
    Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize},
};
use windows_sys::Win32::{
    Foundation::RECT,
    Graphics::Gdi::*,
    Storage::Xps::{PW_CLIENTONLY, PrintWindow},
};
type Target = (isize, u32);
fn foreground() -> Option<Target> {
    unsafe {
        let h = GetForegroundWindow();
        let mut pid = 0;
        GetWindowThreadProcessId(h, &mut pid);
        if pid == 0
            || pid == std::process::id()
            || IsIconic(h) != 0
            || IsWindowVisible(h) == 0
            || h == GetShellWindow()
            || h == GetDesktopWindow()
        {
            return None;
        }
        Some((h as isize, pid))
    }
}
fn recognize(target: Target, cancel: &AtomicBool) -> anyhow::Result<String> {
    let valid = || !cancel.load(Ordering::Acquire) && foreground() == Some(target);
    anyhow::ensure!(valid(), "前台已切换");
    read_window(target.0 as HWND, valid)
}
fn read_window(h: HWND, valid: impl Fn() -> bool) -> anyhow::Result<String> {
    let mut r = RECT::default();
    unsafe {
        GetClientRect(h, &mut r);
    }
    let (w, height) = (r.right, r.bottom);
    anyhow::ensure!(
        w > 0 && height > 0 && w <= 4096 && height <= 4096,
        "窗口尺寸不支持"
    );
    let bytes = unsafe {
        let dc = CreateCompatibleDC(std::ptr::null_mut());
        anyhow::ensure!(!dc.is_null(), "无法初始化");
        let mut bits = std::ptr::null_mut();
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as _,
                biWidth: w,
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..Default::default()
            },
            ..Default::default()
        };
        let bmp = CreateDIBSection(
            dc,
            &info,
            DIB_RGB_COLORS,
            &mut bits,
            std::ptr::null_mut(),
            0,
        );
        if bmp.is_null() {
            DeleteDC(dc);
            anyhow::bail!("窗口不可用")
        }
        let prev = SelectObject(dc, bmp);
        let ok = valid() && PrintWindow(h, dc, PW_CLIENTONLY | PW_RENDERFULLCONTENT) != 0;
        let data = ok.then(|| {
            std::slice::from_raw_parts(bits.cast::<u8>(), (w * height * 4) as usize).to_vec()
        });
        SelectObject(dc, prev);
        DeleteObject(bmp);
        DeleteDC(dc);
        data.ok_or_else(|| anyhow::anyhow!("窗口不可用"))?
    };
    anyhow::ensure!(valid(), "已停止");
    unsafe {
        RoInitialize(RO_INIT_MULTITHREADED)?;
    }
    struct Guard;
    impl Drop for Guard {
        fn drop(&mut self) {
            unsafe { RoUninitialize() }
        }
    }
    let _guard = Guard;
    let writer = DataWriter::new()?;
    writer.WriteBytes(&bytes)?;
    let bitmap = SoftwareBitmap::CreateCopyFromBuffer(
        &writer.DetachBuffer()?,
        BitmapPixelFormat::Bgra8,
        w,
        height,
    )?;
    let result = OcrEngine::TryCreateFromUserProfileLanguages()?
        .RecognizeAsync(&bitmap)?
        .join()?;
    Ok(result.Text()?.to_string())
}
struct Watch {
    target: Option<Target>,
    next: Instant,
    text: String,
    status: &'static str,
    cancel: Arc<AtomicBool>,
    receiver: Option<std::sync::mpsc::Receiver<Option<String>>>,
    once: bool,
    attempted: bool,
}
impl Drop for Watch {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Release)
    }
}
thread_local! {static WATCH:RefCell<Option<Watch>>=const{RefCell::new(None)};}
pub(super) fn stop() {
    WATCH.with(|s| s.replace(None));
}
pub(super) fn active() -> bool {
    WATCH.with(|s| s.borrow().is_some())
}
pub(super) fn start(once: bool) {
    WATCH.with(|s| {
        s.replace(Some(Watch {
            target: None,
            next: Instant::now(),
            text: String::new(),
            status: "请切换到目标窗口",
            cancel: Arc::new(AtomicBool::new(false)),
            receiver: None,
            attempted: false,
            once,
        }))
    });
}
pub(super) fn status() -> (&'static str, bool) {
    WATCH.with(|s| {
        s.borrow()
            .as_ref()
            .map(|w| (w.status, !w.text.is_empty()))
            .unwrap_or(("", false))
    })
}
pub(super) fn take() -> Option<String> {
    WATCH
        .with(|s| s.replace(None))
        .and_then(|mut w| (!w.text.is_empty()).then(|| std::mem::take(&mut w.text)))
}
#[cfg(test)]
mod tests {
    use super::{Ordering, WATCH, active, start, stop, take};
    #[test]
    #[ignore = "requires a Windows OCR language pack"]
    fn local_window_ocr() {
        use std::ptr::{null, null_mut};
        use windows_sys::Win32::{Graphics::Gdi::*, UI::WindowsAndMessaging::*};
        unsafe {
            let h = CreateWindowExW(
                0,
                windows_sys::w!("STATIC"),
                windows_sys::w!("HELLO  12345"),
                WS_POPUP,
                0,
                0,
                640,
                120,
                null_mut(),
                null_mut(),
                null_mut(),
                null(),
            );
            assert!(!h.is_null());
            let font = CreateFontW(
                50,
                0,
                0,
                0,
                400,
                0,
                0,
                0,
                1,
                0,
                0,
                0,
                0,
                windows_sys::w!("Arial"),
            );
            SendMessageW(h, WM_SETFONT, font as usize, 0);
            ShowWindow(h, SW_SHOWNOACTIVATE);
            UpdateWindow(h);
            let target = h as isize;
            let worker = std::thread::spawn(move || super::read_window(target as _, || true));
            while !worker.is_finished() {
                let mut msg = MSG::default();
                while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
                    DispatchMessageW(&msg);
                }
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            let result = worker.join().unwrap();
            DestroyWindow(h);
            DeleteObject(font);
            let text = result.unwrap();
            assert!(text.contains("12345"), "fixture OCR: {text:?}");
        }
    }
    #[test]
    fn stop_discards_text_and_invalidates_worker() {
        start(false);
        let cancel = WATCH.with(|slot| {
            let mut watch = slot.borrow_mut();
            let w = watch.as_mut().unwrap();
            w.text = "synthetic".into();
            w.cancel.clone()
        });
        stop();
        assert!(cancel.load(Ordering::Acquire));
        assert!(take().is_none());
        start(true);
        assert!(active());
        assert!(take().is_none());
        assert!(!active());
    }
}
pub(super) fn tick() {
    WATCH.with(|s| {
        let mut slot = s.borrow_mut();
        let Some(w) = slot.as_mut() else { return };
        if w.once && w.attempted && w.receiver.is_none() {
            return;
        }
        let now = Instant::now();
        let current = foreground();
        if current != w.target {
            w.cancel.store(true, Ordering::Release);
            w.cancel = Arc::new(AtomicBool::new(false));
            w.receiver = None;
            w.text.clear();
            w.target = current;
            if w.once && w.attempted {
                w.status = "窗口已切换 · 单次观察结束";
                return;
            }
            w.status = if current.is_some() {
                "正在识别前台窗口"
            } else {
                "等待前台窗口"
            };
            w.next = now + Duration::from_millis(420);
        }
        let Some(target) = current else { return };
        if let Some(rx) = &w.receiver {
            match rx.try_recv() {
                Err(std::sync::mpsc::TryRecvError::Empty) => return,
                Ok(Some(t)) if !t.trim().is_empty() => {
                    let changed = w.text != t;
                    w.text = t;
                    w.status = if w.once {
                        "单次识别完成"
                    } else if changed {
                        "实时观察中 · 文字有更新"
                    } else {
                        "实时观察中 · 本机识别"
                    };
                }
                _ => {
                    w.text.clear();
                    w.status = "未识别到文字 · 检查窗口或 OCR 语言包";
                }
            }
            w.receiver = None;
            w.next = now + Duration::from_secs(2);
        } else if now >= w.next {
            let (tx, rx) = std::sync::mpsc::sync_channel(1);
            let cancel = w.cancel.clone();
            w.receiver = Some(rx);
            w.attempted = true;
            let _ = std::thread::Builder::new()
                .name("pet-local-ocr".into())
                .spawn(move || {
                    let result = recognize(target, &cancel).ok();
                    if !cancel.load(Ordering::Acquire) {
                        let _ = tx.send(result);
                    }
                });
        }
    });
}
