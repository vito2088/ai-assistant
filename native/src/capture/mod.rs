#[rustfmt::skip]
#[path="../../src/windows/capture/desktop_snapshot.rs"]
mod desktop_snapshot;
#[rustfmt::skip]
#[path="../../src/windows/capture/native_editor.rs"]
mod native_editor;
#[rustfmt::skip]
#[path="../../src/windows/capture/native_icons.rs"]
mod native_icons;
#[rustfmt::skip]
#[path="../../src/windows/capture/native_icon_data.rs"]
mod native_icon_data;
#[rustfmt::skip]
#[path="../../src/windows/capture/native_capture.rs"]
mod native_capture;

pub mod drafts;
mod layers;
mod native_capture_service;
#[rustfmt::skip]
#[path="../../src/windows/tools/color_picker_windows.rs"]
mod color_picker_windows;
mod color_picker {
    #[derive(Clone, Debug, PartialEq)]
    pub struct PickedColor {
        pub hex: String,
        pub r: u8,
        pub g: u8,
        pub b: u8,
    }
    impl PickedColor {
        pub fn new(r: u8, g: u8, b: u8) -> Self {
            Self {
                hex: format!("#{r:02X}{g:02X}{b:02X}"),
                r,
                g,
                b,
            }
        }
    }
}
pub use color_picker::PickedColor;
pub fn pick_color(language: &str) -> Result<Option<PickedColor>, String> {
    color_picker_windows::pick(language, None)
}
mod tools;
use native_capture_service::{Kind, Message, Options};
use std::collections::HashMap;
use std::{
    path::PathBuf,
    sync::{
        Arc, Mutex,
        atomic::{AtomicIsize, Ordering},
    },
};
#[derive(Clone)]
pub struct AppHandle(Arc<State>);
struct State {
    keep: bool,
    language: String,
    provider: crate::workspace::provider::Provider,
    id: String,
    recording: Mutex<tools::native::RecordingState>,
    paused_at: std::sync::atomic::AtomicU64,
    video_dir: Option<PathBuf>,
    hwnd: AtomicIsize,
    messages: Mutex<Vec<Message>>,
    draft: tempfile::TempDir,
    pinned: Mutex<Option<Vec<u8>>>,
    ready: std::sync::atomic::AtomicBool,
}
pub trait Emitter {
    fn emit(&self, event: &str, data: tools::NativeCaptureResult) -> Result<(), String>;
}
impl Emitter for AppHandle {
    fn emit(&self, _: &str, _: tools::NativeCaptureResult) -> Result<(), String> {
        self.0.ready.store(true, Ordering::Release);
        Ok(())
    }
}
static REGIONS: std::sync::LazyLock<Mutex<HashMap<String, String>>> =
    std::sync::LazyLock::new(Default::default);
