use super::*;
use crate::panels::Shortcut;

pub(super) fn close_button(
    label: &'static str,
    id: u64,
) -> impl StatefulInteractiveElement + IntoElement {
    div()
        .id((label, id))
        .role(Role::Button)
        .aria_label(palette::tr(label))
        .size(px(22.))
        .flex_shrink_0()
        .rounded_md()
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .tooltip(move |w, cx| component::tooltip::Tooltip::new(palette::tr(label)).build(w, cx))
        .text_color(palette::ink(MUTED))
        .hover(|d| d.bg(palette::surface()).text_color(palette::ink(INK)))
        .child("×")
}
impl Workspace {
    pub(in crate::workspace) fn close_tab_by_id(
        &mut self,
        id: u64,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(index) = self
            .panels
            .iter()
            .position(|p| p.id == id && !p.saving && !p.reloading)
        else {
            return;
        };
        if self.active_panel != Some(id) {
            if !self.panels[index].dirty {
                self.panels.remove(index);
                cx.notify();
                return;
            }
            if self.select_editor_tab(id, w, cx).is_err() {
                return;
            }
        }
        self.close_editor_tab(w, cx)
    }

    pub(in crate::workspace) fn reload_editor(
        &mut self,
        discard: bool,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> anyhow::Result<()> {
        anyhow::ensure!(self.page == Page::Editor, "请先进入编辑器");
        let p = self
            .panels
            .iter_mut()
            .find(|p| Some(p.id) == self.active_panel)
            .ok_or_else(|| anyhow::anyhow!("尚未打开文件"))?;
        let path = p
            .doc
            .path
            .clone()
            .ok_or_else(|| anyhow::anyhow!("请选择文本文件"))?;
        anyhow::ensure!(
            p.mounted && !p.saving && !p.reloading,
            "文档正在处理，请稍后重试"
        );
        anyhow::ensure!(
            if discard {
                p.confirm && p.confirm_reload
            } else {
                !p.confirm
            },
            "请先完成当前确认"
        );
        if p.dirty && !discard {
            p.confirm = true;
            p.confirm_reload = true;
            p.reload_result = None;
            let _ = p.view.set_visible(false);
            self.file_dialog_focus.focus(w, cx);
            cx.notify();
            return Ok(());
        }
        let id = p.id;
        let grid = p.doc.grid_ext().is_some();
        let ticket = p.start_reload(discard)?;
        if discard {
            self.cancel_editor_close(cx);
        }
        cx.spawn(async move |weak, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    if grid {
                        Document::open_grid(path)
                    } else {
                        Document::open(path)
                    }
                })
                .await;
            let _ = weak.update(cx, |this, cx| {
                if let Some(p) = this.panels.iter_mut().find(|p| p.id == id) {
                    p.stage_reload(ticket, result);
                    cx.notify();
                }
            });
        })
        .detach();
        cx.spawn(async move |weak, cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_secs(30))
                .await;
            let _ = weak.update(cx, |this, cx| {
                if let Some(p) = this.panels.iter_mut().find(|p| p.id == id && p.reloading) {
                    p.expire_reload(ticket);
                    cx.notify();
                }
            });
        })
        .detach();
        cx.notify();
        Ok(())
    }
    pub(super) fn sheet_file_picker(&mut self, new: bool, w: &mut Window, cx: &mut Context<Self>) {
        let Some(p) = self.current_panel() else {
            return;
        };
        if p.doc.grid_ext().is_none()
            || p.reloading
            || p.saving
            || self.files.closing_project.is_some()
        {
            return;
        }
        let id = p.id;
        let Some(source) = p.doc.path.clone() else {
            return;
        };
        let Some(dir) = source.parent() else { return };
        let ext = if new && p.doc.grid_ext() == Some("xls") {
            "xlsx"
        } else {
            p.doc.grid_ext().unwrap()
        };
        let suggested = if new {
            format!("新建工作簿.{ext}")
        } else {
            format!(
                "{} - 副本.{ext}",
                source.file_stem().unwrap().to_string_lossy()
            )
        };
        let picker = cx.prompt_for_new_path(dir, Some(&suggested));
        cx.spawn_in(w, async move |weak, cx| {
            let picked = picker.await;
            let _ = weak.update_in(cx, |this, w, cx| {
                if this.page != Page::Editor
                    || this.active_panel != Some(id)
                    || this.files.closing_project.is_some()
                    || !this.current_panel().is_some_and(|p| {
                        p.doc.path.as_ref() == Some(&source)
                            && !p.saving
                            && !p.reloading
                            && !p.confirm
                    })
                {
                    return;
                }
                let mut target = match picked {
                    Ok(Ok(Some(path))) => path,
                    Ok(Ok(None)) => return,
                    _ => {
                        this.error = Some("无法打开文件对话框".into());
                        cx.notify();
                        return;
                    }
                };
                if target.extension().is_none() {
                    target.set_extension(ext);
                }
                let result = (|| -> anyhow::Result<()> {
                    anyhow::ensure!(
                        target
                            .extension()
                            .is_some_and(|e| e.eq_ignore_ascii_case(ext)),
                        "文件扩展名应为 .{ext}"
                    );
                    transfer::picker::new_target(&target)?;
                    anyhow::ensure!(
                        !this
                            .panels
                            .iter()
                            .any(|p| p.doc.path.as_ref() == Some(&target)),
                        "目标文件已打开"
                    );
                    if new {
                        anyhow::ensure!(!this.files_full(), "最多打开 6 个文件，请先关闭一个标签");
                        crate::services::basic_office::create(&target)?;
                        this.open_file(target, w, cx);
                    } else {
                        this.save_editor_to(Some(target), cx);
                    }
                    Ok(())
                })();
                if let Err(e) = result {
                    this.error = Some(e.to_string());
                }
                cx.notify();
            });
        })
        .detach();
    }
    pub(super) fn save_editor(&mut self, cx: &mut Context<Self>) {
        self.save_editor_to(None, cx)
    }
    fn save_editor_to(&mut self, target: Option<PathBuf>, cx: &mut Context<Self>) {
        if self.files.closing_project.is_some() {
            return;
        }
        let Some(p) = self
            .panels
            .iter_mut()
            .find(|p| Some(p.id) == self.active_panel)
        else {
            return;
        };
        if p.saving || p.reloading {
            return;
        }
        let request = if target.is_some() {
            p.request_save_to(target)
        } else {
            p.request_save()
        };
        match request {
            Err(e) => p.status = e.to_string(),
            Ok(ticket) => {
                let id = p.id;
                cx.spawn(async move |weak, cx| {
                    cx.background_executor()
                        .timer(std::time::Duration::from_secs(15))
                        .await;
                    let _ = weak.update(cx, |this, cx| {
                        if let Some(panel) = this.panels.iter_mut().find(|p| p.id == id && p.saving)
                        {
                            panel.expire_save(ticket);
                            cx.notify();
                        }
                    });
                })
                .detach();
            }
        }
        cx.notify();
    }
    pub(super) fn editor_shortcut(
        &mut self,
        id: u64,
        key: Shortcut,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.page != Page::Editor || self.active_panel != Some(id) {
            return;
        }
        match key {
            Shortcut::Reload => self.invoke(Command::ReloadEditor {}, w, cx),
            Shortcut::NewSheet => self.sheet_file_picker(true, w, cx),
            Shortcut::SaveAs => self.sheet_file_picker(false, w, cx),
            Shortcut::Save => self.save_editor(cx),
            Shortcut::FinishClose | Shortcut::Close => self.close_editor_tab(w, cx),
            Shortcut::Next | Shortcut::Previous => {
                let ids: Vec<_> = self
                    .panels
                    .iter()
                    .filter(|p| p.doc.path.is_some())
                    .map(|p| p.id)
                    .collect();
                if let Some(i) = ids.iter().position(|v| *v == id) {
                    let step = if matches!(key, Shortcut::Previous) {
                        ids.len() - 1
                    } else {
                        1
                    };
                    self.invoke(
                        Command::SelectEditorTab {
                            id: ids[(i + step) % ids.len()],
                        },
                        w,
                        cx,
                    );
                }
            }
        }
    }
    pub(super) fn confirm_editor_close(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let Some(p) = self
            .panels
            .iter_mut()
            .find(|p| Some(p.id) == self.active_panel && !p.saving && !p.reloading)
        else {
            return;
        };
        p.confirm_reload = false;
        p.confirm = true;
        let _ = p.view.set_visible(false);
        self.file_dialog_focus.focus(w, cx);
        cx.notify();
    }
    pub(super) fn cancel_editor_close(&mut self, cx: &mut Context<Self>) {
        self.files.closing_project = None;
        if let Some(p) = self
            .panels
            .iter_mut()
            .find(|p| Some(p.id) == self.active_panel && p.confirm)
        {
            p.confirm_reload = false;
            p.confirm = false;
            let _ = p.view.set_visible(true);
            let _ = p.view.focus();
            cx.notify();
        }
    }
    pub(super) fn discard_editor_changes(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if let Some(p) = self.panels.iter_mut().find(|p| {
            Some(p.id) == self.active_panel && p.confirm && !p.confirm_reload && !p.saving
        }) {
            p.dirty = false;
            self.close_editor_tab(w, cx);
        }
    }
    pub(super) fn editor_dialog(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let p = self.current_panel().filter(|p| p.confirm)?;
        if let Some(review) = &self.files.closing_project {
            return Some(self.project_close_dialog(review, cx));
        }
        if p.confirm_reload {
            return Some(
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
                                    .child("从磁盘重新读取？"),
                            )
                            .child(div().text_sm().truncate().child(p.doc.name.clone()))
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(palette::ink(MUTED))
                                    .child("读取成功后，未保存的修改将被丢弃，无法撤销。"),
                            ),
                    )
                    .child(
                        dialog::footer()
                            .child(action("取消", INK).on_click(
                                cx.listener(|this, _, _, cx| this.cancel_editor_close(cx)),
                            ))
                            .child(action("放弃修改并重新读取", RED).on_click(cx.listener(
                                |this, _, w, cx| {
                                    if let Err(e) = this.reload_editor(true, w, cx) {
                                        this.error = Some(e.to_string());
                                        cx.notify();
                                    }
                                },
                            ))),
                    )
                    .into_any_element(),
            );
        }
        let drawing = p.doc.drawing;
        let footer = dialog::footer()
            .child(
                action("放弃修改", RED)
                    .on_click(cx.listener(|this, _, w, cx| this.discard_editor_changes(w, cx))),
            )
            .child(div().flex_1())
            .child(
                action("取消", INK)
                    .on_click(cx.listener(|this, _, _, cx| this.cancel_editor_close(cx))),
            )
            .when(!drawing, |d| {
                d.child(
                    primary("保存并关闭")
                        .on_click(cx.listener(|this, _, _, cx| this.save_editor(cx))),
                )
            });
        Some(
            div()
                .flex()
                .flex_col()
                .child(
                    div()
                        .p_5()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(div().font_weight(FontWeight::SEMIBOLD).child(if drawing {
                            "关闭画板？"
                        } else {
                            "关闭前保存更改？"
                        }))
                        .child(div().text_sm().truncate().child(p.doc.name.clone()))
                        .child(
                            div()
                                .text_sm()
                                .text_color(palette::ink(MUTED))
                                .child(if drawing {
                                    "画板还有未导出的内容。取消后可返回画板导出 PNG。"
                                } else {
                                    "放弃修改将丢失上次保存后的所有更改。"
                                }),
                        )
                        .when(!drawing && p.status != "未保存", |d| {
                            d.child(
                                div()
                                    .text_sm()
                                    .text_color(palette::ink(if p.saving || p.reloading {
                                        ACCENT
                                    } else {
                                        RED
                                    }))
                                    .child(p.status.clone()),
                            )
                        }),
                )
                .child(footer)
                .into_any_element(),
        )
    }
}
