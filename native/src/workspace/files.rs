use super::*;
use assistant_protocol::FileColumn;
mod archive;
mod bin;
mod chrome;
mod clipboard;
mod dialog;
mod drives;
mod directory;
mod editor;
mod merge;
mod office;
mod open;
mod photo;
mod project_close;
use component::menu::ContextMenuExt;
mod listing;
mod tabs;
include!("files/icons.rs");
use crate::services::transfer::{self, Operation};
use crate::workspace::appearance as palette;
use crate::{panels::Panel, services::documents::Document};
use listing::FileRow;
use std::path::PathBuf;
use webview::dpi::{PhysicalPosition, PhysicalSize};

fn is_picture(path: &std::path::Path) -> bool {
    path.extension().and_then(|s| s.to_str()).is_some_and(|s| {
        matches!(
            s.to_ascii_lowercase().as_str(),
            "png" | "jpg" | "jpeg" | "webp"
        )
    })
}

#[derive(Default)]
pub(super) struct Files {
    bin: bin::Bin,
    tabs: tabs::Tabs,
    multi: bool,
    show_filters: bool,
    picks: selection::Picks,
    clip: Option<clipboard::Clip>,
    review: bool,
    merge: merge::Review,
    archive: Option<bool>,
    archiving: bool,
    archive_completed: usize,
    archive_total: usize,
    archive_failed: bool,
    archive_bytes: u64,
    archive_size: Option<u64>,
    archive_cancelled: bool,
    skip_paste: std::collections::BTreeSet<PathBuf>,
    drives: drives::Drives,
    directory: Option<directory::Picker>,
    pub(super) drive_picker: bool,
    tree: tree::Tree,
    editor_strip: gpui::ScrollHandle,
    recent_editor_tabs: Vec<u64>,
    closing_project: Option<project_close::Review>,
    scan: Option<disk::Scan>,
    office: Option<office::Preview>,
    photo: Option<photo::Preview>,
    preview_request: u64,
    path: Option<PathBuf>,
    entries: Vec<FileRow>,
    filter: assistant_protocol::FileFilter,
    column: FileColumn,
    descending: bool,
    generation: u64,
    loading: bool,
    selected: std::collections::BTreeSet<PathBuf>,
    confirm_batch: bool,
    address_input: Option<Entity<InputState>>,
    scroll: ScrollHandle,
    busy: bool,
    cancel: Arc<std::sync::atomic::AtomicBool>,
    pub(super) offset: usize,
    favorites: Vec<names::Favorite>,
    draft: Option<names::Draft>,
    // None is the virtual "This PC" location, never a filesystem path.
    history: Vec<Option<PathBuf>>,
    cursor: usize,
    places: Vec<(&'static str, PathBuf)>,
}

impl Files {
    // A timeout and a worker result may race. Only the first can finish this request.
    fn finish_loading(&mut self, generation: u64) -> bool {
        if self.generation != generation || !self.loading {
            return false;
        }
        self.loading = false;
        true
    }

    pub(super) fn browser_state(&self) -> serde_json::Value {
        serde_json::json!({"drive_picker":self.drive_picker,"loading":self.loading,"back":self.cursor>0,"forward":self.cursor+1<self.history.len(),"count":self.entries.len(),"filter":self.filter,"column":self.column,"descending":self.descending})
    }