fn db(_: &AppHandle) -> Result<&'static Mutex<HashMap<String, String>>, String> {
    Ok(&REGIONS)
}
fn get_setting(_: AppHandle, key: String) -> Result<Option<String>, String> {
    Ok(REGIONS
        .lock()
        .map_err(|e| e.to_string())?
        .get(&key)
        .cloned())
}
fn store_setting(
    db: &Mutex<HashMap<String, String>>,
    key: &str,
    value: &str,
) -> Result<(), String> {
    db.lock()
        .map_err(|e| e.to_string())?
        .insert(key.into(), value.into());
    Ok(())
}
pub fn archive_dir() -> Result<PathBuf, String> {
    dirs::data_local_dir()
        .map(|p| p.join("com.myassistant.native").join("capture-drafts"))
        .ok_or_else(|| "无法定位本机数据目录".to_owned())
}
fn save_copy(root: &std::path::Path, bytes: &[u8]) -> anyhow::Result<PathBuf> {
    use std::io::Write;
    std::fs::create_dir_all(root)?;
    let mut file = tempfile::NamedTempFile::new_in(root)?;
    file.write_all(bytes)?;
    file.as_file().sync_all()?;
    let path = root.join(format!(
        "{}-{}.png",
        chrono::Local::now().format("%Y%m%d-%H%M%S"),
        uuid::Uuid::new_v4()
    ));
    file.persist_noclobber(&path)?;
    Ok(path)
}
pub fn output() -> PathBuf {
    dirs::video_dir()
        .or_else(dirs::document_dir)
        .unwrap_or_else(std::env::temp_dir)
        .join("MyAssistant")
}
mod capture_workspace {
    use super::*;
    pub fn new_capture_draft(app: AppHandle, ext: String) -> Result<String, String> {
        let root = if ext == "mp4" {
            app.0.video_dir.clone().unwrap_or_else(output)
        } else {
            app.0.draft.path().to_owned()
        };
        std::fs::create_dir_all(&root).map_err(|e| e.to_string())?;
        Ok(root
            .join(format!("capture-{}.{ext}", uuid::Uuid::new_v4()))
            .to_string_lossy()
            .into_owned())
    }
    pub fn pin_native_image(
        app: &AppHandle,
        path: &str,
        _: i32,
        _: i32,
        _: u32,
        _: u32,
        _: i32,
        _: i32,
        _: u32,
        _: u32,
        _: f64,
    ) -> Result<(), String> {
        let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
        native_capture_service::runtime::archive(app, &bytes)?;
        *app.0.pinned.lock().map_err(|e| e.to_string())? = Some(bytes);
        Ok(())
    }
}
pub struct Output {
    pub status: String,
    pub pin: Option<Vec<u8>>,
}
impl AppHandle {
    pub fn create(
        provider: crate::workspace::provider::Provider,
        keep: bool,
        language: String,
        video_dir: Option<PathBuf>,
    ) -> Result<Self, String> {
        Ok(Self(Arc::new(State {
            provider,
            keep,
            language,
            id: uuid::Uuid::new_v4().to_string(),
            recording: Default::default(),
            paused_at: Default::default(),
            video_dir,
            hwnd: AtomicIsize::new(0),
            messages: Default::default(),
            draft: tempfile::tempdir().map_err(|e| e.to_string())?,
            pinned: Default::default(),
            ready: Default::default(),
        })))
    }
    pub fn pause(&self) {
        if self.progress().is_some_and(|p| p.active) {
            native_capture_service::post_for(self, &self.0.id, Message::Pause);
        }
    }
    pub fn progress(&self) -> Option<Progress> {
        let status = self.0.recording.try_lock().ok()?.status();
        let now = chrono::Utc::now().timestamp_millis() as u64;
        Some(progress(
            &status,
            self.0.paused_at.load(Ordering::Relaxed),
            now,
        ))
    }
    pub fn same_session(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
    pub fn stop(&self) {
        native_capture_service::post_for(
            self,
            &self.0.id,
            if self.progress().is_none_or(|progress| progress.active) {
                Message::Stop
            } else {
                Message::Cancel
            },
        )
    }
    pub fn run(
        self,
        reopen: Option<drafts::Draft>,
        layers: bool,
        record: bool,
        display: usize,
        hidden: bool,
        countdown: u32,
        fps: u32,
        cursor: bool,
        screenshot_directory: String,
        auto_ocr: bool,
        auto_translate: bool,
    ) -> Result<Output, String> {
        let options = Options {
            id: self.0.id.clone(),
            kind: if record {
                Kind::Recording
            } else {
                Kind::Screenshot
            },
            display_id: display,
            language: self.0.language.clone(),
            screenshot_directory,
            countdown,
            fps,
            cursor,
            auto_ocr: !record && auto_ocr,
            auto_translate: !record && auto_ocr && auto_translate,
            ai_enabled: !record && self.0.provider.endpoint().is_ok(),
        };
        let result = native_capture::run_editor(self.clone(), options, hidden, reopen, layers);
        self.0.hwnd.store(0, Ordering::Release);
        if tools::recording_active(&self) {
            tools::stop_recording(&self)?;
        }
        let result = result?;
        let status = match result.action.as_str() {
            "recorded" => format!("录屏已保存 · {}", result.path.unwrap_or_default()),
            "saved" => format!("截图已保存 · {}", result.path.unwrap_or_default()),
            "pinned" => "已贴图".into(),
            "copied" => "截图已复制".into(),
            _ => "捕获已结束".into(),
        };
        Ok(Output {
            status,
            pin: self.0.pinned.lock().map_err(|e| e.to_string())?.take(),
        })
    }
}
#[derive(Clone, Copy, Default, serde::Serialize)]
pub struct Progress {
    pub active: bool,
    pub paused: bool,
    pub elapsed: u64,
    pub failed: bool,
}

fn progress(status: &tools::RecordingStatus, paused_at: u64, now: u64) -> Progress {
    let end = if status.paused && paused_at > 0 {
        paused_at
    } else {
        now
    };
    Progress {
        active: status.active,
        paused: status.active && status.paused,
        elapsed: if status.active {
            end.saturating_sub(status.started_at) / 1000
        } else {
            0
        },
        failed: status.error.is_some(),
    }
}

#[test]
fn paused_timer_does_not_advance() {
    let mut status = tools::RecordingStatus {
        active: true,
        started_at: 1000,
        paused: true,
        ..Default::default()
    };
    assert_eq!(progress(&status, 4500, 9000).elapsed, 3);
    status.paused = false;
    status.started_at += 4500;
    assert_eq!(progress(&status, 0, 9000).elapsed, 3);
    assert_eq!(progress(&status, 0, 10000).elapsed, 4);
    status.active = false;
    assert_eq!(progress(&status, 0, 10000).elapsed, 0);
}

pub use tools::DisplayInfo;

pub fn display_info() -> Vec<DisplayInfo> {
    tools::native::displays().unwrap_or_default()
}

pub fn displays() -> Vec<usize> {
    display_info().into_iter().map(|d| d.id).collect()
}

#[cfg(test)]
mod archive_tests {
    #[test]
    fn separate_copies() -> anyhow::Result<()> {
        let root = tempfile::tempdir()?;
        for _ in 0..2 {
            super::save_copy(root.path(), b"test")?;
        }
        assert_eq!(root.path().read_dir()?.count(), 2);
        Ok(())
    }
}
