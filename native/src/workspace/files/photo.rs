use super::*;
use anyhow::ensure;
use serde_json::{Value, json};

#[derive(Clone)]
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
    Ok(render(pixels))
}

fn render(pixels: ::image::RgbaImage) -> Picture {
    let (width, height) = pixels.dimensions();
    let image = Arc::new(RenderImage::new([::image::Frame::new(pixels)]));
    Picture {
        image,
        width,
        height,
    }
}

impl Picture {
    fn buffer(&self) -> ::image::RgbaImage {
        ::image::RgbaImage::from_raw(
            self.width,
            self.height,
            self.image.as_bytes(0).unwrap().to_vec(),
        )
        .unwrap()
    }

    fn transform(&self, op: &str) -> Picture {
        use ::image::imageops::*;
        let mut buf = self.buffer();
        match op {
            "left" => buf = rotate270(&buf),
            "right" => buf = rotate90(&buf),
            "mirror" => flip_horizontal_in_place(&mut buf),
            "mono" => {
                for px in buf.pixels_mut() {
                    let [b, g, r, _] = px.0;
                    let y = (299 * r as u32 + 587 * g as u32 + 114 * b as u32 + 500) / 1000;
                    px.0[..3].fill(y as u8);
                }
            }
            "lighter" | "darker" => {
                for pixel in buf.pixels_mut() {
                    for c in &mut pixel.0[..3] {
                        *c = c.saturating_add_signed(if op == "lighter" { 16 } else { -16 });
                    }
                }
            }
            _ => unreachable!(),
        }
        render(buf)
    }

    fn save_copy(&self, path: &std::path::Path) -> anyhow::Result<PathBuf> {
        let dir = path.parent().unwrap();
        let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
        let mut buf = self.buffer();
        for px in buf.pixels_mut() {
            px.0.swap(0, 2);
        }
        buf.write_to(tmp.as_file_mut(), ::image::ImageFormat::Png)?;
        let stem = path.file_stem().unwrap().to_string_lossy();
        for i in 1..=999 {
            let target = dir.join(format!("{stem}-编辑-{i}.png"));
            match tmp.persist_noclobber(&target) {
                Ok(_) => return Ok(target),
                Err(e) if e.error.kind() == std::io::ErrorKind::AlreadyExists => tmp = e.file,
                Err(e) => return Err(e.error.into()),
            }
        }
        anyhow::bail!("副本重名过多")
    }
}

#[derive(Default)]
struct Editing {
    original: Option<Picture>,
    busy: bool,
    status: String,
    drag: Option<Point<Pixels>>,
}

pub(super) struct Preview {
    edit: Editing,
    saved: Option<PathBuf>,
    paths: Vec<PathBuf>,
    index: usize,
    zoom: u32,
    scroll: ScrollHandle,
    content: Option<Result<Picture, String>>,
}

