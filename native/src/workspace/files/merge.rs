use super::*;
use transfer::merge::{Plan, Version, inspect};

#[derive(Default)]
pub(super) struct Review {
    pending: Option<Arc<()>>,
    pub(super) plan: Option<Plan>,
    pub(super) replace: std::collections::BTreeSet<PathBuf>,
}
impl Review {
    pub(super) fn checking(&self) -> bool {
        self.pending.is_some()
    }
    pub(super) fn active(&self) -> bool {
        self.checking() || self.plan.is_some()
    }
    pub(super) fn merges(&self) -> usize {
        self.plan.as_ref().map_or(0, |p| p.merges.len())
    }
    pub(super) fn conflicts(&self) -> usize {
        self.plan.as_ref().map_or(0, |p| {
            p.entries.iter().filter(|e| e.existing.is_some()).count()
        })
    }
}
fn describe(version: &Version) -> String {
    if version.folder {
        return "文件夹".into();
    }
    let size = listing::size_label(Some(version.bytes));
    version
        .modified
        .map(|t| {
            format!(
                "{size} · {}",
                chrono::DateTime::<chrono::Local>::from(t).format("%Y-%m-%d %H:%M")
            )
        })
        .unwrap_or(size)
}
#[derive(Clone, Copy, PartialEq)]
enum Pick {
    Both,
    Skip,
    Replace,
}
impl Workspace {
    pub(super) fn inspect_merge(&mut self, cx: &mut Context<Self>) {
        let f = &mut self.files;
        let Some(clip) = &f.clip else {
            return;
        };
        let Some(dir) = f.path.clone() else {
            return;
        };
        if clip.sources[0]
            .parent()
            .is_some_and(|p| p.as_os_str().eq_ignore_ascii_case(dir.as_os_str()))
        {
            return;
        }
        let names = f
            .entries
            .iter()
            .map(|r| r.key.as_str())
            .collect::<std::collections::HashSet<_>>();
        if !clip.sources.iter().any(|p| {
            names.contains(
                p.file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_lowercase()
                    .as_str(),
            )
        }) {
            return;
        }
        let sources = clip.sources.clone();
        let token = Arc::new(());
        f.merge.pending = Some(token.clone());
        cx.spawn(async move |weak, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { inspect(sources, dir) })
                .await;
            let _ = weak.update(cx, |this, cx| {
                let f = &mut this.files;
                if !f
                    .merge
                    .pending
                    .as_ref()
                    .is_some_and(|p| Arc::ptr_eq(p, &token))
                {
                    return;
                }
                f.merge.pending = None;
                match result {
                    Ok(plan) => {
                        f.skip_paste.retain(|p| {
                            plan.entries
                                .iter()
                                .any(|e| e.existing.is_some() && e.from == *p)
                        });
                        f.merge.plan = Some(plan);
                    }
                    Err(e) => {
                        f.review = false;
                        f.skip_paste.clear();
                        this.error = Some(e.to_string());
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
    fn choose_conflict(&mut self, index: Option<usize>, pick: Pick, cx: &mut Context<Self>) {
        let f = &mut self.files;
        let Some(plan) = &f.merge.plan else {
            return;
        };
        for (i, e) in plan.entries.iter().enumerate() {
            if e.existing.is_none()
                || index.is_some_and(|j| j != i)
                || (pick == Pick::Replace && !e.replaceable())
            {
                continue;
            }
            f.skip_paste.remove(&e.from);
            f.merge.replace.remove(&e.from);
            match pick {
                Pick::Both => (),
                Pick::Skip => {
                    f.skip_paste.insert(e.from.clone());
                }
                Pick::Replace => {
                    f.merge.replace.insert(e.from.clone());
                }
            }
        }
        cx.notify();
    }
    pub(super) fn merge_panel(&self, cx: &mut Context<Self>) -> Div {
        let f = &self.files;
        let panel = div().flex().flex_col().min_h_0();
        let Some(plan) = &f.merge.plan else {
            return panel
                .child(div().p_5().child("正在检查同名文件…"))
                .child(dialog::footer().child(self.cancel_button(cx)));
        };
        let count = f.merge.conflicts();
        let merges = plan.merges.len();
        let replaced = f.merge.replace.len();
        let skipped = f.skip_paste.len();
        let folder = |p: &std::path::Path| {
            p.file_name()
                .unwrap_or(p.as_os_str())
                .to_string_lossy()
                .into_owned()
        };
        let dest = f.path.as_ref().unwrap();
        let source = f.clip.as_ref().unwrap().sources[0].parent().unwrap();
        let route = format!("{}  →  {}", source.display(), dest.display());
        let cut = f.clip.as_ref().unwrap().cut;
        let mut head = div()
            .px_5()
            .pt_4()
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .text_lg()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(if merges > 0 {
                        "合并文件夹"
                    } else {
                        "文件名冲突"
                    }),
            )
            .child(
                div()
                    .id("merge-route")
                    .text_sm()
                    .text_color(palette::ink(MUTED))
                    .truncate()
                    .child(format!(
                        "{}  ·  {}  →  {}",
                        if cut { "移动" } else { "复制" },
                        folder(source),
                        folder(dest)
                    ))
                    .tooltip(move |w, cx| {
                        component::tooltip::Tooltip::new(route.clone()).build(w, cx)
                    }),
            )
            .when(merges > 0, |d| {
                d.child(div().text_sm().child(format!(
                    "合并 {merges} 个同名文件夹，保留目标中独有的内容。"
                )))
            });
        if count > 1 {
            head = head.child(
                div()
                    .flex()
                    .items_center()
                    .flex_wrap()
                    .gap_1()
                    .child(action("全部保留两份", ACCENT).on_click(
                        cx.listener(|this, _, _, cx| this.choose_conflict(None, Pick::Both, cx)),
                    ))
                    .child(action("全部跳过", MUTED).on_click(
                        cx.listener(|this, _, _, cx| this.choose_conflict(None, Pick::Skip, cx)),
                    ))
                    .when(plan.entries.iter().any(|e| e.replaceable()), |d| {
                        d.child(
                            action("全部替换", RED).on_click(cx.listener(|this, _, _, cx| {
                                this.choose_conflict(None, Pick::Replace, cx)
                            })),
                        )
                    }),
            );
        }
        let mut rows = div()
            .id("merge-conflicts")
            .mx_5()
            .my_3()
            .min_h_0()
            .max_h(px(255.))
            .overflow_y_scroll();
        for (i, e) in plan.entries.iter().enumerate() {
            let Some(old) = &e.existing else {
                continue;
            };
            let name =
                e.to.strip_prefix(dest)
                    .unwrap_or(&e.to)
                    .display()
                    .to_string();
            let selected = if f.skip_paste.contains(&e.from) {
                Pick::Skip
            } else if f.merge.replace.contains(&e.from) {
                Pick::Replace
            } else {
                Pick::Both
            };
            let mut buttons = div().flex().gap_1().items_center();
            for (id, label, pick) in [
                ("both", "保留两份", Pick::Both),
                ("skip", "跳过", Pick::Skip),
                ("replace", "替换", Pick::Replace),
            ] {
                if pick == Pick::Replace && !e.replaceable() {
                    continue;
                }
                buttons = buttons.child(
                    div()
                        .id((id, i))
                        .test_support()
                        .text_sm()
                        .cursor_pointer()
                        .px_2()
                        .py_1()
                        .rounded_lg()
                        .text_color(palette::ink(if pick == Pick::Replace {
                            RED
                        } else if pick == selected {
                            ACCENT
                        } else {
                            MUTED
                        }))
                        .hover(|d| d.bg(palette::ink(TINT)))
                        .when(pick == selected, |d| {
                            d.bg(palette::ink(if pick == Pick::Replace {
                                0xffe2e6
                            } else {
                                TINT
                            }))
                        })
                        .child(label)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.choose_conflict(Some(i), pick, cx)
                        })),
                );
            }
            rows = rows.child(
                div()
                    .py_2()
                    .border_t_1()
                    .border_color(palette::ink(LINE))
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .id(("merge-name", i))
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .text_sm()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(name.clone())
                                    .tooltip(move |w, cx| {
                                        component::tooltip::Tooltip::new(name.clone()).build(w, cx)
                                    }),
                            )
                            .child(buttons),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_3()
                            .text_xs()
                            .text_color(palette::ink(MUTED))
                            .child(format!("来源  {}", describe(&e.incoming)))
                            .child(format!("已有  {}", describe(old))),
                    ),
            );
        }
        let done = skipped == plan.entries.len() && skipped > 0;
        let label = if done {
            "完成"
        } else if replaced > 0 {
            "确认替换并粘贴"
        } else if merges > 0 {
            "确认合并"
        } else if cut {
            "确认移动"
        } else {
            "确认复制"
        };
        panel.child(head).child(rows).child(
            dialog::footer()
                .child(
                    div()
                        .flex_1()
                        .text_xs()
                        .text_color(palette::ink(if replaced > 0 { RED } else { MUTED }))
                        .child(if replaced > 0 {
                            format!("将替换 {replaced} 项 · 跳过 {skipped} 项")
                        } else {
                            format!(
                                "写入 {} 项 · 跳过 {skipped} 项",
                                plan.entries.len() - skipped
                            )
                        }),
                )
                .child(self.cancel_button(cx))
                .child(
                    confirmation_button(label, replaced > 0).on_click(cx.listener(
                        move |this, _, w, cx| {
                            if done {
                                this.dismiss_file_dialog(w, cx)
                            } else {
                                this.commit_paste(transfer::Conflict::KeepBoth, w, cx)
                            }
                        },
                    )),
                ),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::{Page, Store, Workspace, inspect};
    use crate::workspace::files::clipboard::Clip;
    use gpui_kit::{
        AppContext, Keystroke, TestAppContext, base::Root, px, size, test::TestWindowExt,
    };
    #[gpui_kit::test]
    fn replace_then_cancel(cx: &mut TestAppContext) {
        let temp = tempfile::tempdir().unwrap();
        let src = temp.path().join("example.txt");
        let dest = temp.path().join("out");
        std::fs::create_dir(&dest).unwrap();
        std::fs::write(&src, "new").unwrap();
        std::fs::write(dest.join("example.txt"), "previous").unwrap();
        cx.update(gpui_kit::init);
        let mut workspace = None;
        let handle = cx.open_window(size(px(960.), px(620.)), |w, cx| {
            let view = cx.new(|cx| Workspace::new(Store::temporary().unwrap(), w, cx));
            view.update(cx, |this, cx| {
                this.navigate(Page::Files, w, cx);
                this.files.path = Some(dest.clone());
                this.files.review = true;
                this.files.merge.plan = Some(inspect(vec![src.clone()], dest.clone()).unwrap());
                this.files.clip = Some(Clip {
                    cut: false,
                    sources: vec![src.clone()],
                });
                this.file_dialog_focus.focus(w, cx);
            });
            workspace = Some(view.clone());
            Root::new(view, w, cx)
        });
        let view = workspace.unwrap();
        cx.update_window(handle.into(), |_, w, cx| {
            w.render_frame(cx);
            w.click(("replace", 0usize), cx);
            w.render_frame(cx);
            assert!(w.try_find("确认替换并粘贴").is_some());
            assert!(view.read(cx).files.merge.replace.contains(&src));
            w.dispatch_keystroke(Keystroke::parse("escape").unwrap(), cx);
            assert!(!view.read(cx).files.review);
            assert!(view.read(cx).files.merge.replace.is_empty());
        })
        .unwrap();
        assert_eq!(
            std::fs::read_to_string(dest.join("example.txt")).unwrap(),
            "previous"
        );
    }
}
