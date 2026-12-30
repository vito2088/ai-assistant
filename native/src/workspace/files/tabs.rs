use super::*;
use anyhow::{Result, ensure};

#[derive(Default)]
struct Tab {
    id: u64,
    path: Option<PathBuf>,
    project: Option<PathBuf>,
    history: Vec<Option<PathBuf>>,
    cursor: usize,
    query: String,
    filter: assistant_protocol::FileFilter,
    column: FileColumn,
    descending: bool,
}
pub(super) struct Tabs {
    items: Vec<Tab>,
    active: u64,
    next: u64,
}
impl Default for Tabs {
    fn default() -> Self {
        Self {
            items: vec![Tab {
                id: 1,
                ..Default::default()
            }],
            active: 1,
            next: 2,
        }
    }
}
impl Files {
    pub(in crate::workspace) fn rail_tabs(
        &self,
    ) -> impl Iterator<Item = (u64, Option<&std::path::Path>, bool)> {
        self.tabs.items.iter().map(|t| {
            let active = self.tabs.active == t.id;
            (
                t.id,
                if active {
                    self.path.as_deref()
                } else {
                    t.path.as_deref()
                },
                active,
            )
        })
    }
    pub(in crate::workspace) fn project_for_tab(&self, id: u64) -> Option<&std::path::Path> {
        self.tabs
            .items
            .iter()
            .find(|t| t.id == id)?
            .project
            .as_deref()
    }
    pub(in crate::workspace) fn tabs_state(&self) -> serde_json::Value {
        serde_json::json!({"active":self.tabs.active,"ids":self.tabs.items.iter().map(|t|t.id).collect::<Vec<_>>()})
    }
}
impl Workspace {
    pub(in crate::workspace) fn open_project_tab(
        &mut self,
        path: PathBuf,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<()> {
        let existing = self
            .files
            .tabs
            .items
            .iter()
            .find(|tab| tab.project.as_ref() == Some(&path))
            .map(|tab| tab.id);
        if self.page != Page::Files {
            self.navigate(Page::Files, w, cx);
        }
        if let Some(id) = existing {
            self.change_file_tab(Command::SelectFileTab { id }, w, cx)?;
        } else {
            self.change_file_tab(Command::NewFileTab {}, w, cx)?;
            let tabs = &mut self.files.tabs;
            if let Some(tab) = tabs.items.iter_mut().find(|t| t.id == tabs.active) {
                tab.project = Some(path.clone());
            }
            self.browse(path, w, cx);
        }
        self.open_group = Some("workbench".into());
        Ok(())
    }
    pub(in crate::workspace) fn change_file_tab(
        &mut self,
        command: Command,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<()> {
        let f = &mut self.files;
        ensure!(
            self.page == Page::Files
                && !f.confirm_batch
                && f.bin.pending.is_none()
                && !f.loading
                && !f.busy
                && f.archive.is_none()
                && !f.review
                && f.draft.is_none()
                && f.scan.is_none()
                && f.office.is_none()
                && f.photo.is_none(),
            "请先返回文件列表并等待操作完成"
        );
        let tabs = &mut f.tabs;
        let current = tabs.items.iter().position(|t| t.id == tabs.active).unwrap();
        let target = match command {
            Command::NewFileTab {} => {
                let id = tabs.next;
                tabs.next += 1;
                tabs.items.push(Tab {
                    id,
                    ..Default::default()
                });
                id
            }
            Command::SelectFileTab { id } | Command::CloseFileTab { id } => {
                let index = tabs
                    .items
                    .iter()
                    .position(|t| t.id == id)
                    .ok_or_else(|| anyhow::anyhow!("文件夹标签不存在"))?;
                if matches!(command, Command::CloseFileTab { .. }) {
                    tabs.items.remove(index);
                    cx.notify();
                    if id != tabs.active {
                        return Ok(());
                    }
                    if tabs.items.is_empty() {
                        tabs.items.push(Tab {
                            id: tabs.next,
                            ..Default::default()
                        });
                        tabs.next += 1;
                    }
                    tabs.items[index.min(tabs.items.len() - 1)].id
                } else {
                    id
                }
            }
            _ => anyhow::bail!("无效的标签操作"),
        };
        if target == tabs.active {
            if f.bin.open {
                self.close_bin(w, cx);
            }
            return Ok(());
        }
        if !matches!(command, Command::CloseFileTab { .. }) {
            tabs.items[current] = Tab {
                id: tabs.active,
                project: tabs.items[current].project.take(),
                path: f.path.take(),
                history: std::mem::take(&mut f.history),
                cursor: f.cursor,
                query: if f.bin.open {
                    f.bin.query.clone()
                } else {
                    self.search.read(cx).value().to_string()
                },
                filter: f.filter,
                column: f.column,
                descending: f.descending,
            };
        }
        tabs.active = target;
        let tab = tabs.items.iter_mut().find(|t| t.id == target).unwrap();
        f.path = tab.path.take();
        f.history = std::mem::take(&mut tab.history);
        f.cursor = tab.cursor;
        f.filter = tab.filter;
        f.column = tab.column;
        f.descending = tab.descending;
        let query = std::mem::take(&mut tab.query);
        f.bin = Default::default();
        f.address_input = None;
        f.entries.clear();
        f.clear_selection();
        f.drive_picker = false;
        f.generation += 1;
        f.preview_request += 1;
        f.offset = 0;
        self.message = None;
        self.error = None;
        if let Some(path) = f.path.clone() {
            self.browse(path, w, cx);
        } else {
            self.file_focus.focus(w, cx);
        }
        self.search.update(cx, |s, cx| s.set_value(query, w, cx));
        cx.notify();
        Ok(())
    }
    pub(super) fn folder_tabs(&self, narrow: bool, cx: &mut Context<Self>) -> Div {
        div()
            .flex()
            .when(!narrow, |d| d.flex_col().gap_1())
            .when(narrow, |d| d.items_center().flex_shrink_0())
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .px_1()
                    .py_1()
                    .text_sm()
                    .text_color(palette::ink(MUTED))
                    .when(!narrow, |d| d.child(palette::tr("文件夹标签")))
                    .child(
                        div()
                            .id("new-folder-tab")
                            .cursor_pointer()
                            .rounded_md()
                            .bg(palette::ink(TINT))
                            .text_color(palette::ink(ACCENT))
                            .size(px(26.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child("＋")
                            .tooltip(|w, cx| {
                                component::tooltip::Tooltip::new(palette::tr("新建文件夹标签"))
                                    .build(w, cx)
                            })
                            .on_click(cx.listener(|this, _, w, cx| {
                                this.invoke(Command::NewFileTab {}, w, cx)
                            })),
                    ),
            )
            .children(self.files.tabs.items.iter().map(|t| {
                let id = t.id;
                let active = !self.files.bin.open && id == self.files.tabs.active;
                let path = if active { &self.files.path } else { &t.path };
                let label = path
                    .as_ref()
                    .map(|p| {
                        p.file_name()
                            .unwrap_or(p.as_os_str())
                            .to_string_lossy()
                            .into_owned()
                    })
                    .unwrap_or_else(|| palette::tr("此电脑").into());
                let full = path
                    .as_ref()
                    .map(|p| p.display().to_string())
                    .unwrap_or_else(|| label.clone());
                div()
                    .id(("folder-tab", id))
                    .flex()
                    .items_center()
                    .rounded_lg()
                    .h(px(34.))
                    .px_2()
                    .gap_2()
                    .cursor_pointer()
                    .when(narrow, |d| d.w(px(144.)).flex_shrink_0())
                    .when(active, |d| {
                        d.bg(palette::surface())
                            .text_color(palette::ink(ACCENT))
                            .border_1()
                            .border_color(palette::ink(LINE))
                    })
                    .when(!active, |d| d.hover(|s| s.bg(palette::ink(TINT))))
                    .tooltip(move |w, cx| {
                        component::tooltip::Tooltip::new(full.clone()).build(w, cx)
                    })
                    .child(
                        Icon::default()
                            .data(if path.is_some() { FOLDER } else { COMPUTER })
                            .size(px(16.)),
                    )
                    .child(div().flex_1().min_w_0().truncate().text_sm().child(label))
                    .child(
                        div()
                            .id(("close-tab", id))
                            .size(px(19.))
                            .rounded_md()
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_sm()
                            .text_color(palette::ink(MUTED))
                            .hover(|d| d.bg(palette::ink(TINT)))
                            .child("×")
                            .on_click(cx.listener(move |this, _, w, cx| {
                                cx.stop_propagation();
                                this.invoke(Command::CloseFileTab { id }, w, cx)
                            })),
                    )
                    .on_click(cx.listener(move |this, _, w, cx| {
                        this.invoke(Command::SelectFileTab { id }, w, cx)
                    }))
            }))
    }
}
