use super::AppHandle;
use serde::{Deserialize, Serialize};
#[rustfmt::skip]
#[path="../../src/windows/tools/tools_windows.rs"]
pub mod native;
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DisplayInfo {
    pub id: usize,
    pub name: String,
    pub width: u32,
    pub height: u32,
}

#[derive(Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordingStatus {
    pub active: bool,
    pub started_at: u64,
    pub path: String,
    pub error: Option<String>,
    pub paused: bool,
}

#[derive(Clone, Copy, Deserialize, Serialize, Debug)]
pub struct CaptureRegion {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

impl CaptureRegion {
    pub fn checked(self, width: u32, height: u32) -> Result<Self, String> {
        if self.width < 2
            || self.height < 2
            || self.x >= width
            || self.y >= height
            || self.width > width - self.x
            || self.height > height - self.y
        {
            return Err("选区超出屏幕，请重新选择".into());
        }
        Ok(Self {
            width: self.width & !1,
            height: self.height & !1,
            ..self
        })
    }
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NativeCaptureResult {
    pub action: String,
    pub capture_ms: u64,
    pub prepare_ms: u64,
    pub ready_ms: u64,
    pub path: Option<String>,
}

pub fn recording_snapshot(app: &AppHandle) -> Result<RecordingStatus, String> {
    Ok(app.0.recording.lock().map_err(|e| e.to_string())?.status())
}
pub fn recording_active(app: &AppHandle) -> bool {
    recording_snapshot(app).is_ok_and(|r| r.active)
}
pub async fn start_screen_recording(
    app: AppHandle,
    id: usize,
    path: String,
    region: Option<CaptureRegion>,
    fps: Option<u32>,
    cursor: Option<bool>,
) -> Result<RecordingStatus, String> {
    app.0.recording.lock().map_err(|e| e.to_string())?.start(
        id,
        path.into(),
        region,
        fps.unwrap_or(30).clamp(15, 60),
        cursor.unwrap_or(true),
    )
}
pub fn pause_screen_recording(app: AppHandle, paused: bool) -> Result<RecordingStatus, String> {
    let mut lock = app.0.recording.lock().map_err(|e| e.to_string())?;
    let status = lock.pause(paused)?;
    app.0.paused_at.store(
        if paused {
            chrono::Utc::now().timestamp_millis() as u64
        } else {
            0
        },
        std::sync::atomic::Ordering::Relaxed,
    );
    Ok(status)
}
pub fn stop_recording(app: &AppHandle) -> Result<RecordingStatus, String> {
    app.0.recording.lock().map_err(|e| e.to_string())?.stop()
}
