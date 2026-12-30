use super::*;
use gpui_kit::component::text::TextView;

pub(super) struct Preview {
    id: Option<i64>,
    text: SharedString,
}

fn markdown(id: impl Into<ElementId>, body: SharedString) -> TextView {
    TextView::markdown(id, body)
        // Pasted documents must never fetch images or read local paths.
        .image_source(|_| ImageSource::Custom(Arc::new(|_, _| None)))
        .on_link_click(|href, _, _, cx| {
            if let Ok(url) = url::Url::parse(href)
                && matches!(url.scheme(), "https" | "http")
            {
                cx.open_url(url.as_str());
            }
        })
}

pub(super) fn summary(entry: &Entry, compact: bool) -> impl IntoElement {
    markdown(("entry-body", entry.id as u64), entry.body.clone().into())
        .selectable(false)
        .scrollable(false)
        .max_lines(if compact { 1 } else { 3 })
        .link(|_, _| None)
}

impl Workspace {
    pub(super) fn writing_input(&self) -> &Entity<TextareaState> {
        if self.page == Page::Notes {
            &self.note
        } else {
            &self.todo
        }
    }

    pub(super) fn preview_state(&self) -> serde_json::Value {
        serde_json::json!({
            "open": self.entry_preview.is_some(),
            "id": self.entry_preview.as_ref().and_then(|p| p.id)
        })
    }

    pub(super) fn open_reading_view(
        &mut self,
        id: Option<i64>,
        text: SharedString,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if text.trim().is_empty() {
            self.error = Some("请先输入要预览的内容".into());
        } else {
            w.blur(cx);
            self.error = None;
            self.confirming = None;
            self.entry_preview = Some(Preview { id, text });
        }
        cx.notify();
    }

    pub(super) fn close_reading_view(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let Some(preview) = self.entry_preview.take() else { return };
        if preview.id.is_none() {
            self.writing_input().update(cx, |s, cx| s.focus(w, cx));
        } else {
            self.search.update(cx, |s, cx| s.focus(w, cx));
        }
        cx.notify();
    }

    pub(super) fn reading_view(&self, preview: &Preview, cx: &mut Context<Self>) -> Div {
        let title = if preview.id.is_none() {
            "草稿预览"
        } else if self.page == Page::Notes {
            "笔记预览"
        } else {
            "事项预览"
        };
        div()
            .flex()
            .flex_col()
            .size_full()
            .gap_3()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .pb_2()
                    .border_b_1()
                    .border_color(palette::ink(LINE))
                    .child(div().text_lg().child(title))
                    .child(
                        div()
                            .flex_1()
                            .text_xs()
                            .text_color(palette::ink(MUTED))
                            .child(format!(
                                "Markdown  ·  {} 字符",
                                preview.text.chars().count()
                            )),
                    )
                    .child(
                        primary(if preview.id.is_none() {
                            "继续编辑"
                        } else {
                            "返回列表"
                        })
                        .on_click(cx.listener(|this, _, w, cx| this.close_reading_view(w, cx))),
                    ),
            )
            .child(
                div()
                    .id("reading-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .px_4()
                    .py_3()
                    .text_size(px(16.))
                    .line_height(px(28.))
                    .child(
                        markdown("reading-content", preview.text.clone())
                            .scrollable(false)
                            .selectable(true),
                    ),
            )
    }

    pub(super) fn writing_toolbar(&self, cx: &mut Context<Self>) -> Div {
        div()
            .flex()
            .items_center()
            .gap(px(1.))
            .children(
                [
                    ("标题", Glyph::Heading, "## ", ""),
                    ("加粗", Glyph::Bold, "**", "**"),
                    ("列表", Glyph::List, "- ", ""),
                    ("引用", Glyph::Quote, "> ", ""),
                    ("代码", Glyph::Code, "`", "`"),
                ]
                .into_iter()
                .map(|(name, icon, prefix, suffix)| {
                    icon_button(name, icon, MUTED).on_click(cx.listener(move |this, _, w, cx| {
                        this.writing_input().update(cx, |input, cx| {
                            let body = input.value();
                            let mut range = input.selected_range();
                            let block = suffix.is_empty();
                            if block {
                                range.start = body[..range.start].rfind('\n').map_or(0, |i| i + 1);
                            }
                            let selected = &body[range.clone()];
                            let content = if block {
                                selected.replace('\n', &format!("\n{prefix}"))
                            } else {
                                selected.to_string()
                            };
                            let start = range.start + prefix.len();
                            input.focus(w, cx);
                            input.set_selected_range(range, cx);
                            input.replace(format!("{prefix}{content}{suffix}"), w, cx);
                            let end = start + content.len();
                            input.set_selected_range(if block { end..end } else { start..end }, cx);
                        });
                    }))
                }),
            )
            .child(div().mx_1().w(px(1.)).h(px(15.)).bg(palette::ink(LINE)))
            .child(
                icon_button("预览草稿", Glyph::Eye, MUTED).on_click(cx.listener(|this, _, w, cx| {
                    this.open_reading_view(None, this.draft(cx), w, cx);
                })),
            )
    }
}
