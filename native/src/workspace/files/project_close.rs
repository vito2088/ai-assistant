use super::*;
use anyhow::{Result, ensure};

#[derive(PartialEq)]
pub(super) struct Review {
    pub(super) root: u64,
    name: String,
    tabs: Vec<(u64, bool)>,
}

impl Workspace {
    fn project_review(&self, root: u64) -> Result<Review> {
        let tree = &self.files.tree;
        let path = tree
            .root_path(root)
            .ok_or_else(|| anyhow::anyhow!("项目不在工作区"))?;
        let mut tabs = vec![];
        for panel in &self.panels {
            if panel.doc.path.as_ref().and_then(|p| tree.root_id(p)) == Some(root) {
                ensure!(
                    panel.mounted && !panel.reloading && !panel.saving,
                    "项目中仍有文件正在处理"
                );
                tabs.push((panel.id, panel.dirty));
            }
        }
        ensure!(!tabs.is_empty(), "项目没有打开的文件，可直接移出工作区");
        Ok(Review {
            root,
            name: path
                .file_name()
                .unwrap_or(path.as_os_str())
                .to_string_lossy()
                .into_owned(),
            tabs,
        })
    }
    pub(in crate::workspace) fn prompt_close_editor_project(
        &mut self,
        root: u64,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<()> {
        ensure!(
            self.page == Page::Editor
                && self
                    .current_panel()
                    .is_some_and(|p| p.mounted && !p.saving && !p.reloading && !p.confirm),
            "请先打开编辑器并完成当前操作"
        );
        let review = self.project_review(root)?;
        self.files.closing_project = Some(review);
        self.confirm_editor_close(w, cx);
        Ok(())
    }
    pub(super) fn finish_project_close(&mut self, keep_tabs: bool, cx: &mut Context<Self>) {
        let Some(review) = self.files.closing_project.take() else {
            return;
        };
        if !self.current_panel().is_some_and(|p| p.confirm)
            || self.project_review(review.root).as_ref().ok() != Some(&review)
        {
            self.cancel_editor_close(cx);
            self.error = Some("项目文件状态已变化，请重新确认".into());
            cx.notify();
            return;
        }
        if let Err(e) = self.remove_editor_root(review.root, cx) {
            self.cancel_editor_close(cx);
            self.error = Some(e.to_string());
            cx.notify();
            return;
        }
        if keep_tabs {
            self.cancel_editor_close(cx);
            return;
        }
        let closing_active = review
            .tabs
            .iter()
            .any(|(id, _)| Some(*id) == self.active_panel);
        self.panels
            .retain(|p| !review.tabs.iter().any(|(id, _)| *id == p.id));
        if closing_active {
            self.active_panel = self
                .files
                .recent_editor_tabs
                .iter()
                .rev()
                .copied()
                .find(|id| self.panels.iter().any(|p| p.id == *id))
                .or_else(|| self.panels.last().map(|p| p.id));
            self.remember_editor_tab();
            self.focus_editor();
        } else {
            self.cancel_editor_close(cx);
        }
        cx.notify();
    }
    pub(super) fn project_close_dialog(
        &self,
        review: &Review,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let dirty = review.tabs.iter().filter(|(_, dirty)| *dirty).count();
        div()
            .flex()
            .flex_col()
            .child(
                div()
                    .p_5()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .truncate()
                            .child(format!("关闭项目「{}」？", review.name)),
                    )
                    .child(div().text_sm().child(format!(
                        "此项目打开了 {} 个文件。仅移出目录会保留所有标签和草稿。",
                        review.tabs.len()
                    )))
                    .when(dirty > 0, |d| {
                        d.child(
                            div()
                                .text_sm()
                                .text_color(palette::ink(RED))
                                .child(format!("关闭项目会丢弃 {dirty} 个文件未保存的修改。")),
                        )
                    }),
            )
            .child(
                dialog::footer()
                    .child(action("仅移出目录", INK).on_click(
                        cx.listener(|this, _, _, cx| this.finish_project_close(true, cx)),
                    ))
                    .child(div().flex_1())
                    .child(
                        action("取消", INK)
                            .on_click(cx.listener(|this, _, _, cx| this.cancel_editor_close(cx))),
                    )
                    .child(
                        action(
                            if dirty > 0 {
                                "放弃修改并关闭"
                            } else {
                                "关闭项目"
                            },
                            if dirty > 0 { RED } else { ACCENT },
                        )
                        .on_click(
                            cx.listener(|this, _, _, cx| this.finish_project_close(false, cx)),
                        ),
                    ),
            )
            .into_any_element()
    }
}
