use super::*;
use crate::capture::{self, AppHandle};
use crate::workspace::appearance as palette;
use serde::{Deserialize, Serialize};
mod controls;
mod setup;
use assistant_protocol::CapturePanel;
mod translation;

#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
pub(super) struct Options {
    display: usize,
    delay: u32,
    fps: u32,
    cursor: bool,
    hide_recording: bool,
    hide_screenshot: bool,
    keep: bool,
    layers: bool,
    screenshot_directory: String,
    video_dir: Option<std::path::PathBuf>,
    auto_ocr: bool,
}
impl Default for Options {
    fn default() -> Self {
        Self {
            display: 0,
            delay: 3,
            fps: 30,
            cursor: true,
            hide_recording: true,
            hide_screenshot: false,
            keep: false,
            layers: false,
            screenshot_directory: String::new(),
            video_dir: None,
            auto_ocr: false,
        }
    }
}
pub(super) struct Capture {
    pub active: Option<AppHandle>,
    prefs: Options,
    recording: bool,
    pub(super) panel: CapturePanel,
    displays: Vec<capture::DisplayInfo>,
    directories: bool,
    translate: Option<(String, String)>,
    translate_review: bool,
    videos: bool,
    drafts: Option<Vec<capture::drafts::Draft>>,
    deleting: Option<usize>,
    busy: bool,
    status: String,
}
impl Capture {
    pub fn new(store: &Store) -> Self {
        let prefs = store
            .preference("capture")
            .ok()
            .flatten()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        Self {
            active: None,
            prefs,
            recording: false,
            panel: CapturePanel::Home,
            displays: Vec::new(),
            directories: false,
            translate: None,
            translate_review: false,
            videos: false,
            drafts: None,
            deleting: None,
            busy: false,
            status: String::new(),
        }
    }
    pub fn state(&self, provider: &provider::Provider) -> serde_json::Value {
        let p = &self.prefs;
        serde_json::json!({"panel":self.panel,"active":self.active.is_some(),
            "drafts_open":self.drafts.is_some(),"drafts_count":self.drafts.as_ref().map(Vec::len),
            "drafts_busy":self.busy, "deleting":self.deleting.is_some(),
            "videos_open":self.videos && self.drafts.is_some(),
            "recording":self.recording && self.active.is_some(),
            "progress":self.active.as_ref().and_then(AppHandle::progress),
            "options":{"display":p.display,"delay":p.delay,"fps":p.fps,"cursor":p.cursor,
                "hide_recording":p.hide_recording,"hide_screenshot":p.hide_screenshot,
                "keep":p.keep,"auto_ocr":p.auto_ocr,"auto_translate":self.translating(provider),"custom_screenshot_directory":!p.screenshot_directory.is_empty(),
                "custom_recording_directory":p.video_dir.is_some()}})
    }
}
struct Pin(Arc<Image>);
impl Render for Pin {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(palette::ink(0x172139))
            .child(
                div().flex_1().min_h_0().child(
                    img(self.0.clone())
                        .size_full()
                        .object_fit(ObjectFit::Contain),
                ),
            )
            .child(
                div()
                    .flex()
                    .bg(palette::surface())
                    .justify_end()
                    .gap_2()
                    .child(
                        action("复制图片", ACCENT).on_click(cx.listener(|this, _, _, cx| {
                            cx.write_to_clipboard(ClipboardItem::new_image(&this.0));
                        })),
                    )
                    .child(
                        action("关闭贴图", MUTED)
                            .on_click(cx.listener(|_, _, w, _| w.remove_window())),
                    ),
            )
    }
}
impl Workspace {
    pub(super) fn start_capture(&mut self, record: bool, cx: &mut Context<Self>) {
        self.open_capture(record, None, cx)
    }
    fn open_capture(
        &mut self,
        record: bool,
        reopen: Option<capture::drafts::Draft>,
        cx: &mut Context<Self>,
    ) {
        if let Some(active) = &self.capture.active {
            if reopen.is_none() && self.capture.recording == record {
                active.stop();
            }
            return;
        }
        if self.utility.picking
            || !self
                .layout
                .feature(if record { "recording" } else { "screenshot" })
        {
            return;
        }
        let displays = capture::display_info();
        let Some(display) = setup::selected_display(&displays, self.capture.prefs.display) else {
            self.error = Some("未找到显示器，请刷新后重新选择".into());
            cx.notify();
            return;
        };
        if self.capture.panel != CapturePanel::Home && display != self.capture.prefs.display {
            self.capture.displays = displays;
            self.capture.prefs.display = display;
            self.error = Some("显示器已变更，请确认后重新开始".into());
            cx.notify();
            return;
        }
        self.capture.recording = record;
        let app = match AppHandle::create(
            self.browser.provider.clone(),
            !record && !self.store.is_temporary() && self.capture.prefs.keep,
            palette::state()["language"]
                .as_str()
                .unwrap_or("zh-CN")
                .to_owned(),
            self.capture.prefs.video_dir.clone(),
        ) {
            Ok(app) => app,
            Err(e) => {
                self.error = Some(e);
                cx.notify();
                return;
            }
        };
        self.desktop.pet.suspend(true);
        self.capture.active = Some(app.clone());
        if record {
            let session = app.clone();
            cx.spawn(async move |weak, cx| {
                loop {
                    cx.background_executor()
                        .timer(std::time::Duration::from_millis(500))
                        .await;
                    if weak
                        .update(cx, |this, cx| {
                            if this
                                .capture
                                .active
                                .as_ref()
                                .is_some_and(|active| active.same_session(&session))
                            {
                                if let Some(p) = session.progress() {
                                    this.desktop.recording(p.active.then_some(p.paused));
                                }
                                cx.notify();
                                true
                            } else {
                                false
                            }
                        })
                        .ok()
                        != Some(true)
                    {
                        break;
                    }
                }
            })
            .detach();
        }
        self.capture.status = "拖动框选区域 · Esc 取消".into();
        self.error = None;
        let opts = self.capture.prefs.clone();
        let translate = !record && self.capture.translating(&self.browser.provider);
        let (tx, rx) = async_channel::bounded(1);
        let hide = if record {
            opts.hide_recording
        } else {
            opts.hide_screenshot
        };
        let hidden = hide && self.desktop.hide_for_capture();
        let spawn = std::thread::Builder::new()
            .name("capture-editor".into())
            .spawn(move || {
                let _ = tx.send_blocking(app.run(
                    reopen,
                    opts.layers,
                    record,
                    display,
                    hidden,
                    opts.delay,
                    opts.fps,
                    opts.cursor,
                    opts.screenshot_directory,
                    opts.auto_ocr,
                    translate,
                ));
            });
        if let Err(e) = spawn {
            if hidden {
                self.desktop.restore_after_capture();
            }
            self.desktop.pet.suspend(false);
            self.capture.active = None;
            self.error = Some(e.to_string());
            cx.notify();
            return;
        }
        cx.spawn(async move |weak, cx| {
            let result = rx
                .recv()
                .await
                .unwrap_or_else(|_| Err("捕获窗口已关闭".into()));
            let _ = weak.update(cx, |this, cx| {
                if hidden {
                    this.desktop.restore_after_capture();
                }
                this.desktop.pet.suspend(false);
                this.desktop.recording(None);
                this.capture.active = None;
                match result {
                    Ok(result) => {
                        this.capture.status = result.status;
                        if let Some(data) = result.pin {
                            this.show_pin(data, cx);
                        }
                    }
                    Err(e) => {
                        this.capture.status.clear();
                        this.error = Some(e)
                    }
                }
                cx.notify()
            });
        })
        .detach();
        cx.notify()
    }
    fn capture_options(&self, record: bool, cx: &mut Context<Self>) -> Div {
        let p = &self.capture.prefs;
        let screenshot = !record;
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .flex()
                    .gap_1()
                    .items_center()
                    .flex_wrap()
                    .when(record, |d| {
                        d.when(!self.store.is_temporary(), |d| {
                            d.child(action("录屏结果库", ACCENT).on_click(
                                cx.listener(|this, _, _, cx| this.refresh_drafts(true, cx)),
                            ))
                        })
                        .child(
                            action("录屏目录", MUTED).on_click(cx.listener(|this, _, _, cx| {
                                let dir = this
                                    .capture
                                    .prefs
                                    .video_dir
                                    .clone()
                                    .unwrap_or_else(capture::output);
                                match std::fs::create_dir_all(&dir) {
                                    Ok(()) => cx.open_with_system(&dir),
                                    Err(e) => this.error = Some(e.to_string()),
                                }
                                cx.notify()
                            })),
                        )
                    })
                    .child(
                        action(
                            if record {
                                "录屏设置"
                            } else {
                                "截图设置"
                            },
                            ACCENT,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.capture.directories = !this.capture.directories;
                            cx.notify();
                        })),
                    ),
            )
            .when(self.capture.directories, |d| {
                d.child(self.directory_settings(record, cx))
            })
            .when(screenshot && !self.store.is_temporary(), |d| {
                d.child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap_2()
                        .items_center()
                        .child(
                            action(
                                if p.keep {
                                    "停用复制与贴图留存"
                                } else {
                                    "保留复制与贴图草稿"
                                },
                                ACCENT,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                let mut prefs = this.capture.prefs.clone();
                                prefs.keep = !prefs.keep;
                                if !prefs.keep {
                                    prefs.layers = false;
                                }
                                if let Err(e) = this.save_capture_options(prefs, cx) {
                                    this.error = Some(e.to_string());
                                    cx.notify();
                                }
                            })),
                        )
                        .when(p.keep, |d| {
                            d.child(
                                action(
                                    if p.layers {
                                        "停止保留标注原图"
                                    } else {
                                        "保留复制前原图及标注（含遮挡内容）"
                                    },
                                    MUTED,
                                )
                                .on_click(cx.listener(
                                    |this, _, _, cx| {
                                        let mut prefs = this.capture.prefs.clone();
                                        prefs.layers = !prefs.layers;
                                        if let Err(e) = this.save_capture_options(prefs, cx) {
                                            this.error = Some(e.to_string());
                                            cx.notify();
                                        }
                                    },
                                )),
                            )
                        })
                        .child(
                            action("截图草稿库", ACCENT).on_click(
                                cx.listener(|this, _, _, cx| this.refresh_drafts(false, cx)),
                            ),
                        )
                        .child(action("草稿目录", MUTED).on_click(cx.listener(
                            |this, _, w, cx| match capture::archive_dir().and_then(|dir| {
                                std::fs::create_dir_all(&dir)
                                    .map(|_| dir)
                                    .map_err(|e| e.to_string())
                            }) {
                                Ok(dir) => this.browse(dir, w, cx),
                                Err(e) => {
                                    this.error = Some(e);
                                    cx.notify()
                                }
                            },
                        ))),
                )
            })
            .when(
                screenshot && self.browser.provider.endpoint().is_ok(),
                |d| {
                    d.child(div().text_xs().text_color(palette::ink(MUTED)).child(
                        if self.capture.translating(&self.browser.provider) {
                            palette::tr(
                                "自动翻译已开启，每次截图将发送识别文字。在截图设置中停用。",
                            )
                        } else {
                            palette::tr(
                                "OCR 在本机运行。点击 AI 翻译会将识别文字发送给已配置的模型。",
                            )
                        },
                    ))
                },
            )
            .when(!self.capture.status.is_empty(), |d| {
                d.child(
                    div()
                        .truncate()
                        .text_color(palette::ink(MUTED))
                        .text_xs()
                        .child(self.capture.status.clone()),
                )
            })
    }
}