    fn visited(&mut self, path: Option<PathBuf>, target: Option<usize>) {
        if let Some(index) = target {
            self.cursor = index;
        } else if self.path != path {
            self.history.truncate(self.cursor + 1);
            self.history.push(path.clone());
            if self.history.len() > 64 {
                self.history.remove(0);
            }
            self.cursor = self.history.len() - 1;
        }
        self.path = path;
    }
    pub(super) fn new(store: &Store) -> Self {
        let favorites = names::load(store);
        Self {
            favorites,
            places: [
                ("用户目录", dirs::home_dir()),
                ("桌面", dirs::desktop_dir()),
                ("下载", dirs::download_dir()),
                ("文档", dirs::document_dir()),
                ("图片", dirs::picture_dir()),
            ]
            .into_iter()
            .filter_map(|(name, path)| path.map(|p| (name, p)))
            .collect(),
            ..Default::default()
        }
    }
}
const MAX_FILES: usize = 6;
const PAGE_SIZE: usize = 100;
impl Workspace {
    fn matching_files(&self, cx: &App) -> Vec<&FileRow> {
        let query = self.search.read(cx).value().trim().to_lowercase();
        self.files
            .entries
            .iter()
            .filter(|row| {
                row.matches_filter(self.files.filter)
                    && (query.is_empty() || row.key.contains(&query))
            })
            .collect()
    }
    pub(super) fn visible_files(&self, cx: &App) -> serde_json::Value {
        if self.files.confirm_batch
            || self.files.bin.open
            || self.files.archive.is_some()
            || self.files.review
            || self.files.draft.is_some()
            || self.files.scan.is_some()
            || self.files.office.is_some()
            || self.files.photo.is_some()
        {
            return serde_json::json!([]);
        }
        serde_json::json!(
            self.matching_files(cx)
                .into_iter()
                .skip(self.files.offset)
                .take(PAGE_SIZE)
                .map(|row| serde_json::json!({"name":row.name,"directory":row.folder}))
                .collect::<Vec<_>>()
        )
    }
    fn transfer_file(
        &mut self,
        op: Operation,
        source: PathBuf,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(folder) = self.files.path.clone() else {
            return;
        };
        let generation = self.files.generation;
        let name = source.file_name().and_then(|s| s.to_str());
        let picker = cx.prompt_for_new_path(&folder, name);
        cx.spawn_in(w, async move |weak, cx| {
            let Ok(Ok(Some(target))) = picker.await else {
                return;
            };
            let allowed = weak
                .update(cx, |this, cx| {
                    if this.files.generation != generation || this.page != Page::Files {
                        return false;
                    }
                    if op == Operation::Move
                        && this
                            .panels
                            .iter()
                            .any(|p| p.doc.path.as_ref() == Some(&source))
                    {
                        this.error = Some("请先关闭要移动的文档".into());
                        cx.notify();
                        return false;
                    }
                    this.message = Some("正在处理文件…".into());
                    this.error = None;
                    cx.notify();
                    true
                })
                .unwrap_or(false);
            if !allowed {
                return;
            }
            let result = cx
                .background_executor()
                .spawn(async move {
                    transfer::picker::new_target(&target)?;
                    transfer::apply(op, &source, &target)
                })
                .await;
            let _ = weak.update_in(cx, |this, w, cx| {
                if this.files.generation != generation || this.page != Page::Files {
                    return;
                }
                this.message = None;
                match result {
                    Ok(()) => {
                        this.browse(folder, w, cx);
                        this.message = Some("文件操作已完成".into());
                    }
                    Err(e) => this.error = Some(e.to_string()),
                }
                cx.notify();
            });
        })
        .detach();
    }
    fn new_file(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self
            .current_panel()
            .is_some_and(|p| p.doc.grid_ext().is_some())
        {
            self.sheet_file_picker(true, w, cx);
            return;
        }
        if self.files_full() {
            self.error = Some("最多打开 6 个文件，请先关闭一个标签".into());
            cx.notify();
            return;
        }
        let dir = self
            .files
            .tree
            .default_directory(self.current_panel().and_then(|p| p.doc.path.as_ref()))
            .or_else(|| self.files.path.clone())
            .or_else(dirs::home_dir)
            .unwrap_or_else(std::env::temp_dir);
        let picker = cx.prompt_for_new_path(&dir, Some("untitled.txt"));
        cx.spawn_in(w, async move |weak, cx| {
            let Ok(Ok(Some(path))) = picker.await else {
                return;
            };
            let result = cx
                .background_executor()
                .spawn(async move {
                    transfer::picker::new_target(&path)?;
                    std::fs::File::create_new(&path)?;
                    Ok::<_, anyhow::Error>(path)
                })
                .await;
            let _ = weak.update_in(cx, |this, w, cx| match result {
                Ok(path) => {
                    if this.files.tree.reveal_file(&path) {
                        let _ = this.refresh_editor_tree(cx);
                    }
                    this.open_file(path, w, cx)
                }
                Err(e) => {
                    this.error = Some(format!("新建失败 · {e}"));
                    cx.notify();
                }
            });
        })
        .detach();
    }
    fn files_full(&self) -> bool {
        self.panels.iter().filter(|p| p.doc.path.is_some()).count() >= MAX_FILES
    }
    fn current_panel(&self) -> Option<&Panel> {
        self.panels.iter().find(|p| Some(p.id) == self.active_panel)
    }
    fn remember_editor_tab(&mut self) {
        let Some(index) = self
            .panels
            .iter()
            .position(|p| Some(p.id) == self.active_panel)
        else {
            return;
        };
        self.files.editor_strip.scroll_to_item(index);
        let panel = &self.panels[index];
        let Some(path) = &panel.doc.path else { return };
        self.files.tree.select_file(path);
        self.files
            .recent_editor_tabs
            .retain(|&id| id != panel.id && self.panels.iter().any(|p| p.id == id));
        self.files.recent_editor_tabs.push(panel.id);
    }
    pub(super) fn restore_project_tab(
        &mut self,
        root: &std::path::Path,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> anyhow::Result<()> {
        let Some(root_id) = self.files.tree.root_id(root) else {
            return Ok(());
        };
        if let Some(id) = self
            .files
            .recent_editor_tabs
            .iter()
            .rev()
            .copied()
            .find(|&id| {
                self.panels.iter().any(|p| {
                    p.id == id
                        && p.doc
                            .path
                            .as_ref()
                            .and_then(|path| self.files.tree.root_id(path))
                            == Some(root_id)
                })
            })
        {
            self.select_editor_tab(id, w, cx)?;
        }
        Ok(())
    }
    pub(super) fn hide_panel(&mut self) {
        self.files.closing_project = None;
        if let Some(p) = self
            .panels
            .iter_mut()
            .find(|p| Some(p.id) == self.active_panel)
        {
            p.confirm_reload = false;
            p.confirm = false;
            let _ = p.view.set_visible(false);
        }
    }
    pub(super) fn select_editor_tab(
        &mut self,
        id: u64,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> anyhow::Result<()> {
        anyhow::ensure!(self.editing.is_none(), "请先完成当前编辑");
        anyhow::ensure!(self.panels.iter().any(|p| p.id == id), "文档标签不存在");
        if self.active_panel != Some(id) {
            self.hide_panel();
            self.active_panel = Some(id);
        }
        if self.page != Page::Editor {
            self.navigate(Page::Editor, w, cx)
        }
        self.remember_editor_tab();
        self.focus_editor();
        self.error = None;
        cx.notify();
        Ok(())
    }
    fn focus_editor(&self) {
        if let Some(p) = self
            .current_panel()
            .filter(|p| p.mounted && !p.confirm && p.doc.path.is_some())
        {
            let _ = p.view.set_visible(true);
            let _ = p.view.focus();
        }
    }
    pub(super) fn editor_status(&self) -> serde_json::Value {
        let summary = |p: &Panel| {
            serde_json::json!({
                "id":p.id,"ready":p.mounted,"dirty":p.dirty,"saving":p.saving,
                "confirming":p.confirm,"confirm_reload":p.confirm_reload,"reloading":p.reloading,
                "reload_ok":p.reload_result,"wrap":p.wrap,"search_open":p.search,
                "line":p.cursor.0,"column":p.cursor.1,"lines":p.cursor.2,
                "drawing":p.doc.drawing,"readonly":p.doc.path.is_none()&&!p.doc.drawing,
                "root_id":p.doc.path.as_ref().and_then(|path|self.files.tree.root_id(path)),
                "encoding":p.doc.path.as_ref().map(|_|p.doc.encoding()),
                "line_ending":p.doc.path.as_ref().map(|_|p.doc.line_ending()),
            })
        };
        let mut result = self
            .current_panel()
            .map(summary)
            .unwrap_or_else(|| serde_json::json!({}));
        result["tree"] = self.files.tree.state();
        result["closing_project"] = self
            .files
            .closing_project
            .as_ref()
            .map(|review| review.root)
            .into();
        result["open"] = self.active_panel.is_some().into();
        result["tabs"] = self.panels.iter().map(summary).collect::<Vec<_>>().into();
        result
    }
    pub(crate) fn allow_close(&mut self, w: &mut Window, cx: &mut Context<Self>) -> bool {
        #[cfg(windows)]
        if self.desktop.hide_on_close() {
            return false;
        }
        #[cfg(windows)]
        if self.utility.cleanup.removing {
            self.error = Some("正在将所选文件移入回收站，请稍后关闭".into());
            cx.notify();
            return false;
        }
        if self.picker.as_ref().is_some_and(|p| p.switching) {
            return false;
        }
        if self.files.busy {
            self.error = Some("文件操作尚未结束，请等待完成或在文件管理中取消".into());
            cx.notify();
            return false;
        }
        #[cfg(windows)]
        if let Some(active) = &self.capture.active {
            active.stop();
            self.error = Some("正在结束捕获，完成后请再次关闭窗口".into());
            cx.notify();
            return false;
        }
        let pending = |p: &&Panel| p.dirty || p.saving;
        let Some(id) = self
            .current_panel()
            .filter(pending)
            .or_else(|| self.panels.iter().find(pending))
            .map(|p| p.id)
        else {
            return true;
        };
        if let Err(e) = self.select_editor_tab(id, w, cx) {
            self.error = Some(e.to_string());
            cx.notify();
        } else {
            self.confirm_editor_close(w, cx);
        }
        false
    }
    fn close_editor_tab(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let Some(index) = self
            .panels
            .iter()
            .position(|p| Some(p.id) == self.active_panel)
        else {
            return;
        };
        let p = &mut self.panels[index];
        if p.saving || p.reloading {
            return;
        }
        if p.dirty {
            self.confirm_editor_close(w, cx);
            return;
        }
        let back = p.back;
        self.hide_panel();
        self.panels.remove(index);
        self.active_panel = self
            .panels
            .get(index)
            .or_else(|| self.panels.last())
            .map(|p| p.id);
        if self.active_panel.is_none() && !self.files.tree.available() {
            self.navigate(back, w, cx)
        } else {
            self.remember_editor_tab();
            self.focus_editor();
        }
        cx.notify();
    }
    pub(super) fn drawing(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if let Some(p) = self.panels.iter().find(|p| p.doc.drawing) {
            self.invoke(Command::SelectEditorTab { id: p.id }, w, cx);
            return;
        }
        let mut doc = Document::preview("绘画".into(), String::new());
        doc.drawing = true;
        self.show_doc(doc, w, cx);
    }
    fn choose_png(&mut self, id: u64, revision: u64, bytes: Vec<u8>, cx: &mut Context<Self>) {
        let dir = dirs::picture_dir().unwrap_or_else(std::env::temp_dir);
        let picker = cx.prompt_for_new_path(&dir, Some("drawing.png"));
        cx.spawn(async move |weak, cx| {
            let result = match picker.await {
                Ok(Ok(Some(path))) => {
                    cx.background_executor()
                        .spawn(async move {
                            use std::io::Write;
                            if !path
                                .extension()
                                .is_some_and(|v| v.eq_ignore_ascii_case("png"))
                            {
                                anyhow::bail!("请使用 .png 后缀")
                            }
                            transfer::picker::new_target(&path)?;
                            let mut temp = tempfile::NamedTempFile::new_in(
                                path.parent().ok_or_else(|| anyhow::anyhow!("目录无效"))?,
                            )?;
                            temp.write_all(&bytes)?;
                            temp.persist_noclobber(path)?;
                            Ok::<_, anyhow::Error>(true)
                        })
                        .await
                }
                _ => Ok(false),
            };
            let _ = weak.update(cx, |this, cx| {
                if let Some(p) = this.panels.iter_mut().find(|p| p.id == id) {
                    p.saving = false;
                    p.status = match result {
                        Ok(true) => {
                            let _ = p.exported(revision);
                            "已导出 PNG".into()
                        }
                        Ok(false) => "已取消导出".into(),
                        Err(e) => e.to_string(),
                    };
                    cx.notify()
                }
            });
        })
        .detach()
    }
    pub(in crate::workspace) fn preview(
        &mut self,
        name: String,
        text: String,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.show_doc(Document::preview(name, text), w, cx);
    }
    fn show_doc(&mut self, doc: Document, w: &mut Window, cx: &mut Context<Self>) {
        if let Some(path) = &doc.path
            && let Some(panel) = self
                .panels
                .iter()
                .find(|p| p.doc.path.as_ref() == Some(path))
        {
            self.invoke(Command::SelectEditorTab { id: panel.id }, w, cx);
            return;
        }
        if self.editing.is_some() {
            self.error = Some("请先完成当前编辑".into());
            cx.notify();
            return;
        }
        if doc.path.is_some() && self.files_full() {
            self.error = Some("最多打开 6 个文件，请先关闭一个标签".into());
            cx.notify();
            return;
        }
        let back = if self.page == Page::Editor && doc.path.is_none() {
            self.current_panel().map_or(Page::Files, |p| p.back)
        } else if self.page == Page::Editor {
            Page::Files
        } else {
            self.page
        };
        let (p, rx) = match Panel::create(doc, back, w) {
            Ok(p) => p,
            Err(e) => {
                self.error = Some(e.to_string());
                cx.notify();
                return;
            }
        };
        let id = p.id;
        self.hide_panel();
        if p.doc.path.is_none() && !p.doc.drawing {
            self.panels
                .retain(|old| old.doc.path.is_some() || old.doc.drawing);
        }
        self.panels.push(p);
        self.active_panel = Some(id);
        self.remember_editor_tab();
        self.navigate(Page::Editor, w, cx);
        cx.spawn_in(w, async move |weak, cx| {
            while let Ok(body) = rx.recv().await {
                if !weak
                    .update_in(cx, |this, w, cx| {
                        let Some(p) = this.panels.iter_mut().find(|p| p.id == id) else {
                            return false;
                        };
                        if let Err(e) = p.receive(&body) {
                            p.status = e.to_string();
                        }
                        let shortcut = p.shortcut.take();
                        if let Some((rev, data)) = p.export.take() {
                            if this.page == Page::Editor && this.active_panel == Some(id) {
                                this.choose_png(id, rev, data, cx)
                            } else {
                                p.saving = false
                            }
                        }
                        if let Some(key) = shortcut {
                            this.editor_shortcut(id, key, w, cx);
                        }
                        cx.notify();
                        true
                    })
                    .unwrap_or(false)
                {
                    break;
                }
            }
        })
        .detach();
        cx.notify();
    }
    fn choose_path(&mut self, folder: bool, w: &mut Window, cx: &mut Context<Self>) {
        let picker = cx.prompt_for_paths(PathPromptOptions {
            files: !folder,
            directories: folder,
            multiple: !folder,
            prompt: Some(
                if folder {
                    "打开文件夹"
                } else {
                    "打开文本文件（可多选）"
                }
                .into(),
            ),
        });
        cx.spawn_in(w, async move |weak, cx| {
            if let Ok(Ok(Some(paths))) = picker.await {
                let result = cx
                    .background_executor()
                    .spawn(async move {
                        transfer::picker::selection(
                            paths,
                            folder,
                            if folder { 1 } else { MAX_FILES },
                        )
                    })
                    .await;
                let _ = weak.update_in(cx, |this, w, cx| {
                    let paths = match result {
                        Ok(paths) => paths,
                        Err(e) => {
                            this.error = Some(e.to_string());
                            cx.notify();
                            return;
                        }
                    };
                    if folder {
                        if let Some(path) = paths.into_iter().next() {
                            this.browse(path, w, cx)
                        }
                    } else {
                        this.open_files(paths, w, cx);
                    }
                });
            }
        })
        .detach();
    }
    fn open_files(&mut self, paths: Vec<PathBuf>, w: &mut Window, cx: &mut Context<Self>) {
        if paths.len() > MAX_FILES {
            self.error = Some(format!("一次最多选择 {MAX_FILES} 个文件"));
            cx.notify();
            return;
        }
        let mut failures = Vec::new();
        for path in paths {
            self.error = None;
            self.open_file(path, w, cx);
            if let Some(error) = self.error.take() {
                failures.push(error)
            }
        }
        if let Some(first) = failures.first() {
            self.error = Some(format!("{} 个文件未打开 · {first}", failures.len()));
            cx.notify();
        }
    }
    pub(super) fn open_file(&mut self, path: PathBuf, w: &mut Window, cx: &mut Context<Self>) {
        self.files.preview_request += 1;
        if let Some(id) = self
            .panels
            .iter()
            .find(|p| p.doc.path.as_ref() == Some(&path))
            .map(|p| p.id)
        {
            self.invoke(Command::SelectEditorTab { id }, w, cx);
            return;
        }
        if path.extension().is_some_and(|e| {
            ["xlsx", "csv", "tsv", "xls"]
                .iter()
                .any(|ext| e.eq_ignore_ascii_case(ext))
        }) && let Ok(doc) = Document::open_grid(path.clone())
        {
            self.show_doc(doc, w, cx);
            return;
        }
        if office::supported(&path) {
            if self.page != Page::Files {
                self.navigate(Page::Files, w, cx);
            }
            self.start_office(path, 0, w, cx);
            return;
        }
        if is_picture(&path) {
            if self.page == Page::Editor {
                self.navigate(Page::Files, w, cx)
            }
            self.start_photo(path, w, cx);
            return;
        }
        match Document::open(path) {
            Ok(doc) => self.show_doc(doc, w, cx),
            Err(e) => {
                self.error = Some(e.to_string());
                cx.notify();
            }
        }
    }
    pub(super) fn browse(&mut self, path: PathBuf, w: &mut Window, cx: &mut Context<Self>) {
        self.load_folder(path, None, w, cx)
    }

    pub(super) fn file_history(
        &mut self,
        forward: bool,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> anyhow::Result<()> {
        anyhow::ensure!(
            self.page == Page::Files
                && !self.files.confirm_batch
                && !self.files.bin.open
                && !self.files.loading
                && !self.files.busy
                && self.files.archive.is_none()
                && !self.files.review
                && self.files.draft.is_none()
                && self.files.scan.is_none()
                && self.files.office.is_none()
                && self.files.photo.is_none(),
            "当前不能切换目录"
        );
        let index = self
            .files
            .cursor
            .checked_add_signed(if forward { 1 } else { -1 })
            .filter(|i| *i < self.files.history.len())
            .ok_or_else(|| anyhow::anyhow!("没有更多目录记录"))?;
        if let Some(path) = self.files.history[index].clone() {
            self.load_folder(path, Some(index), w, cx);
        } else {
            self.show_computer(Some(index), w, cx);
        }
        Ok(())
    }

    fn load_folder(
        &mut self,
        path: PathBuf,
        target: Option<usize>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.load_and_reveal(path, target, None, w, cx);
    }
    fn load_and_reveal(
        &mut self,
        path: PathBuf,
        target: Option<usize>,
        reveal: Option<PathBuf>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.files.address_input = None;
        self.files.bin = Default::default();
        self.files.archive = None;
        self.files.review = false;
        self.files.merge = Default::default();
        self.files.draft = None;
        self.files.scan = None;
        self.files.office = None;
        self.files.photo = None;
        self.files.preview_request += 1;
        if reveal.is_none() || self.page != Page::Files {
            self.navigate(Page::Files, w, cx);
        }
        self.file_focus.focus(w, cx);
        self.files.offset = 0;
        self.files.picks = Default::default();
        self.files.selected.clear();
        self.files.confirm_batch = false;
        self.files.drive_picker = false;
        self.files.generation += 1;
        let generation = self.files.generation;
        self.files.loading = true;
        let (tx, rx) = async_channel::bounded(1);
        let (column, descending) = (self.files.column, self.files.descending);
        let language = palette::language();
        let timeout = cx.spawn(async move |weak, cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_secs(30))
                .await;
            let _ = weak.update(cx, |this, cx| {
                if this.files.finish_loading(generation) {
                    this.error = Some("读取文件夹超时，请检查磁盘或网络连接后重试".into());
                    cx.notify();
                }
            });
        });
        cx.background_executor()
            .spawn(async move {
                let entries = std::panic::catch_unwind(|| {
                    std::fs::read_dir(&path).map(|dir| {
                        let mut rows = dir.flatten().map(FileRow::read).collect::<Vec<_>>();
                        listing::order(&mut rows, column, descending, language);
                        rows
                    })
                })
                .unwrap_or_else(|_| Err(std::io::Error::other("处理文件列表时发生异常")));
                let _ = tx.send((path, entries)).await;
            })
            .detach();
        cx.spawn(async move |weak, cx| {
            let result = rx.recv().await;
            drop(timeout);
            if let Ok((path, entries)) = result {
                let _ = weak.update(cx, |this, cx| {
                    if !this.files.finish_loading(generation) {
                        return;
                    }
                    match entries {
                        Ok(rows) => {
                            this.files.visited(Some(path), target);
                            this.files.entries = rows;
                            if palette::language() != language {
                                this.files.resort();
                            }
                            if let Some(path) = reveal
                                && let Some(i) = this
                                    .matching_files(cx)
                                    .iter()
                                    .position(|row| row.path == path)
                            {
                                this.files.selected.insert(path);
                                this.files.offset = i / PAGE_SIZE * PAGE_SIZE;
                                this.files.scroll.scroll_to_item(i % PAGE_SIZE);
                            }
                        }
                        Err(e) => this.error = Some(format!("无法读取文件夹 · {e}")),
                    }
                    cx.notify();
                });
            } else {
                let _ = weak.update(cx, |this, cx| {
                    if this.files.finish_loading(generation) {
                        this.error = Some("读取文件夹中断，请重试".into());
                        cx.notify();
                    }
                });
            }
        })
        .detach();
    }
    pub(super) fn files_view(&mut self, narrow: bool, scale: f32, cx: &mut Context<Self>) -> Div {
        self.ensure_drives(cx);
        if let Some(preview) = &self.files.office {
            return self.office_panel(preview, cx);
        }
        if let Some(photo) = &self.files.photo {
            return div()
                .flex()
                .flex_1()
                .min_h_0()
                .min_w_0()
                .child(self.photo_panel(photo, scale, cx));
        }
        if let Some(scan) = self.files.scan.as_ref() {
            return self.scan_view(scan, cx);
        }
        let mut places = div()
            .id("places")
            .bg(palette::ink(0xeef1f8))
            .px_2()
            .py_2()
            .flex_shrink_0()
            .w_full()
            .flex()
            .items_center()
            .overflow_x_scroll()
            .border_b_1()
            .border_color(palette::ink(LINE));
        for (title, items) in [
            (
                "快速访问",
                self.files
                    .places
                    .iter()
                    .map(|(name, p)| (palette::tr(name), p.clone()))
                    .collect::<Vec<_>>(),
            ),
            (
                "收藏",
                self.files
                    .favorites
                    .iter()
                    .map(|p| (p.name.as_str(), p.path.clone()))
                    .collect(),
            ),
        ] {
            if items.is_empty() {
                continue;
            }
            places = places.child(
                div()
                    .flex_shrink_0()
                    .p_2()
                    .text_xs()
                    .text_color(palette::ink(MUTED))
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(palette::tr(title))
                    .when(title == "收藏", |d| {
                        d.child(
                            action("管理", ACCENT).on_click(cx.listener(|this, _, w, cx| {
                                this.invoke(Command::ManageFolderFavorites {}, w, cx)
                            })),
                        )
                    }),
            );
            for (i, (label, path)) in items.into_iter().enumerate() {
                let active = !self.files.bin.open && self.files.path.as_ref() == Some(&path);
                let full = path.display().to_string();
                places = places.child(
                    div()
                        .id((title, i))
                        .flex_shrink_0()
                        .max_w(px(148.))
                        .flex()
                        .items_center()
                        .gap_2()
                        .p_2()
                        .rounded_lg()
                        .cursor_pointer()
                        .hover(|d| d.bg(palette::ink(TINT)))
                        .when(active, |d| {
                            d.bg(palette::ink(TINT)).text_color(palette::ink(ACCENT))
                        })
                        .tooltip(move |w, cx| {
                            component::tooltip::Tooltip::new(full.clone()).build(w, cx)
                        })
                        .child(
                            Icon::default()
                                .data(if label == palette::tr("下载") {
                                    DOWNLOAD
                                } else {
                                    FOLDER
                                })
                                .size(px(16.))
                                .text_color(palette::ink(if title == "收藏" {
                                    0xe19d22
                                } else {
                                    MUTED
                                })),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_sm()
                                .child(label.to_owned()),
                        )
                        .on_click(
                            cx.listener(move |this, _, w, cx| this.browse(path.clone(), w, cx)),
                        ),
                );
            }
        }
        let visible = self.show_places;
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .child(
                div()
                    .id("directory-tools")
                    .flex()
                    .items_center()
                    .flex_shrink_0()
                    .px_3()
                    .py_1()
                    .gap_2()
                    .overflow_x_scroll()
                    .border_b_1()
                    .border_color(palette::ink(LINE))
                    .child(
                        action(
                            if visible {
                                "收起目录"
                            } else {
                                "快速访问"
                            },
                            ACCENT,
                        )
                        .on_click(cx.listener(move |this, _, w, cx| {
                            this.invoke(Command::SetFilePlaces { visible: !visible }, w, cx)
                        })),
                    )
                    .when(cfg!(windows), |d| d.child(self.bin_link(cx)))
                    .when(visible, |d| d.child(self.folder_tabs(true, cx)))
                    .when(!visible, |d| {
                        d.child(action("＋ 新标签", ACCENT).on_click(cx.listener(
                            |this, _, w, cx| {
                                this.invoke(Command::NewFileTab {}, w, cx);
                                this.open_group = Some("files".into());
                            },
                        )))
                    }),
            )
            .when(visible, |d| d.child(places))
            .child(
                if self.files.bin.open {
                    self.bin_panel(cx)
                } else {
                    self.directory_panel(narrow, cx)
                }
                .px_4()
                .py_3(),
            )
    }

    fn directory_panel(&self, narrow: bool, cx: &mut Context<Self>) -> Div {
        let path = self.files.path.clone();
        let entries = self.matching_files(cx);
        let offset = self.files.offset;
        let total = entries.len();
        let label = if self.files.loading {
            "正在读取…".to_owned()
        } else {
            format!("{total} 项")
        };
        let panel = div()
            .min_w_0()
            .flex_1()
            .flex()
            .flex_col()
            .min_h_0()
            .gap_2()
            .capture_key_down(cx.listener(|this, event: &KeyDownEvent, w, cx| {
                let k = &event.keystroke;
                if this.ready_for_names().is_err() {
                    return;
                }
                if k.key == "f5"
                    && this.files.path.is_none()
                    && !k.modifiers.control
                    && !k.modifiers.alt
                    && !k.modifiers.shift
                {
                    this.invoke(Command::RefreshFileDrives {}, w, cx);
                } else if k.key == "escape" && this.files.address_input.is_some() {
                    this.files.address_input = None;
                    this.file_focus.focus(w, cx);
                    this.error = None;
                    cx.notify();
                } else if k.key == "escape"
                    && this.files.path.is_none()
                    && !this.search.read(cx).value().is_empty()
                {
                    this.search.update(cx, |s, cx| s.set_value("", w, cx));
                    this.file_focus.focus(w, cx);
                    cx.notify();
                } else if k.modifiers.control && !k.modifiers.alt && k.key == "l" {
                    this.edit_address(w, cx);
                } else if k.modifiers.control && !k.modifiers.alt && k.key == "f" {
                    this.files.address_input = None;
                    this.search.update(cx, |s, cx| s.focus(w, cx));
                    w.dispatch_action(Box::new(component::input::SelectAll), cx);
                    cx.notify();
                } else {
                    return;
                }
                cx.stop_propagation();
                w.prevent_default();
            }))
            .child(self.address(cx))
            .when(self.files.drive_picker && path.is_some(), |d| {
                d.child(self.drive_choices(cx))
            })
            .child(self.file_tools(narrow, cx))
            .when_some(self.message.clone(), |d, msg| {
                d.child(div().text_sm().text_color(palette::ink(ACCENT)).child(msg))
            });
        if path.is_none() && !self.files.loading {
            return panel.child(self.computer(cx));
        }
        panel
            .when(
                path.is_some()
                    && (self.files.show_filters
                        || self.files.filter != assistant_protocol::FileFilter::All),
                |d| d.child(self.file_filter_bar(cx)),
            )
            .when(path.is_some() && total == 0 && !self.files.loading, |d| {
                d.child(
                    div()
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap_3()
                        .mt_12()
                        .child(
                            Icon::new(Glyph::FolderCode)
                                .size(px(36.))
                                .text_color(palette::ink(ACCENT)),
                        )
                        .child(palette::tr(if self.files.path.is_none() {
                            "打开文件夹"
                        } else if self.files.entries.is_empty()
                            && self.search.read(cx).value().is_empty()
                        {
                            "此文件夹为空"
                        } else {
                            "未找到匹配的文件"
                        })),
                )
            })
            .when(total > PAGE_SIZE, |d| d.child(self.file_pages(total, cx)))
            .when(total > 0, |d| {
                d.child(self.file_columns(total.saturating_sub(offset).min(PAGE_SIZE), narrow, cx))
            })
            .child(
                div()
                    .relative()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .child(
                        div()
                            .id("file-list")
                            .border_1()
                            .rounded_lg()
                            .border_color(palette::ink(LINE))
                            .test_support()
                            .track_scroll(&self.files.scroll)
                            .track_focus(&self.file_focus)
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, e: &MouseDownEvent, w, cx| {
                                    this.start_marquee(e, w, cx)
                                }),
                            )
                            .on_mouse_move(cx.listener(|this, e: &MouseMoveEvent, _, cx| {
                                this.move_marquee(e, cx)
                            }))
                            .on_mouse_up(
                                MouseButton::Left,
                                cx.listener(|this, _, _, cx| this.finish_marquee(cx)),
                            )
                            .on_mouse_up_out(
                                MouseButton::Left,
                                cx.listener(|this, _, _, cx| this.finish_marquee(cx)),
                            )
                            .on_click(cx.listener(|this, e: &ClickEvent, _, cx| {
                                if !this.files.picks.suppress
                                    && !e.modifiers().control
                                    && this.ready_for_names().is_ok()
                                {
                                    this.files.clear_selection();
                                    cx.notify();
                                }
                            }))
                            .on_key_down(
                                cx.listener(|this, e: &KeyDownEvent, w, cx| {
                                    this.file_key(e, w, cx)
                                }),
                            )
                            .flex_1()
                            .min_h_0()
                            .overflow_y_scroll()
                            .children(
                                entries
                                    .into_iter()
                                    .skip(offset)
                                    .take(PAGE_SIZE)
                                    .enumerate()
                                    .map(|(i, row)| {
                                        let path = row.path.clone();
                                        let folder = row.folder;
                                        let menu = self.file_menu(path.clone(), folder, cx);
                                        div()
                                            .id(("file", i))
                                            .test_support()
                                            .when(self.files.selected.contains(&path), |d| {
                                                d.bg(palette::ink(TINT))
                                            })
                                            .flex()
                                            .items_center()
                                            .gap_2()
                                            .px_2()
                                            .py_1()
                                            .border_b_1()
                                            .border_color(palette::ink(0xe9edf6))
                                            .cursor_pointer()
                                            .hover(|d| d.bg(palette::ink(TINT)))
                                            .h(px(35.))
                                            .flex_shrink_0()
                                            .when(self.files.multi, |d| {
                                                d.child(self.pick_box(
                                                    Some(i),
                                                    self.files.selected.contains(&path),
                                                    false,
                                                    cx,
                                                ))
                                            })
                                            .child(
                                                div()
                                                    .w(px(29.))
                                                    .flex()
                                                    .items_center()
                                                    .justify_center()
                                                    .child(row.file_icon()),
                                            )
                                            .child(
                                                div()
                                                    .flex_1()
                                                    .min_w_0()
                                                    .text_sm()
                                                    .truncate()
                                                    .when(folder, |d| {
                                                        d.text_color(palette::ink(ACCENT))
                                                    })
                                                    .child(row.name.clone()),
                                            )
                                            .when(!narrow, |d| {
                                                d.child(listing::cell(row.date(), 124.))
                                                    .child(listing::cell(row.kind.clone(), 64.))
                                            })
                                            .child(listing::cell(row.size_label(), 74.))
                                            .on_click(cx.listener(
                                                move |this, event: &ClickEvent, w, cx| {
                                                    cx.stop_propagation();
                                                    if this.files.picks.suppress
                                                        || this.ready_for_names().is_err()
                                                    {
                                                        return;
                                                    }
                                                    let m = event.modifiers();
                                                    if event.click_count() == 2
                                                        && !m.shift
                                                        && !m.control
                                                    {
                                                        this.open_entry(path.clone(), folder, w, cx)
                                                    } else {
                                                        this.click_file(
                                                            i, m.control, m.shift, w, cx,
                                                        );
                                                    }
                                                },
                                            ))
                                            .context_menu(menu)
                                    }),
                            )
                            .context_menu(self.background_menu(cx)),
                    )
                    .children(self.files.marquee()),
            )
            .when(
                self.files.busy
                    || self.files.selected.len() > 1
                    || (self.files.multi && !self.files.selected.is_empty()),
                |d| d.child(self.batch_bar(cx)),
            )
            .when(path.is_some() || self.files.loading, |d| {
                d.child(
                    div()
                        .border_t_1()
                        .border_color(palette::ink(LINE))
                        .pt_2()
                        .flex()
                        .items_center()
                        .justify_between()
                        .text_xs()
                        .text_color(palette::ink(MUTED))
                        .child(label)
                        .when(self.files.clip.is_none(), |d| {
                            d.child(palette::tr("单击选择，双击打开，Ctrl 多选"))
                        })
                        .when_some(self.files.clip.as_ref(), |d, clip| {
                            d.child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(format!(
                                        "{} · {}",
                                        palette::tr(if clip.cut { "剪切" } else { "复制" }),
                                        clip.sources.len()
                                    ))
                                    .child(action("清空剪贴板", MUTED).on_click(cx.listener(
                                        |this, _, w, cx| {
                                            this.invoke(Command::ClearFileClipboard {}, w, cx)
                                        },
                                    ))),
                            )
                        }),
                )
            })
    }
    pub(super) fn editor_view(&self, narrow: bool, cx: &mut Context<Self>) -> Div {
        div()
            .flex()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .when(self.files.tree.visible, |d| d.child(self.tree_view(cx)))
            .child(self.editor_content(narrow || self.files.tree.visible, cx))
    }
    fn editor_content(&self, compact: bool, cx: &mut Context<Self>) -> Div {
        let tree = &self.files.tree;
        let directory = if !tree.available() {
            "添加目录"
        } else if tree.visible {
            "收起目录"
        } else {
            "展开目录"
        };
        let mut header = div()
            .h(px(38.))
            .px_1()
            .border_b_1()
            .border_color(palette::ink(LINE))
            .flex()
            .gap_1()
            .items_center()
            .flex_shrink_0()
            .when(self.layout.available(Page::Files), |d| {
                d.child(
                    action("返回文件", ACCENT).on_click(cx.listener(|this, _, w, cx| {
                        this.invoke(Command::Navigate { page: Page::Files }, w, cx)
                    })),
                )
            })
            .child(
                chrome::tool(directory, FOLDER, !compact, tree.visible).on_click(cx.listener(
                    |this, _, w, cx| {
                        if this.files.tree.available() {
                            this.files.tree.visible = !this.files.tree.visible;
                            cx.notify();
                        } else {
                            this.pick_tree(cx, w)
                        }
                    },
                )),
            )
            .child(
                chrome::tool("打开文件", FILE, !compact, false)
                    .on_click(cx.listener(|this, _, w, cx| this.choose_path(false, w, cx))),
            )
            .child(
                chrome::tool("新建文件", ADD, !compact, false)
                    .on_click(cx.listener(|this, _, w, cx| this.new_file(w, cx))),
            );
        let body = div().flex_1().min_w_0().flex().flex_col().min_h_0();
        let Some(p) = self.current_panel() else {
            let has_tree = self.files.tree.available();
            return body.child(header).child(
                div()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap_3()
                    .child(
                        Icon::default()
                            .data(FOLDER)
                            .size(px(34.))
                            .text_color(palette::ink(ACCENT)),
                    )
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(if has_tree {
                        "选择文件开始编辑"
                    } else {
                        "打开文件或添加项目目录"
                    }))
                    .child(
                        div()
                            .text_sm()
                            .text_color(palette::ink(MUTED))
                            .child(if has_tree {
                                "在目录树中选择文件，或打开本机的其他文件。"
                            } else {
                                "可以同时添加多个项目，切换文件时会保留未保存的修改。"
                            }),
                    )
                    .child(
                        div()
                            .id("editor-start")
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(action("打开文件", ACCENT).on_click(
                                cx.listener(|this, _, w, cx| this.choose_path(false, w, cx)),
                            ))
                            .child(
                                action("添加项目文件夹", ACCENT)
                                    .on_click(cx.listener(|this, _, w, cx| this.pick_tree(cx, w))),
                            ),
                    ),
            );
        };
        let confirm = p.confirm;
        let path = p
            .doc
            .path
            .as_ref()
            .map(|path| path.display().to_string())
            .unwrap_or_else(|| p.doc.name.clone());
        header = header
            .child(
                div()
                    .id("editor-path")
                    .flex_1()
                    .min_w_0()
                    .px_2()
                    .text_sm()
                    .text_color(palette::ink(MUTED))
                    .truncate()
                    .child(match &p.doc.path {
                        Some(file) if tree.root_id(file).is_some() => tree.label(file, false),
                        _ if compact => p.doc.name.clone(),
                        _ => path.clone(),
                    })
                    .tooltip(move |w, cx| {
                        component::tooltip::Tooltip::new(path.clone()).build(w, cx)
                    }),
            )
            .child(
                div()
                    .max_w(px(if compact { 88. } else { 180. }))
                    .truncate()
                    .id("editor-status")
                    .tooltip({
                        let message = p.status.clone();
                        move |w, cx| component::tooltip::Tooltip::new(message.clone()).build(w, cx)
                    })
                    .text_xs()
                    .text_color(palette::ink(if p.reloading {
                        ACCENT
                    } else if p.dirty || p.reload_result == Some(false) {
                        RED
                    } else {
                        MUTED
                    }))
                    .child(p.status.clone()),
            )
            .when(p.doc.path.is_some(), |d| {
                d.child(
                    chrome::tool("从磁盘重新读取", REFRESH, false, false).on_click(
                        cx.listener(|this, _, w, cx| this.invoke(Command::ReloadEditor {}, w, cx)),
                    ),
                )
                .child(
                    action("保存", ACCENT)
                        .on_click(cx.listener(|this, _, _, cx| this.save_editor(cx))),
                )
            });
        let view = p.view.clone();
        let tabs = div()
            .id("editor-tabs")
            .flex()
            .bg(palette::ink(0xf6f8fc))
            .min_w_0()
            .h(px(34.))
            .flex_shrink_0()
            .overflow_x_scroll()
            .track_scroll(&self.files.editor_strip)
            .children(self.panels.iter().map(|item| {
                let id = item.id;
                let active = id == p.id;
                let duplicate = self
                    .panels
                    .iter()
                    .any(|other| other.id != id && other.doc.name == item.doc.name);
                let title = match &item.doc.path {
                    Some(path) if duplicate => tree.label(path, true),
                    _ => item.doc.name.clone(),
                };
                let hint = item
                    .doc
                    .path
                    .as_ref()
                    .map(|p| p.display().to_string())
                    .unwrap_or_else(|| item.doc.name.clone());
                div()
                    .id(("editor-tab", id))
                    .tooltip(move |w, cx| {
                        component::tooltip::Tooltip::new(hint.clone()).build(w, cx)
                    })
                    .flex()
                    .items_center()
                    .gap_1()
                    .flex_shrink_0()
                    .text_sm()
                    .border_r_1()
                    .border_color(palette::ink(LINE))
                    .pl_3()
                    .pr_1()
                    .relative()
                    .cursor_pointer()
                    .text_color(palette::ink(if active { ACCENT } else { MUTED }))
                    .when(active, |d| {
                        d.bg(palette::surface())
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(
                                div()
                                    .absolute()
                                    .top_0()
                                    .left_0()
                                    .w_full()
                                    .h(px(2.))
                                    .bg(palette::ink(ACCENT)),
                            )
                    })
                    .when(!active, |d| d.hover(|s| s.bg(palette::ink(TINT))))
                    .when(item.dirty, |d| {
                        d.child(div().size(px(6.)).rounded_full().bg(palette::ink(RED)))
                    })
                    .when(item.doc.path.is_none() && !item.doc.drawing, |d| {
                        d.child(div().text_xs().child(palette::tr("预览")))
                    })
                    .child(
                        div()
                            .max_w(px(if duplicate { 220. } else { 155. }))
                            .truncate()
                            .child(title),
                    )
                    .child(editor::close_button("关闭标签", id).on_click(cx.listener(
                        move |this, _, w, cx| {
                            cx.stop_propagation();
                            this.close_tab_by_id(id, w, cx);
                        },
                    )))
                    .on_click(cx.listener(move |this, _, w, cx| {
                        this.invoke(Command::SelectEditorTab { id }, w, cx)
                    }))
            }));
        body.child(tabs)
            .child(header)
            .child(if confirm {
                div().flex_1().min_h_0()
            } else {
                embedded_view(view)
            })
            .when(p.cursor.0 > 0 && p.doc.grid_ext().is_none(), |d| {
                let wrap = p.wrap;
                let search = p.search;
                d.child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1()
                        .pl_1()
                        .pr_3()
                        .h(px(32.))
                        .border_t_1()
                        .border_color(palette::ink(LINE))
                        .bg(palette::ink(0xf6f8fc))
                        .flex_shrink_0()
                        .text_xs()
                        .text_color(palette::ink(MUTED))
                        .child(chrome::tool("查找替换", FIND, !compact, search).on_click(
                            cx.listener(move |this, _, w, cx| {
                                this.invoke(Command::SetEditorSearch { open: !search }, w, cx)
                            }),
                        ))
                        .child(chrome::tool("自动换行", WRAP, !compact, wrap).on_click(
                            cx.listener(move |this, _, w, cx| {
                                this.invoke(Command::SetEditorWrap { enabled: !wrap }, w, cx)
                            }),
                        ))
                        .child(div().flex_1().min_w_0())
                        .child(
                            div()
                                .id("editor-position")
                                .px_2()
                                .py_1()
                                .rounded_md()
                                .cursor_pointer()
                                .hover(|d| {
                                    d.bg(palette::ink(TINT)).text_color(palette::ink(ACCENT))
                                })
                                .tooltip(|w, cx| {
                                    component::tooltip::Tooltip::new("转到行  Ctrl+G").build(w, cx)
                                })
                                .child(if compact {
                                    format!("行 {}  列 {}", p.cursor.0, p.cursor.1)
                                } else {
                                    format!(
                                        "第 {} 行，第 {} 列  ·  共 {} 行",
                                        p.cursor.0, p.cursor.1, p.cursor.2
                                    )
                                })
                                .on_click(cx.listener(|this, _, w, cx| {
                                    this.invoke(Command::PromptEditorLine {}, w, cx)
                                })),
                        )
                        .child(div().min_w_0().truncate().child(format!(
                            "{} · {}",
                            p.doc.encoding(),
                            p.doc.line_ending()
                        ))),
                )
            })
    }
}

