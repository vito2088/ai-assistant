use super::*;
use crate::panels::media;
use crate::services::office::{DocumentPreview, WorkbookPreview, read_document, read_workbook};
use crate::services::pdf;
use anyhow::ensure;
use std::path::Path;

pub(super) fn delimited(path: &Path) -> bool {
    matches!(extension(path).as_str(), "csv" | "tsv")
}
fn extension(path: &Path) -> String {
    path.extension()
        .and_then(|s| s.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase()
}
pub(super) fn supported(path: &Path) -> bool {
    media::mime(&extension(path)).is_some()
        || matches!(
            extension(path).as_str(),
            "pdf"
                | "csv"
                | "tsv"
                | "xlsx"
                | "xls"
                | "xlsb"
                | "xlsm"
                | "xlam"
                | "ods"
                | "docx"
                | "odt"
        )
}
struct PdfView {
    page: pdf::Page,
    image: Arc<Image>,
}
enum Content {
    Media,
    Pdf(PdfView),
    Loading,
    Error(String),
    Sheet(WorkbookPreview),
    Text(DocumentPreview),
}
pub(super) struct Preview {
    editable: bool,
    path: PathBuf,
    index: usize,
    content: Content,
    session: Option<pdf::Session>,
    rendering: bool,
    player: Option<media::Player>,
}

impl Preview {
    fn copy_format(&self) -> Option<&'static str> {
        match &self.content {
            Content::Text(doc) if !doc.truncated => Some(".docx"),
            Content::Sheet(book)
                if !book.truncated
                    && (book.first_row as usize) + book.rows.len() <= 300
                    && (book.first_column as usize) + book.rows.first().map_or(0, |r| r.len())
                        <= 60
                    && !book
                        .rows
                        .iter()
                        .flatten()
                        .any(|s| s.contains(['\n', '\r', '\t'])) =>
            {
                Some(".xlsx")
            }
            _ => None,
        }
    }
    fn copy_text(&self) -> String {
        match &self.content {
            Content::Text(doc) => doc.text.strip_suffix('\n').unwrap_or(&doc.text).to_owned(),
            Content::Sheet(book) => {
                let prefix = "\t".repeat(book.first_column as usize);
                let mut text = "\n".repeat(book.first_row as usize);
                for (index, row) in book.rows.iter().enumerate() {
                    if index > 0 {
                        text.push('\n');
                    }
                    text.push_str(&prefix);
                    text.push_str(&row.join("\t"));
                }
                text
            }
            _ => String::new(),
        }
    }
}
fn column(mut index: usize) -> String {
    let mut label = String::new();
    loop {
        label.insert(0, (b'A' + (index % 26) as u8) as char);
        if index < 26 {
            return label;
        }
        index = index / 26 - 1;
    }
}
impl Workspace {
    pub(in crate::workspace) fn office_command(
        &mut self,
        command: Command,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> anyhow::Result<serde_json::Value> {
        use serde_json::json;
        match command {
            Command::PreviewOffice { name } => {
                self.ready_for_names()?;
                let row = self
                    .matching_files(cx)
                    .into_iter()
                    .skip(self.files.offset)
                    .take(PAGE_SIZE)
                    .find(|row| row.name == name && !row.folder && supported(&row.path))
                    .ok_or_else(|| anyhow::anyhow!("请选择列表中可预览的文件"))?;
                self.start_office(row.path.clone(), 0, w, cx);
            }
            Command::SelectWorksheet { index } => {
                let Some(Preview {
                    path,
                    content: Content::Sheet(book),
                    ..
                }) = &self.files.office
                else {
                    anyhow::bail!("请先打开工作簿")
                };
                ensure!(index < book.sheets.len(), "找不到工作表");
                self.start_office(path.clone(), index, w, cx);
            }
            Command::SetPdfView { page, zoom } => {
                let Some(Preview {
                    content: Content::Pdf(view),
                    rendering: false,
                    player: None,
                    ..
                }) = &self.files.office
                else {
                    anyhow::bail!("请先等待 PDF 显示")
                };
                ensure!(
                    (1..=view.page.count).contains(&page) && (50..=300).contains(&zoom),
                    "页码或缩放比例超出范围"
                );
                self.render_pdf(page, zoom, cx);
            }
            Command::ControlMedia { playing, position } => {
                self.files
                    .office
                    .as_mut()
                    .and_then(|p| p.player.as_mut())
                    .ok_or_else(|| anyhow::anyhow!("请先打开音频或视频"))?
                    .control(playing, position)?;
            }
            Command::CloseOfficePreview {} => {
                ensure!(self.files.office.take().is_some(), "当前没有文档预览");
                self.files.preview_request += 1;
                self.file_focus.focus(w, cx);
                cx.notify();
            }
            Command::PrepareOfficeCopy {} => {
                let p = self
                    .files
                    .office
                    .as_ref()
                    .ok_or_else(|| anyhow::anyhow!("请先打开文档"))?;
                ensure!(
                    p.path.parent() == self.files.path.as_deref(),
                    "请从所在目录打开文件"
                );
                let ext = p
                    .copy_format()
                    .ok_or_else(|| anyhow::anyhow!("无法完整复制该预览"))?;
                let text = p.copy_text();
                ensure!(
                    text.len() <= 512 * 1024 && text.split('\n').count() <= 20000,
                    "正文太长，无法创建基础副本"
                );
                let stem = p.path.file_stem().unwrap_or_default().to_string_lossy();
                let name = format!("{stem} - 可编辑副本{ext}");
                let previous = self.files.office.take();
                if let Err(e) = self.preview_create(false, None, w, cx) {
                    self.files.office = previous;
                    return Err(e);
                }
                self.files.draft.as_mut().unwrap().office_copy = Some((ext, text));
                self.files
                    .draft
                    .as_ref()
                    .unwrap()
                    .set_copy_name(name, w, cx);
                return Ok(json!({"pending":true,"extension":ext}));
            }
            Command::EditOffice {} => {
                ensure!(self.page == Page::Files, "请先进入文件页");
                let preview = self
                    .files
                    .office
                    .as_ref()
                    .filter(|p| p.editable)
                    .ok_or_else(|| anyhow::anyhow!("请先预览可编辑的文档"))?;
                let doc = Document::open_grid(preview.path.clone())?;
                self.show_doc(doc, w, cx);
                ensure!(self.page == Page::Editor, "无法打开编辑器");
                self.files.office = None;
                return Ok(json!({"editing":true}));
            }
            Command::OfficePreviewState {} => (),
            _ => anyhow::bail!("无效的预览操作"),
        }
        let Some(p) = &self.files.office else {
            return Ok(json!({"open":false}));
        };
        let mut state = json!({"open":true,"loading":p.rendering||matches!(p.content,Content::Loading),"failed":matches!(p.content,Content::Error(_))});
        state["editable"] = json!(p.editable);
        state["copy_format"] = json!(
            p.copy_format()
                .filter(|_| p.path.parent() == self.files.path.as_deref())
        );
        match &p.content {
            Content::Media => {
                if let Some(player) = &p.player {
                    state["media"] = json!(player.status);
                    state["video"] = json!(player.video);
                    state["loading"] = json!(!player.status.ready && !player.status.failed);
                    state["failed"] = json!(player.status.failed);
                }
            }
            Content::Pdf(view) => {
                state["pdf"] =
                    json!({"page":view.page.number,"pages":view.page.count,"zoom":view.page.zoom})
            }
            Content::Sheet(book) => {
                state["workbook"] = json!({"index":p.index,"sheets":book.sheets.len(),"rows":book.rows.len(),"columns":book.rows.first().map_or(0,Vec::len),"first_row":book.first_row,"first_column":book.first_column});
                state["truncated"] = json!(book.truncated);
            }
            Content::Text(doc) => {
                state["truncated"] = json!(doc.truncated);
                state["document"] = json!(true);
            }
            _ => (),
        }
        Ok(state)
    }
    pub(super) fn start_office(
        &mut self,
        path: PathBuf,
        index: usize,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.files.preview_request += 1;
        let request = self.files.preview_request;
        self.files.photo = None;
        self.files.scan = None;
        self.files.office = Some(Preview {
            editable: false,
            path: path.clone(),
            index,
            content: Content::Loading,
            session: (extension(&path) == "pdf").then(|| {
                pdf::open(
                    path.clone(),
                    (f32::from(w.viewport_size().width) - 252.).clamp(120., 900.),
                )
            }),
            rendering: false,
            player: None,
        });
        self.error = None;
        self.message = None;
        self.file_focus.focus(w, cx);
        cx.notify();
        if let Some(mime) = media::mime(&extension(&path)) {
            self.open_media(path, mime, request, w, cx);
            return;
        }
        if extension(&path) == "pdf" {
            self.render_pdf(1, 100, cx);
            return;
        }
        let (tx, rx) = async_channel::bounded(1);
        std::thread::spawn(move || {
            let result = if delimited(&path) {
                crate::services::office::read_delimited(&path, extension(&path) == "tsv")
                    .map(Content::Sheet)
            } else if matches!(extension(&path).as_str(), "docx" | "odt") {
                read_document(&path).map(Content::Text)
            } else {
                read_workbook(&path, Some(index)).map(Content::Sheet)
            };
            let editable = result.is_ok()
                && matches!(extension(&path).as_str(), "docx" | "xlsx" | "csv" | "tsv" | "xls")
                && Document::open_grid(path).is_ok();
            let _ = tx.send_blocking((
                result.unwrap_or_else(|e| Content::Error(e.to_string())),
                editable,
            ));
        });
        cx.spawn(async move |weak, cx| {
            let (content, editable) = rx
                .recv()
                .await
                .unwrap_or_else(|_| (Content::Error("读取中断".into()), false));
            let _ = weak.update(cx, |this, cx| {
                if this.files.preview_request == request
                    && let Some(p) = &mut this.files.office
                {
                    p.content = content;
                    p.editable = editable;
                    cx.notify();
                }
            });
        })
        .detach();
    }
    fn open_media(
        &mut self,
        path: PathBuf,
        mime: &'static str,
        request: u64,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cx.spawn_in(w, async move |weak, cx| {
            let data = cx
                .background_executor()
                .spawn(async move {
                    crate::services::transfer::ordinary(&path)?;
                    Ok::<_, anyhow::Error>(crate::services::office::read_data(
                        &path,
                        64 * 1024 * 1024,
                        false,
                    )?)
                })
                .await;
            let Ok(Some(rx)) = weak.update_in(cx, |this, w, cx| {
                if this.files.preview_request != request {
                    return None;
                }
                let p = this.files.office.as_mut()?;
                cx.notify();
                match data.and_then(|bytes| media::Player::create(w, mime, bytes)) {
                    Ok((player, rx)) => {
                        p.player = Some(player);
                        p.content = Content::Media;
                        Some(rx)
                    }
                    Err(e) => {
                        p.content = Content::Error(e.to_string());
                        None
                    }
                }
            }) else {
                return;
            };
            while let Ok(body) = rx.recv().await {
                let keep = weak.update_in(cx, |this, w, cx| {
                    if this.files.preview_request != request {
                        return false;
                    }
                    let Some(player) = this.files.office.as_mut().and_then(|p| p.player.as_mut())
                    else {
                        return false;
                    };
                    match player.receive(&body) {
                        Ok(true) => {
                            this.invoke(Command::CloseOfficePreview {}, w, cx);
                            return false;
                        }
                        Ok(false) => cx.notify(),
                        Err(e) => {
                            this.error = Some(e.to_string());
                            cx.notify();
                        }
                    }
                    true
                });
                if !matches!(keep, Ok(true)) {
                    break;
                }
            }
        })
        .detach();
    }
    fn render_pdf(&mut self, page: u32, zoom: u32, cx: &mut Context<Self>) {
        let request = self.files.preview_request;
        let Some(p) = &mut self.files.office else {
            return;
        };
        let Some(session) = &p.session else {
            return;
        };
        let (tx, rx) = async_channel::bounded(1);
        if session.try_send((page, zoom, tx)).is_err() {
            p.content = Content::Error("PDF 读取中断".into());
            cx.notify();
            return;
        }
        p.rendering = true;
        self.error = None;
        cx.notify();
        cx.spawn(async move |weak, cx| {
            let result = rx
                .recv()
                .await
                .map_err(|_| anyhow::anyhow!("PDF 渲染中断"))
                .and_then(|r| r);
            let _ = weak.update(cx, |this, cx| {
                if this.files.preview_request != request {
                    return;
                }
                let Some(p) = &mut this.files.office else {
                    return;
                };
                p.rendering = false;
                match result {
                    Ok(mut page) => {
                        let image = Arc::new(Image::from_bytes(
                            ImageFormat::Png,
                            std::mem::take(&mut page.png),
                        ));
                        p.content = Content::Pdf(PdfView { page, image });
                    }
                    Err(e) if matches!(p.content, Content::Pdf(_)) => {
                        this.error = Some(e.to_string())
                    }
                    Err(e) => p.content = Content::Error(format!("PDF 可能已损坏或需要密码 · {e}")),
                }
                cx.notify();
            });
        })
        .detach();
    }
    pub(super) fn office_panel(&self, p: &Preview, cx: &mut Context<Self>) -> Div {
        let title = p
            .path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        let subtitle = match &p.content {
            Content::Media => if p.player.as_ref().is_some_and(|p| p.video) {
                "视频预览"
            } else {
                "音频预览"
            }
            .to_owned(),
            Content::Sheet(book) => format!(
                "{} 行 × {} 列{}",
                book.rows.len(),
                book.rows.first().map_or(0, Vec::len),
                if book.truncated {
                    " · 部分内容已截断"
                } else {
                    ""
                }
            ),
            Content::Text(doc) => if doc.truncated {
                "正文预览 · 已截断"
            } else {
                "正文预览"
            }
            .to_owned(),
            _ => String::new(),
        };
        let body =
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .min_w_0()
                .gap_2()
                .p_4()
                .child(
                    div()
                        .id("office-toolbar")
                        .track_focus(&self.file_focus)
                        .on_key_down(cx.listener(|this, e: &KeyDownEvent, w, cx| {
                            if e.keystroke.key == "escape" {
                                this.invoke(Command::CloseOfficePreview {}, w, cx);
                                cx.stop_propagation()
                            }
                        }))
                        .flex()
                        .items_center()
                        .gap_3()
                        .child(action("返回文件", ACCENT).on_click(cx.listener(
                            |this, _, w, cx| this.invoke(Command::CloseOfficePreview {}, w, cx),
                        )))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(title),
                        )
                        .child(
                            div()
                                .text_sm()
                                .text_color(palette::ink(MUTED))
                                .child(subtitle),
                        )
                        .when(
                            !p.editable
                                && p.path.parent() == self.files.path.as_deref()
                                && p.copy_format().is_some(),
                            |d| {
                                d.child(action("创建可编辑副本", ACCENT).on_click(cx.listener(
                                    |this, _, w, cx| {
                                        this.invoke(Command::PrepareOfficeCopy {}, w, cx)
                                    },
                                )))
                            },
                        )
                        .when(p.editable, |d| {
                            d.child(primary("内置编辑").on_click(cx.listener(|this, _, w, cx| {
                                this.invoke(Command::EditOffice {}, w, cx)
                            })))
                        })
                        .child({
                            let path = p.path.clone();
                            action("用系统应用打开", ACCENT).on_click(cx.listener(
                                move |this, _, _, cx| this.system_open(path.clone(), false, cx),
                            ))
                        })
                        .when(!p.editable, |d| d.child(div().text_xs().child("只读"))),
                );
        match &p.content {
            Content::Media => {
                let Some(player) = &p.player else {
                    return body;
                };
                body.child(super::embedded_view(player.view.clone()))
            }

            Content::Pdf(view) => {
                let page = &view.page;
                let (number, count, zoom) = (page.number, page.count, page.zoom);
                let button = |label: &'static str, n: u32, z: u32, cx: &mut Context<Self>| {
                    let enabled = !p.rendering
                        && (1..=count).contains(&n)
                        && (50..=300).contains(&z)
                        && (n != number || z != zoom);
                    div()
                        .when(enabled, |d| {
                            d.child(action(label, ACCENT).on_click(cx.listener(
                                move |this, _, w, cx| {
                                    this.invoke(Command::SetPdfView { page: n, zoom: z }, w, cx)
                                },
                            )))
                        })
                        .when(!enabled, |d| {
                            d.child(
                                div()
                                    .text_sm()
                                    .px_2()
                                    .text_color(palette::ink(MUTED))
                                    .opacity(0.55)
                                    .child(label),
                            )
                        })
                };
                body.child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap_2()
                        .text_sm()
                        .child(button("上一页", number - 1, zoom, cx))
                        .child(format!("{number} / {count}"))
                        .child(button("下一页", number + 1, zoom, cx))
                        .child(div().flex_1())
                        .when(p.rendering, |d| d.child("正在渲染…"))
                        .child(button("缩小", number, zoom.saturating_sub(25).max(50), cx))
                        .child(format!("{zoom}%"))
                        .child(button("放大", number, (zoom + 25).min(300), cx))
                        .child(button("适合宽度", number, 100, cx)),
                )
                .child(
                    div()
                        .id(("pdf-page", number as usize))
                        .flex_1()
                        .min_w_0()
                        .min_h_0()
                        .rounded_lg()
                        .bg(palette::ink(0xeef1f8))
                        .overflow_scroll()
                        .p_3()
                        .child(
                            div()
                                .w(px(page.width))
                                .h(px(page.height))
                                .mx_auto()
                                .shadow_md()
                                .bg(gpui::white())
                                .child(img(view.image.clone()).size_full()),
                        ),
                )
            }
            Content::Loading => body.child(div().p_4().child("正在读取预览…")),
            Content::Error(error) => body.child(
                div()
                    .p_4()
                    .text_color(palette::ink(RED))
                    .child(format!("无法预览此文件 · {error}")),
            ),
            Content::Text(doc) => body.child(
                div()
                    .id("office-text")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .rounded_lg()
                    .border_1()
                    .border_color(palette::ink(LINE))
                    .p_5()
                    .line_height(px(26.))
                    .child(if doc.text.trim().is_empty() {
                        "未找到可预览的正文".into()
                    } else {
                        doc.text.clone()
                    }),
            ),
            Content::Sheet(book) => {
                let cols = book.rows.first().map_or(0, Vec::len);
                let width = 54. + cols as f32 * 148.;
                let row = || {
                    div()
                        .flex()
                        .w(px(width))
                        .h(px(34.))
                        .flex_shrink_0()
                        .border_b_1()
                        .border_color(palette::ink(LINE))
                        .text_sm()
                };
                let cell = |text: String, header: bool| {
                    div()
                        .flex_shrink_0()
                        .h_full()
                        .w(px(if header { 54. } else { 148. }))
                        .px_2()
                        .py_1()
                        .truncate()
                        .border_r_1()
                        .border_color(palette::ink(LINE))
                        .when(header, |d| {
                            d.bg(palette::ink(TINT)).text_color(palette::ink(MUTED))
                        })
                        .child(text)
                };
                body.child(
                    div()
                        .id(("office-grid", p.index))
                        .flex_1()
                        .min_h_0()
                        .min_w_0()
                        .rounded_lg()
                        .border_1()
                        .border_color(palette::ink(LINE))
                        .overflow_scroll()
                        .when(cols == 0, |d| d.child(div().p_4().child("此工作表为空")))
                        .when(cols > 0, |d| {
                            d.child(
                                row()
                                    .bg(palette::ink(TINT))
                                    .child(cell(String::new(), true))
                                    .children((0..cols).map(|c| {
                                        cell(column(book.first_column as usize + c), false)
                                    })),
                            )
                        })
                        .children(book.rows.iter().enumerate().map(|(r, values)| {
                            row()
                                .hover(|d| d.bg(palette::ink(TINT)))
                                .child(cell((book.first_row as usize + r + 1).to_string(), true))
                                .children(values.iter().enumerate().map(|(c, value)| {
                                    let full = value.clone();
                                    cell(value.clone(), false)
                                        .id(("office-cell", r * cols + c))
                                        .tooltip(move |w, cx| {
                                            component::tooltip::Tooltip::new(full.clone())
                                                .build(w, cx)
                                        })
                                }))
                        })),
                )
                .child(
                    div()
                        .id("office-sheets")
                        .flex()
                        .flex_shrink_0()
                        .overflow_x_scroll()
                        .items_center()
                        .gap_1()
                        .children(book.sheets.iter().enumerate().map(|(index, name)| {
                            div()
                                .id(("worksheet", index))
                                .rounded_lg()
                                .flex_shrink_0()
                                .max_w(px(220.))
                                .truncate()
                                .text_sm()
                                .px_3()
                                .py_2()
                                .cursor_pointer()
                                .hover(|d| d.bg(palette::ink(TINT)))
                                .when(index == p.index, |d| {
                                    d.bg(palette::ink(TINT)).text_color(palette::ink(ACCENT))
                                })
                                .child(name.clone())
                                .on_click(cx.listener(move |this, _, w, cx| {
                                    this.invoke(Command::SelectWorksheet { index }, w, cx)
                                }))
                        })),
                )
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::column;
    #[test]
    fn spreadsheet_columns() {
        for (i, label) in [
            (0, "A"),
            (25, "Z"),
            (26, "AA"),
            (701, "ZZ"),
            (702, "AAA"),
            (16383, "XFD"),
        ] {
            assert_eq!(column(i), label);
        }
    }
}
