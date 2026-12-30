use super::*;
use anyhow::ensure;
use serde_json::{Value, json};

struct Picture {
    image: Arc<RenderImage>,
    width: u32,
    height: u32,
}

fn decode(path: &std::path::Path) -> anyhow::Result<Picture> {
    transfer::ordinary(path)?;
    let mut pixels = super::super::details::decode_picture(path)?.into_rgba8();
    // GPUI's native texture format is BGRA.
    for pixel in pixels.pixels_mut() {
        pixel.0.swap(0, 2);
    }
    let (width, height) = pixels.dimensions();
    let image = Arc::new(RenderImage::new([::image::Frame::new(pixels)]));
    Ok(Picture {
        image,
        width,
        height,
    })
}

pub(super) struct Preview {
    paths: Vec<PathBuf>,
    index: usize,
    zoom: u32,
    scroll: ScrollHandle,
    content: Option<Result<Picture, String>>,
}

impl Preview {
    fn release(&mut self, w: &mut Window) {
        if let Some(Ok(pic)) = self.content.take() {
            let _ = w.drop_image(pic.image);
        }
    }
    fn zoom_step(&self, scale: f32, delta: i32) -> u32 {
        let current = if self.zoom == 0
            && let Some(pic) = self.picture()
        {
            let size = self.scroll.bounds().size;
            let fit = (f32::from(size.width) / pic.width as f32)
                .min(f32::from(size.height) / pic.height as f32);
            (fit * scale * 100.).round() as i32
        } else {
            self.zoom as i32
        };
        (current + delta).clamp(25, 400) as u32
    }
    fn picture(&self) -> Option<&Picture> {
        self.content.as_ref()?.as_ref().ok()
    }
    pub(super) fn state(&self) -> Value {
        json!({"open":true,"index":self.index,"count":self.paths.len(),"zoom":self.zoom,
            "loading": self.content.is_none(), "failed":matches!(self.content,Some(Err(_))),
            "width":self.picture().map(|p|p.width),"height":self.picture().map(|p|p.height)})
    }
    fn neighbor(&self, next: bool) -> Option<usize> {
        if self.content.is_none() {
            return None;
        }
        if next {
            (self.index + 1 < self.paths.len()).then_some(self.index + 1)
        } else {
            self.index.checked_sub(1)
        }
    }
}

impl Workspace {
    pub(super) fn start_photo(&mut self, path: PathBuf, w: &mut Window, cx: &mut Context<Self>) {
        let paths: Vec<_> = self
            .matching_files(cx)
            .into_iter()
            .skip(self.files.offset)
            .take(PAGE_SIZE)
            .filter(|r| !r.folder && is_picture(&r.path))
            .map(|r| r.path.clone())
            .collect();
        let (paths, index) = match paths.iter().position(|p| p == &path) {
            Some(i) => (paths, i),
            None => (vec![path], 0),
        };
        self.files.scan = None;
        self.files.photo = Some(Preview {
            paths,
            index,
            zoom: 0,
            scroll: ScrollHandle::new(),
            content: None,
        });
        self.file_focus.focus(w, cx);
        self.load_photo(index, w, cx);
    }

