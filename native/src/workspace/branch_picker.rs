use super::*;
use anyhow::{Result, ensure};
use assistant_core::branch::{self, Branch, Choice};
use assistant_protocol::{ChangeKind, ChangeReview};
use branch::Edit;
mod review;
use review::Review;
use serde_json::{Value, json};
use std::path::Path;

const PAGE: usize = 6;

struct DiffView {
    index: usize,
    name: String,
    result: Option<Result<branch::Diff, ()>>,
}

fn change_matches(row: &branch::Change, kind: ChangeKind, query: &str) -> bool {
    let conflict = matches!(&row.xy, b"AA" | b"DD" | [b'U', _] | [_, b'U']);
    let untracked = row.xy == *b"??";
    let included = match kind {
        ChangeKind::All => true,
        ChangeKind::Staged => !conflict && !untracked && row.xy[0] != b'.',
        ChangeKind::Modified => !conflict && !untracked && row.xy[1] != b'.',
        ChangeKind::Untracked => untracked,
        ChangeKind::Conflicts => conflict,
    };
    included
        && (query.is_empty()
            || row.path.to_lowercase().contains(query)
            || row
                .original
                .as_ref()
                .is_some_and(|name| name.to_lowercase().contains(query)))
}

pub(super) struct Picker {
    pub(super) id: i64,
    path: String,
    loading: bool,
    fetching: bool,
    advancing: bool,
    advanced: bool,
    fetched: Option<bool>,
    summary: Option<branch::Status>,
    pub(super) switching: bool,
    head: Option<Branch>,
    rows: Vec<Choice>,
    matches: Vec<usize>,
    selected: Option<usize>,
    offset: usize,
    change_page: usize,
    change_input: Entity<InputState>,
    change_kind: ChangeKind,
    change_query: String,
    change_matches: Vec<usize>,
    diff: Option<DiffView>,
    review: Option<Review>,
    write_ok: Option<bool>,
    error: Option<String>,
}

impl Picker {
    fn change_pages(&self) -> usize {
        if self.summary.as_ref().is_some_and(|s| !s.changes.is_empty()) {
            self.change_matches.len().div_ceil(PAGE).max(1)
        } else {
            0
        }
    }
    fn update_changes(&mut self) {
        self.change_matches.clear();
        if let Some(summary) = &self.summary {
            self.change_matches.extend(
                summary
                    .changes
                    .iter()
                    .enumerate()
                    .filter(|(_, row)| change_matches(row, self.change_kind, &self.change_query))
                    .map(|(i, _)| i),
            );
        }
    }
    fn filter_changes(&mut self, text: &str, kind: ChangeKind) {
        self.change_kind = kind;
        self.change_query = text.trim().to_lowercase();
        self.update_changes();
        self.diff = None;
        self.change_page = 1;
    }
    fn filter(&mut self, query: &str) {
        let q = query.trim().to_lowercase();
        self.matches = self
            .rows
            .iter()
            .enumerate()
            .filter(|(_, b)| q.is_empty() || b.name.to_lowercase().contains(&q))
            .map(|(i, _)| i)
            .collect();
        self.diff = None;
        self.change_page = 0;
        self.offset = 0;
        self.selected = None;
    }
    fn step(&mut self, up: bool) {
        let n = self.matches.len();
        let start = self
            .selected
            .unwrap_or(if up { 0 } else { n.saturating_sub(1) });
        for delta in 1..=n {
            let pos = if up {
                (start + n - delta) % n
            } else {
                (start + delta) % n
            };
            if self.rows[self.matches[pos]].blocked.is_none() {
                self.selected = Some(pos);
                self.offset = pos / PAGE * PAGE;
                return;
            }
        }
    }
    fn target(&self) -> Option<&Choice> {
        self.selected
            .and_then(|pos| self.matches.get(pos))
            .map(|&i| &self.rows[i])
            .filter(|r| r.blocked.is_none())
    }
    fn page(&self) -> impl Iterator<Item = (usize, &Choice)> {
        self.matches
            .iter()
            .enumerate()
            .skip(self.offset)
            .take(PAGE)
            .map(|(pos, &i)| (pos, &self.rows[i]))
    }
    fn label(&self) -> &str {
        match &self.head {
            Some(Branch::Named(n)) => n,
            Some(Branch::Detached) => "分离 HEAD",
            _ => "—",
        }
    }
}

