use super::*;
use crate::capture::drafts;
use anyhow::{Context as _, Result, ensure};
use std::path::PathBuf;

impl Capture {
    pub(in crate::workspace) fn leave(&mut self) {
        self.panel = CapturePanel::Home;
        self.displays.clear();
        self.drafts = None;
        self.deleting = None;
        self.directories = false;
        self.translate_review = false;
    }
}

impl Workspace {
    pub(super) fn save_capture_options(
        &mut self,
        prefs: Options,
        cx: &mut Context<Self>,
    ) -> Result<()> {
        self.store
            .set_preference("capture", &serde_json::to_string(&prefs)?)?;
        self.capture.prefs = prefs;
        self.error = None;
        cx.notify();
        Ok(())
    }

    pub(in crate::workspace) fn configure_capture(
        &mut self,
        display: Option<usize>,
        delay: Option<u32>,
        fps: Option<u32>,
        cursor: Option<bool>,
        hide_helper: Option<bool>,
        cx: &mut Context<Self>,
    ) -> Result<serde_json::Value> {
        ensure!(
            self.page == Page::Tools && self.capture.active.is_none() && !self.utility.picking,
            "请在应用页空闲时配置"
        );
        let recording = self.layout.feature("recording");
        ensure!(
            recording || self.layout.feature("screenshot"),
            "请先启用截图或录屏"
        );
        ensure!(
            recording || (delay.is_none() && fps.is_none() && cursor.is_none()),
            "请先启用录屏"
        );
        let mut p = self.capture.prefs.clone();
        if let Some(display) = display {
            ensure!(capture::displays().contains(&display), "未找到显示器");
            p.display = display;
        }
        if let Some(delay) = delay {
            ensure!(
                matches!(delay, 0 | 3 | 5 | 10),
                "倒计时仅支持 0、3、5 或 10 秒"
            );
            p.delay = delay;
        }
        if let Some(fps) = fps {
            ensure!(matches!(fps, 15 | 30 | 60), "帧率仅支持 15、30 或 60");
            p.fps = fps;
        }
        if let Some(cursor) = cursor {
            p.cursor = cursor;
        }
        if let Some(hide) = hide_helper {
            match self.capture.panel {
                CapturePanel::Recording => p.hide_recording = hide,
                CapturePanel::Screenshot => p.hide_screenshot = hide,
                CapturePanel::Home => anyhow::bail!("请先打开截图或录屏设置页"),
            }
        }
        self.save_capture_options(p, cx)?;
        Ok(self.capture.state(&self.browser.provider))
    }

    pub(in crate::workspace) fn capture_bar(&self, cx: &mut Context<Self>) -> Option<Div> {
        let app = self.capture.active.as_ref()?;
        let status = app.progress().unwrap_or_default();
        let label = if status.active {
            format!(
                "{}  {:02}:{:02}",
                if status.paused {
                    "录屏已暂停"
                } else {
                    "正在录屏"
                },
                status.elapsed / 60,
                status.elapsed % 60
            )
        } else if self.capture.recording {
            "录屏准备或保存中".into()
        } else {
            "正在截图".into()
        };
        Some(
            div()
                .flex()
                .flex_shrink_0()
                .gap_2()
                .px_3()
                .items_center()
                .bg(palette::ink(TINT))
                .text_sm()
                .child(div().flex_1().child(label))
                .when(status.active, |d| {
                    d.child(
                        action(
                            if status.paused {
                                "继续录屏"
                            } else {
                                "暂停录屏"
                            },
                            ACCENT,
                        )
                        .on_click(cx.listener(move |this, _, _, _| {
                            if let Some(active) = &this.capture.active
                                && active
                                    .progress()
                                    .is_some_and(|p| p.active && p.paused == status.paused)
                            {
                                active.pause();
                            }
                        })),
                    )
                })
                .child(
                    action(
                        if status.active {
                            "结束录屏"
                        } else {
                            "结束捕获"
                        },
                        RED,
                    )
                    .on_click(cx.listener(|this, _, _, _| {
                        if let Some(active) = &this.capture.active {
                            active.stop();
                        }
                    })),
                ),
        )
    }

