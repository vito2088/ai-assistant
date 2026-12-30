use super::*;
mod observe;
mod panda;
mod pet;
mod rig;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::cell::RefCell;
use windows_sys::Win32::{
    Foundation::{HWND, POINT},
    UI::{
        Input::KeyboardAndMouse::{
            MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, RegisterHotKey, UnregisterHotKey,
        },
        Shell::{
            DefSubclassProc, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW,
            RemoveWindowSubclass, SetWindowSubclass, Shell_NotifyIconW,
        },
        WindowsAndMessaging::*,
    },
};

static TASKBAR_CREATED: std::sync::LazyLock<u32> =
    std::sync::LazyLock::new(|| unsafe { RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()) });
const RESTORE_TRAY: usize = 3;
const CALLBACK: u32 = WM_APP + 432;
const SCREEN: usize = 0x5011;
const VIDEO: usize = 0x5012;
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const NAME: &str = "MyAssistantNative";
thread_local! {
    static SINK:RefCell<Option<async_channel::Sender<usize>>>= const{RefCell::new(None)};
}
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
fn signal(n: usize) {
    SINK.with(|slot| {
        if let Some(tx) = slot.borrow().as_ref() {
            let _ = tx.try_send(n);
        }
    });
}
unsafe extern "system" fn callback(
    hwnd: HWND,
    msg: u32,
    w: usize,
    l: isize,
    id: usize,
    draw_frame: usize,
) -> isize {
    unsafe {
        if msg == WM_NCHITTEST && draw_frame != 0 {
            if let Some(hit) = crate::corners::resize_hit(hwnd, l) {
                return hit;
            }
        }
        if msg != 0 && msg == *TASKBAR_CREATED {
            signal(RESTORE_TRAY);
        }
        if msg == WM_HOTKEY && matches!(w, SCREEN | VIDEO) {
            signal(w);
            return 0;
        }
        if msg == CALLBACK {
            match l as u32 {
                WM_LBUTTONUP => {
                    signal(pet::BACK);
                }
                WM_RBUTTONUP => {
                    let menu = CreatePopupMenu();
                    if !menu.is_null() {
                        AppendMenuW(menu, MF_STRING, 1, wide("显示主窗口").as_ptr());
                        AppendMenuW(menu, MF_STRING, 2, wide("退出").as_ptr());
                        let mut pt = POINT::default();
                        GetCursorPos(&mut pt);
                        SetForegroundWindow(hwnd);
                        let selected = TrackPopupMenu(
                            menu,
                            TPM_RETURNCMD | TPM_RIGHTBUTTON,
                            pt.x,
                            pt.y,
                            0,
                            hwnd,
                            std::ptr::null(),
                        );
                        DestroyMenu(menu);
                        PostMessageW(hwnd, WM_NULL, 0, 0);
                        if selected == 1 {
                            signal(pet::BACK);
                        }
                        if selected == 2 {
                            signal(2)
                        }
                    }
                }
                _ => {}
            }
            return 0;
        }
        if msg == WM_NCDESTROY {
            RemoveWindowSubclass(hwnd, Some(callback), id);
        }
        DefSubclassProc(hwnd, msg, w, l)
    }
}
#[derive(Default)]
pub(super) struct Desktop {
    pub(super) pet: pet::Pet,
    hwnd: isize,
    icon: isize,
    recording_icon: isize,
    recording: Option<bool>,
    tray: bool,
    keys: bool,
    startup: bool,
    exit: bool,
    letters: Option<[Shortcut; 2]>,
    fields: Option<[Entity<InputState>; 2]>,
}
impl Desktop {
    fn letters(&self) -> [Shortcut; 2] {
        self.letters.unwrap_or_else(|| parse_pair("ZR").unwrap())
    }
    fn data(&self) -> NOTIFYICONDATAW {
        let mut data = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.hwnd as HWND,
            uID: 1,
            uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
            uCallbackMessage: CALLBACK,
            hIcon: if self.recording.is_some() && self.recording_icon != 0 {
                self.recording_icon as _
            } else {
                self.icon as _
            },
            ..Default::default()
        };
        let title = wide(match self.recording {
            Some(true) => "桌面小助手 · 录屏已暂停",
            Some(false) => "桌面小助手 · 正在录屏",
            None => "桌面小助手",
        });
        data.szTip[..title.len()].copy_from_slice(&title);
        data
    }
    pub(super) fn recording(&mut self, paused: Option<bool>) {
        if self.recording == paused {
            return;
        }
        self.recording = paused;
        if self.tray {
            unsafe {
                Shell_NotifyIconW(windows_sys::Win32::UI::Shell::NIM_MODIFY, &self.data());
            }
        }
    }
    fn tray(&mut self, on: bool) -> anyhow::Result<()> {
        if on == self.tray {
            return Ok(());
        }
        if self.icon == 0 && on {
            let bytes = include_bytes!("../../assets/32x32.png");
            self.icon = unsafe {
                CreateIconFromResourceEx(bytes.as_ptr(), bytes.len() as u32, 1, 0x30000, 16, 16, 0)
            } as isize;
            anyhow::ensure!(self.icon != 0, "托盘图标加载失败");
            if let Ok(mut icon) = ::image::load_from_memory(bytes).map(|image| image.to_rgba8()) {
                for (x, y, pixel) in icon.enumerate_pixels_mut() {
                    let dist = (x as i32 - 23).pow(2) + (y as i32 - 23).pow(2);
                    if dist <= 81 {
                        *pixel = ::image::Rgba(if dist <= 49 {
                            [230, 38, 55, 255]
                        } else {
                            [255; 4]
                        });
                    }
                }
                let mut png = std::io::Cursor::new(Vec::new());
                if icon.write_to(&mut png, ::image::ImageFormat::Png).is_ok() {
                    let bytes = png.into_inner();
                    self.recording_icon = unsafe {
                        CreateIconFromResourceEx(
                            bytes.as_ptr(),
                            bytes.len() as u32,
                            1,
                            0x30000,
                            16,
                            16,
                            0,
                        )
                    } as isize;
                }
            }
        }
        let ok = unsafe { Shell_NotifyIconW(if on { NIM_ADD } else { NIM_DELETE }, &self.data()) };
        anyhow::ensure!(!on || ok != 0, "系统托盘不可用");
        self.tray = on;
        Ok(())
    }
    fn keys(&mut self, on: bool) -> anyhow::Result<()> {
        if on == self.keys {
            return Ok(());
        }
        unsafe {
            let h = self.hwnd as HWND;
            if on {
                anyhow::ensure!(
                    RegisterHotKey(
                        h,
                        SCREEN as _,
                        MOD_NOREPEAT | self.letters()[0].0,
                        self.letters()[0].1 as u32
                    ) != 0,
                    "{} 已被占用",
                    self.letters()[0]
                );
                if RegisterHotKey(
                    h,
                    VIDEO as _,
                    MOD_NOREPEAT | self.letters()[1].0,
                    self.letters()[1].1 as u32,
                ) == 0
                {
                    UnregisterHotKey(h, SCREEN as _);
                    anyhow::bail!("{} 已被占用", self.letters()[1])
                }
            } else {
                UnregisterHotKey(h, SCREEN as _);
                UnregisterHotKey(h, VIDEO as _);
            }
        }
        self.keys = on;
        Ok(())
    }
    fn startup(&mut self, on: bool) -> anyhow::Result<()> {
        let key = windows_registry::CURRENT_USER.create(RUN)?;
        if on {
            key.set_string(NAME, format!("\"{}\"", std::env::current_exe()?.display()))?
        } else {
            key.remove_value(NAME)?
        }
        self.startup = on;
        Ok(())
    }
    pub(super) fn state(&self) -> serde_json::Value {
        serde_json::json!({"tray":self.tray,"hotkeys":self.keys,"startup":self.startup})
    }
    pub(super) fn hide_for_capture(&self) -> bool {
        let hwnd = self.hwnd as HWND;
        unsafe {
            !hwnd.is_null()
                && IsWindowVisible(hwnd) != 0
                && IsIconic(hwnd) == 0
                && ShowWindow(hwnd, SW_HIDE) != 0
        }
    }
    pub(super) fn restore_after_capture(&self) {
        let hwnd = self.hwnd as HWND;
        unsafe {
            if !hwnd.is_null() && IsWindowVisible(hwnd) == 0 {
                ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            }
        }
    }
    pub(super) fn hide_on_close(&mut self) -> bool {
        if std::mem::take(&mut self.exit) || !self.tray {
            return false;
        }
        // Explorer may have restarted. Recreate the icon before hiding the only window.
        unsafe {
            use windows_sys::Win32::UI::Shell::NIM_MODIFY;
            if Shell_NotifyIconW(NIM_MODIFY, &self.data()) == 0
                && Shell_NotifyIconW(NIM_ADD, &self.data()) == 0
            {
                return false;
            }
            ShowWindow(self.hwnd as HWND, SW_HIDE);
        }
        true
    }
}
impl Drop for Desktop {
    fn drop(&mut self) {
        if self.hwnd == 0 {
            return;
        }
        let _ = self.tray(false);
        let _ = self.keys(false);
        unsafe {
            RemoveWindowSubclass(self.hwnd as HWND, Some(callback), 1);
            if self.icon != 0 {
                DestroyIcon(self.icon as _);
            }
            if self.recording_icon != 0 {
                DestroyIcon(self.recording_icon as _);
            }
        }
        SINK.with(|slot| slot.replace(None));
    }
}
// Queue WM_CLOSE after GPUI finishes dispatching the click.
pub(super) fn request_close(window: &Window) {
    if let Ok(handle) = HasWindowHandle::window_handle(window) {
        if let RawWindowHandle::Win32(win) = handle.as_raw() {
            unsafe {
                PostMessageW(win.hwnd.get() as HWND, WM_CLOSE, 0, 0);
            }
        }
    }
}

