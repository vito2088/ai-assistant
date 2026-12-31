use super::*;
use component::menu::PopupMenuItem;
use serde_json::{Value, json};

// Shared, read-only volume enumeration. It suppresses empty-media prompts and
// skips volume label and free-space queries on network drives.
include!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/src/windows/file_manager/volumes.rs"
));

#[derive(Default)]
pub(super) struct Drives {
    revision: u64,
    loading: bool,
    failed: bool,
    rows: Vec<Volume>,
}

impl Space {
    fn low(&self) -> bool {
        u128::from(self.available) * 10 < u128::from(self.total)
    }

    fn used(&self) -> f32 {
        (self.total - self.available) as f32 / self.total as f32
    }

    fn description(&self) -> String {
        palette::tr("{0} 可用，共 {1}")
            .replace("{0}", &listing::size_label(Some(self.available)))
            .replace("{1}", &listing::size_label(Some(self.total)))
    }
}

impl Volume {
    fn id(&self) -> &str {
        self.path.trim_end_matches('\\')
    }

    fn category(&self) -> &'static str {
        palette::tr(match self.kind {
            "local" => "本地磁盘",
            "removable" => "可移动磁盘",
            "network" => "网络驱动器",
            "optical" => "光盘驱动器",
            "filesystem" => "文件系统",
            _ => "驱动器",
        })
    }

    fn matches(&self, query: &str) -> bool {
        query.is_empty()
            || self.path.to_lowercase().contains(query)
            || self.category().to_lowercase().contains(query)
            || self
                .label
                .as_ref()
                .is_some_and(|label| label.to_lowercase().contains(query))
    }

    fn public_info(&self) -> Value {
        let space = self.space.as_ref();
        json!({
            "id": self.id(),
            "kind": self.kind,
            "available_bytes": space.map(|s| s.available),
            "total_bytes": space.map(|s| s.total),
            "low_space": space.is_some_and(Space::low),
        })
    }
}

impl Workspace {
    fn at_computer(&self) -> bool {
        self.files.path.is_none() && self.ready_for_names().is_ok()
    }

    fn matching_drives(&self, cx: &App) -> Vec<(usize, &Volume)> {
        let query = self.search.read(cx).value().trim().to_lowercase();
        self.files
            .drives
            .rows
            .iter()
            .enumerate()
            .filter(|(_, drive)| drive.matches(&query))
            .collect()
    }

    pub(in crate::workspace) fn file_drives(&self, cx: &App) -> Value {
        let open = self.at_computer();
        let drives = &self.files.drives;
        let rows: Vec<_> = if open {
            drives.rows.iter().map(Volume::public_info).collect()
        } else {
            vec![]
        };
        let visible_ids: Vec<_> = if open {
            self.matching_drives(cx)
                .into_iter()
                .map(|(_, drive)| drive.id())
                .collect()
        } else {
            vec![]
        };
        json!({
            "open": open,
            "loading": open && (drives.loading || drives.revision == 0),
            "failed": open && drives.failed,
            "visible_ids": visible_ids,
            "drives": rows,
        })
    }

    pub(super) fn ensure_drives(&mut self, cx: &mut Context<Self>) {
        if self.files.drives.revision == 0 && self.at_computer() {
            self.start_drive_scan(cx);
        }
    }

    pub(in crate::workspace) fn refresh_file_drives(
        &mut self,
        cx: &mut Context<Self>,
    ) -> anyhow::Result<()> {
        anyhow::ensure!(self.at_computer(), "请先打开「此电脑」");
        self.error = None;
        self.start_drive_scan(cx);
        cx.notify();
        Ok(())
    }

