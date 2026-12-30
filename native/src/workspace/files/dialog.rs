use super::*;

impl Files {
    pub(in crate::workspace) fn has_dialog(&self) -> bool {
        self.confirm_batch
            || self.bin.pending.is_some()
            || self.review
            || self.archive.is_some()
            || self.draft.is_some()
    }
}
pub(super) fn footer() -> Div {
    div()
        .flex()
        .flex_shrink_0()
        .items_center()
        .justify_end()
        .gap_2()
        .rounded_b_xl()
        .bg(palette::ink(0xf6f8fc))
        .border_t_1()
        .border_color(palette::ink(LINE))
        .px_5()
        .py_3()
}
impl Workspace {
    pub(super) fn cancel_button(&self, cx: &mut Context<Self>) -> Div {
        div()
            .rounded_lg()
            .border_1()
            .border_color(palette::ink(LINE))
            .bg(palette::surface())
            .child(
                action("取消", INK)
                    .on_click(cx.listener(|this, _, w, cx| this.dismiss_file_dialog(w, cx))),
            )
    }

    pub(super) fn dismiss_file_dialog(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.files.busy {
            return;
        }
        if self.files.confirm_batch {
            self.files.confirm_batch = false;
        } else if self.files.bin.pending.is_some() {
            self.files.bin.pending = None;
        } else if self.files.review {
            self.files.review = false;
            self.files.merge = Default::default();
            self.files.skip_paste.clear();
        } else if self.files.archive.is_some() {
            self.invoke(Command::CancelArchive {}, w, cx);
        } else if self.files.draft.is_some() {
            self.invoke(Command::CancelFileNames {}, w, cx);
        }
        self.error = None;
        self.file_focus.focus(w, cx);
        cx.notify();
    }
    pub(in crate::workspace) fn file_dialog(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let f = &self.files;
        let (body, width) = if self.page == Page::Editor {
            (div().child(self.editor_dialog(cx)?), 466.)
        } else if f.confirm_batch {
            (self.recycle_panel(cx), 462.)
        } else if f.review && f.merge.active() {
            (self.merge_panel(cx), 590.)
        } else if let Some(item) = &f.bin.pending {
            (self.restore_panel(item, cx), 452.)
        } else if f.review {
            (
                self.paste_panel(f.clip.as_ref()?, f.path.as_ref()?, cx),
                492.,
            )
        } else if let Some(extract) = f.archive {
            (self.archive_panel(extract, cx), 554.)
        } else if let Some(draft) = &f.draft {
            if draft.create.is_some() {
                (self.create_panel(draft, cx), 456.)
            } else {
                (self.names_panel(draft, cx), 622.)
            }
        } else {
            return None;
        };
        Some(
            div()
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .bg(gpui::rgba(0x101a343f))
                .occlude()
                .id("file-modal")
                .test_support()
                .track_focus(&self.file_dialog_focus)
                .on_key_down(cx.listener(|this, e: &KeyDownEvent, w, cx| {
                    if e.keystroke.key == "escape" {
                        if this.page == Page::Editor {
                            this.cancel_editor_close(cx)
                        } else {
                            this.dismiss_file_dialog(w, cx);
                        }
                        cx.stop_propagation();
                        w.prevent_default();
                    }
                }))
                .child(
                    div()
                        .w(px(width))
                        .max_w(relative(0.94))
                        .max_h(relative(0.95))
                        .flex()
                        .flex_col()
                        .bg(palette::surface())
                        .border_1()
                        .border_color(palette::ink(LINE))
                        .rounded_xl()
                        .shadow_lg()
                        .overflow_hidden()
                        .child(body)
                        .when_some(self.error.clone(), |d, error| {
                            d.child(
                                div()
                                    .text_sm()
                                    .px_4()
                                    .pb_3()
                                    .text_color(palette::ink(RED))
                                    .child(error),
                            )
                        }),
                )
                .into_any_element(),
        )
    }
}
