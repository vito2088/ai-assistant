//! Rust owns capture lifecycle and global shortcuts; WebView events are UI updates only.
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet, VecDeque},
    str::FromStr,
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex,
    },
};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutEvent, ShortcutState};
use windows::Win32::{
    Foundation::{HWND, LPARAM, WPARAM},
    UI::WindowsAndMessaging::{PostMessageW, WM_APP},
};

pub const NOTIFY: u32 = WM_APP + 27;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Screenshot,
    Recording,
}
impl Kind {
    pub fn key(self) -> &'static str {
        if self == Self::Screenshot {
            "screenshot"
        } else {
            "recording"
        }
    }
    pub fn parse(s: &str) -> Result<Self, String> {
        match s {
            "screenshot" => Ok(Self::Screenshot),
            "recording" => Ok(Self::Recording),
            _ => Err("无效捕获类型".into()),
        }
    }
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeOptions {
    pub display_id: usize,
    pub hide_helper: bool,
    pub hide_screenshot: bool,
}
impl Default for RuntimeOptions {
    fn default() -> Self {
        Self {
            display_id: 1,
            hide_helper: true,
            hide_screenshot: false,
        }
    }
}

#[derive(Clone)]
pub struct Options {
    pub id: String,
    pub kind: Kind,
    pub display_id: usize,
    pub language: String,
    pub screenshot_directory: String,
    pub countdown: u32,
    pub fps: u32,
    pub cursor: bool,
    pub auto_ocr: bool,
    pub auto_translate: bool,
    pub ai_enabled: bool,
}
impl Options {
    /// None means automatic analysis is off; Some selects OCR with/without translation.
    pub fn automatic_ocr(&self) -> Option<bool> {
        (self.kind == Kind::Screenshot && self.auto_ocr)
            .then_some(self.auto_translate && self.ai_enabled)
    }
    pub fn tr<'a>(&self, zh: &'a str, en: &'a str, es: &'a str) -> &'a str {
        match self.language.as_str() {
            "en" => en,
            "es" => es,
            _ => zh,
        }
    }
}
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub active: bool,
    pub id: Option<String>,
    pub kind: Option<Kind>,
}

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OcrResult {
    pub id: String,
    pub revision: u64,
    pub text: String,
    pub translated: String,
    pub error: String,
}
pub enum Message {
    Cancel,
    Stop,
    Pause,
    Ocr(OcrResult),
    Recording(super::tools::RecordingStatus),
    Failure(String),
}
struct Context {
    id: String,
    kind: Kind,
    hwnd: isize,
    revision: u64,
    messages: VecDeque<Message>,
    drafts: HashSet<String>,
    pending_ocr: Option<serde_json::Value>,
}
impl Context {
    fn new(id: String, kind: Kind) -> Self {
        Self {id,kind,hwnd:0,revision:0,messages:VecDeque::new(),drafts:HashSet::new(),pending_ocr:None}
    }
    fn notify(&self) {
        if self.hwnd != 0 {
            unsafe {let _=PostMessageW(Some(HWND(self.hwnd as *mut _)),NOTIFY,WPARAM(0),LPARAM(0));}
        }
    }
}
#[derive(Default)]
pub struct Service {
    pub busy: AtomicBool,
    runtime: Mutex<RuntimeOptions>,
    current: Mutex<Option<Context>>,
    shortcuts: Mutex<HashMap<u32, (Kind, String)>>,
    editing: Mutex<Option<Kind>>,
}

fn setting(app: &AppHandle, key: &str) -> serde_json::Value {
    super::get_setting(app.clone(), key.into())
        .ok()
        .flatten()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}