impl Workspace {
    pub(super) fn branch_filter_changed(&mut self, cx: &mut Context<Self>) {
        if let Some(p) = &mut self.picker
            && !p.switching
            && p.review.is_none()
        {
            p.filter(&self.branch_input.read(cx).value());
            cx.notify();
        }
    }
    fn branch_state(&self) -> Value {
        let Some(p) = &self.picker else {
            return json!({"open":false});
        };
        let rows=p.page().map(|(_,r)|json!({"reference":r.reference,"remote":r.remote,"disabled":r.blocked.is_some()})).collect::<Vec<_>>();
        let status = p.summary.as_ref().map(|s| {
            json!({
                "change_count": s.changes.len(),
                "change_page": p.change_page,
                "diff_index": p.diff.as_ref().map_or(0, |v| v.index),
                "diff_loading": p.diff.as_ref().is_some_and(|v| v.result.is_none()),
                "diff_failed": p.diff.as_ref().is_some_and(|v| matches!(v.result, Some(Err(_)))),
                "diff_truncated": p.diff.as_ref().is_some_and(|v| matches!(&v.result, Some(Ok(diff)) if diff.truncated)),
                "change_pages": p.change_pages(),
                "change_matches": p.change_matches.len(),
                "change_searching": !p.change_query.is_empty(),
                "change_kind": p.change_kind,
                "review": p.review.as_ref().map(|r| r.action),
                "writing": p.review.is_some() && p.switching,
                "write_ok": p.write_ok,
                "can_stage_all": p.allows_edit(Edit::StageAll),
                "can_commit": p.allows_edit(Edit::Commit),
                "can_advance": s.can_advance(),
                "upstream": s.upstream,
                "ahead": s.ahead,
                "behind": s.behind,
                "staged": s.staged,
                "modified": s.modified,
                "untracked": s.untracked,
                "conflicts": s.conflicts
            })
        });
        json!({"open":true,"status":status,"advancing":p.advancing,"advanced":p.advanced,"fetching":p.fetching,"fetch_ok":p.fetched,"id":p.id,"loading":p.loading,"switching":p.switching,"head":p.label(),"total":p.matches.len(),"pages":p.matches.len().div_ceil(PAGE),"offset":p.offset,"rows":rows,"selected":p.target().map(|b|&b.reference),"failed":p.error.is_some()})
    }
    pub(super) fn branch_command(
        &mut self,
        command: Command,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<Value> {
        use Command::*;
        if matches!(command, ProjectBranches {}) {
            return Ok(self.branch_state());
        }
        ensure!(
            matches!(self.page, Page::Workbench | Page::Favorites),
            "请先进入项目管理"
        );
        ensure!(
            !self.picker.as_ref().is_some_and(|p| p.switching),
            "正在切换分支"
        );
        ensure!(
            !self.picker.as_ref().is_some_and(|p| p.review.is_some())
                || matches!(
                    command,
                    ReviewProjectChanges {
                        action: ChangeReview::Cancel,
                        ..
                    } | CloseProjectBranches {}
                ),
            "请先取消当前确认"
        );
        match command {
            ReviewProjectChanges { action, index } => self.open_review(action, index, w, cx)?,
            OpenProjectBranches { id } => {
                ensure!(self.project_dialog.is_none(), "请先关闭项目弹窗");
                let project = self
                    .projects
                    .iter()
                    .find(|p| p.id == id)
                    .ok_or_else(|| anyhow::anyhow!("项目不存在"))?;
                let path = project.path.clone();
                ensure!(
                    !self.picker.as_ref().is_some_and(|p| p.fetching),
                    "正在获取远程更新"
                );
                let change_input =
                    cx.new(|cx| InputState::new(w, cx).placeholder("搜索文件名或路径"));
                cx.subscribe(&change_input, |this, input, event: &InputEvent, cx| {
                    if matches!(event, InputEvent::Change)
                        && let Some(p) = &mut this.picker
                        && p.review.is_none()
                        && p.change_input == input
                        && p.change_page != 0
                    {
                        let text = input.read(cx).value();
                        if p.change_query != text.trim().to_lowercase() {
                            p.filter_changes(&text, p.change_kind);
                            cx.notify();
                        }
                    }
                })
                .detach();
                self.picker = Some(Picker {
                    id,
                    path,
                    loading: true,
                    fetching: false,
                    advancing: false,
                    advanced: false,
                    fetched: None,
                    summary: None,
                    switching: false,
                    head: None,
                    rows: Vec::new(),
                    matches: Vec::new(),
                    selected: None,
                    offset: 0,
                    change_page: 0,
                    change_input,
                    change_kind: ChangeKind::All,
                    review: None,
                    write_ok: None,
                    change_query: String::new(),
                    change_matches: Vec::new(),
                    diff: None,
                    error: None,
                });
                self.branch_input.update(cx, |s, cx| {
                    s.set_value("", w, cx);
                    s.focus(w, cx);
                });
                self.load_branch_list(false, cx);
            }
            FilterProjectChanges { text, kind } => {
                ensure!(text.len() <= 512, "搜索词过长");
                let p = self
                    .picker
                    .as_mut()
                    .ok_or_else(|| anyhow::anyhow!("未打开分支列表"))?;
                ensure!(!p.loading && p.change_page > 0, "请先打开变更明细");
                p.filter_changes(&text, kind);
                p.change_input.update(cx, |s, cx| {
                    s.set_value(text, w, cx);
                    s.focus(w, cx);
                });
            }
            ProjectChangeDiff { index } => {
                self.preview_change(index, cx)?;
                if let Some(p) = &self.picker {
                    p.change_input.update(cx, |s, cx| s.focus(w, cx));
                }
            }
            ProjectChangePage { page } => {
                let p = self
                    .picker
                    .as_mut()
                    .ok_or_else(|| anyhow::anyhow!("未打开分支列表"))?;
                ensure!(!p.loading, "请等待分支加载");
                ensure!(p.summary.is_some(), "无法读取工作区状态");
                ensure!(page <= p.change_pages(), "变更页码无效");
                p.diff = None;
                p.change_page = page;
                p.selected = None;
                let input = if page == 0 {
                    &self.branch_input
                } else {
                    &p.change_input
                };
                input.update(cx, |s, cx| s.focus(w, cx));
            }
            ProjectBranchPage { page } => {
                let p = self
                    .picker
                    .as_mut()
                    .ok_or_else(|| anyhow::anyhow!("未打开分支列表"))?;
                ensure!(
                    (1..=p.matches.len().div_ceil(PAGE)).contains(&page),
                    "分支页码无效"
                );
                p.diff = None;
                p.change_page = 0;
                p.offset = (page - 1) * PAGE;
                p.selected = None;
            }
            FilterProjectBranches { text } => {
                ensure!(text.len() <= 512, "搜索词过长");
                let p = self
                    .picker
                    .as_mut()
                    .ok_or_else(|| anyhow::anyhow!("未打开分支列表"))?;
                self.branch_input
                    .update(cx, |s, cx| s.set_value(text.clone(), w, cx));
                p.filter(&text);
            }
            SelectProjectBranch { reference } => {
                ensure!(
                    !self.picker.as_ref().is_some_and(|p| p.loading),
                    "请等待分支加载"
                );
                let p = self
                    .picker
                    .as_mut()
                    .ok_or_else(|| anyhow::anyhow!("未打开分支列表"))?;
                let pos = p
                    .matches
                    .iter()
                    .position(|&i| p.rows[i].reference == reference && p.rows[i].blocked.is_none())
                    .ok_or_else(|| anyhow::anyhow!("分支不可选，请检查搜索条件和当前分支"))?;
                p.diff = None;
                p.change_page = 0;
                p.selected = Some(pos);
                p.offset = pos / PAGE * PAGE;
            }
            CloseProjectBranches {} => {
                self.picker = None;
                self.search.update(cx, |s, cx| s.focus(w, cx));
            }
            _ => anyhow::bail!("未知分支操作"),
        }
        cx.notify();
        Ok(self.branch_state())
    }
    fn preview_change(&mut self, index: usize, cx: &mut Context<Self>) -> Result<()> {
        let p = self
            .picker
            .as_mut()
            .ok_or_else(|| anyhow::anyhow!("未打开分支列表"))?;
        ensure!(!p.loading && p.change_page > 0, "请先打开变更明细");
        if index == 0 {
            p.diff = None;
            return Ok(());
        }
        ensure!(index <= PAGE, "变更序号无效");
        ensure!(
            !p.diff.as_ref().is_some_and(|v| v.result.is_none()),
            "正在读取差异"
        );
        let pos = (p.change_page - 1) * PAGE + index - 1;
        let change = p
            .summary
            .as_ref()
            .and_then(|s| s.changes.get(*p.change_matches.get(pos)?))
            .ok_or_else(|| anyhow::anyhow!("变更序号无效"))?
            .clone();
        ensure!(change.can_preview(), "此项不支持差异预览");
        p.diff = Some(DiffView {
            index,
            name: change.path.clone(),
            result: None,
        });
        let path = p.path.clone();
        self.branch_request += 1;
        let request = self.branch_request;
        cx.spawn(async move |weak, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { branch::preview(Path::new(&path), &change).map_err(|_| ()) })
                .await;
            let _ = weak.update(cx, |this, cx| {
                if this.branch_request == request
                    && let Some(view) = this.picker.as_mut().and_then(|p| p.diff.as_mut())
                {
                    view.result = Some(result);
                    cx.notify();
                }
            });
        })
        .detach();
        Ok(())
    }

    fn load_branch_list(&mut self, fetch: bool, cx: &mut Context<Self>) {
        let Some(p) = &mut self.picker else { return };
        if p.switching || p.fetching {
            return;
        }
        if fetch {
            p.advanced = false;
        }
        p.diff = None;
        let restore_page = p.change_page;
        p.change_page = 0;
        p.fetching = fetch;
        p.loading = true;
        p.error = None;
        p.selected = None;
        let id = p.id;
        let path = p.path.clone();
        self.branch_request += 1;
        let request = self.branch_request;
        cx.notify();
        cx.spawn(async move |weak, cx| {
            let (update, result, summary) = cx
                .background_executor()
                .spawn(async move {
                    let path = Path::new(&path);
                    let update = fetch.then(|| branch::fetch(path));
                    let result = branch::choices(path);
                    let summary = if result.is_ok() {
                        branch::status(path).ok()
                    } else {
                        None
                    };
                    (update, result, summary)
                })
                .await;
            let _ = weak.update(cx, |this, cx| {
                if this.branch_request != request {
                    return;
                }
                let Some(p) = &mut this.picker else { return };
                p.loading = false;
                p.fetching = false;
                p.summary = summary;
                p.update_changes();
                p.fetched = update.as_ref().map(Result::is_ok);
                p.error = update.and_then(Result::err).map(|e| e.to_string());
                p.selected = None;
                match result {
                    Ok((head, rows)) => {
                        this.branches.insert(id, Some(head.clone()));
                        p.head = Some(head);
                        p.rows = rows;
                        p.filter(&this.branch_input.read(cx).value());
                        p.change_page = restore_page.min(p.change_pages());
                    }
                    Err(e) => {
                        p.error = Some(e.to_string());
                        p.head = None;
                        p.rows.clear();
                        p.matches.clear();
                        let _ = this.refresh_branch(id, cx);
                    }
                }
                cx.notify()
            });
        })
        .detach();
    }
    fn apply_branch(&mut self, advance: bool, cx: &mut Context<Self>) {
        let Some(p) = &mut self.picker else { return };
        if p.loading || p.switching || p.change_page != 0 {
            return;
        }
        let operation = if advance {
            let Some(plan) = p.summary.clone().filter(|s| s.can_advance()) else {
                return;
            };
            Some(plan)
        } else {
            None
        };
        let reference = if advance {
            String::new()
        } else {
            let Some(b) = p.target() else { return };
            b.reference.clone()
        };
        let Some(head) = p.head.clone() else { return };
        let id = p.id;
        let path = p.path.clone();
        if !self
            .projects
            .iter()
            .any(|item| item.id == id && item.path == path)
        {
            return;
        }
        if self.panels.iter().any(|panel| {
            panel
                .doc
                .path
                .as_ref()
                .is_some_and(|file| file.starts_with(&path))
                && (panel.dirty || panel.saving || panel.reloading)
        }) {
            p.error = Some("项目中有未保存或正在处理的文件，请先完成编辑。".into());
            cx.notify();
            return;
        }
        p.switching = true;
        p.advancing = advance;
        p.advanced = false;
        p.error = None;
        cx.notify();
        cx.spawn(async move |weak, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    match operation {
                        Some(plan) => branch::advance(Path::new(&path), &head, &plan),
                        None => branch::switch(Path::new(&path), &head, &reference),
                    }
                })
                .await;
            let _ = weak.update(cx, |this, cx| {
                match result {
                    Ok(head) => {
                        this.branches.insert(id, Some(head));
                        if advance {
                            if let Some(p) = &mut this.picker {
                                p.switching = false;
                                p.advancing = false;
                                p.advanced = true;
                            }
                            this.load_branch_list(false, cx);
                        } else {
                            this.picker = None;
                        }
                        let _ = this.refresh_editor_tree(cx);
                    }
                    Err(e) => {
                        if let Some(p) = &mut this.picker {
                            p.advancing = false;
                            p.switching = false;
                            p.error = Some(e.to_string());
                        }
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
}

impl Workspace {
    pub(super) fn branch_dialog(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let p = self.picker.as_ref()?;
        if let Some(review) = &p.review {
            return Some(self.review_dialog(p, review, cx));
        }
        let id = p.id;
        let name = Path::new(&p.path)
            .file_name()
            .unwrap_or_default()
            .to_string_lossy();
        let preview = p.diff.is_some();
        let details = p.change_page > 0;
        let pages = p.matches.len().div_ceil(PAGE);
        let mut list = div().flex().flex_col().gap_1();
        if !details && (p.loading || p.matches.is_empty()) {
            let label = if p.fetching {
                "正在获取远程更新…"
            } else if p.loading {
                "正在读取分支…"
            } else if p.error.is_some() {
                "暂时无法显示分支"
            } else if p.rows.is_empty() {
                "暂无分支，请先创建首次提交"
            } else {
                "没有匹配的分支"
            };
            list = list.child(
                div()
                    .py_5()
                    .text_sm()
                    .text_color(palette::ink(MUTED))
                    .child(label),
            );
        }
        for (pos, b) in p.page().filter(|_| !p.loading && !details) {
            let active = p.selected == Some(pos);
            let enabled = b.blocked.is_none() && !p.switching;
            let reference = b.reference.clone();
            let title = b.name.clone();
            list = list.child(
                div()
                    .id(("git-ref", pos))
                    .flex()
                    .gap_2()
                    .items_center()
                    .rounded_md()
                    .px_2()
                    .h(px(34.))
                    .text_sm()
                    .tooltip(move |w, cx| {
                        component::tooltip::Tooltip::new(title.clone()).build(w, cx)
                    })
                    .when(active, |d| {
                        d.bg(palette::ink(TINT)).text_color(palette::ink(ACCENT))
                    })
                    .when(!enabled, |d| d.text_color(palette::ink(MUTED)))
                    .child(
                        div()
                            .text_xs()
                            .rounded_md()
                            .px_1()
                            .bg(palette::ink(if b.remote { 0xf1f4fa } else { TINT }))
                            .text_color(palette::ink(if b.remote { MUTED } else { ACCENT }))
                            .child(if b.remote { "远程" } else { "本地" }),
                    )
                    .child(div().flex_1().min_w_0().truncate().child(b.name.clone()))
                    .when_some(b.blocked, |d, note| d.child(div().text_xs().child(note)))
                    .when(active, |d| d.child("✓"))
                    .when(enabled, |d| {
                        d.cursor_pointer()
                            .hover(|d| d.bg(palette::ink(TINT)))
                            .on_click(cx.listener(move |this, _, w, cx| {
                                this.invoke(
                                    Command::SelectProjectBranch {
                                        reference: reference.clone(),
                                    },
                                    w,
                                    cx,
                                );
                                this.branch_input.update(cx, |s, cx| s.focus(w, cx));
                            }))
                    }),
            );
        }
        let panel = div()
            .w(px(if preview {
                760.
            } else if details {
                620.
            } else {
                504.
            }))
            .max_w(relative(0.94))
            .max_h(relative(0.95))
            .rounded_xl()
            .shadow_lg()
            .border_1()
            .border_color(palette::ink(LINE))
            .bg(palette::surface())
            .overflow_hidden()
            .flex()
            .flex_col()
            .child(
                div()
                    .id("branch-body")
                    .min_h_0()
                    .overflow_y_scroll()
                    .p_4()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .child(div().flex_1().font_weight(FontWeight::SEMIBOLD).child(
                                if preview {
                                    "文件差异"
                                } else if details {
                                    "工作区变更"
                                } else {
                                    "切换分支"
                                },
                            ))
                            .when(preview, |d| {
                                d.child(action("返回明细", ACCENT).on_click(cx.listener(
                                    |this, _, w, cx| {
                                        this.invoke(Command::ProjectChangeDiff { index: 0 }, w, cx)
                                    },
                                )))
                            })
                            .when(!preview && !p.switching && !p.loading, |d| {
                                d.when(p.head.is_some(), |d| {
                                    d.child(action("获取远程更新", ACCENT).on_click(cx.listener(
                                        |this, _, _, cx| this.load_branch_list(true, cx),
                                    )))
                                })
                                .child(
                                    action("刷新列表", ACCENT).on_click(cx.listener(
                                        move |this, _, w, cx| {
                                            this.invoke(Command::OpenProjectBranches { id }, w, cx)
                                        },
                                    )),
                                )
                            }),
                    )
                    .child(
                        div()
                            .text_sm()
                            .truncate()
                            .text_color(palette::ink(MUTED))
                            .child(format!("{name}   ·   当前分支  {}", p.label())),
                    )
                    .when_some(p.summary.as_ref().filter(|_| !preview), |d, s| {
                        let mut changes = vec![];
                        for (count, label) in [
                            (s.conflicts, "冲突"),
                            (s.staged, "已暂存"),
                            (s.modified, "未暂存"),
                            (s.untracked, "未跟踪"),
                        ] {
                            if count > 0 {
                                changes.push(format!("{label} {count}"));
                            }
                        }
                        let text = if changes.is_empty() {
                            "工作区干净".into()
                        } else {
                            changes.join("  ·  ")
                        };
                        let sync = if s.upstream.is_some() {
                            format!("领先 {}   落后 {}", s.ahead, s.behind)
                        } else {
                            "未设置上游".into()
                        };
                        d.child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .px_2()
                                .py_1()
                                .rounded_md()
                                .bg(palette::ink(0xf6f8fc))
                                .text_xs()
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .truncate()
                                        .text_color(palette::ink(if s.conflicts > 0 {
                                            RED
                                        } else {
                                            INK
                                        }))
                                        .child(text),
                                )
                                .child(div().text_color(palette::ink(MUTED)).child(sync))
                                .when(!s.changes.is_empty() && !p.loading && !p.switching, |d| {
                                    d.child(
                                        action(
                                            if details {
                                                "返回分支"
                                            } else {
                                                "查看明细"
                                            },
                                            ACCENT,
                                        )
                                        .on_click(
                                            cx.listener(move |this, _, w, cx| {
                                                this.invoke(
                                                    Command::ProjectChangePage {
                                                        page: if details { 0 } else { 1 },
                                                    },
                                                    w,
                                                    cx,
                                                );
                                            }),
                                        ),
                                    )
                                })
                                .when(
                                    !details && s.can_advance() && !p.loading && !p.switching,
                                    |d| {
                                        d.child(action("快进更新", ACCENT).on_click(cx.listener(
                                            |this, _, _, cx| this.apply_branch(true, cx),
                                        )))
                                    },
                                ),
                        )
                    })
                    .when(p.write_ok == Some(true) && !p.loading, |d| {
                        d.child(
                            div()
                                .text_xs()
                                .text_color(palette::ink(ACCENT))
                                .child("操作已完成，已刷新 Git 状态"),
                        )
                    })
                    .when(p.advanced && !p.loading, |d| {
                        d.child(
                            div()
                                .text_xs()
                                .text_color(palette::ink(ACCENT))
                                .child("快进完成，已打开的文件可按 Ctrl+R 重新读取"),
                        )
                    })
                    .when(p.fetched == Some(true) && !p.loading && !p.switching, |d| {
                        d.child(
                            div()
                                .text_xs()
                                .text_color(palette::ink(ACCENT))
                                .child("已获取远程引用，当前分支未合并"),
                        )
                    })
                    .when(!details, |d| {
                        d.child(Input::new(&self.branch_input).id("branch-search"))
                            .child(list)
                    })
                    .when_some(p.diff.as_ref(), |d, view| {
                        d.child(self.diff_panel(view, &p.change_input, cx))
                    })
                    .when_some(
                        p.summary.as_ref().filter(|_| details && !preview),
                        |d, status| d.child(self.change_list(status, p, cx)),
                    )
                    .when(!details && !p.loading && pages > 1, |d| {
                        d.child(
                            div()
                                .flex()
                                .items_center()
                                .justify_end()
                                .gap_2()
                                .text_xs()
                                .when(p.offset > 0, |d| {
                                    d.child(action("上一页", ACCENT).on_click(
                                        cx.listener(|this, _, _, cx| this.branch_page(false, cx)),
                                    ))
                                })
                                .child(format!("{} / {pages}", p.offset / PAGE + 1))
                                .when(p.offset + PAGE < p.matches.len(), |d| {
                                    d.child(action("下一页", ACCENT).on_click(
                                        cx.listener(|this, _, _, cx| this.branch_page(true, cx)),
                                    ))
                                }),
                        )
                    })
                    .when_some(p.error.clone(), |d, error| {
                        d.child(div().text_sm().text_color(palette::ink(RED)).child(error))
                    }),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .flex_shrink_0()
                    .px_4()
                    .py_3()
                    .border_t_1()
                    .border_color(palette::ink(LINE))
                    .rounded_b_xl()
                    .bg(palette::ink(0xf6f8fc))
                    .child(
                        div()
                            .flex_1()
                            .text_xs()
                            .text_color(palette::ink(MUTED))
                            .child(if preview {
                                "只读   ·   Esc 返回明细"
                            } else if details {
                                "Esc 返回分支"
                            } else if p.advancing {
                                "正在快进更新…"
                            } else if p.switching {
                                "正在切换…"
                            } else {
                                "↑ ↓ 选择   ·   Enter 切换   ·   Esc 取消"
                            }),
                    )
                    .when(details && !preview && p.allows_edit(Edit::StageAll), |d| {
                        d.child(action("暂存全部", ACCENT).on_click(cx.listener(
                            |this, _, w, cx| {
                                this.invoke(
                                    Command::ReviewProjectChanges {
                                        action: ChangeReview::StageAll,
                                        index: None,
                                    },
                                    w,
                                    cx,
                                )
                            },
                        )))
                    })
                    .when(details && !preview && p.allows_edit(Edit::Commit), |d| {
                        d.child(
                            primary("提交暂存项").on_click(cx.listener(|this, _, w, cx| {
                                this.invoke(
                                    Command::ReviewProjectChanges {
                                        action: ChangeReview::Commit,
                                        index: None,
                                    },
                                    w,
                                    cx,
                                )
                            })),
                        )
                    })
                    .when(!p.switching, |d| {
                        d.child(action(if details { "关闭" } else { "取消" }, INK).on_click(
                            cx.listener(|this, _, w, cx| {
                                this.invoke(Command::CloseProjectBranches {}, w, cx)
                            }),
                        ))
                    })
                    .when_some(p.target().filter(|_| !p.switching), |d, b| {
                        d.child(
                            primary(if b.remote {
                                "创建并跟踪"
                            } else {
                                "切换分支"
                            })
                            .on_click(cx.listener(|this, _, _, cx| this.apply_branch(false, cx))),
                        )
                    }),
            );
        Some(
            div()
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .bg(gpui::rgba(0x101a343f))
                .occlude()
                .id("branch-dialog")
                .test_support()
                .capture_key_down(cx.listener(move |this, e: &KeyDownEvent, w, cx| {
                    match e.keystroke.key.as_str() {
                        "escape" if preview => {
                            this.invoke(Command::ProjectChangeDiff { index: 0 }, w, cx)
                        }
                        "escape" if details => {
                            this.invoke(Command::ProjectChangePage { page: 0 }, w, cx)
                        }
                        "escape" => this.invoke(Command::CloseProjectBranches {}, w, cx),
                        _ if details => return,
                        "up" | "down" => {
                            if let Some(p) = &mut this.picker
                                && !p.loading
                                && !p.switching
                            {
                                p.step(e.keystroke.key == "up");
                                cx.notify()
                            }
                        }
                        "enter" => this.apply_branch(false, cx),
                        _ => return,
                    }
                    cx.stop_propagation();
                    w.prevent_default();
                }))
                .child(panel)
                .into_any_element(),
        )
    }
    fn diff_panel(
        &self,
        view: &DiffView,
        input: &Entity<InputState>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let name = view.name.clone();
        let header = div()
            .id("diff-name")
            .text_sm()
            .truncate()
            .child(name.clone())
            .tooltip(move |w, cx| component::tooltip::Tooltip::new(name.clone()).build(w, cx));
        let mut panel = div()
            .track_focus(&input.read(cx).focus_handle(cx))
            .flex()
            .flex_col()
            .gap_2()
            .min_w_0()
            .text_sm()
            .child(header);
        match &view.result {
            None => panel.child("正在读取差异…"),
            Some(Err(())) => panel.child("无法读取差异，请刷新变更列表后重试。"),
            Some(Ok(diff)) => {
                if diff.truncated {
                    panel = panel.child(
                        div()
                            .text_xs()
                            .text_color(palette::ink(MUTED))
                            .child("仅显示部分差异，每区最多 160 行或 32 KiB"),
                    );
                }
                if diff.staged.is_empty() && diff.working.is_empty() {
                    return panel.child("未发现差异，请刷新变更列表。");
                }
                let mut body = div()
                    .id(("git-diff", view.index))
                    .overflow_scroll()
                    .max_h(px(360.))
                    .min_w_0()
                    .rounded_md()
                    .bg(palette::ink(0xf6f8fc))
                    .p_2()
                    .text_xs();
                for (title, lines) in [("已暂存", &diff.staged), ("未暂存", &diff.working)] {
                    if lines.is_empty() {
                        continue;
                    }
                    body = body.child(div().py_1().font_weight(FontWeight::SEMIBOLD).child(title));
                    for line in lines {
                        let color = if line.starts_with("+++")
                            || line.starts_with("---")
                            || line.starts_with("diff --git")
                            || line.starts_with("index ")
                        {
                            MUTED
                        } else if line.starts_with('-') {
                            RED
                        } else if line.starts_with('+') || line.starts_with("@@") {
                            ACCENT
                        } else {
                            INK
                        };
                        body = body.child(
                            div()
                                .font_family("Consolas")
                                .whitespace_nowrap()
                                .text_color(palette::ink(color))
                                .child(line.clone()),
                        );
                    }
                }
                panel.child(body)
            }
        }
    }

    fn change_list(
        &self,
        status: &branch::Status,
        p: &Picker,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let pages = p.change_pages();
        let page = p.change_page;
        let start = (page - 1) * PAGE;
        let mut tabs = div().flex().flex_wrap().gap_1().items_center();
        for (kind, label) in [
            (ChangeKind::All, "全部"),
            (ChangeKind::Staged, "已暂存"),
            (ChangeKind::Modified, "未暂存"),
            (ChangeKind::Untracked, "未跟踪"),
            (ChangeKind::Conflicts, "冲突"),
        ] {
            tabs = tabs.child(
                div()
                    .id(label)
                    .px_2()
                    .py_1()
                    .rounded_md()
                    .text_xs()
                    .cursor_pointer()
                    .text_color(palette::ink(MUTED))
                    .hover(|d| d.bg(palette::ink(TINT)))
                    .when(p.change_kind == kind, |d| {
                        d.bg(palette::ink(TINT)).text_color(palette::ink(ACCENT))
                    })
                    .child(label)
                    .on_click(cx.listener(move |this, _, w, cx| {
                        if let Some(p) = &mut this.picker {
                            let text = p.change_input.read(cx).value();
                            p.filter_changes(&text, kind);
                            p.change_input.update(cx, |s, cx| s.focus(w, cx));
                            cx.notify();
                        }
                    })),
            );
        }
        let mut list = div()
            .flex()
            .flex_col()
            .gap_1()
            .text_sm()
            .child(Input::new(&p.change_input).id("git-change-search"))
            .child(tabs)
            .when(p.change_matches.is_empty(), |d| {
                d.child(
                    div()
                        .py_5()
                        .text_color(palette::ink(MUTED))
                        .child("没有符合条件的变更"),
                )
            });
        for (i, &row) in p.change_matches.iter().enumerate().skip(start).take(PAGE) {
            let change = &status.changes[row];
            let [index, tree] = change.xy;
            let (label, color) = match &change.xy {
                b"??" => ("未跟踪", MUTED),
                b"AA" | b"DD" | [b'U', _] | [_, b'U'] => ("冲突", RED),
                [b'.', _] => ("未暂存", INK),
                [_, b'.'] => ("已暂存", ACCENT),
                _ => ("暂存后修改", ACCENT),
            };
            let text = if let Some(old) = &change.original {
                format!("{old} → {}", change.path)
            } else {
                change.path.clone()
            };
            let title = text.clone();
            let mut controls = div().flex().items_center().gap_1();
            for (edit, action, text) in [
                (Edit::Stage(row), ChangeReview::Stage, "暂存"),
                (Edit::Unstage(row), ChangeReview::Unstage, "取消暂存"),
            ] {
                if p.allows_edit(edit) {
                    controls = controls.child(
                        div()
                            .id((text, i))
                            .test_support()
                            .aria_label(text)
                            .role(Role::Button)
                            .text_xs()
                            .px_1()
                            .py_1()
                            .rounded_md()
                            .text_color(palette::ink(ACCENT))
                            .cursor_pointer()
                            .hover(|d| d.bg(palette::ink(TINT)))
                            .child(text)
                            .on_click(cx.listener(move |this, _, w, cx| {
                                cx.stop_propagation();
                                this.invoke(
                                    Command::ReviewProjectChanges {
                                        action,
                                        index: Some(i - start + 1),
                                    },
                                    w,
                                    cx,
                                )
                            })),
                    );
                }
            }
            list = list.child(
                div()
                    .id(("git-change", i))
                    .h(px(34.))
                    .px_2()
                    .rounded_md()
                    .flex()
                    .items_center()
                    .gap_2()
                    .hover(|d| d.bg(palette::ink(TINT)))
                    .tooltip(move |w, cx| {
                        component::tooltip::Tooltip::new(title.clone()).build(w, cx)
                    })
                    .child(
                        div()
                            .w(px(28.))
                            .text_xs()
                            .text_color(palette::ink(color))
                            .child(format!("{}{}", index as char, tree as char)),
                    )
                    .child(div().flex_1().min_w_0().truncate().child(text))
                    .child(div().text_xs().text_color(palette::ink(color)).child(label))
                    .when(change.can_preview(), |d| {
                        d.cursor_pointer()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(palette::ink(ACCENT))
                                    .child("差异 ›"),
                            )
                            .on_click(cx.listener(move |this, _, w, cx| {
                                this.invoke(
                                    Command::ProjectChangeDiff {
                                        index: i - start + 1,
                                    },
                                    w,
                                    cx,
                                )
                            }))
                    })
                    .child(controls),
            );
        }
        list.child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .text_xs()
                .text_color(palette::ink(MUTED))
                .child(div().flex_1().child(format!(
                    "{} / {} 项",
                    p.change_matches.len(),
                    status.changes.len()
                )))
                .when(page > 1, |d| {
                    d.child(action("上一页", ACCENT).on_click(cx.listener(
                        move |this, _, w, cx| {
                            this.invoke(Command::ProjectChangePage { page: page - 1 }, w, cx)
                        },
                    )))
                })
                .when(pages > 1, |d| d.child(format!("{page} / {pages}")))
                .when(page < pages, |d| {
                    d.child(action("下一页", ACCENT).on_click(cx.listener(
                        move |this, _, w, cx| {
                            this.invoke(Command::ProjectChangePage { page: page + 1 }, w, cx)
                        },
                    )))
                }),
        )
    }

    fn branch_page(&mut self, next: bool, cx: &mut Context<Self>) {
        if let Some(p) = &mut self.picker
            && !p.switching
        {
            if next && p.offset + PAGE < p.matches.len() {
                p.offset += PAGE
            }
            if !next {
                p.offset = p.offset.saturating_sub(PAGE)
            }
            p.selected = None;
            cx.notify();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{ChangeKind, branch, change_matches};

    #[test]
    fn change_filter_uses_both_names_and_disjoint_conflict_status() {
        use ChangeKind::*;
        let mut row = branch::Change {
            xy: *b"RM",
            path: "notes/New File.txt".into(),
            original: Some("Old.txt".into()),
        };
        assert!(change_matches(&row, Staged, "old.txt"));
        assert!(change_matches(&row, Modified, "new file"));
        assert!(!change_matches(&row, Untracked, ""));
        for xy in [*b"AA", *b"DD", *b"DU", *b"UU"] {
            row.xy = xy;
            assert!(change_matches(&row, Conflicts, ""));
            assert!(!change_matches(&row, Staged, ""));
            assert!(!change_matches(&row, Modified, ""));
        }
    }
}
