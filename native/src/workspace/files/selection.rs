use super::*;
use anyhow::ensure;
use std::collections::BTreeSet;

#[derive(Default)]
pub(super) struct Picks {
    anchor: Option<PathBuf>,
    cursor: Option<PathBuf>,
    drag: Option<Drag>,
    pub(super) suppress: bool,
}
struct Drag {
    start: Point<Pixels>,
    end: Point<Pixels>,
    paths: Vec<PathBuf>,
    base: BTreeSet<PathBuf>,
}
impl Files {
    fn mark(&mut self, paths: &[PathBuf], index: usize, add: bool, range: bool) {
        let Some(path) = paths.get(index) else { return };
        let anchor = self
            .picks
            .anchor
            .as_ref()
            .and_then(|p| paths.iter().position(|v| v == p));
        if !add {
            self.selected.clear();
        }
        if range && let Some(first) = anchor {
            self.selected
                .extend(paths[first.min(index)..=first.max(index)].iter().cloned());
        } else {
            if !add || !self.selected.remove(path) {
                self.selected.insert(path.clone());
            }
            self.picks.anchor = Some(path.clone());
        }
        self.picks.cursor = Some(path.clone());
    }
    pub(super) fn marquee(&self) -> Option<Div> {
        let drag = self.picks.drag.as_ref().filter(|_| self.picks.suppress)?;
        let bounds = self.scroll.bounds();
        let a = drag.start;
        let b = drag.end;
        Some(
            div()
                .absolute()
                .left(a.x.min(b.x) - bounds.left())
                .top(a.y.min(b.y) - bounds.top())
                .w((a.x - b.x).abs().max(px(1.)))
                .h((a.y - b.y).abs().max(px(1.)))
                .bg(gpui::rgba(0x5360df20))
                .border_1()
                .border_color(palette::ink(ACCENT))
                .rounded_sm(),
        )
    }
}
impl Workspace {
    fn page_paths(&self, cx: &App) -> Vec<PathBuf> {
        self.matching_files(cx)
            .into_iter()
            .skip(self.files.offset)
            .take(PAGE_SIZE)
            .map(|r| r.path.clone())
            .collect()
    }
    pub(in crate::workspace) fn reconcile_selection(&mut self, cx: &App) {
        let f = &self.files;
        if self.page != Page::Files
            || f.has_dialog()
            || f.bin.open
            || f.office.is_some()
            || f.photo.is_some()
            || f.scan.is_some()
        {
            return;
        }
        self.files.picks = Default::default();
        self.files.scroll.scroll_to_top_of_item(0);
        if self.files.selected.is_empty() {
            return;
        }
        let page = self.page_paths(cx).into_iter().collect::<BTreeSet<_>>();
        self.files.selected.retain(|p| page.contains(p));
    }
    pub(in crate::workspace) fn select_page_items(
        &mut self,
        names: Option<Vec<String>>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> anyhow::Result<()> {
        self.ready_for_names()?;
        ensure!(self.files.path.is_some(), "请先打开文件夹");
        let rows = self
            .matching_files(cx)
            .into_iter()
            .skip(self.files.offset)
            .take(PAGE_SIZE);
        let selected = if let Some(names) = names {
            let requested = names.iter().collect::<BTreeSet<_>>();
            let paths = rows
                .filter(|e| requested.contains(&e.name))
                .map(|e| e.path.clone())
                .collect::<BTreeSet<_>>();
            ensure!(
                requested.len() == names.len() && paths.len() == names.len(),
                "只能选择本页不重复的文件名"
            );
            paths
        } else {
            rows.map(|e| e.path.clone()).collect()
        };
        self.files.picks = Default::default();
        self.files.selected = selected;
        self.files.picks.anchor = self
            .files
            .selected
            .first()
            .cloned()
            .filter(|_| self.files.selected.len() == 1);
        self.files.picks.cursor = self.files.picks.anchor.clone();
        self.file_focus.focus(w, cx);
        cx.notify();
        Ok(())
    }
    pub(super) fn click_file(
        &mut self,
        index: usize,
        add: bool,
        range: bool,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.files.picks.suppress || self.ready_for_names().is_err() {
            return;
        }
        let paths = self.page_paths(cx);
        self.files.mark(&paths, index, add, range);
        self.file_focus.focus(w, cx);
        cx.notify();
    }
    pub(super) fn move_pick(&mut self, key: &str, extend: bool, cx: &mut Context<Self>) {
        let paths = self.page_paths(cx);
        if paths.is_empty() {
            return;
        }
        let f = &mut self.files;
        let current = f
            .picks
            .cursor
            .as_ref()
            .and_then(|p| paths.iter().position(|v| v == p))
            .or_else(|| paths.iter().position(|p| f.selected.contains(p)));
        let last = paths.len() - 1;
        let next = match key {
            "home" => 0,
            "end" => last,
            "up" => current.map_or(last, |i| i.saturating_sub(1)),
            _ => current.map_or(0, |i| (i + 1).min(last)),
        };
        if extend && f.picks.anchor.is_none() {
            f.picks.anchor = current.map(|i| paths[i].clone());
        }
        f.mark(&paths, next, false, extend);
        f.scroll.scroll_to_item(next);
        cx.notify();
    }
    pub(super) fn pick_box(
        &self,
        index: Option<usize>,
        checked: bool,
        partial: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let id = index.unwrap_or(PAGE_SIZE);
        div()
            .id(("file-pick", id))
            .test_support()
            .cursor_pointer()
            .w(px(20.))
            .h(px(26.))
            .flex()
            .items_center()
            .justify_center()
            .tooltip(move |w, cx| {
                component::tooltip::Tooltip::new(if index.is_none() {
                    "全选本页 · Ctrl+A"
                } else {
                    "切换选择"
                })
                .build(w, cx)
            })
            .child(
                div()
                    .size(px(15.))
                    .rounded(px(4.))
                    .border_1()
                    .flex()
                    .items_center()
                    .justify_center()
                    .border_color(palette::ink(if checked || partial {
                        ACCENT
                    } else {
                        0x9aa8c1
                    }))
                    .when(checked || partial, |d| d.bg(palette::ink(ACCENT)))
                    .when(checked, |d| {
                        d.child(
                            Icon::default()
                                .data(CHECK)
                                .size(px(13.))
                                .text_color(gpui::white()),
                        )
                    })
                    .when(partial, |d| {
                        d.child(div().w(px(8.)).h(px(2.)).bg(gpui::white()))
                    }),
            )
            .on_click(cx.listener(move |this, event: &ClickEvent, w, cx| {
                cx.stop_propagation();
                if (index.is_some() && this.files.picks.suppress) || this.ready_for_names().is_err()
                {
                    return;
                }
                if let Some(i) = index {
                    let m = event.modifiers();
                    this.click_file(i, !m.shift || m.control, m.shift, w, cx);
                } else {
                    this.invoke(
                        if checked {
                            Command::SelectFiles { names: vec![] }
                        } else {
                            Command::SelectPageFiles {}
                        },
                        w,
                        cx,
                    );
                }
            }))
    }
    pub(super) fn start_marquee(
        &mut self,
        event: &MouseDownEvent,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.ready_for_names().is_err() {
            return;
        }
        self.file_focus.focus(w, cx);
        let paths = self.page_paths(cx);
        let f = &mut self.files;
        f.picks.suppress = false;
        f.picks.drag = Some(Drag {
            paths,
            start: event.position,
            end: event.position,
            base: if event.modifiers.control {
                f.selected.clone()
            } else {
                BTreeSet::new()
            },
        });
    }
    pub(super) fn move_marquee(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        if event.pressed_button != Some(MouseButton::Left) || self.files.picks.drag.is_none() {
            return;
        }
        let f = &mut self.files;
        let drag = f.picks.drag.as_mut().unwrap();
        let b = f.scroll.bounds();
        let end = point(
            event.position.x.clamp(b.left(), b.right()),
            event.position.y.clamp(b.top(), b.bottom()),
        );
        if !f.picks.suppress
            && (end.x - drag.start.x)
                .abs()
                .max((end.y - drag.start.y).abs())
                < px(5.)
        {
            return;
        }
        f.picks.suppress = true;
        drag.end = end;
        let top = end.y.min(drag.start.y) - f.scroll.offset().y;
        let bottom = end.y.max(drag.start.y) - f.scroll.offset().y;
        let mut selection = drag.base.clone();
        let paths = &drag.paths;
        for (i, path) in paths.iter().enumerate() {
            if f.scroll
                .bounds_for_item(i)
                .is_some_and(|r| r.top() < bottom && r.bottom() > top)
            {
                selection.insert(path.clone());
            }
        }
        f.picks.anchor = paths.iter().find(|p| selection.contains(*p)).cloned();
        f.picks.cursor = paths.iter().rev().find(|p| selection.contains(*p)).cloned();
        f.selected = selection;
        cx.notify();
    }
    pub(super) fn finish_marquee(&mut self, cx: &mut Context<Self>) {
        if self.files.picks.drag.take().is_some() && self.files.picks.suppress {
            cx.notify();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Command, FileRow, PAGE_SIZE, Page, Store, Workspace};
    use gpui_kit::{
        AppContext, Keystroke, Modifiers, TestAppContext, base::Root, px, size, test::TestWindowExt,
    };
    #[gpui_kit::test]
    fn folder_double_click_recovers_after_directory_disappears(cx: &mut TestAppContext) {
        let temp = tempfile::tempdir().unwrap();
        let child = temp.path().join("测试目录");
        std::fs::create_dir(&child).unwrap();
        cx.update(gpui_kit::init);
        let mut workspace = None;
        let handle = cx.open_window(size(px(1160.), px(830.)), |w, cx| {
            let view = cx.new(|cx| Workspace::new(Store::temporary().unwrap(), w, cx));
            view.update(cx, |this, cx| this.browse(temp.path().to_owned(), w, cx));
            workspace = Some(view.clone());
            Root::new(view, w, cx)
        });
        let view = workspace.unwrap();
        cx.run_until_parked();
        std::fs::remove_dir(&child).unwrap();
        for retry in [false, true] {
            if retry {
                std::fs::create_dir(&child).unwrap();
            }
            cx.update_window(handle.into(), |_, w, cx| {
                w.render_frame(cx);
                w.double_click(("file", 0usize), cx);
            })
            .unwrap();
            cx.run_until_parked();
            cx.update_window(handle.into(), |_, w, cx| {
                w.render_frame(cx);
                let state = view.read(cx);
                assert!(!state.files.loading);
                assert_eq!(state.error.is_some(), !retry);
                let expected = if retry { child.as_path() } else { temp.path() };
                assert_eq!(state.files.path.as_deref(), Some(expected));
            })
            .unwrap();
        }
    }

    #[gpui_kit::test]
    fn file_selection_input(cx: &mut TestAppContext) {
        let temp = tempfile::tempdir().unwrap();
        for i in 0..PAGE_SIZE + 2 {
            std::fs::write(temp.path().join(format!("{i:03}.txt")), "demo").unwrap();
        }
        cx.update(gpui_kit::init);
        let mut workspace = None;
        let handle = cx.open_window(size(px(1160.), px(830.)), |w, cx| {
            let view = cx.new(|cx| Workspace::new(Store::temporary().unwrap(), w, cx));
            view.update(cx, |this, cx| {
                this.navigate(Page::Files, w, cx);
                this.files.path = Some(temp.path().to_owned());
                this.files.entries = temp
                    .path()
                    .read_dir()
                    .unwrap()
                    .flatten()
                    .map(FileRow::read)
                    .collect();
                this.files.resort();
                this.file_focus.focus(w, cx);
            });
            workspace = Some(view.clone());
            Root::new(view, w, cx)
        });
        let view = workspace.unwrap();
        cx.update_window(handle.into(), |_, w, cx| {
            w.render_frame(cx);
            w.click(("file", 0usize), cx);
            w.render_frame(cx);
            assert!(w.try_find(("file-pick", 0usize)).is_none());
            assert!(w.try_find(("file-pick", PAGE_SIZE)).is_none());
            w.click_with_modifiers(
                ("file", 2usize),
                Modifiers { control: true, ..Default::default() },
                cx,
            );
            assert_eq!(view.read(cx).selected_names(), ["000.txt", "002.txt"]);
            w.click(("file", 1usize), cx);
            assert_eq!(view.read(cx).selected_names(), ["001.txt"]);
            w.click_with_modifiers(
                ("file", 4usize),
                Modifiers {
                    shift: true,
                    ..Default::default()
                },
                cx,
            );
            assert_eq!(view.read(cx).files.selected.len(), 4);
            w.dispatch_keystroke(Keystroke::parse("shift-up").unwrap(), cx);
            assert_eq!(view.read(cx).files.selected.len(), 3);
            w.click("多选", cx);
            w.click(("file-pick", 0usize), cx);
            assert_eq!(view.read(cx).files.selected.len(), 4);
            w.click(("file", 2usize), cx);
            assert_eq!(view.read(cx).selected_names(), ["002.txt"]);
            w.click(("file-pick", PAGE_SIZE), cx);
            assert_eq!(view.read(cx).files.selected.len(), PAGE_SIZE);
            w.click(("file-pick", PAGE_SIZE), cx);
            assert!(view.read(cx).files.selected.is_empty());
            w.click("多选", cx);
            w.drag_to(("file", 1usize), ("file", 3usize), cx);
            assert_eq!(view.read(cx).files.selected.len(), 3);
            w.dispatch_keystroke(Keystroke::parse("end").unwrap(), cx);
            assert_eq!(view.read(cx).selected_names(), ["099.txt"]);
            w.dispatch_keystroke(Keystroke::parse("ctrl-a").unwrap(), cx);
            assert_eq!(view.read(cx).files.selected.len(), PAGE_SIZE);
            w.render_frame(cx);
            w.click("下一页", cx);
            assert_eq!(view.read(cx).files.offset, PAGE_SIZE);
            assert!(view.read(cx).files.selected.is_empty());
            w.click("多选", cx);
            w.click(("file-pick", PAGE_SIZE), cx);
            assert_eq!(view.read(cx).files.selected.len(), 2);
            view.update(cx, |this, cx| {
                this.dispatch(Command::Search { text: "101".into() }, w, cx)
                    .unwrap();
            });
            w.render_frame(cx);
            assert_eq!(view.read(cx).selected_names(), ["101.txt"]);
        })
        .unwrap();
    }
}