pub fn configure(app: &AppHandle, display_id: usize, hide_helper: bool, hide_screenshot: bool) -> Result<(), String> {
    if display_id < 1 {
        return Err("无效显示器".into());
    }
    *app.state::<Service>()
        .runtime
        .lock()
        .map_err(|e| e.to_string())? = RuntimeOptions {
        display_id,
        hide_helper,
        hide_screenshot,
    };
    Ok(())
}
pub fn runtime(app: &AppHandle) -> Result<RuntimeOptions, String> {
    Ok(app
        .state::<Service>()
        .runtime
        .lock()
        .map_err(|e| e.to_string())?
        .clone())
}
pub fn status(app: &AppHandle) -> Status {
    let s = app.state::<Service>();
    let current = s
        .current
        .lock()
        .ok()
        .and_then(|c| c.as_ref().map(|c| (c.kind, c.id.clone())));
    Status {
        active: s.busy.load(Ordering::Acquire),
        kind: current.as_ref().map(|c| c.0),
        id: current.map(|c| c.1),
    }
}

pub fn attach(app: &AppHandle, options: &Options, hwnd: HWND) {
    let s=app.state::<Service>();
    let mut current=s.current.lock().unwrap_or_else(|e| e.into_inner());
    let c=current.get_or_insert_with(||Context::new(options.id.clone(),options.kind));
    c.hwnd=hwnd.0 as isize;
    if !c.messages.is_empty(){c.notify();}
}
pub fn messages(app: &AppHandle, id: &str) -> Vec<Message> {
    let s = app.state::<Service>();
    let mut guard = s.current.lock().unwrap_or_else(|e| e.into_inner());
    guard
        .as_mut()
        .filter(|c| c.id == id)
        .map(|c| c.messages.drain(..).collect())
        .unwrap_or_default()
}
pub fn post(app: &AppHandle, message: Message) {
    if let Ok(mut current) = app.state::<Service>().current.lock() {
        if let Some(c) = current.as_mut() {
            c.messages.push_back(message);
            c.notify();
        }
    }
}
pub fn post_for(app: &AppHandle, id: &str, message: Message) {
    if let Ok(mut guard) = app.state::<Service>().current.lock() {
        if let Some(c) = guard.as_mut().filter(|c| c.id == id) {
            c.messages.push_back(message);
            c.notify();
        }
    }
}
pub fn request_ocr(
    app: &AppHandle,
    options: &Options,
    revision: u64,
    path: String,
    translate: bool,
    text: String,
) -> Result<(), String> {
    let state = app.state::<Service>();
    let mut guard = state.current.lock().map_err(|e| e.to_string())?;
    let c = guard
        .as_mut()
        .filter(|c| c.id == options.id)
        .ok_or("捕获已结束")?;
    for old in c.drafts.drain() {
        let _ = super::capture_workspace::delete_capture_draft(app.clone(), old);
    }
    c.revision = revision;
    if !path.is_empty() {
        c.drafts.insert(path.clone());
    }
    let payload = serde_json::json!({"id":options.id,"revision":revision,"path":path,"translate":translate,"text":text});
    c.pending_ocr = Some(payload.clone());
    drop(guard);
    app.emit("native-capture-ocr", payload).map_err(|e|e.to_string())
}
pub fn pending_ocr(app: &AppHandle) -> Option<serde_json::Value> {
    app.state::<Service>().current.lock().ok().and_then(|c| c.as_ref().and_then(|c| c.pending_ocr.clone()))
}
pub fn ocr_result(app: &AppHandle, result: OcrResult) -> Result<(), String> {
    if result.text.len() > 100_000
        || result.translated.len() > 100_000
        || result.error.len() > 10_000
    {
        return Err("识别结果过长".into());
    }
    let state = app.state::<Service>();
    let mut guard = state.current.lock().map_err(|e| e.to_string())?;
    if let Some(c) = guard
        .as_mut()
        .filter(|c| c.id == result.id && c.revision == result.revision)
    {
        c.pending_ocr = None;
        for old in c.drafts.drain() {
            let _ = super::capture_workspace::delete_capture_draft(app.clone(), old);
        }
        c.messages.push_back(Message::Ocr(result));
        unsafe {
            let _ = PostMessageW(Some(HWND(c.hwnd as *mut _)), NOTIFY, WPARAM(0), LPARAM(0));
        }
    }
    Ok(())
}
fn detach(app: &AppHandle) {
    if let Some(c) = app
        .state::<Service>()
        .current
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .take()
    {
        for p in c.drafts {
            let _ = super::capture_workspace::delete_capture_draft(app.clone(), p);
        }
    }
}