    // The cache belongs to the computer, not to a tab. Coalesce concurrent
    // refreshes and never change the current folder when a read finishes.
    pub(super) fn start_drive_scan(&mut self, cx: &mut Context<Self>) {
        let drives = &mut self.files.drives;
        if drives.loading {
            return;
        }
        drives.revision += 1;
        drives.loading = true;
        drives.failed = false;
        drives.rows.clear();
        cx.spawn(async move |weak, cx| {
            let result = cx.background_executor().spawn(async { list() }).await;
            let _ = weak.update(cx, |this, cx| {
                let drives = &mut this.files.drives;
                drives.loading = false;
                drives.failed = result.is_err();
                drives.rows = result.unwrap_or_default();
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn show_computer(
        &mut self,
        target: Option<usize>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.ready_for_names().is_err() {
            return;
        }
        self.files.drive_picker = false;
        self.files.visited(None, target);
        self.files.generation += 1;
        self.files.preview_request += 1;
        self.files.address_input = None;
        self.files.entries.clear();
        self.files.clear_selection();
        self.files.offset = 0;
        self.search.update(cx, |s, cx| s.set_value("", w, cx));
        self.file_focus.focus(w, cx);
        self.message = None;
        self.error = None;
        self.start_drive_scan(cx);
        cx.notify();
    }

    pub(super) fn up_directory(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let Some(path) = self.files.path.as_ref() else {
            return;
        };
        if let Some(parent) = path.parent() {
            self.browse(parent.to_owned(), w, cx);
        } else {
            self.show_computer(None, w, cx);
        }
    }

    fn open_drive(
        &mut self,
        token: (u64, u64),
        index: usize,
        new_tab: bool,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.at_computer() || token != (self.files.generation, self.files.drives.revision) {
            return;
        }
        let Some((_, drive)) = self
            .matching_drives(cx)
            .into_iter()
            .find(|(i, _)| *i == index)
        else {
            return;
        };
        let path = PathBuf::from(&drive.path);
        if new_tab && self.change_file_tab(Command::NewFileTab {}, w, cx).is_err() {
            return;
        }
        // Only real user clicks on a listed drive can browse a root.
        if self.files.history.is_empty() {
            self.files.history.push(None);
        }
        self.browse(path, w, cx);
    }

    pub(in crate::workspace) fn toggle_drive_picker(
        &mut self,
        open: bool,
        cx: &mut Context<Self>,
    ) -> anyhow::Result<()> {
        self.ready_for_names()?;
        anyhow::ensure!(self.files.path.is_some(), "请先打开文件夹");
        self.files.drive_picker = open;
        if open {
            self.start_drive_scan(cx);
        }
        cx.notify();
        Ok(())
    }

    pub(super) fn drive_choices(&self, cx: &mut Context<Self>) -> Div {
        let drives = &self.files.drives;
        let token = (self.files.generation, drives.revision);
        div()
            .flex()
            .items_center()
            .gap_1()
            .flex_wrap()
            .text_sm()
            .rounded_lg()
            .bg(palette::ink(0xf6f8fc))
            .px_2()
            .child(
                div()
                    .text_xs()
                    .text_color(palette::ink(MUTED))
                    .child(palette::tr("切换驱动器")),
            )
            .when(drives.loading, |d| d.child(palette::tr("正在读取驱动器…")))
            .when(!drives.loading && drives.rows.is_empty(), |d| {
                d.child(
                    action("请重试", ACCENT).on_click(cx.listener(|this, _, w, cx| {
                        this.invoke(Command::ToggleDrivePicker { open: true }, w, cx)
                    })),
                )
            })
            .children(drives.rows.iter().enumerate().map(|(index, drive)| {
                let path = PathBuf::from(&drive.path);
                let active = self
                    .files
                    .path
                    .as_ref()
                    .is_some_and(|p| p.starts_with(&path));
                let label = drive
                    .label
                    .as_deref()
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| drive.category());
                div()
                    .id(("switch-drive", index))
                    .test_support()
                    .flex()
                    .gap_1()
                    .items_center()
                    .px_2()
                    .py_1()
                    .rounded_md()
                    .cursor_pointer()
                    .when(active, |d| {
                        d.bg(palette::ink(TINT)).text_color(palette::ink(ACCENT))
                    })
                    .hover(|d| d.bg(palette::ink(TINT)))
                    .child(Icon::new(Glyph::HardDrive).size(px(15.)))
                    .child(format!("{} {}", drive.id(), label))
                    .on_click(cx.listener(move |this, _, w, cx| {
                        if this.files.drive_picker
                            && token == (this.files.generation, this.files.drives.revision)
                            && this.ready_for_names().is_ok()
                            && this
                                .files
                                .drives
                                .rows
                                .get(index)
                                .is_some_and(|v| std::path::Path::new(&v.path) == path)
                        {
                            this.browse(path.clone(), w, cx);
                        }
                    }))
            }))
            .child(div().flex_1())
            .child(
                action("收起", MUTED).on_click(cx.listener(|this, _, w, cx| {
                    this.invoke(Command::ToggleDrivePicker { open: false }, w, cx)
                })),
            )
    }

    pub(super) fn computer(&self, cx: &mut Context<Self>) -> Div {
        let drives = &self.files.drives;
        let token = (self.files.generation, drives.revision);
        let mut panel = div().flex().flex_col().min_h_0().flex_1().gap_3().child(
            div()
                .text_sm()
                .font_weight(FontWeight::SEMIBOLD)
                .child(palette::tr("设备和驱动器")),
        );
        let visible = self.matching_drives(cx);
        if visible.is_empty() {
            let info = if drives.loading {
                palette::tr("正在读取驱动器…").to_owned()
            } else if drives.failed {
                palette::tr("无法读取驱动器：{0}").replace("{0}", palette::tr("请重试"))
            } else if !drives.rows.is_empty() {
                palette::tr("没有符合筛选条件的驱动器").to_owned()
            } else {
                palette::tr("没有可用的驱动器").to_owned()
            };
            panel = panel.child(div().text_sm().text_color(palette::ink(MUTED)).child(info));
        }
        let cards = visible.into_iter().map(|(i, drive)| {
            let label = drive.label.as_deref().unwrap_or_else(|| drive.category());
            let full = match &drive.label {
                Some(name) => format!("{} · {} ({})", drive.category(), name, drive.id()),
                None => format!("{} ({})", drive.category(), drive.id()),
            };
            let weak = cx.weak_entity();
            div()
                .id(("drive", i))
                .test_support()
                .role(Role::Button)
                .aria_label(full.clone())
                .cursor_pointer()
                .flex()
                .items_center()
                .gap_3()
                .px_3()
                .py_2()
                .w(px(274.))
                .max_w_full()
                .h(px(90.))
                .border_1()
                .border_color(palette::ink(LINE))
                .rounded_lg()
                .hover(|d| d.bg(palette::ink(TINT)))
                .tooltip(move |w, cx| component::tooltip::Tooltip::new(full.clone()).build(w, cx))
                .child(
                    Icon::new(Glyph::HardDrive)
                        .size(px(24.))
                        .text_color(palette::ink(ACCENT)),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .text_sm()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(drive.id().to_owned())
                                .child(div().min_w_0().truncate().child(label.to_owned())),
                        )
                        .when(drive.label.is_some(), |d| {
                            d.child(
                                div()
                                    .text_xs()
                                    .text_color(palette::ink(MUTED))
                                    .child(drive.category()),
                            )
                        })
                        .when_some(drive.space.as_ref(), |d, space| {
                            d.child(
                                div()
                                    .w_full()
                                    .h(px(5.))
                                    .rounded_full()
                                    .overflow_hidden()
                                    .bg(palette::ink(LINE))
                                    .child(
                                        div().h_full().w(relative(space.used())).bg(palette::ink(
                                            if space.low() { RED } else { ACCENT },
                                        )),
                                    ),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .truncate()
                                    .text_color(palette::ink(if space.low() { RED } else { MUTED }))
                                    .child(space.description()),
                            )
                        }),
                )
                .on_click(
                    cx.listener(move |this, _, w, cx| this.open_drive(token, i, false, w, cx)),
                )
                .context_menu(move |menu, _, _| {
                    let weak = weak.clone();
                    menu.item(PopupMenuItem::new(palette::tr("在新标签中打开")).on_click(
                        move |_, w, cx| {
                            let _ =
                                weak.update(cx, |this, cx| this.open_drive(token, i, true, w, cx));
                        },
                    ))
                })
        });
        panel.child(
            div()
                .id("computer-drives")
                .track_focus(&self.file_focus)
                .on_key_down(cx.listener(|this, e: &KeyDownEvent, w, cx| this.file_key(e, w, cx)))
                .min_h_0()
                .flex_1()
                .overflow_y_scroll()
                .child(div().flex().flex_wrap().gap_3().children(cards)),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::{Space, Volume};

    #[test]
    fn capacity_threshold_and_redaction() {
        let mut volume = Volume {
            path: "C:\\".into(),
            label: Some("private".into()),
            kind: "local",
            space: None,
        };
        let state = volume.public_info();
        assert_eq!(state["id"], "C:");
        assert!(volume.matches("c:"));
        assert!(volume.matches("c:\\"));
        assert!(volume.matches("priv"));
        assert!(volume.matches(&volume.category().to_lowercase()));
        assert!(!volume.matches("d:"));
        assert!(!state.to_string().contains("private"));
        assert!(state["total_bytes"].is_null());
        assert_eq!(state["low_space"], false);
        for (available, total, expected) in [
            (0, 100, true),
            (1, 11, true),
            (10, 100, false),
            (u64::MAX, u64::MAX, false),
        ] {
            volume.space = Some(Space { available, total });
            let state = volume.public_info();
            assert_eq!(state["low_space"], expected);
            let fill = volume.space.as_ref().unwrap().used();
            assert!((0.0..=1.0).contains(&fill));
        }
    }

    #[cfg(windows)]
    #[gpui_kit::test]
    fn narrow_drive_opens_only_from_current_inventory(cx: &mut gpui_kit::TestAppContext) {
        use super::{Page, Store, Workspace};
        use gpui_kit::{
            AppContext, Focusable, Keystroke, base::Root, px, size, test::TestWindowExt,
        };

        let dir = tempfile::tempdir().unwrap();
        cx.update(gpui_kit::init);
        let mut workspace = None;
        let handle = cx.open_window(size(px(760.), px(540.)), |w, cx| {
            let view = cx.new(|cx| Workspace::new(Store::temporary().unwrap(), w, cx));
            view.update(cx, |this, cx| {
                this.navigate(Page::Files, w, cx);
                this.file_focus.focus(w, cx);
                this.files.drives.revision = 2;
                this.files.drives.rows.push(Volume {
                    path: dir.path().display().to_string(),
                    label: Some("private".into()),
                    kind: "local",
                    space: Some(Space {
                        available: 1,
                        total: 100,
                    }),
                });
            });
            workspace = Some(view.clone());
            Root::new(view, w, cx)
        });
        let view = workspace.unwrap();
        cx.update_window(handle.into(), |_, w, cx| {
            w.render_frame(cx);
            w.dispatch_keystroke(Keystroke::parse("ctrl-f").unwrap(), cx);
            assert!(view.read(cx).search.read(cx).focus_handle(cx).is_focused(w));
            view.update(cx, |this, cx| {
                let generation = this.files.generation;
                this.search
                    .update(cx, |s, cx| s.set_value("  PrIVate ", w, cx));
                let info = this.file_drives(cx);
                assert_eq!(info["visible_ids"].as_array().unwrap().len(), 1);
                assert!(!info.to_string().contains("private"));
                this.search
                    .update(cx, |s, cx| s.set_value("no matches here", w, cx));
                assert_eq!(this.file_drives(cx)["visible_ids"], serde_json::json!([]));
                this.open_drive((generation, 2), 0, true, w, cx);
                this.open_drive((generation, 1), 0, true, w, cx);
                assert!(!this.files.loading);
                assert_eq!(this.files.tabs_state()["ids"], serde_json::json!([1]));
            });
            w.render_frame(cx);
            assert!(w.try_find(("drive", 0usize)).is_none());
            w.dispatch_keystroke(Keystroke::parse("escape").unwrap(), cx);
            assert!(view.read(cx).search.read(cx).value().is_empty());
            w.render_frame(cx);
            w.click(("drive", 0usize), cx);
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(handle.into(), |_, _, cx| {
            let files = &view.read(cx).files;
            assert_eq!(files.path.as_deref(), Some(dir.path()));
            assert_eq!(files.history, [None, files.path.clone()]);
        })
        .unwrap();
    }
}

impl Drives {
    pub(super) fn paths(&self) -> impl Iterator<Item = PathBuf> + '_ {
        self.rows.iter().map(|volume| PathBuf::from(&volume.path))
    }
}
