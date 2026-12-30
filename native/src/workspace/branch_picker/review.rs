use super::*;

pub(super) struct Review {
    pub(super) action: ChangeReview,
    edit: Edit,
    message: Option<Entity<TextareaState>>,
    page: usize,
}

impl Picker {
    pub(super) fn allows_edit(&self, edit: Edit) -> bool {
        !self.loading
            && !self.switching
            && matches!(self.head, Some(Branch::Named(_)))
            && self.summary.as_ref().is_some_and(|s| s.allows(edit))
    }
}

impl Workspace {
    pub(super) fn open_review(
        &mut self,
        action: ChangeReview,
        index: Option<usize>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<()> {
        let p = self
            .picker
            .as_mut()
            .ok_or_else(|| anyhow::anyhow!("请先打开变更明细"))?;
        ensure!(
            p.change_page > 0 && !p.loading && !p.switching,
            "请先打开变更明细"
        );
        let edit = match action {
            ChangeReview::Stage | ChangeReview::Unstage => {
                let index = index
                    .filter(|i| (1..=PAGE).contains(i))
                    .ok_or_else(|| anyhow::anyhow!("变更序号无效"))?;
                let row = *p
                    .change_matches
                    .get((p.change_page - 1) * PAGE + index - 1)
                    .ok_or_else(|| anyhow::anyhow!("变更序号无效"))?;
                if action == ChangeReview::Stage {
                    Edit::Stage(row)
                } else {
                    Edit::Unstage(row)
                }
            }
            _ => {
                ensure!(index.is_none(), "该操作不接受行号");
                match action {
                    ChangeReview::Cancel => {
                        ensure!(p.review.is_some(), "没有待确认的操作");
                        p.review = None;
                        p.error = None;
                        p.change_input.update(cx, |s, cx| s.focus(w, cx));
                        return Ok(());
                    }
                    ChangeReview::Commit => Edit::Commit,
                    ChangeReview::StageAll => Edit::StageAll,
                    _ => unreachable!(),
                }
            }
        };
        ensure!(p.allows_edit(edit), "当前分支或文件状态不支持此操作");
        let message = if edit == Edit::Commit {
            let input = cx.new(|cx| {
                TextareaState::new(w, cx)
                    .rows(3)
                    .placeholder("填写提交说明（1 至 4000 字）")
            });
            input.update(cx, |s, cx| s.focus(w, cx));
            Some(input)
        } else {
            p.change_input.update(cx, |s, cx| s.focus(w, cx));
            None
        };
        self.branch_request += 1;
        p.diff = None;
        p.review = Some(Review {
            action,
            edit,
            message,
            page: 0,
        });
        p.error = None;
        p.write_ok = None;
        Ok(())
    }

    // The protocol can present a review but has no equivalent of this click handler.
    fn confirm_git_edit(&mut self, expected: u64, w: &mut Window, cx: &mut Context<Self>) {
        let Some(p) = &mut self.picker else { return };
        let Some(review) = &p.review else { return };
        let edit = review.edit;
        if self.branch_request != expected
            || !p.allows_edit(edit)
            || !self
                .projects
                .iter()
                .any(|entry| entry.id == p.id && entry.path == p.path)
        {
            return;
        }
        let message = review
            .message
            .as_ref()
            .map(|input| input.read(cx).value().trim().to_owned())
            .unwrap_or_default();
        if edit == Edit::Commit
            && (!(1..=4000).contains(&message.chars().count()) || message.contains('\0'))
        {
            p.error = Some("请填写 1 至 4000 个字符的提交说明".into());
            cx.notify();
            return;
        }
        if self.panels.iter().any(|panel| {
            panel
                .doc
                .path
                .as_ref()
                .is_some_and(|file| file.starts_with(&p.path))
                && (panel.dirty || panel.saving || panel.reloading)
        }) {
            p.error = Some("请先保存或完成此项目中正在编辑的文件".into());
            cx.notify();
            return;
        }
        let Some(plan) = p.summary.clone() else {
            return;
        };
        let Some(head) = p.head.clone() else { return };
        let path = p.path.clone();
        p.switching = true;
        p.error = None;
        p.write_ok = None;
        cx.notify();
        cx.spawn_in(w, async move |weak, cx| {
            let result =
                cx.background_executor()
                    .spawn(async move {
                        branch::apply_edit(Path::new(&path), &head, &plan, edit, &message)
                    })
                    .await;
            let _ = weak.update_in(cx, |this, w, cx| {
                if this.branch_request != expected {
                    return;
                }
                let Some(p) = &mut this.picker else { return };
                p.switching = false;
                p.write_ok = Some(result.is_ok());
                if let Err(err) = result {
                    p.error = Some(err.to_string());
                } else {
                    p.review = None;
                    p.change_input.update(cx, |s, cx| s.focus(w, cx));
                    this.load_branch_list(false, cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn review_dialog(
        &self,
        p: &Picker,
        review: &Review,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let expected = self.branch_request;
        let summary = p.summary.as_ref().expect("review requires loaded status");
        let (title, help, confirm) = match review.edit {
            Edit::Stage(_) => (
                "暂存文件",
                "以磁盘上的当前版本更新暂存区，已有的部分暂存也会被替换。",
                "确认暂存",
            ),
            Edit::Unstage(_) => (
                "取消暂存",
                "将此项从暂存区还原到上次提交的状态，保留工作区文件。",
                "确认取消暂存",
            ),
            Edit::StageAll => (
                "暂存全部改动",
                "包含筛选外的改动和未跟踪文件。请先核对敏感文件与部分暂存项。",
                "确认全部暂存",
            ),
            Edit::Commit => (
                "提交暂存项",
                "提交当前分支的全部暂存项，包括筛选外的文件。Git 会运行仓库配置的提交钩子。",
                "确认本地提交",
            ),
        };
        let count = summary.affected(review.edit).count();
        let page = review.page;
        let pages = count.div_ceil(PAGE);
        let mut list = div()
            .flex()
            .flex_col()
            .rounded_md()
            .p_2()
            .bg(palette::ink(0xf6f8fc))
            .gap_1()
            .text_sm();
        for (i, row) in summary
            .affected(review.edit)
            .skip(page * PAGE)
            .take(PAGE)
            .enumerate()
        {
            let text = if let Some(old) = &row.original {
                format!("{old} → {}", row.path)
            } else {
                row.path.clone()
            };
            list = list.child(
                div()
                    .id(("review-path", i))
                    .truncate()
                    .child(text.clone())
                    .tooltip(move |w, cx| {
                        component::tooltip::Tooltip::new(text.clone()).build(w, cx)
                    }),
            );
        }
        let busy = p.switching;
        let panel = div()
            .w(px(500.))
            .max_w(relative(0.94))
            .max_h(relative(0.95))
            .rounded_xl()
            .shadow_lg()
            .border_1()
            .border_color(palette::ink(LINE))
            .bg(palette::surface())
            .flex()
            .flex_col()
            .overflow_hidden()
            .child(
                div()
                    .id("git-review-body")
                    .min_h_0()
                    .overflow_y_scroll()
                    .p_4()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(format!("{title}  ·  {count} 项")),
                    )
                    .child(div().text_sm().truncate().child(format!(
                        "{}   ·   {}",
                        p.path,
                        p.label()
                    )))
                    .child(div().text_sm().text_color(palette::ink(MUTED)).child(help))
                    .child(list)
                    .when(pages > 1 && !busy, |d| {
                        d.child(
                            div()
                                .flex()
                                .items_center()
                                .justify_end()
                                .text_xs()
                                .when(page > 0, |d| {
                                    d.child(action("上一页", ACCENT).on_click(cx.listener(
                                        move |this, _, _, cx| {
                                            if let Some(r) =
                                                this.picker.as_mut().and_then(|p| p.review.as_mut())
                                            {
                                                r.page = page - 1;
                                                cx.notify();
                                            }
                                        },
                                    )))
                                })
                                .child(format!("{} / {pages}", page + 1))
                                .when(page + 1 < pages, |d| {
                                    d.child(action("下一页", ACCENT).on_click(cx.listener(
                                        move |this, _, _, cx| {
                                            if let Some(r) =
                                                this.picker.as_mut().and_then(|p| p.review.as_mut())
                                            {
                                                r.page = page + 1;
                                                cx.notify();
                                            }
                                        },
                                    )))
                                }),
                        )
                    })
                    .when_some(review.message.as_ref().filter(|_| !busy), |d, input| {
                        d.child(
                            div()
                                .id("git-message")
                                .test_support()
                                .child(Textarea::new(input).aria_label("提交说明").h(px(82.))),
                        )
                    })
                    .when_some(p.error.clone(), |d, error| {
                        d.child(div().text_sm().text_color(palette::ink(RED)).child(error))
                    }),
            )
            .child(
                div()
                    .flex()
                    .flex_shrink_0()
                    .items_center()
                    .justify_end()
                    .gap_2()
                    .px_4()
                    .py_3()
                    .border_t_1()
                    .border_color(palette::ink(LINE))
                    .when(busy, |d| d.child("正在执行 Git 操作…"))
                    .when(!busy, |d| {
                        d.child(action("取消", INK).on_click(cx.listener(|this, _, w, cx| {
                            this.invoke(
                                Command::ReviewProjectChanges {
                                    action: ChangeReview::Cancel,
                                    index: None,
                                },
                                w,
                                cx,
                            )
                        })))
                        .child(
                            primary(confirm).on_click(cx.listener(move |this, _, w, cx| {
                                this.confirm_git_edit(expected, w, cx)
                            })),
                        )
                    }),
            );
        div()
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .bg(gpui::rgba(0x101a343f))
            .occlude()
            .id("git-review")
            .test_support()
            .when(review.message.is_none(), |d| {
                d.track_focus(&p.change_input.read(cx).focus_handle(cx))
            })
            .capture_key_down(cx.listener(move |this, e: &KeyDownEvent, w, cx| {
                if e.keystroke.key == "escape" && !busy {
                    this.invoke(
                        Command::ReviewProjectChanges {
                            action: ChangeReview::Cancel,
                            index: None,
                        },
                        w,
                        cx,
                    );
                    cx.stop_propagation();
                    w.prevent_default();
                }
            }))
            .child(panel)
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::Workspace;
    use assistant_core::Store;
    use gpui_kit::{AppContext, TestAppContext, base::Root, px, size, test::TestWindowExt};
    use std::process::Command;

    #[gpui_kit::test]
    fn git_index_requires_explicit_click(cx: &mut TestAppContext) {
        if Command::new("git").arg("--version").output().is_err() {
            return;
        }
        let temp = tempfile::tempdir().unwrap();
        let git = |args: &[&str]| {
            let out = Command::new("git")
                .arg("-C")
                .arg(temp.path())
                .env_remove("GIT_DIR")
                .env_remove("GIT_WORK_TREE")
                .env_remove("GIT_INDEX_FILE")
                .env_remove("GIT_COMMON_DIR")
                .args(args)
                .output()
                .unwrap();
            assert!(out.status.success());
            String::from_utf8(out.stdout).unwrap()
        };
        git(&["init", "-q", "-b", "main"]);
        git(&["config", "--local", "user.name", "Test"]);
        git(&["config", "--local", "user.email", "test@example.invalid"]);
        git(&["config", "--local", "commit.gpgsign", "false"]);
        git(&["config", "--local", "core.hooksPath", ".no-hooks"]);
        std::fs::write(temp.path().join("review.txt"), "content").unwrap();
        cx.update(gpui_kit::init);
        let handle = cx.open_window(size(px(760.), px(540.)), |w, cx| {
            let store = Store::temporary().unwrap();
            store.add_project(temp.path().to_str().unwrap()).unwrap();
            let view = cx.new(|cx| Workspace::new(store, w, cx));
            Root::new(view, w, cx)
        });
        for label in [
            "项目",
            "查看分支",
            "查看明细",
            "暂存",
            "取消",
            "暂存",
            "确认暂存",
            "取消暂存",
            "确认取消暂存",
            "暂存全部",
            "确认全部暂存",
            "提交暂存项",
            "确认本地提交",
        ] {
            cx.update_window(handle.into(), |_, w, cx| {
                w.render_frame(cx);
                if label == "确认本地提交" {
                    w.click("确认本地提交", cx);
                    w.render_frame(cx);
                    w.click("git-message", cx);
                    w.input("review commit", cx);
                    w.render_frame(cx);
                }
                if matches!(label, "暂存" | "取消暂存") {
                    w.click((label, 0usize), cx);
                } else {
                    w.click(label, cx);
                }
            })
            .unwrap();
            cx.run_until_parked();
            let state = git(&["status", "--porcelain"]);
            match label {
                "取消" | "暂存" | "确认取消暂存" | "暂存全部" => {
                    assert!(state.starts_with("??"), "{label}")
                }
                "确认暂存" | "取消暂存" | "确认全部暂存" | "提交暂存项" => {
                    assert!(state.starts_with("A "), "{label}")
                }
                "确认本地提交" => assert!(state.is_empty()),
                _ => {}
            }
        }
        assert_eq!(git(&["log", "-1", "--format=%s"]).trim(), "review commit");
    }
}