mod batch;
mod disk;
#[cfg(all(test, windows))]
mod integration;
mod names;
mod selection;
mod tree;

impl Workspace {
    fn file_pages(&self, total: usize, cx: &mut Context<Self>) -> Div {
        let offset = self.files.offset;
        div()
            .flex()
            .gap_2()
            .items_center()
            .when(offset > 0, |d| {
                d.child(
                    action("上一页", ACCENT).on_click(cx.listener(|this, _, _, cx| {
                        this.files.offset = this.files.offset.saturating_sub(PAGE_SIZE);
                        this.reconcile_selection(cx);
                        cx.notify();
                    })),
                )
            })
            .child(format!(
                "{} / {}",
                offset / PAGE_SIZE + 1,
                total.div_ceil(PAGE_SIZE)
            ))
            .when(offset + PAGE_SIZE < total, |d| {
                d.child(
                    action("下一页", ACCENT).on_click(cx.listener(|this, _, _, cx| {
                        this.files.offset += PAGE_SIZE;
                        this.reconcile_selection(cx);
                        cx.notify();
                    })),
                )
            })
    }
}

fn embedded_view(view: std::rc::Rc<webview::WebView>) -> Div {
    div().flex_1().min_h_0().child(
        canvas(
            |_, _, _| (),
            move |bounds, _, w, _| {
                let physical = |x: Pixels| (f32::from(x) * w.scale_factor()).round() as i32;
                let _ = view.set_bounds(webview::Rect {
                    position: PhysicalPosition::new(
                        physical(bounds.origin.x),
                        physical(bounds.origin.y),
                    )
                    .into(),
                    size: PhysicalSize::new(
                        physical(bounds.size.width).max(1) as u32,
                        physical(bounds.size.height).max(1) as u32,
                    )
                    .into(),
                });
                let _ = view.set_visible(true);
            },
        )
        .size_full(),
    )
}