impl Workspace {
    pub(crate) fn install_desktop(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let Ok(handle) = HasWindowHandle::window_handle(w) else {
            return;
        };
        let RawWindowHandle::Win32(win) = handle.as_raw() else {
            return;
        };
        let hwnd = win.hwnd.get() as HWND;
        if unsafe { SetWindowSubclass(hwnd, Some(callback), 1, self.draw_frame as usize) } == 0 {
            return;
        }
        self.desktop.hwnd = hwnd as isize;
        unsafe {
            let module =
                windows::Win32::System::LibraryLoader::GetModuleHandleW(None).unwrap_or_default();
            for (kind, metric) in [(ICON_SMALL, SM_CXSMICON), (ICON_BIG, SM_CXICON)] {
                let size = GetSystemMetrics(metric);
                let icon = LoadImageW(module.0, 1usize as _, IMAGE_ICON, size, size, LR_SHARED);
                if !icon.is_null() {
                    SendMessageW(hwnd, WM_SETICON, kind as usize, icon as isize);
                }
            }
        }
        self.load_pet_style();
        self.desktop.letters = self
            .store
            .preference("shortcut_letters")
            .ok()
            .flatten()
            .and_then(|s| parse_pair(&s).ok());
        self.desktop.fields = Some(self.desktop.letters().map(|key| {
            let field = cx.new(|cx| InputState::new(w, cx));
            field.update(cx, |s, cx| s.set_value(key.to_string(), w, cx));
            field
        }));
        let (tx, rx) = async_channel::bounded(8);
        crate::instance::listen(tx.clone(), pet::BACK);
        SINK.with(|slot| slot.replace(Some(tx)));
        if !self.store.is_temporary() {
            self.desktop.startup = windows_registry::CURRENT_USER
                .open(RUN)
                .and_then(|k| k.get_string(NAME))
                .is_ok();
            for (key, on) in [("tray", 0), ("hotkeys", 1)] {
                let enabled = self.store.preference(key).ok().flatten();
                if enabled.as_deref().map_or(key == "tray", |v| v == "true") {
                    let result = if on == 0 {
                        self.desktop.tray(true)
                    } else {
                        self.desktop.keys(true)
                    };
                    if let Err(e) = result {
                        self.error = Some(e.to_string())
                    }
                }
            }
        }
        cx.spawn_in(w, async move |weak, cx| {
            while let Ok(code) = rx.recv().await {
                if weak
                    .update_in(cx, |this, w, cx| match code {
                        SCREEN if this.capture.active.is_none() => this.start_capture(false, cx),
                        VIDEO => this.start_capture(true, cx),
                        RESTORE_TRAY if this.desktop.tray => unsafe {
                            if Shell_NotifyIconW(NIM_ADD, &this.desktop.data()) == 0
                                && Shell_NotifyIconW(
                                    windows_sys::Win32::UI::Shell::NIM_MODIFY,
                                    &this.desktop.data(),
                                ) == 0
                            {
                                signal(pet::BACK);
                            }
                        },
                        pet::BACK => {
                            this.pet_action(code, w, cx);
                            let hwnd = this.desktop.hwnd as HWND;
                            unsafe {
                                let mode = if IsIconic(hwnd) != 0 {
                                    SW_RESTORE
                                } else {
                                    SW_SHOW
                                };
                                ShowWindow(hwnd, mode);
                                SetForegroundWindow(hwnd);
                            }
                        }
                        600..=620 => this.pet_action(code, w, cx),
                        2 => {
                            this.desktop.exit = true;
                            if this.allow_close(w, cx) {
                                let _ = this.desktop.tray(false);
                                w.remove_window();
                                cx.quit();
                            } else {
                                signal(pet::BACK);
                            }
                            this.desktop.exit = false;
                        }
                        _ => {}
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach()
    }
    fn update_keys(&mut self, cx: &App) -> anyhow::Result<()> {
        let d = &mut self.desktop;
        let Some(fields) = &d.fields else {
            return Ok(());
        };
        let keys = parse_pair(&format!(
            "{},{}",
            fields[0].read(cx).value(),
            fields[1].read(cx).value()
        ))?;
        let text = format!("{},{}", keys[0], keys[1]);
        let old = d.letters();
        let enabled = d.keys;
        if enabled {
            d.keys(false)?
        }
        d.letters = Some(keys);
        let result = (|| {
            if enabled {
                d.keys(true)?;
            }
            self.store
                .set_preference("shortcut_letters", &text.to_ascii_uppercase())
        })();
        if let Err(e) = result {
            d.keys(false)?;
            d.letters = Some(old);
            if enabled {
                d.keys(true)?
            }
            return Err(e);
        }
        self.message = Some(format!("{} · {}", keys[0], keys[1]));
        Ok(())
    }
    pub(super) fn shortcut_state(&self) -> serde_json::Value {
        let [a, b] = self.desktop.letters();
        serde_json::json!({"screenshot":a.to_string(),"recording":b.to_string()})
    }
    pub(super) fn capture_keys(&self, record: bool, cx: &mut Context<Self>) -> Div {
        let [a, b] = self.desktop.letters();
        let key = if record { b.to_string() } else { a.to_string() };
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .text_sm()
            .child(div().w(px(110.)).child(appearance::tr("全局快捷键")))
            .child(
                div()
                    .rounded_md()
                    .px_2()
                    .py_1()
                    .bg(appearance::ink(TINT))
                    .text_color(appearance::ink(ACCENT))
                    .child(key),
            )
            .child(
                settings::toggle("全局快捷键", self.desktop.keys).on_click(cx.listener(
                    |this, _, _, cx| {
                        this.error = this
                            .set_capture_keys(!this.desktop.keys)
                            .err()
                            .map(|e| e.to_string());
                        cx.notify();
                    },
                )),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(appearance::ink(MUTED))
                    .child("截图与录屏共用开关，可在设置中修改按键"),
            )
    }

    fn set_capture_keys(&mut self, enabled: bool) -> anyhow::Result<()> {
        let old = self.desktop.keys;
        self.desktop.keys(enabled)?;
        if let Err(e) = self
            .store
            .set_preference("hotkeys", if enabled { "true" } else { "false" })
        {
            self.desktop.keys(old)?;
            return Err(e.into());
        }
        Ok(())
    }

    pub(super) fn desktop_options(&self, cx: &mut Context<Self>) -> Div {
        let d = &self.desktop;
        let tr = crate::workspace::appearance::tr;
        div()
            .flex()
            .flex_col()
            .gap_2()
            .children(
                [
                    ("tray", "关闭时驻留系统托盘", d.tray),
                    ("startup", "登录 Windows 时启动", d.startup),
                    ("hotkeys", "全局快捷键", d.keys),
                ]
                .into_iter()
                .filter(|(key, _, _)| *key != "startup" || !self.store.is_temporary())
                .map(|(key, label, on)| {
                    settings::row(label)
                        .id(key)
                        .child(settings::toggle(label, on).on_click(cx.listener(
                            move |this, _, _, cx| {
                                let d = &mut this.desktop;
                                let result = match key {
                                    "tray" => d.tray(!on),
                                    "hotkeys" => this.set_capture_keys(!on),
                                    _ => d.startup(!on),
                                };
                                this.error = result
                                    .and_then(|_| {
                                        if key != "tray" {
                                            Ok(())
                                        } else {
                                            this.store.set_preference(
                                                key,
                                                if on { "false" } else { "true" },
                                            )
                                        }
                                    })
                                    .err()
                                    .map(|e| e.to_string());
                                cx.notify()
                            },
                        )))
                }),
            )
            .when_some(d.fields.as_ref(), |d, fields| {
                d.child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .flex_wrap()
                        .child(format!("{}", tr("截图")))
                        .child(
                            div()
                                .w(px(145.))
                                .child(Input::new(&fields[0]).id("screen-key")),
                        )
                        .child(format!("{}", tr("录屏")))
                        .child(
                            div()
                                .w(px(145.))
                                .child(Input::new(&fields[1]).id("record-key")),
                        )
                        .child(action("应用按键", ACCENT).on_click(cx.listener(
                            |this, _, _, cx| {
                                this.error = this.update_keys(cx).err().map(|e| e.to_string());
                                cx.notify()
                            },
                        ))),
                )
            })
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Shortcut(u32, u8);
impl std::fmt::Display for Shortcut {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for (bit, name) in [
            (MOD_CONTROL, "Ctrl"),
            (MOD_ALT, "Alt"),
            (MOD_SHIFT, "Shift"),
        ] {
            if self.0 & bit != 0 {
                write!(f, "{name}+")?;
            }
        }
        write!(f, "{}", self.1 as char)
    }
}
fn parse_pair(text: &str) -> anyhow::Result<[Shortcut; 2]> {
    if !text.contains(',') {
        let [a, b] = parse_letters(text)?;
        return Ok([Shortcut(MOD_ALT, a), Shortcut(MOD_CONTROL | MOD_ALT, b)]);
    }
    fn one(s: &str) -> anyhow::Result<Shortcut> {
        let mut parts = s.split('+').map(str::trim);
        let key = parts.next_back().unwrap_or("");
        anyhow::ensure!(
            key.len() == 1 && key.as_bytes()[0].is_ascii_alphanumeric(),
            "末尾需要一个字母或数字"
        );
        let mut flags = 0;
        for part in parts {
            let flag = match part.to_ascii_lowercase().as_str() {
                "alt" => MOD_ALT,
                "ctrl" => MOD_CONTROL,
                "shift" => MOD_SHIFT,
                _ => anyhow::bail!("支持 Ctrl、Alt、Shift，例如 Ctrl+Shift+S"),
            };
            anyhow::ensure!(flags & flag == 0, "修饰键重复");
            flags |= flag;
        }
        anyhow::ensure!(flags & (MOD_ALT | MOD_CONTROL) != 0, "至少包含 Ctrl 或 Alt");
        Ok(Shortcut(flags, key.as_bytes()[0].to_ascii_uppercase()))
    }
    let (a, b) = text.split_once(',').unwrap();
    let pair = [one(a)?, one(b)?];
    anyhow::ensure!(pair[0] != pair[1], "两个快捷键不能相同");
    Ok(pair)
}
fn parse_letters(text: &str) -> anyhow::Result<[u8; 2]> {
    anyhow::ensure!(
        text.len() == 2 && text.bytes().all(|b| b.is_ascii_alphanumeric()),
        "只支持英文字母和数字"
    );
    Ok([
        text.as_bytes()[0].to_ascii_uppercase(),
        text.as_bytes()[1].to_ascii_uppercase(),
    ])
}
#[cfg(test)]
mod tests {
    #[test]
    fn tray_tip_tracks_mock_recording_without_registering_an_icon() {
        let mut desktop = super::Desktop::default();
        for (state, text) in [
            (Some(false), "正在录屏"),
            (Some(true), "录屏已暂停"),
            (None, "桌面小助手"),
        ] {
            assert!(!desktop.tray);
            desktop.recording(state);
            let tip = desktop.data().szTip;
            let len = tip.iter().position(|&c| c == 0).unwrap();
            assert!(String::from_utf16_lossy(&tip[..len]).ends_with(text));
        }
    }

    #[test]
    fn shortcut_validation() {
        assert_eq!(
            super::parse_pair("ZR").unwrap(),
            super::parse_pair("Alt+Z,Ctrl+Alt+R").unwrap()
        );
        assert_eq!(
            super::parse_pair("shift+ctrl+s,alt+9").unwrap()[0].to_string(),
            "Ctrl+Shift+S"
        );
        for text in ["Alt+a,Alt+A", "Shift+Z,Alt+R", "Ctrl+Ctrl+A,Alt+R"] {
            assert!(super::parse_pair(text).is_err());
        }
        assert_eq!(super::parse_letters("a9").unwrap(), *b"A9");
        for value in ["", "ab3", "aa\n", "é", " a"] {
            assert!(super::parse_letters(value).is_err())
        }
    }
}