    fn load_photo(&mut self, index: usize, w: &mut Window, cx: &mut Context<Self>) {
        let Some(p) = self.files.photo.as_mut() else {
            return;
        };
        p.index = index;
        p.zoom = 0;
        p.release(w);
        p.scroll = ScrollHandle::new();
        let path = p.paths[index].clone();
        self.files.preview_request += 1;
        let request = self.files.preview_request;
        cx.notify();
        cx.spawn(async move |weak, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { decode(&path).map_err(|e| e.to_string()) })
                .await;
            let _ = weak.update(cx, |this, cx| {
                if this.files.preview_request == request
                    && let Some(p) = this.files.photo.as_mut()
                {
                    p.content = Some(result);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub(in crate::workspace) fn photo_command(
        &mut self,
        command: Command,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> anyhow::Result<Value> {
        ensure!(self.page == Page::Files, "请先进入文件管理");
        match command {
            Command::PreviewPhoto { name } => {
                self.ready_for_names()?;
                let row = self
                    .matching_files(cx)
                    .into_iter()
                    .skip(self.files.offset)
                    .take(PAGE_SIZE)
                    .find(|r| !r.folder && r.name == name && is_picture(&r.path))
                    .ok_or_else(|| anyhow::anyhow!("请选择本页图片"))?;
                self.start_photo(row.path.clone(), w, cx);
            }
            Command::MovePhoto { next } => {
                let i = self
                    .files
                    .photo
                    .as_ref()
                    .and_then(|p| p.neighbor(next))
                    .ok_or_else(|| anyhow::anyhow!("当前无法切换图片"))?;
                self.load_photo(i, w, cx);
            }
            Command::SetPhotoZoom { percent } => {
                ensure!(
                    percent == 0 || (25..=400).contains(&percent),
                    "缩放范围为 25% 至 400%"
                );
                let p = self
                    .files
                    .photo
                    .as_mut()
                    .filter(|p| p.picture().is_some())
                    .ok_or_else(|| anyhow::anyhow!("请先等待图片显示"))?;
                p.zoom = percent;
                cx.notify();
            }
            Command::ClosePhotoPreview {} => {
                let mut photo = self
                    .files
                    .photo
                    .take()
                    .ok_or_else(|| anyhow::anyhow!("当前没有图片预览"))?;
                photo.release(w);
                self.files.preview_request += 1;
                self.file_focus.focus(w, cx);
                cx.notify();
            }
            Command::PhotoPreviewState {} => (),
            _ => unreachable!(),
        }
        Ok(self
            .files
            .photo
            .as_ref()
            .map(Preview::state)
            .unwrap_or_else(|| json!({"open":false})))
    }

    pub(super) fn photo_panel(&self, p: &Preview, dpi: f32, cx: &mut Context<Self>) -> AnyElement {
        let path = p.paths[p.index].clone();
        let title = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        let nav = |label, next, cx: &mut Context<Self>| {
            action(label, ACCENT)
                .when(p.neighbor(next).is_none(), |d| {
                    d.opacity(0.35).cursor_default()
                })
                .when(p.neighbor(next).is_some(), |d| {
                    d.on_click(cx.listener(move |this, _, w, cx| {
                        this.invoke(Command::MovePhoto { next }, w, cx)
                    }))
                })
        };
        let zoom = |label, percent, cx: &mut Context<Self>| {
            action(label, ACCENT).on_click(cx.listener(move |this, _, w, cx| {
                this.invoke(Command::SetPhotoZoom { percent }, w, cx)
            }))
        };
        let step = |label, delta, cx: &mut Context<Self>| {
            action(label, ACCENT).on_click(cx.listener(move |this, _, w, cx| {
                if let Some(p) = this.files.photo.as_ref() {
                    let percent = p.zoom_step(w.scale_factor(), delta);
                    this.invoke(Command::SetPhotoZoom { percent }, w, cx);
                }
            }))
        };
        let body = match &p.content {
            None => div().p_4().child("正在读取图片…").into_any_element(),
            Some(Err(e)) => div()
                .p_4()
                .text_color(palette::ink(RED))
                .child(format!("无法预览图片 · {e}"))
                .into_any_element(),
            Some(Ok(pic)) => {
                let scale = p.zoom as f32 / (100. * dpi);
                div()
                    .id(("photo-view", p.index))
                    .flex_1()
                    .min_h_0()
                    .min_w_0()
                    .rounded_lg()
                    .bg(palette::ink(0xeef1f8))
                    .overflow_scroll()
                    .track_scroll(&p.scroll)
                    .child(
                        div()
                            .flex_shrink_0()
                            .mx_auto()
                            .my_auto()
                            .when(p.zoom == 0, |d| d.size_full())
                            .when(p.zoom != 0, |d| {
                                d.w(px(pic.width as f32 * scale))
                                    .h(px(pic.height as f32 * scale))
                            })
                            .child(
                                img(pic.image.clone())
                                    .size_full()
                                    .object_fit(ObjectFit::Contain),
                            ),
                    )
                    .into_any_element()
            }
        };
        div()
            .id("photo-preview")
            .track_focus(&self.file_focus)
            .on_key_down(cx.listener(|this, e: &KeyDownEvent, w, cx| {
                let Some(p) = this.files.photo.as_ref() else {
                    return;
                };
                let cmd = match e.keystroke.key.as_str() {
                    "escape" => Command::ClosePhotoPreview {},
                    "left" if p.neighbor(false).is_some() => Command::MovePhoto { next: false },
                    "right" if p.neighbor(true).is_some() => Command::MovePhoto { next: true },
                    _ => return,
                };
                cx.stop_propagation();
                this.invoke(cmd, w, cx);
            }))
            .flex()
            .flex_col()
            .size_full()
            .min_h_0()
            .gap_2()
            .p_3()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        action("关闭图片", ACCENT).on_click(cx.listener(|this, _, w, cx| {
                            this.invoke(Command::ClosePhotoPreview {}, w, cx)
                        })),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(title),
                    )
                    .child(action("用系统应用打开", ACCENT).on_click(cx.listener(
                        move |this, _, _, cx| this.system_open(path.clone(), false, cx),
                    ))),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .text_sm()
                    .child(nav("上一张", false, cx))
                    .child(format!("{} / {}", p.index + 1, p.paths.len()))
                    .child(nav("下一张", true, cx))
                    .child(div().flex_1())
                    .when_some(p.picture(), |d, pic| {
                        d.child(
                            div()
                                .text_xs()
                                .text_color(palette::ink(MUTED))
                                .child(format!("{} × {}", pic.width, pic.height)),
                        )
                        .child(step("缩小", -25, cx))
                        .child(if p.zoom == 0 {
                            "适应".to_owned()
                        } else {
                            format!("{}%", p.zoom)
                        })
                        .child(step("放大", 25, cx))
                        .child(zoom("原始大小", 100, cx))
                        .child(zoom("适应窗口", 0, cx))
                    }),
            )
            .child(body)
            .into_any_element()
    }
}