impl Preview {
    fn zoom_at(&mut self, percent: u32, dpi: f32, pointer: Option<Point<Pixels>>) {
        let Some(pic) = self.picture() else { return };
        let bounds = self.scroll.bounds();
        let anchor = pointer.unwrap_or(bounds.center()) - bounds.origin;
        let old = self.scroll.offset();
        let fit = (f32::from(bounds.size.width) / pic.width as f32)
            .min(f32::from(bounds.size.height) / pic.height as f32);
        let before = if self.zoom == 0 {
            fit
        } else {
            self.zoom as f32 / (100. * dpi)
        };
        let after = percent as f32 / (100. * dpi);
        let axis = |size: Pixels, len: u32, pos: Pixels, offset: Pixels| {
            if percent == 0 || before <= 0. {
                return px(0.);
            }
            let size = f32::from(size);
            let center = ((size - len as f32 * before) * 0.5).max(0.);
            let pos = f32::from(pos);
            px((pos - (pos - center - f32::from(offset)) * after / before)
                .clamp((size - len as f32 * after).min(0.), 0.))
        };
        self.scroll.set_offset(point(
            axis(bounds.size.width, pic.width, anchor.x, old.x),
            axis(bounds.size.height, pic.height, anchor.y, old.y),
        ));
        self.zoom = percent;
    }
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
        (current + delta).clamp(1, 3200) as u32
    }
    fn picture(&self) -> Option<&Picture> {
        self.content.as_ref()?.as_ref().ok()
    }
    pub(super) fn state(&self) -> Value {
        json!({"open":true,"index":self.index,"count":self.paths.len(),"zoom":self.zoom,
            "edited":self.edit.original.is_some(),"loading": self.content.is_none()||self.edit.busy, "failed":matches!(self.content,Some(Err(_))),
            "width":self.picture().map(|p|p.width),"height":self.picture().map(|p|p.height)})
    }
    fn neighbor(&self, next: bool) -> Option<usize> {
        if self.content.is_none() || self.edit.busy {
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
    fn edit_photo(
        &mut self,
        op: String,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> anyhow::Result<()> {
        let p = self
            .files
            .photo
            .as_mut()
            .filter(|p| !p.edit.busy && p.picture().is_some())
            .ok_or_else(|| anyhow::anyhow!("请等待图片显示"))?;
        if op == "reset" {
            let original = p
                .edit
                .original
                .take()
                .ok_or_else(|| anyhow::anyhow!("图片未修改"))?;
            p.release(w);
            p.content = Some(Ok(original));
            p.zoom_at(0, w.scale_factor(), None);
            p.edit.status.clear();
            cx.notify();
            return Ok(());
        }
        ensure!(
            matches!(
                op.as_str(),
                "left" | "right" | "mirror" | "mono" | "lighter" | "darker" | "save"
            ),
            "不支持的图片操作"
        );
        let pic = p.picture().unwrap().clone();
        let source = p.paths[p.index].clone();
        let request = self.files.preview_request;
        enum Output {
            Edited(Picture),
            Saved(PathBuf),
        }
        p.edit.busy = true;
        cx.notify();
        cx.spawn_in(w, async move |weak, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    if op == "save" {
                        pic.save_copy(&source).map(Output::Saved)
                    } else {
                        Ok(Output::Edited(pic.transform(&op)))
                    }
                })
                .await;
            let _ = weak.update_in(cx, |this, w, cx| {
                if this.files.preview_request != request {
                    return;
                }
                let Some(p) = this.files.photo.as_mut() else {
                    return;
                };
                p.edit.busy = false;
                match result {
                    Ok(Output::Edited(pic)) => {
                        if p.edit.original.is_none() {
                            p.edit.original = p.picture().cloned();
                        }
                        let resized = p.picture().is_some_and(|v| v.width != pic.width);
                        p.release(w);
                        p.content = Some(Ok(pic));
                        if resized {
                            p.zoom_at(0, w.scale_factor(), None);
                        }
                        p.edit.status = "未保存 · 切图或关闭将丢弃修改".into();
                    }
                    Ok(Output::Saved(path)) => {
                        p.edit.status =
                            format!("已保存 {}", path.file_name().unwrap().to_string_lossy());
                        p.saved = Some(path);
                    }
                    Err(e) => p.edit.status = format!("保存失败 · {e}"),
                }
                cx.notify();
            });
        })
        .detach();
        Ok(())
    }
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
            edit: Editing::default(),
            saved: None,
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
        p.edit = Editing::default();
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
                p.zoom_at(percent, w.scale_factor(), None);
                cx.notify();
            }
            Command::EditPhoto { action } => {
                ensure!(action != "save", "请在界面保存副本");
                self.edit_photo(action, w, cx)?;
            }
            Command::ClosePhotoPreview {} => {
                ensure!(
                    !self.files.photo.as_ref().is_some_and(|p| p.edit.busy),
                    "正在处理图片"
                );
                let mut photo = self
                    .files
                    .photo
                    .take()
                    .ok_or_else(|| anyhow::anyhow!("当前没有图片预览"))?;
                photo.release(w);
                if let Some(path) = photo.saved {
                    self.load_and_reveal(
                        path.parent().unwrap().to_owned(),
                        None,
                        Some(path),
                        w,
                        cx,
                    );
                }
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
                if let Some(p) = this.files.photo.as_mut() {
                    let percent = p.zoom_step(w.scale_factor(), delta);
                    p.zoom_at(percent, w.scale_factor(), None);
                    cx.notify();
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
                    .bg(gpui::rgb(0x202530))
                    .overflow_hidden()
                    .on_scroll(cx.listener(|this, e: &ScrollEvent, w, cx| {
                        cx.stop_propagation();
                        let dy = f32::from(e.delta.pixel_delta(px(20.)).y);
                        if dy != 0.
                            && let Some(p) = this.files.photo.as_mut()
                        {
                            let dpi = w.scale_factor();
                            let current = p.zoom_step(dpi, 0);
                            let step = (current as i32 / 8).max(1);
                            let percent = p.zoom_step(dpi, if dy > 0. { step } else { -step });
                            p.zoom_at(percent, dpi, Some(e.position));
                            cx.notify();
                        }
                    }))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, e: &MouseDownEvent, _, _| {
                            if let Some(p) = this.files.photo.as_mut() {
                                p.edit.drag = Some(e.position);
                            }
                        }),
                    )
                    .on_mouse_move(cx.listener(|this, e: &MouseMoveEvent, _, cx| {
                        if let Some(p) = this.files.photo.as_mut() {
                            if e.pressed_button != Some(MouseButton::Left) {
                                p.edit.drag = None;
                            } else if let Some(last) = p.edit.drag {
                                p.scroll.set_offset(p.scroll.offset() + (e.position - last));
                                p.edit.drag = Some(e.position);
                                cx.notify();
                            }
                        }
                    }))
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
                                    .absolute()
                                    .inset_0()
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
            .when(p.picture().is_some(), |d| {
                d.child(
                    div()
                        .flex()
                        .items_center()
                        .flex_wrap()
                        .gap_1()
                        .text_sm()
                        .children(
                            [
                                ("左转", "left"),
                                ("右转", "right"),
                                ("镜像", "mirror"),
                                ("黑白", "mono"),
                                ("提亮", "lighter"),
                                ("调暗", "darker"),
                                ("还原", "reset"),
                            ]
                            .into_iter()
                            .map(|(label, op)| {
                                let enabled =
                                    !p.edit.busy && (op != "reset" || p.edit.original.is_some());
                                action(label, ACCENT)
                                    .when(!enabled, |d| d.opacity(0.35))
                                    .when(enabled, |d| {
                                        d.on_click(cx.listener(move |this, _, w, cx| {
                                            this.invoke(
                                                Command::EditPhoto { action: op.into() },
                                                w,
                                                cx,
                                            )
                                        }))
                                    })
                            }),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_xs()
                                .text_color(palette::ink(MUTED))
                                .child(if p.edit.busy {
                                    "处理中…".to_owned()
                                } else if p.edit.status.is_empty() {
                                    "滚轮缩放 · 拖动查看".into()
                                } else {
                                    p.edit.status.clone()
                                }),
                        )
                        .child(
                            confirmation_button("保存 PNG 副本", false).on_click(cx.listener(
                                |this, _, w, cx| {
                                    let _ = this.edit_photo("save".into(), w, cx);
                                },
                            )),
                        ),
                )
            })
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::decode;

    #[test]
    fn photo_edit_and_export_preserve_source_and_alpha() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("sample.png");
        let rgba = ::image::RgbaImage::from_raw(2, 1, vec![255, 0, 0, 80, 0, 0, 255, 255]).unwrap();
        rgba.save(&source).unwrap();
        let pic = decode(&source).unwrap();
        let rotated = pic.transform("right");
        assert_eq!((rotated.width, rotated.height), (1, 2));
        assert_eq!(rotated.transform("left").buffer(), pic.buffer());
        assert_eq!(
            pic.transform("mirror").buffer().get_pixel(0, 0).0,
            [255, 0, 0, 255]
        );
        assert_eq!(
            pic.transform("mono").buffer().get_pixel(0, 0).0,
            [76, 76, 76, 80]
        );
        assert_eq!(
            pic.transform("lighter").buffer().get_pixel(0, 0).0,
            [16, 16, 255, 80]
        );
        let first = rotated.save_copy(&source).unwrap();
        assert_ne!(first, pic.save_copy(&source).unwrap());
        assert_eq!(
            ::image::open(first).unwrap().into_rgba8(),
            ::image::imageops::rotate90(&rgba)
        );
        assert_eq!(::image::open(source).unwrap().into_rgba8(), rgba);
    }
}