    fn set_capture_dir(&mut self, video: bool, path: Option<PathBuf>, cx: &mut Context<Self>) {
        if !self
            .layout
            .feature(if video { "recording" } else { "screenshot" })
        {
            return;
        }
        let mut prefs = self.capture.prefs.clone();
        let result = (|| -> Result<()> {
            let directory = if let Some(path) = path {
                let text = path
                    .to_str()
                    .ok_or_else(|| anyhow::anyhow!("目录编码不可用"))?;
                let text = text.strip_prefix(r"\\?\").unwrap_or(text);
                let dir = PathBuf::from(text);
                ensure!(
                    !text.starts_with(['\\', '/']) && dir.is_absolute() && dir.is_dir(),
                    "请选择本机目录"
                );
                Some(dir)
            } else {
                None
            };
            if video {
                prefs.video_dir = directory;
            } else {
                prefs.screenshot_directory =
                    directory.unwrap_or_default().to_string_lossy().into_owned();
            }
            self.save_capture_options(prefs, cx)
        })();
        if let Err(err) = result {
            self.error = Some(err.to_string());
            cx.notify();
        }
    }

    pub(super) fn directory_settings(&self, record: bool, cx: &mut Context<Self>) -> Div {
        let p = &self.capture.prefs;
        let mut panel = div().flex().flex_col().gap_1().text_sm();
        for (video, label, path) in [
            (false, "截图位置", p.screenshot_directory.clone()),
            (
                true,
                "录屏位置",
                p.video_dir
                    .clone()
                    .unwrap_or_else(capture::output)
                    .to_string_lossy()
                    .into_owned(),
            ),
        ] {
            if video != record
                || !self
                    .layout
                    .feature(if video { "recording" } else { "screenshot" })
            {
                continue;
            }
            let text = if path.is_empty() {
                "跟随系统保存对话框".into()
            } else {
                path
            };
            panel = panel.child(
                div()
                    .id(label)
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .child(label)
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(100.))
                            .truncate()
                            .text_xs()
                            .text_color(palette::ink(MUTED))
                            .child(text),
                    )
                    .child(
                        action("选择目录", ACCENT).on_click(cx.listener(move |_, _, _, cx| {
                            let picker = cx.prompt_for_paths(PathPromptOptions {
                                files: false,
                                directories: true,
                                multiple: false,
                                prompt: Some(label.into()),
                            });
                            cx.spawn(async move |weak, cx| {
                                if let Ok(Ok(Some(paths))) = picker.await
                                    && let Some(path) = paths.into_iter().next()
                                {
                                    let _ = weak.update(cx, |this, cx| {
                                        this.set_capture_dir(video, Some(path), cx)
                                    });
                                }
                            })
                            .detach();
                        })),
                    )
                    .child(action("恢复默认", MUTED).on_click(
                        cx.listener(move |this, _, _, cx| this.set_capture_dir(video, None, cx)),
                    )),
            );
        }
        panel.when(!record && self.layout.feature("screenshot"), |d| {
            d.child(
                action(
                    if p.auto_ocr {
                        "关闭自动 OCR"
                    } else {
                        "开启自动 OCR"
                    },
                    ACCENT,
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    let mut p = this.capture.prefs.clone();
                    p.auto_ocr = !p.auto_ocr;
                    this.capture.translate = None;
                    this.capture.translate_review = false;
                    if let Err(err) = this.save_capture_options(p, cx) {
                        this.error = Some(err.to_string());
                        cx.notify();
                    }
                })),
            )
            .child(self.translation_controls(cx))
        })
    }

    pub(super) fn show_pin(&self, data: Vec<u8>, cx: &mut Context<Self>) {
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                None,
                size(px(460.), px(350.)),
                cx,
            ))),
            ..Default::default()
        };
        let pin = cx.open_window(options, move |w, cx| {
            w.set_window_title("贴图");
            let _ = crate::corners::set_topmost(w, true);
            cx.new(|_| Pin(Arc::new(Image::from_bytes(ImageFormat::Png, data))))
        });
        cx.spawn(async move |weak, cx| {
            if let Err(e) = pin.await {
                let _ = weak.update(cx, |this, cx| {
                    this.error = Some(e.to_string());
                    cx.notify()
                });
            }
        })
        .detach();
    }

    fn results_dir(&self, video: bool) -> Result<PathBuf> {
        if video {
            Ok(self
                .capture
                .prefs
                .video_dir
                .clone()
                .unwrap_or_else(capture::output))
        } else {
            capture::archive_dir().map_err(anyhow::Error::msg)
        }
    }

    pub(super) fn refresh_drafts(&mut self, video: bool, cx: &mut Context<Self>) {
        if self.store.is_temporary()
            || !self
                .layout
                .feature(if video { "recording" } else { "screenshot" })
            || self.capture.busy
        {
            return;
        }
        if video && self.capture.active.is_some() {
            self.error = Some("结束捕获后再打开录屏结果库".into());
            cx.notify();
            return;
        }
        let root = self.results_dir(video);
        self.capture.videos = video;
        self.capture.busy = true;
        self.capture.drafts = Some(Vec::new());
        self.capture.deleting = None;
        self.error = None;
        cx.notify();
        cx.spawn(async move |weak, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { root.and_then(|dir| drafts::list(&dir, video)) })
                .await;
            let _ = weak.update(cx, |this, cx| {
                this.capture.busy = false;
                if this.capture.drafts.is_none() {
                    return;
                }
                match result {
                    Ok(rows) => this.capture.drafts = Some(rows),
                    Err(err) => this.error = Some(err.to_string()),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn use_draft(&mut self, index: usize, task: DraftTask, cx: &mut Context<Self>) {
        let video = self.capture.videos;
        if self.capture.busy
            || !self
                .layout
                .feature(if video { "recording" } else { "screenshot" })
            || self.store.is_temporary()
        {
            return;
        }
        let root = self.results_dir(video);
        let Some(row) = self
            .capture
            .drafts
            .as_ref()
            .and_then(|rows| rows.get(index))
            .cloned()
        else {
            return;
        };
        if matches!(task, DraftTask::Delete) && self.capture.deleting != Some(index) {
            return;
        }
        self.capture.busy = true;
        self.capture.deleting = None;
        self.error = None;
        let destination = matches!(task, DraftTask::Export).then(|| {
            let root = if video {
                dirs::video_dir()
            } else {
                dirs::picture_dir()
            }
            .unwrap_or_else(std::env::temp_dir);
            cx.prompt_for_new_path(
                &root,
                Some(if video {
                    "recording.mp4"
                } else {
                    "screenshot.png"
                }),
            )
        });
        cx.notify();
        cx.spawn(async move |weak, cx| {
            let path = if let Some(destination) = destination {
                if let Ok(Ok(Some(path))) = destination.await {
                    Some(path)
                } else {
                    let _ = weak.update(cx, |this, cx| {
                        this.capture.busy = false;
                        cx.notify();
                    });
                    return;
                }
            } else {
                None
            };
            let result: Result<Option<Vec<u8>>> = cx
                .background_executor()
                .spawn(async move {
                    let root = root?;
                    if matches!(task, DraftTask::Delete) {
                        row.delete(&root, video)?;
                        return Ok(None);
                    }
                    if video {
                        row.export_video(&root, &path.context("请选择保存位置")?)?;
                        return Ok(None);
                    }
                    let bytes = row.read(&root)?;
                    if let Some(path) = path {
                        drafts::export(&bytes, &path)?;
                        return Ok(None);
                    }
                    Ok(Some(bytes))
                })
                .await;
            let _ = weak.update(cx, |this, cx| {
                this.capture.busy = false;
                if this.capture.drafts.is_none() {
                    return;
                }
                match result {
                    Err(e) => this.error = Some(e.to_string()),
                    Ok(Some(data)) => this.show_pin(data, cx),
                    Ok(None) if matches!(task, DraftTask::Delete) => this.refresh_drafts(video, cx),
                    Ok(None) => this.message = Some("已另存副本".into()),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(in crate::workspace) fn capture_drafts_panel(&self, cx: &mut Context<Self>) -> Option<Div> {
        let rows = self.capture.drafts.as_ref()?;
        let video = self.capture.videos;
        if !self
            .layout
            .feature(if video { "recording" } else { "screenshot" })
            || self.store.is_temporary()
        {
            return None;
        }
        let mut list = div()
            .id("capture-drafts")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll();
        if self.capture.busy || rows.is_empty() {
            list = list.child(if self.capture.busy {
                "正在处理…"
            } else if video {
                "当前录屏目录没有本机录屏结果"
            } else {
                "暂无截图草稿"
            });
        } else {
            for (index, row) in rows.iter().enumerate() {
                let time: chrono::DateTime<chrono::Local> = row.modified.into();
                let preview = video && row.bytes <= 64 << 20 && self.layout.available(Page::Files);
                list = list.child(
                    div()
                        .id(("capture-draft", index))
                        .flex()
                        .items_center()
                        .gap_1()
                        .py_1()
                        .child(div().flex_1().min_w_0().truncate().child(format!(
                            "{}  ·  {} KiB",
                            time.format("%Y-%m-%d %H:%M:%S"),
                            row.bytes.div_ceil(1024)
                        )))
                        .when(self.capture.deleting == Some(index), |d| {
                            d.child(action("取消", MUTED).on_click(cx.listener(
                                |this, _, _, cx| {
                                    this.capture.deleting = None;
                                    cx.notify();
                                },
                            )))
                            .child(
                                action(
                                    if video {
                                        "永久删除录屏"
                                    } else {
                                        "永久删除草稿"
                                    },
                                    RED,
                                )
                                .on_click(cx.listener(
                                    move |this, _, _, cx| {
                                        this.use_draft(index, DraftTask::Delete, cx)
                                    },
                                )),
                            )
                        })
                        .when(
                            !video && self.capture.deleting.is_none() && !self.capture.busy,
                            |d| {
                                d.child(action("重新标注", ACCENT).on_click(cx.listener(
                                    move |this, _, _, cx| {
                                        if let Some(row) = this
                                            .capture
                                            .drafts
                                            .as_ref()
                                            .and_then(|r| r.get(index))
                                            .cloned()
                                        {
                                            this.open_capture(false, Some(row), cx);
                                        }
                                    },
                                )))
                            },
                        )
                        .when(self.capture.deleting != Some(index), |d| {
                            d.child(
                                action(
                                    if !video {
                                        "贴图预览"
                                    } else if preview {
                                        "播放预览"
                                    } else {
                                        "系统播放"
                                    },
                                    ACCENT,
                                )
                                .on_click(cx.listener(
                                    move |this, _, w, cx| {
                                        if !video {
                                            this.use_draft(index, DraftTask::Pin, cx);
                                            return;
                                        }
                                        let Some(row) = this
                                            .capture
                                            .drafts
                                            .as_ref()
                                            .and_then(|rows| rows.get(index))
                                        else {
                                            return;
                                        };
                                        match this
                                            .results_dir(true)
                                            .and_then(|root| row.video(&root))
                                        {
                                            Ok(path) if preview => this.open_file(path, w, cx),
                                            Ok(path) => cx.open_with_system(&path),
                                            Err(e) => {
                                                this.error = Some(e.to_string());
                                                cx.notify();
                                            }
                                        }
                                    },
                                )),
                            )
                            .child(action("另存为", ACCENT).on_click(cx.listener(
                                move |this, _, _, cx| this.use_draft(index, DraftTask::Export, cx),
                            )))
                            .child(action("删除", RED).on_click(cx.listener(
                                move |this, _, _, cx| {
                                    this.capture.deleting = Some(index);
                                    cx.notify();
                                },
                            )))
                        }),
                );
            }
        }
        Some(
            div()
                .flex()
                .flex_col()
                .gap_2()
                .flex_1()
                .min_h_0()
                .text_sm()
                .child(
                    crate::workspace::tools::detail_bar()
                        .child(div().flex_1().child(format!(
                            "{} · {} 项",
                            if video {
                                "录屏结果"
                            } else {
                                "截图草稿"
                            },
                            rows.len()
                        )))
                        .child(action("刷新", ACCENT).on_click(
                            cx.listener(move |this, _, _, cx| this.refresh_drafts(video, cx)),
                        ))
                        .child(action("返回应用", MUTED).on_click(cx.listener(
                            |this, _, _, cx| {
                                this.capture.leave();
                                cx.notify();
                            },
                        ))),
                )
                .child(list),
        )
    }
}

#[derive(Clone, Copy)]
enum DraftTask {
    Pin,
    Export,
    Delete,
}
