use super::*;
use crate::workspace::appearance as palette;

impl Files {
    pub(in crate::workspace) fn clear_selection(&mut self) {
        self.address_input = None;
        self.office = None;
        self.bin = Default::default();
        self.archive = None;
        self.review = false;
        self.merge = Default::default();
        self.skip_paste.clear();
        self.draft = None;
        self.picks = Default::default();
        self.selected.clear();
        self.confirm_batch = false;
    }
    fn selected_sizes(&self) -> (usize, u64, usize) {
        let mut folders = 0;
        let mut bytes = 0u64;
        let mut unknown = 0;
        if !self.selected.is_empty() {
            for row in self.entries.iter().filter(|r| self.selected.contains(&r.path)) {
                if row.folder {
                    folders += 1;
                } else if let Some(size) = row.size {
                    bytes = bytes.saturating_add(size);
                } else {
                    unknown += 1;
                }
            }
        }
        (folders, bytes, unknown)
    }

    pub(in crate::workspace) fn selection(&self) -> serde_json::Value {
        let (folders, bytes, unknown) = self.selected_sizes();
        serde_json::json!({"folders":folders,"file_bytes":bytes,"unknown_sizes":unknown,"count":self.selected.len(),"confirming":self.confirm_batch,"busy":self.busy,"cancelling":self.busy&&self.cancel.load(std::sync::atomic::Ordering::Relaxed)})
    }
}
impl Workspace {
    pub(in crate::workspace) fn add_selected_directories(
        &mut self,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> anyhow::Result<()> {
        self.ready_for_names()?;
        let f = &self.files;
        let selected = self
            .matching_files(cx)
            .into_iter()
            .skip(f.offset)
            .take(PAGE_SIZE)
            .filter(|r| r.folder && f.selected.contains(&r.path))
            .map(|r| r.path.clone())
            .collect::<Vec<_>>();
        anyhow::ensure!(
            !selected.is_empty() && selected.len() == f.selected.len(),
            "请仅选择当前页中的文件夹"
        );
        let dirs = transfer::picker::selection(selected, true, 64)?;
        self.add_editor_roots(dirs, w, cx)
    }
    pub(super) fn batch_bar(&self, cx: &mut Context<Self>) -> Div {
        let f = &self.files;
        let mut row = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_1()
            .text_sm()
            .rounded_lg()
            .bg(palette::ink(0xf6f8fc))
            .px_2()
            .py_1();
        if f.busy {
            return row
                .child(palette::tr("正在处理文件…"))
                .when(f.archiving, |d| {
                    let Some(size) = f.archive_size else {
                        return d.child("正在统计大小…");
                    };
                    let ratio = if size > 0 {
                        (f.archive_bytes as f64 / size as f64).min(1.) as f32
                    } else {
                        f.archive_completed as f32 / f.archive_total.max(1) as f32
                    };
                    d.child(format!(
                        "ZIP · {}/{} 项",
                        f.archive_completed, f.archive_total
                    ))
                    .child(
                        div()
                            .w(px(108.))
                            .h(px(6.))
                            .rounded_full()
                            .bg(palette::ink(TINT))
                            .child(
                                div()
                                    .h_full()
                                    .rounded_full()
                                    .bg(palette::ink(ACCENT))
                                    .w(relative(ratio)),
                            ),
                    )
                    .child(format!(
                        "{:.0}%  ·  {} / {}",
                        ratio * 100.,
                        listing::size_label(Some(f.archive_bytes)),
                        listing::size_label(Some(size))
                    ))
                })
                .child(action("停止", RED).on_click(cx.listener(|this, _, _, cx| {
                    this.files
                        .cancel
                        .store(true, std::sync::atomic::Ordering::Relaxed);
                    cx.notify()
                })));
        }
        let (folders, bytes, unknown) = f.selected_sizes();
        let mut summary = format!("已选 {} 项", f.selected.len());
        if folders > 0 {
            summary.push_str(&format!(" · {folders} 文件夹"));
        }
        if folders < f.selected.len() {
            summary.push_str(&format!(" · 文件 {}", listing::size_label(Some(bytes))));
            if unknown > 0 {
                summary.push_str(&format!(" + {unknown} 未知"));
            }
        }
        row = row.child(summary).child(
            editor::close_button("取消选择", 0).on_click(cx.listener(|this, _, _, cx| {
                this.files.clear_selection();
                cx.notify()
            })),
        );
        if !f.selected.is_empty()
            && f.selected.len() <= 64
            && f.entries
                .iter()
                .filter(|r| r.folder && f.selected.contains(&r.path))
                .count()
                == f.selected.len()
        {
            row = row.child(
                chrome::tool("加入工作区", FOLDER, true, true).on_click(cx.listener(
                    |this, _, w, cx| this.invoke(Command::AddSelectedFoldersToEditor {}, w, cx),
                )),
            );
        }
        row = row.child(
            action("压缩为 ZIP", ACCENT).on_click(cx.listener(|this, _, w, cx| {
                this.invoke(
                    Command::PreviewArchive {
                        names: this.selected_names(),
                        extract: false,
                    },
                    w,
                    cx,
                )
            })),
        );
        if f.selected
            .iter()
            .all(|p| p.extension().is_some_and(|s| s.eq_ignore_ascii_case("zip")))
        {
            row = row.child(
                action("解压 ZIP", ACCENT).on_click(cx.listener(|this, _, w, cx| {
                    this.invoke(
                        Command::PreviewArchive {
                            names: this.selected_names(),
                            extract: true,
                        },
                        w,
                        cx,
                    )
                })),
            );
        }
        let names = f
            .entries
            .iter()
            .filter(|r| f.selected.contains(&r.path))
            .map(|r| r.name.clone())
            .collect::<Vec<_>>();
        row = row.child(
            action(
                if names.len() > 1 {
                    "批量重命名"
                } else {
                    "重命名"
                },
                ACCENT,
            )
            .on_click(cx.listener(move |this, _, w, cx| {
                this.invoke(
                    Command::PreviewFileRename {
                        names: names.clone(),
                    },
                    w,
                    cx,
                )
            })),
        );
        if f.selected.len() == 1
            && let Some(entry) = f
                .entries
                .iter()
                .find(|r| r.folder && f.selected.contains(&r.path))
        {
            let favorite = f.pinned(&entry.path);
            let name = entry.name.clone();
            row = row.child(
                action(if favorite { "取消收藏" } else { "收藏" }, ACCENT).on_click(cx.listener(
                    move |this, _, w, cx| {
                        this.invoke(
                            Command::SetFolderFavorite {
                                child: Some(name.clone()),
                                favorite: !favorite,
                            },
                            w,
                            cx,
                        )
                    },
                )),
            );
        }
        if f.selected.len() == 1
            && let Some(path) = f.selected.first()
            && f.entries.iter().any(|row| &row.path == path && !row.folder)
        {
            row = row.children(
                [
                    ("复制到", Operation::Copy),
                    ("移动或重命名", Operation::Move),
                ]
                .map(|(label, op)| {
                    let source = path.clone();
                    action(label, ACCENT).on_click(cx.listener(move |this, _, w, cx| {
                        this.transfer_file(op, source.clone(), w, cx)
                    }))
                }),
            );
        }
        row.children(
            [("批量复制", Operation::Copy), ("批量移动", Operation::Move)].map(|(label, op)| {
                action(label, ACCENT).on_click(cx.listener(move |this, _, w, cx| {
                    let picker = cx.prompt_for_paths(PathPromptOptions {
                        directories: true,
                        files: false,
                        multiple: false,
                        prompt: Some("选择目标文件夹".into()),
                    });
                    let chosen = this.files.selected.clone();
                    cx.spawn_in(w, async move |weak, cx| {
                        if let Ok(Ok(Some(paths))) = picker.await
                            && let Some(dir) = paths.into_iter().next()
                        {
                            let _ = weak.update_in(cx, |this, w, cx| {
                                if this.page == Page::Files && this.files.selected == chosen {
                                    this.batch_run(Some((op, dir)), w, cx)
                                }
                            });
                        }
                    })
                    .detach();
                }))
            }),
        )
        .child(
            chrome::tool("移入回收站", TRASH, false, false)
                .text_color(palette::ink(RED))
                .on_click(cx.listener(|this, _, w, cx| {
                    this.invoke(
                        Command::PreviewRecycle {
                            names: this.selected_names(),
                        },
                        w,
                        cx,
                    );
                })),
        )
    }
    fn batch_run(
        &mut self,
        target: Option<(Operation, PathBuf)>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(folder) = self.files.path.clone() else {
            return;
        };
        let f = &mut self.files;
        if f.busy || f.selected.is_empty() || target.is_none() && !f.confirm_batch {
            return;
        }
        f.confirm_batch = false;
        if self.panels.iter().any(|p| {
            p.doc
                .path
                .as_ref()
                .is_some_and(|path| f.selected.iter().any(|root| path.starts_with(root)))
        }) {
            self.error = Some("请先关闭选中的编辑器文档".into());
            cx.notify();
            return;
        }
        let generation = f.generation;
        let selected = std::mem::take(&mut f.selected);
        f.busy = true;
        f.cancel = Default::default();
        let cancel = f.cancel.clone();
        self.error = None;
        self.message = None;
        cx.notify();
        cx.spawn_in(w, async move |weak, cx| {
            let (tx, rx) = async_channel::bounded(1);
            std::thread::spawn(move || {
                let mut count = 0;
                let mut failed = vec![];
                if let Some((op, dir)) = target {
                    let sources = selected.into_iter().collect::<Vec<_>>();
                    match transfer::picker::selection(vec![dir.clone()], true, 1)
                        .and_then(|_| transfer::batch(op, &sources, &dir, &cancel))
                    {
                        Ok(()) => count = sources.len(),
                        Err(e) => failed.push(e.to_string()),
                    }
                } else {
                    for file in selected {
                        if cancel.load(std::sync::atomic::Ordering::Relaxed) {
                            failed.push("回收已停止，已处理的文件可从系统回收站恢复".into());
                            break;
                        }
                        match crate::services::recycle_file(&file) {
                            Ok(()) => count += 1,
                            Err(e) => {
                                failed.push(format!("{} · {e}", file.display()));
                                break;
                            }
                        }
                    }
                }
                let _ = tx.send_blocking((count, failed));
            });
            let result = rx.recv().await;
            let _ = weak.update_in(cx, |this, w, cx| {
                this.files.busy = false;
                cx.notify();
                if this.files.generation != generation || this.page != Page::Files {
                    return;
                }
                this.browse(folder, w, cx);
                match result {
                    Ok((n, failed)) => {
                        this.message = Some(format!("已完成 {n} 项"));
                        this.error = failed.into_iter().next();
                    }
                    Err(_) => this.error = Some("批量操作中断，请核对目录".into()),
                }
            });
        })
        .detach()
    }
}

impl Workspace {
    pub(in crate::workspace) fn preview_recycle(
        &mut self,
        names: Vec<String>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> anyhow::Result<()> {
        self.ready_for_names()?;
        anyhow::ensure!(
            self.files.path.is_some() && !names.is_empty(),
            "请先选择要移入回收站的项目"
        );
        let requested = names.iter().collect::<std::collections::HashSet<_>>();
        let selected = self
            .files
            .entries
            .iter()
            .filter(|e| requested.contains(&e.name))
            .map(|e| e.path.clone())
            .collect::<std::collections::BTreeSet<_>>();
        anyhow::ensure!(
            selected.len() == names.len() && requested.len() == names.len(),
            "存在重复或未知的项目"
        );
        self.files.selected = selected;
        self.files.confirm_batch = true;
        self.error = None;
        self.message = None;
        self.file_dialog_focus.focus(w, cx);
        cx.notify();
        Ok(())
    }
    pub(in crate::workspace) fn cancel_recycle(
        &mut self,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> anyhow::Result<()> {
        anyhow::ensure!(self.files.confirm_batch, "没有等待确认的回收操作");
        self.dismiss_file_dialog(w, cx);
        Ok(())
    }
    pub(super) fn recycle_panel(&self, cx: &mut Context<Self>) -> Div {
        let count = self.files.selected.len();
        let entries = self
            .files
            .entries
            .iter()
            .filter(|e| self.files.selected.contains(&e.path));
        let title = if count == 1 {
            "移入回收站？".to_owned()
        } else {
            format!("将 {count} 项移入回收站？")
        };
        div()
            .flex()
            .flex_col()
            .min_h_0()
            .child(
                div()
                    .px_5()
                    .pt_4()
                    .flex()
                    .items_center()
                    .gap_2()
                    .text_lg()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(
                        Icon::new(Glyph::Trash)
                            .size(px(20.))
                            .text_color(palette::ink(RED)),
                    )
                    .child(title),
            )
            .child(
                div()
                    .mx_5()
                    .my_3()
                    .rounded_lg()
                    .bg(palette::ink(0xf6f8fc))
                    .id("recycle-items")
                    .min_h_0()
                    .max_h(px(170.))
                    .overflow_y_scroll()
                    .children(entries.enumerate().map(|(i, e)| {
                        let path = e.path.display().to_string();
                        div()
                            .id(("delete-item", i))
                            .flex()
                            .items_center()
                            .gap_2()
                            .px_3()
                            .py_2()
                            .text_sm()
                            .tooltip(move |w, cx| {
                                component::tooltip::Tooltip::new(path.clone()).build(w, cx)
                            })
                            .child(
                                Icon::default()
                                    .data(if e.folder { FOLDER } else { FILE })
                                    .size(px(16.))
                                    .text_color(palette::ink(MUTED)),
                            )
                            .child(div().flex_1().min_w_0().truncate().child(e.name.clone()))
                            .child(div().text_xs().text_color(palette::ink(MUTED)).child(
                                if e.folder {
                                    "文件夹".into()
                                } else {
                                    e.size_label()
                                },
                            ))
                    })),
            )
            .child(
                div()
                    .px_5()
                    .pb_4()
                    .text_sm()
                    .text_color(palette::ink(MUTED))
                    .child("可从系统回收站还原。"),
            )
            .child(dialog::footer().child(self.cancel_button(cx)).child(
                confirmation_button("确认移入", true).on_click(cx.listener(|this, _, w, cx| {
                    if this.files.confirm_batch {
                        this.batch_run(None, w, cx);
                        this.file_focus.focus(w, cx);
                    }
                })),
            ))
    }
}
