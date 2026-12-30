use super::*;
use std::collections::HashSet;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
static NEXT_ROOT: AtomicU64 = AtomicU64::new(1);

use crate::workspace::appearance as palette;

#[derive(Default)]
pub(super) struct Tree {
    pub(super) visible: bool,
    rows: Vec<Node>,
    generation: u64,
    pending: Option<usize>,
    refreshing: bool,
    selected_dir: Option<PathBuf>,
    reveal: Option<PathBuf>,
}
#[derive(Clone)]
struct Node {
    root_id: u64,
    path: PathBuf,
    depth: usize,
    directory: bool,
    expanded: bool,
}
impl Tree {
    fn owner(&self, path: &Path) -> Option<&Node> {
        self.rows
            .iter()
            .filter(|r| r.depth == 0 && path.starts_with(&r.path))
            .max_by_key(|r| r.path.components().count())
    }
    pub(super) fn root_id(&self, path: &Path) -> Option<u64> {
        self.owner(path).map(|r| r.root_id)
    }
    pub(super) fn root_path(&self, id: u64) -> Option<&Path> {
        self.rows
            .iter()
            .find(|r| r.depth == 0 && r.root_id == id)
            .map(|r| r.path.as_path())
    }
    pub(super) fn label(&self, path: &Path, short: bool) -> String {
        if let Some(root) = self.owner(path) {
            let name = root
                .path
                .file_name()
                .unwrap_or(root.path.as_os_str())
                .to_string_lossy();
            if short {
                return format!(
                    "{} · {name}",
                    path.file_name().unwrap_or_default().to_string_lossy()
                );
            }
            return format!(
                "{name} / {}",
                path.strip_prefix(&root.path).unwrap_or(path).display()
            );
        }
        if short {
            let parent = path
                .parent()
                .and_then(Path::file_name)
                .unwrap_or_default()
                .to_string_lossy();
            return format!(
                "{} · {parent}",
                path.file_name().unwrap_or_default().to_string_lossy()
            );
        }
        path.display().to_string()
    }
    pub(super) fn select_file(&mut self, path: &Path) {
        self.selected_dir = self
            .owner(path)
            .and_then(|_| path.parent().map(Path::to_owned));
    }
    pub(super) fn reveal_file(&mut self, path: &Path) -> bool {
        if self.owner(path).is_none() {
            return false;
        }
        self.select_file(path);
        self.reveal = Some(path.to_owned());
        self.visible = true;
        true
    }
    pub(super) fn available(&self) -> bool {
        !self.rows.is_empty()
    }
    pub(super) fn state(&self) -> serde_json::Value {
        let roots = self
            .rows
            .iter()
            .filter(|r| r.depth == 0)
            .map(|r| serde_json::json!({"id":r.root_id,"expanded":r.expanded}))
            .collect::<Vec<_>>();
        serde_json::json!({"visible":self.visible,"loading":self.pending.is_some()||self.refreshing,"rows":self.rows.len(),"roots":roots.len(),"items":roots})
    }
    pub(super) fn default_directory(&self, current: Option<&PathBuf>) -> Option<PathBuf> {
        if let Some(dir) = &self.selected_dir
            && self.owner(dir).is_some()
        {
            return Some(dir.clone());
        }
        let mut roots = self.rows.iter().filter(|r| r.depth == 0);
        if let Some(path) = current
            && roots.clone().any(|r| path.starts_with(&r.path))
        {
            return path.parent().map(|d| d.to_owned());
        }
        roots.next().map(|r| r.path.clone())
    }
    fn remove(&mut self, id: u64) -> anyhow::Result<()> {
        let index = self
            .rows
            .iter()
            .position(|r| r.depth == 0 && r.root_id == id)
            .ok_or_else(|| anyhow::anyhow!("目录已移除或不属于当前工作区"))?;
        self.generation += 1;
        if let Some(index) = self.pending.take() {
            self.rows[index].expanded = true;
        }
        self.refreshing = false;
        self.collapse(index);
        self.rows.remove(index);
        if self
            .selected_dir
            .as_ref()
            .is_some_and(|p| self.owner(p).is_none())
        {
            self.selected_dir = None;
        }
        if self.rows.is_empty() {
            self.visible = false;
        }
        Ok(())
    }
    // Keep expansion independent when a folder is also a nested workspace root.
    fn plan(&self) -> Vec<(Node, HashSet<PathBuf>)> {
        let mut plan = Vec::new();
        for row in &self.rows {
            if row.depth == 0 {
                plan.push((row.clone(), HashSet::new()));
            }
            if row.expanded {
                plan.last_mut().unwrap().1.insert(row.path.clone());
            }
        }
        if let Some(path) = &self.reveal
            && let Some(root) = self.owner(path)
            && let Some((_, expanded)) = plan.iter_mut().find(|(r, _)| r.root_id == root.root_id)
        {
            expanded.extend(
                path.ancestors()
                    .skip(1)
                    .take_while(|p| p.starts_with(&root.path))
                    .map(Path::to_owned),
            );
        }
        plan
    }
    fn collapse(&mut self, index: usize) {
        let level = self.rows[index].depth;
        let count = self.rows[index + 1..]
            .iter()
            .take_while(|r| r.depth > level)
            .count();
        self.rows.drain(index + 1..index + 1 + count);
        self.rows[index].expanded = false;
    }
}
fn children(path: &PathBuf, depth: usize) -> std::io::Result<Vec<Node>> {
    let mut rows = Vec::new();
    for entry in std::fs::read_dir(path)? {
        let entry = entry?;
        let ty = entry.file_type()?;
        if ty.is_file() || ty.is_dir() {
            rows.push(Node {
                root_id: 0,
                path: entry.path(),
                depth,
                directory: ty.is_dir(),
                expanded: false,
            });
        }
    }
    rows.sort_by_cached_key(|r| {
        (
            !r.directory,
            r.path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_lowercase(),
        )
    });
    Ok(rows)
}
fn rebuild(plan: Vec<(Node, HashSet<PathBuf>)>) -> (Vec<Node>, Option<String>) {
    let mut rows = Vec::new();
    let mut error = None;
    for (root, expanded) in plan {
        let mut stack = vec![root];
        while let Some(mut node) = stack.pop() {
            node.expanded = false;
            if node.directory && expanded.contains(&node.path) {
                match children(&node.path, node.depth + 1) {
                    Ok(items) => {
                        node.expanded = true;
                        stack.extend(items.into_iter().rev());
                    }
                    Err(e) => {
                        error = Some(format!("无法刷新 {} · {e}", node.path.display()));
                    }
                }
            }
            rows.push(node);
        }
    }
    (rows, error)
}
impl Workspace {
    pub(in crate::workspace) fn remove_editor_root(
        &mut self,
        id: u64,
        cx: &mut Context<Self>,
    ) -> anyhow::Result<()> {
        anyhow::ensure!(self.files.closing_project.is_none(), "请先完成项目关闭确认");
        let busy = self.files.tree.refreshing || self.files.tree.pending.is_some();
        self.files.tree.remove(id)?;
        if busy && self.files.tree.available() {
            self.refresh_editor_tree(cx)?;
        }
        self.error = None;
        cx.notify();
        Ok(())
    }
    pub(in crate::workspace) fn add_editor_roots(
        &mut self,
        paths: Vec<PathBuf>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> anyhow::Result<()> {
        anyhow::ensure!(self.editing.is_none(), "请先完成当前编辑");
        let tree = &mut self.files.tree;
        let mut seen = tree
            .rows
            .iter()
            .filter(|r| r.depth == 0)
            .map(|r| r.path.clone())
            .collect::<HashSet<_>>();
        let requested = paths.iter().cloned().collect::<HashSet<_>>();
        let selected = paths.last().cloned();
        let new = paths
            .into_iter()
            .filter(|path| seen.insert(path.clone()))
            .collect::<Vec<_>>();
        anyhow::ensure!(seen.len() <= 64, "工作区最多包含 64 个目录");
        tree.selected_dir = selected;
        for root in tree
            .rows
            .iter_mut()
            .filter(|r| r.depth == 0 && requested.contains(&r.path))
        {
            root.expanded = true;
        }
        for path in new {
            tree.rows.push(Node {
                root_id: NEXT_ROOT.fetch_add(1, Ordering::Relaxed),
                path,
                depth: 0,
                directory: true,
                expanded: true,
            });
        }
        tree.visible = true;
        if self.page != Page::Editor {
            self.navigate(Page::Editor, w, cx);
        }
        self.refresh_editor_tree(cx)
    }
    pub(in crate::workspace) fn refresh_editor_tree(
        &mut self,
        cx: &mut Context<Self>,
    ) -> anyhow::Result<()> {
        let tree = &mut self.files.tree;
        anyhow::ensure!(tree.available(), "尚未打开工作区");
        tree.generation += 1;
        let generation = tree.generation;
        tree.refreshing = true;
        if let Some(index) = tree.pending.take() {
            tree.rows[index].expanded = true;
        }
        let plan = tree.plan();
        cx.notify();
        cx.spawn(async move |weak, cx| {
            let (rows, error) = cx
                .background_executor()
                .spawn(async move { rebuild(plan) })
                .await;
            let _ = weak.update(cx, |this, cx| {
                let tree = &mut this.files.tree;
                if tree.generation != generation {
                    return;
                }
                tree.rows = rows;
                tree.reveal = None;
                tree.refreshing = false;
                this.error = error;
                cx.notify();
            });
        })
        .detach();
        Ok(())
    }

    pub(in crate::workspace) fn editor_folder(
        &mut self,
        path: PathBuf,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.editor_roots(vec![path], w, cx);
    }
    pub(in crate::workspace) fn editor_roots(
        &mut self,
        paths: Vec<PathBuf>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if paths.is_empty() || paths.len() > 64 {
            self.error = Some("工作区支持 1 到 64 个目录".into());
            cx.notify();
            return;
        }
        self.navigate(Page::Editor, w, cx);
        if self.page != Page::Editor {
            return;
        }
        self.files.tree = Tree {
            visible: true,
            generation: self.files.tree.generation + 1,
            rows: paths
                .into_iter()
                .map(|path| Node {
                    root_id: NEXT_ROOT.fetch_add(1, Ordering::Relaxed),
                    path,
                    depth: 0,
                    directory: true,
                    expanded: false,
                })
                .collect(),
            pending: None,
            refreshing: false,
            ..Default::default()
        };
        self.toggle_node(0, w, cx);
    }
    fn toggle_node(&mut self, index: usize, w: &mut Window, cx: &mut Context<Self>) {
        let tree = &mut self.files.tree;
        let Some(node) = tree.rows.get(index) else {
            return;
        };
        let path = node.path.clone();
        if !node.directory {
            self.open_file(path, w, cx);
            return;
        }
        if tree.pending.is_some() || tree.refreshing {
            return;
        }
        tree.selected_dir = Some(path.clone());
        if node.expanded {
            tree.collapse(index);
            cx.notify();
            return;
        }
        let generation = tree.generation;
        let depth = node.depth + 1;
        tree.pending = Some(index);
        cx.notify();
        cx.spawn(async move |weak, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { children(&path, depth) })
                .await;
            let _ = weak.update(cx, |this, cx| {
                let tree = &mut this.files.tree;
                if generation != tree.generation {
                    return;
                }
                tree.pending = None;
                match result {
                    Ok(rows) => {
                        tree.rows[index].expanded = true;
                        tree.rows.splice(index + 1..index + 1, rows);
                        this.error = None;
                    }
                    Err(e) => this.error = Some(e.to_string()),
                }
                cx.notify();
            });
        })
        .detach();
    }
    pub(super) fn tree_view(&self, cx: &mut Context<Self>) -> Div {
        let mut side = div()
            .w(px(198.))
            .h_full()
            .min_h_0()
            .flex()
            .flex_col()
            .border_r_1()
            .border_color(palette::ink(LINE))
            .bg(palette::ink(0xf6f8fc));
        side = side.child(
            div()
                .flex()
                .items_center()
                .gap_1()
                .h(px(34.))
                .flex_shrink_0()
                .border_b_1()
                .border_color(palette::ink(LINE))
                .pl_3()
                .child(
                    div()
                        .flex_1()
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(if self.files.tree.refreshing {
                            "刷新中…"
                        } else {
                            "工作区"
                        }),
                )
                .child(
                    chrome::tool("添加项目文件夹", ADD, false, false)
                        .on_click(cx.listener(|this, _, w, cx| this.pick_tree(cx, w))),
                )
                .child(chrome::tool("刷新目录", REFRESH, false, false).on_click(
                    cx.listener(|this, _, w, cx| this.invoke(Command::RefreshEditorTree {}, w, cx)),
                )),
        );
        side.child(
            gpui::uniform_list(
                "editor-tree",
                self.files.tree.rows.len(),
                cx.processor(|this, range: std::ops::Range<usize>, _, cx| {
                    range
                        .filter_map(|index| {
                            let tree = &this.files.tree;
                            let node = tree.rows.get(index)?;
                            let prefix = if tree.pending == Some(index) {
                                "… "
                            } else if node.expanded {
                                "▾ "
                            } else if node.directory {
                                "▸ "
                            } else {
                                "   "
                            };
                            let name = node
                                .path
                                .file_name()
                                .unwrap_or(node.path.as_os_str())
                                .to_string_lossy();
                            let active = if node.depth == 0 {
                                tree.selected_dir.as_ref().and_then(|dir| tree.root_id(dir))
                                    == Some(node.root_id)
                            } else if node.directory {
                                tree.selected_dir.as_ref() == Some(&node.path)
                            } else {
                                this.current_panel().and_then(|p| p.doc.path.as_ref())
                                    == Some(&node.path)
                            };
                            let path = node.path.clone();
                            let hint = path.display().to_string();
                            Some(
                                div()
                                    .id(("tree-row", index))
                                    .w_full()
                                    .tooltip(move |w, cx| {
                                        component::tooltip::Tooltip::new(hint.clone()).build(w, cx)
                                    })
                                    .h(px(28.))
                                    .pl(px(5. + 12. * node.depth.min(8) as f32))
                                    .flex()
                                    .items_center()
                                    .text_sm()
                                    .pr_1()
                                    .gap_1()
                                    .cursor_pointer()
                                    .overflow_hidden()
                                    .when(active, |d| d.bg(palette::ink(TINT)))
                                    .hover(|d| d.bg(palette::ink(TINT)))
                                    .text_color(palette::ink(if active {
                                        ACCENT
                                    } else {
                                        INK
                                    }))
                                    .child(
                                        div()
                                            .w(px(12.))
                                            .flex_shrink_0()
                                            .whitespace_nowrap()
                                            .child(prefix.trim_end()),
                                    )
                                    .child(
                                        Icon::default()
                                            .data(if node.directory { FOLDER } else { FILE })
                                            .size(px(14.))
                                            .text_color(palette::ink(if node.directory { ACCENT } else { MUTED })),
                                    )
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .truncate()
                                            .child(name.into_owned()),
                                    )
                                    .when(node.depth == 0, |d| {
                                        let id = node.root_id;
                                        let has_tabs = this.panels.iter().any(|p| {
                                            p.doc.path.as_ref().and_then(|path| tree.root_id(path))
                                                == Some(id)
                                        });
                                        d.font_weight(FontWeight::SEMIBOLD).child(
                                            super::editor::close_button(
                                                if has_tabs {
                                                    "关闭项目"
                                                } else {
                                                    "移出工作区"
                                                },
                                                id,
                                            )
                                            .on_click(
                                                cx.listener(move |this, _, w, cx| {
                                                    cx.stop_propagation();
                                                    this.invoke(
                                                        if has_tabs {
                                                            Command::PromptCloseEditorProject { id }
                                                        } else {
                                                            Command::RemoveEditorRoot { id }
                                                        },
                                                        w,
                                                        cx,
                                                    )
                                                }),
                                            ),
                                        )
                                    })
                                    .on_click(cx.listener(move |this, _, w, cx| {
                                        if this
                                            .files
                                            .tree
                                            .rows
                                            .get(index)
                                            .is_some_and(|r| r.path == path)
                                        {
                                            this.toggle_node(index, w, cx)
                                        }
                                    })),
                            )
                        })
                        .collect::<Vec<_>>()
                }),
            )
            .flex_1()
            .min_h_0(),
        )
    }
    pub(super) fn pick_tree(&self, cx: &mut Context<Self>, w: &mut Window) {
        let picker = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: true,
            prompt: Some("添加项目文件夹".into()),
        });
        cx.spawn_in(w, async move |weak, cx| {
            if let Ok(Ok(Some(paths))) = picker.await
                && !paths.is_empty()
            {
                let result = cx
                    .background_executor()
                    .spawn(async move { transfer::picker::selection(paths, true, 64) })
                    .await;
                let _ = weak.update_in(cx, |this, w, cx| match result {
                    Ok(paths) => {
                        if let Err(e) = this.add_editor_roots(paths, w, cx) {
                            this.error = Some(e.to_string());
                            cx.notify()
                        }
                    }
                    Err(e) => {
                        this.error = Some(e.to_string());
                        cx.notify();
                    }
                });
            }
        })
        .detach()
    }
}

