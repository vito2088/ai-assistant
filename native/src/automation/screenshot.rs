use anyhow::{Context as _, Result, bail};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use serde_json::{Value, json};
use std::{path::PathBuf, sync::mpsc, time::Duration};
use windows_capture::{
    capture::{Context, GraphicsCaptureApiHandler},
    encoder::ImageFormat,
    frame::Frame,
    graphics_capture_api::InternalCaptureControl,
    settings::*,
    window::Window,
};

pub(super) fn own_handle(w: &gpui_kit::Window) -> Result<isize> {
    let RawWindowHandle::Win32(handle) = HasWindowHandle::window_handle(w)
        .map_err(|err| anyhow::anyhow!("{err}"))?
        .as_raw()
    else {
        bail!("未找到应用窗口")
    };
    Ok(handle.hwnd.get())
}

struct Shot {
    path: PathBuf,
    tx: mpsc::Sender<Result<(u32, u32)>>,
}
impl GraphicsCaptureApiHandler for Shot {
    type Flags = Self;
    type Error = Box<dyn std::error::Error + Send + Sync>;
    fn new(ctx: Context<Self>) -> Result<Self, Self::Error> {
        Ok(ctx.flags)
    }
    fn on_frame_arrived(
        &mut self,
        frame: &mut Frame,
        control: InternalCaptureControl,
    ) -> Result<(), Self::Error> {
        let size = (frame.width(), frame.height());
        let result = frame
            .save_as_image(&self.path, ImageFormat::Png)
            .map(|_| size)
            .map_err(|e| anyhow::anyhow!("{e}"));
        let _ = self.tx.send(result);
        control.stop();
        Ok(())
    }
}

pub(super) fn capture(hwnd: isize) -> Result<Value> {
    let dir = dirs::data_local_dir()
        .context("无法定位数据目录")?
        .join("com.myassistant.native/screenshots");
    std::fs::create_dir_all(&dir)?;
    let path = tempfile::Builder::new()
        .prefix("window-")
        .suffix(".png")
        .tempfile_in(dir)?
        .into_temp_path();
    let (tx, rx) = mpsc::channel();
    let settings = Settings::new(
        Window::from_raw_hwnd(hwnd as *mut _),
        CursorCaptureSettings::WithoutCursor,
        DrawBorderSettings::Default,
        SecondaryWindowSettings::Default,
        MinimumUpdateIntervalSettings::Default,
        DirtyRegionSettings::Default,
        ColorFormat::Rgba8,
        Shot {
            path: path.to_path_buf(),
            tx,
        },
    );
    let control = Shot::start_free_threaded(settings).map_err(|e| anyhow::anyhow!("{e}"))?;
    let output = rx.recv_timeout(Duration::from_secs(6));
    let _ = control.stop();
    let (width, height) = output.context("窗口截屏超时，请还原窗口后重试")??;
    let path = path.keep()?;
    Ok(json!({"path":path,"width":width,"height":height}))
}