pub fn start(app: &AppHandle, kind: Kind) -> Result<(), String> {
    if kind == Kind::Recording && super::tools::recording_active(app) {
        post(app, Message::Stop);
        return Ok(());
    }
    let service = app.state::<Service>();
    service
        .busy
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
        .map_err(|_| "请先完成当前截图或录屏".to_string())?;
    let id=uuid::Uuid::new_v4().to_string();
    *service.current.lock().unwrap_or_else(|e|e.into_inner())=Some(Context::new(id.clone(),kind));
    // Each Win32 editor owns an STA and a message queue. Never reuse a worker
    // that may still be receiving input or WM_QUIT from another native window.
    let owner = app.clone();
    std::thread::Builder::new().name("capture-editor".into()).spawn(move || {
        let app = owner;
        let outcome = (|| {
            let settings = super::settings_file::capture_settings(&app)?;
            let visibility = &settings["feature_visibility"];
            if visibility[kind.key()] == false {
                return Err("请先在设置中显示此功能".into());
            }
            if super::tools::recording_active(&app) {
                return Err("请先结束录屏".into());
            }
            let runtime = runtime(&app)?;
            let p = &settings["capture_preferences"];
            let options = Options {
                id: id.clone(),
                kind,
                display_id: runtime.display_id,
                language: settings["ui_language"].as_str().unwrap_or("zh-CN").into(),
                screenshot_directory: p["screenshotDirectory"].as_str().unwrap_or("").into(),
                countdown: p["countdown"].as_u64().unwrap_or(3).min(10) as u32,
                fps: p["fps"].as_u64().unwrap_or(30).clamp(15, 60) as u32,
                cursor: p["cursor"].as_bool().unwrap_or(true),
                auto_ocr: p["autoOcr"].as_bool().unwrap_or(false),
                auto_translate: p["autoTranslate"].as_bool().unwrap_or(false),
                ai_enabled: visibility["aiChat"] != false,
            };
            let main = app.get_webview_window("main").ok_or("主窗口不可用")?;
            let hide = match kind {
                Kind::Screenshot => runtime.hide_screenshot,
                Kind::Recording => runtime.hide_helper,
            };
            let hidden = hide && main.is_visible().map_err(|e| e.to_string())?
                && !main.is_minimized().map_err(|e| e.to_string())?;
            let focused = hidden && main.is_focused().unwrap_or(false);
            if hidden {
                main.hide().map_err(|e| e.to_string())?;
            }
            let _ = app.emit(
                "native-capture-started",
                serde_json::json!({"kind":kind,"id":id}),
            );
            let result = super::native_capture::run_editor(app.clone(), options, hidden);
            let force = kind == Kind::Recording || result.is_err();
            if force || hidden {
                let _ = main.show();
                let _ = main.unminimize();
                if force || focused {
                    let _ = main.set_focus();
                }
            }
            result
        })();
        detach(&app);
        app.state::<Service>().busy.store(false, Ordering::Release);
        match outcome {
            Ok(result) => {
                let _ = app.emit(
                    "native-capture-finished",
                    serde_json::json!({"kind":kind,"id":id,"result":result}),
                );
            }
            Err(error) => {
                let _ = app.emit(
                    "native-capture-finished",
                    serde_json::json!({"kind":kind,"id":id,"error":error}),
                );
            }
        }
    }).map_err(|error| {
        detach(app);
        service.busy.store(false, Ordering::Release);
        error.to_string()
    })?;
    Ok(())
}