#[cfg(test)]
mod tests {
    use super::{Node, PathBuf, Tree};
    #[test]
    fn selected_folder_and_reveal_respect_nearest_project() {
        let tmp = tempfile::tempdir().unwrap();
        let nested = tmp.path().join("lib");
        let src = nested.join("src");
        std::fs::create_dir_all(&src).unwrap();
        let path = src.join("main.rs");
        std::fs::write(&path, "").unwrap();
        let mut tree = Tree::default();
        for (root_id, path) in [(1, tmp.path().to_owned()), (2, nested.clone())] {
            tree.rows.push(Node {
                root_id,
                path,
                depth: 0,
                directory: true,
                expanded: false,
            });
        }
        assert_eq!(tree.root_id(&path), Some(2));
        assert_eq!(tree.label(&path, true), "main.rs · lib");
        assert!(tree.reveal_file(&path));
        assert_eq!(tree.default_directory(None), Some(src));
        tree.rows = super::rebuild(tree.plan()).0;
        assert!(!tree.rows[0].expanded);
        assert!(tree.rows[1].expanded && tree.rows[2].expanded);
        assert_eq!(tree.rows[3].path, path);
        assert!(!tree.reveal_file(&tmp.path().with_extension("outside")));
    }
    #[test]
    fn refresh_nested_roots_and_remove_without_touching_disk() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("project");
        std::fs::create_dir(&path).unwrap();
        let root = |id, path| Node {
            root_id: id,
            path,
            depth: 0,
            directory: true,
            expanded: true,
        };
        let mut tree = Tree {
            visible: true,
            rows: vec![root(1, tmp.path().to_owned()), root(2, path.clone())],
            ..Default::default()
        };
        tree.rows = super::rebuild(tree.plan()).0;
        assert_eq!(tree.rows.len(), 3);
        assert!(!tree.rows[1].expanded);
        assert!(tree.rows[2].expanded);
        let file = path.join("new.md");
        std::fs::write(&file, "draft").unwrap();
        tree.rows = super::rebuild(tree.plan()).0;
        assert_eq!(tree.rows.len(), 4);
        assert_eq!(tree.rows[3].path, file);
        assert_eq!(tree.default_directory(Some(&file)), Some(path));
        assert!(tree.remove(0).is_err());
        tree.remove(1).unwrap();
        assert_eq!(tree.rows.len(), 2);
        assert_eq!(tree.rows[0].root_id, 2);
        assert!(tree.remove(1).is_err());
        tree.remove(2).unwrap();
        assert!(!tree.visible);
        assert_eq!(std::fs::read_to_string(file).unwrap(), "draft");
    }
    #[test]
    fn collapse_preserves_siblings() {
        let mut tree = Tree::default();
        for depth in [0, 1, 2, 3, 1] {
            tree.rows.push(Node {
                root_id: 0,
                path: PathBuf::new(),
                depth,
                directory: true,
                expanded: true,
            })
        }
        tree.collapse(1);
        assert_eq!(tree.rows.len(), 3);
        assert!(!tree.rows[1].expanded);
        assert!(tree.rows[2].expanded);
    }
}