fn parsed(key: &str) -> Result<Shortcut, String> {
    if !key
        .split('+')
        .any(|p| matches!(p, "Ctrl" | "Alt" | "Shift" | "Super"))
    {
        return Err("快捷键必须包含 Ctrl、Alt、Shift 或 Win/⌘".into());
    }
    Shortcut::from_str(key).map_err(|e| e.to_string())
}
pub fn register(app: &AppHandle, kind: Kind, key: String) -> Result<(), String> {
    let shortcut = parsed(&key)?;
    let state = app.state::<Service>();
    if state
        .shortcuts
        .lock()
        .map_err(|e| e.to_string())?
        .contains_key(&shortcut.id())
    {
        state
            .shortcuts
            .lock()
            .map_err(|e| e.to_string())?
            .insert(shortcut.id(), (kind, key));
        return Ok(());
    }
    app.global_shortcut()
        .register(shortcut)
        .map_err(|e| e.to_string())?;
    state
        .shortcuts
        .lock()
        .map_err(|e| e.to_string())?
        .insert(shortcut.id(), (kind, key));
    Ok(())
}
pub fn unregister(app: &AppHandle, key: &str) -> Result<(), String> {
    let shortcut = parsed(key)?;
    app.global_shortcut()
        .unregister(shortcut)
        .map_err(|e| e.to_string())?;
    app.state::<Service>()
        .shortcuts
        .lock()
        .map_err(|e| e.to_string())?
        .remove(&shortcut.id());
    Ok(())
}
pub fn sync_shortcuts(app: &AppHandle) -> Result<(), String> {
    let saved = setting(app, "capture_shortcuts");
    let mut wanted = HashSet::new();
    for kind in [Kind::Screenshot, Kind::Recording] {
        let key = saved[kind.key()]
            .as_str()
            .unwrap_or(if kind == Kind::Screenshot {
                "Alt+KeyZ"
            } else {
                "Ctrl+Alt+KeyR"
            });
        if key.is_empty() {
            continue;
        }
        let Ok(shortcut) = parsed(key) else {
            continue;
        };
        wanted.insert(shortcut.id());
        let _ = register(app, kind, key.into());
    }
    let existing = app
        .state::<Service>()
        .shortcuts
        .lock()
        .map_err(|e| e.to_string())?
        .clone();
    for (id, (_, key)) in existing {
        if !wanted.contains(&id) {
            unregister(app, &key)?;
        }
    }
    Ok(())
}
pub fn edit_shortcut(app: &AppHandle, kind: Option<Kind>) {
    let kind = kind.filter(|_| app.get_webview_window("main").is_some_and(|w| w.is_focused().unwrap_or(false)));
    *app.state::<Service>()
        .editing
        .lock()
        .unwrap_or_else(|e| e.into_inner()) = kind;
}
pub fn shortcut(app: &AppHandle, key: &Shortcut, event: ShortcutEvent) {
    let state = app.state::<Service>();
    let binding = state
        .shortcuts
        .lock()
        .ok()
        .and_then(|m| m.get(&key.id()).cloned());
    if let Some((kind, value)) = binding {
        // Start the snapshot on key down instead of waiting for the user to let go.
        let trigger = if kind == Kind::Screenshot { ShortcutState::Pressed } else { ShortcutState::Released };
        if event.state != trigger {
            return;
        }
        if let Some(edit) = state.editing.lock().ok().and_then(|e| *e) {
            let _ = app.emit(
                "native-shortcut-edit",
                serde_json::json!({"kind":edit,"key":value}),
            );
            return;
        }
        if state.busy.load(Ordering::Acquire)
            && !(kind == Kind::Recording && super::tools::recording_active(app))
        {
            return;
        }
        if let Err(error) = start(app, kind) {
            let _ = app.emit("native-capture-error", error);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // Run explicitly on a Windows desktop. The test owns its editor windows,
    // does not register system hotkeys and never writes an image or clipboard.
    #[test]
    #[ignore = "opens a native overlay twice on the interactive desktop"]
    fn desktop_editor_survives_shortcut_release_and_reopen() {
        use std::{sync::mpsc, time::Duration};
        use tauri::Listener;
        use windows::Win32::UI::WindowsAndMessaging::{
            GetForegroundWindow, IsWindowVisible, WM_KEYDOWN, WM_SYSKEYUP, WM_RBUTTONUP,
        };
        let mut context = tauri::generate_context!();
        context.config_mut().app.windows.clear();
        let app = tauri::Builder::default().any_thread().manage(Service::default())
            .build(context).unwrap();
        let handle = app.handle();
        let (ready, events) = mpsc::channel();
        handle.listen("native-capture-ready", move |_| { let _ = ready.send(()); });
        for index in 0..2 {
            let options = Options {
                id: format!("desktop-test-{index}"), kind: Kind::Screenshot, display_id: 1,
                language: "zh-CN".into(), screenshot_directory: String::new(), countdown: 3,
                fps: 30, cursor: true, auto_ocr: false, auto_translate: false, ai_enabled: false,
            };
            let editor = handle.clone();
            let worker = std::thread::spawn(move || {
                super::super::native_capture::run_editor(editor, options, false)
            });
            events.recv_timeout(Duration::from_secs(12)).expect("first visible frame");
            let raw = handle.state::<Service>().current.lock().unwrap().as_ref().unwrap().hwnd;
            let hwnd = HWND(raw as *mut _);
            unsafe {
                for key in [0x5a, 0x12] {
                    PostMessageW(Some(hwnd), WM_SYSKEYUP, WPARAM(key), LPARAM(0)).unwrap();
                }
                PostMessageW(Some(hwnd), WM_RBUTTONUP, WPARAM(0), LPARAM(0)).unwrap();
            }
            std::thread::sleep(Duration::from_millis(1200));
            let visible = unsafe { IsWindowVisible(hwnd).as_bool() };
            let focused = unsafe { GetForegroundWindow() == hwnd };
            eprintln!("session {index} after 1200ms: visible={visible}, foreground={focused}");
            if !worker.is_finished() {
                unsafe { PostMessageW(Some(hwnd), WM_KEYDOWN, WPARAM(27), LPARAM(0)).unwrap(); }
            }
            let result = worker.join().unwrap().unwrap();
            detach(handle);
            assert!(visible, "overlay vanished before Escape");
            assert_eq!(result.action, "cancelled");
        }
    }

    #[test]
    fn automatic_translation_requires_ocr_and_never_starts_for_recording() {
        for auto_ocr in [false,true] {
            for auto_translate in [false,true] {
                for ai_enabled in [false,true] {
                    let mut options=Options {
                        id:"test".into(),kind:Kind::Screenshot,display_id:1,language:"en".into(),
                        screenshot_directory:String::new(),countdown:3,fps:30,cursor:true,
                        auto_ocr,auto_translate,ai_enabled,
                    };
                    assert_eq!(options.automatic_ocr(), if auto_ocr {Some(auto_translate && ai_enabled)} else {None});
                    options.kind=Kind::Recording;
                    assert_eq!(options.automatic_ocr(),None);
                }
            }
        }
    }
    #[test]
    fn hotkey_ids_normalize_and_require_a_global_modifier() {
        assert_eq!(
            parsed("Ctrl+Alt+KeyA").unwrap().id(),
            Shortcut::from_str("Ctrl+Alt+KeyA").unwrap().id()
        );
        assert!(parsed("KeyA").is_err());
        assert!(parsed("Alt+KeyZ").is_ok());
        assert!(parsed("Shift+KeyA").is_ok());
        assert!(!RuntimeOptions::default().hide_screenshot);
        assert!(RuntimeOptions::default().hide_helper);
        assert!(parsed("Super+KeyA").is_ok());
    }
}
