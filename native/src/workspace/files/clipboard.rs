use super::*;
use anyhow::{Context as _, Result, ensure};
use component::menu::{PopupMenu, PopupMenuItem};

#[derive(Clone)]
pub(super) struct Clip {
    pub cut: bool,
    pub sources: Vec<PathBuf>,
}
impl Files {
    pub(in crate::workspace) fn clear_clip(&mut self, cx: &mut Context<Workspace>) -> Result<()> {
        ensure!(!self.busy, "请等待操作完成");
        self.skip_paste.clear();
        self.clip = None;
        self.review = false;
        self.merge = Default::default();
        cx.notify();
        Ok(())
    }
    pub(in crate::workspace) fn clipboard_status(&self) -> serde_json::Value {
        serde_json::json!({"count":self.clip.as_ref().map_or(0,|c|c.sources.len()),
        "cut":self.clip.as_ref().is_some_and(|c|c.cut),"preview":self.review,"checking":self.merge.checking(),"merges":self.merge.merges(),"conflicts":self.merge.conflicts(),"replacing":self.merge.replace.len(),"skipped":if self.review{self.skip_paste.len()}else{0},"busy":self.busy})
    }
}
impl Workspace {
    pub(super) fn file_key(&mut self, e: &KeyDownEvent, w: &mut Window, cx: &mut Context<Self>) {
        if !self.file_focus.is_focused(w) || self.ready_for_names().is_err() {
            return;
        }
        let key = e.keystroke.key.as_str();
        let m = e.keystroke.modifiers;
        let selected = !self.files.selected.is_empty();
        match (m.control, m.alt, m.shift, key) {
            (true, false, false, "a") => self.invoke(Command::SelectPageFiles {}, w, cx),
            (false, false, extend, "up" | "down" | "home" | "end") => {
                self.move_pick(key, extend, cx)
            }
            (false, false, false, "enter") if !e.is_held && self.files.selected.len() == 1 => {
                if let Some(row) = self
                    .matching_files(cx)
                    .into_iter()
                    .skip(self.files.offset)
                    .take(PAGE_SIZE)
                    .find(|row| self.files.selected.contains(&row.path))
                {
                    self.open_entry(row.path.clone(), row.folder, w, cx);
                }
            }
            (true, false, false, "c" | "x") if selected => self.invoke(
                Command::StageFiles {
                    names: self.selected_names(),
                    cut: key == "x",
                },
                w,
                cx,
            ),
            (true, false, false, "v") if self.files.clip.is_some() => {
                self.invoke(Command::PreviewPaste {}, w, cx)
            }
            (false, false, false, "f2") if selected => self.invoke(
                Command::PreviewFileRename {
                    names: self.selected_names(),
                },
                w,
                cx,
            ),
            (false, false, false, "delete") if selected => {
                self.invoke(
                    Command::PreviewRecycle {
                        names: self.selected_names(),
                    },
                    w,
                    cx,
                );
            }
            (false, false, false, "escape") => {
                self.files.clear_selection();
                cx.notify();
            }
            (false, false, false, "f5") => {
                if let Some(p) = self.files.path.clone() {
                    self.browse(p, w, cx)
                }
            }
            (false, true, false, "left" | "right") => self.invoke(
                Command::FileHistory {
                    forward: key == "right",
                },
                w,
                cx,
            ),
            (false, true, false, "up") => self.up_directory(w, cx),
            (true, false, folder, "n") => self.invoke(
                Command::PreviewFileCreate {
                    directory: folder,
                    name: None,
                },
                w,
                cx,
            ),
            _ => return,
        }
        cx.stop_propagation();
        w.prevent_default();
    }
    pub(in crate::workspace) fn stage_clip(
        &mut self,
        names: Vec<String>,
        cut: bool,
        cx: &mut Context<Self>,
    ) -> Result<()> {
        self.ready_for_names()?;
        ensure!(!names.is_empty() && !self.files.review, "请先选择文件");
        let requested = names.iter().collect::<std::collections::HashSet<_>>();
        let sources = self
            .files
            .entries
            .iter()
            .filter(|r| requested.contains(&r.name))
            .map(|r| r.path.clone())
            .collect::<Vec<_>>();
        ensure!(
            sources.len() == names.len() && requested.len() == names.len(),
            "重复或未知的文件名"
        );
        self.files.clip = Some(Clip { sources, cut });
        self.files.clear_selection();
        self.message = None;
        self.error = None;
        cx.notify();
        Ok(())
    }
    pub(in crate::workspace) fn preview_paste(&mut self, cx: &mut Context<Self>) -> Result<()> {
        self.ready_for_names()?;
        ensure!(
            self.files.clip.is_some() && self.files.path.is_some(),
            "请先复制或剪切，再打开目标目录"
        );
        self.files.clear_selection();
        self.files.review = true;
        self.inspect_merge(cx);
        self.error = None;
        cx.notify();
        Ok(())
    }
    pub(in crate::workspace) fn set_conflict(
        &mut self,
        name: &str,
        skip: bool,
        cx: &mut Context<Self>,
    ) -> Result<()> {
        let f = &mut self.files;
        ensure!(f.review && !f.busy && !f.loading, "请先预览粘贴");
        if let Some(plan) = &f.merge.plan {
            let path = plan
                .entries
                .iter()
                .find(|item| {
                    item.existing.is_some()
                        && item
                            .to
                            .strip_prefix(f.path.as_ref().unwrap())
                            .ok()
                            .and_then(|v| v.to_str())
                            == Some(name)
                })
                .context("无效的冲突文件名")?
                .from
                .clone();
            f.merge.replace.remove(&path);
            if skip {
                f.skip_paste.insert(path);
            } else {
                f.skip_paste.remove(&path);
            }
            cx.notify();
            return Ok(());
        }
        let clip = f.clip.as_ref().context("剪贴板为空")?;
        let path = clip
            .sources
            .iter()
            .find(|p| p.file_name().and_then(|x| x.to_str()) == Some(name))
            .context("无效的来源名称")?;
        let key = name.to_lowercase();
        ensure!(f.entries.iter().any(|r| r.key == key), "此文件没有名称冲突");
        if skip {
            f.skip_paste.insert(path.clone());
        } else {
            f.skip_paste.remove(path);
        }
        cx.notify();
        Ok(())
    }
    pub(super) fn selected_names(&self) -> Vec<String> {
        self.files
            .entries
            .iter()
            .filter(|r| self.files.selected.contains(&r.path))
            .map(|r| r.name.clone())
            .collect()
    }
    pub(super) fn paste_panel(&self, clip: &Clip, dir: &PathBuf, cx: &mut Context<Self>) -> Div {
        let count = clip.sources.len();
        let current = self
            .files
            .entries
            .iter()
            .map(|r| r.key.as_str())
            .collect::<std::collections::HashSet<_>>();
        let source = clip.sources[0].parent().unwrap_or(&clip.sources[0]);
        let same = clip.cut && source.as_os_str().eq_ignore_ascii_case(dir.as_os_str());
        let conflict = |p: &PathBuf| {
            current.contains(
                p.file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_lowercase()
                    .as_str(),
            )
        };
        let conflicts = clip.sources.iter().filter(|p| conflict(p)).count();
        let folder_name = |p: &std::path::Path| {
            p.file_name()
                .unwrap_or(p.as_os_str())
                .to_string_lossy()
                .into_owned()
        };
        let title = if same {
            "已在当前文件夹"
        } else if conflicts > 0 {
            "文件名冲突"
        } else if clip.cut {
            "移动到此处"
        } else {
            "复制到此处"
        };
        let location = |id: &'static str, p: &std::path::Path| {
            let full = p.display().to_string();
            div()
                .id(id)
                .min_w_0()
                .truncate()
                .text_sm()
                .tooltip(move |w, cx| component::tooltip::Tooltip::new(full.clone()).build(w, cx))
                .child(folder_name(p))
        };
        div()
            .flex()
            .flex_col()
            .min_h_0()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .px_5()
                    .pt_4()
                    .child(
                        div()
                            .rounded_lg()
                            .bg(palette::ink(TINT))
                            .text_color(palette::ink(ACCENT))
                            .size(px(34.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(
                                Icon::default()
                                    .data(if clip.cut { CUT } else { COPY })
                                    .size(px(19.)),
                            ),
                    )
                    .child(
                        div()
                            .flex_1()
                            .text_lg()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(palette::tr(title)),
                    )
                    .child(
                        div()
                            .id("dismiss-paste")
                            .cursor_pointer()
                            .rounded_md()
                            .size(px(28.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_lg()
                            .text_color(palette::ink(MUTED))
                            .hover(|s| s.bg(palette::ink(TINT)))
                            .child("×")
                            .on_click(
                                cx.listener(|this, _, w, cx| this.dismiss_file_dialog(w, cx)),
                            ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_5()
                    .mt_3()
                    .text_sm()
                    .text_color(palette::ink(MUTED))
                    .child(palette::tr(if clip.cut { "移动" } else { "复制" }))
                    .child(location("source-dir", source))
                    .child("→")
                    .child(location("target-dir", dir)),
            )
            .child(div().px_5().mt_2().text_sm().child(if same {
                "所选项目已在此目录中，无需移动。".into()
            } else if conflicts == 1 && count == 1 {
                "目标中已有同名项目。保留两份会自动给新副本编号。".into()
            } else if conflicts > 0 {
                format!("共 {count} 项，{conflicts} 项同名。原文件不会被覆盖。")
            } else {
                format!("共 {count} 项")
            }))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_5()
                    .when(conflicts > 1 && !same, |d| {
                        d.child(action("全部跳过同名", MUTED).on_click(cx.listener(
                            |this, _, _, cx| {
                                if let Some(c) = &this.files.clip {
                                    let keys = this
                                        .files
                                        .entries
                                        .iter()
                                        .map(|r| r.key.as_str())
                                        .collect::<std::collections::HashSet<_>>();
                                    this.files.skip_paste = c
                                        .sources
                                        .iter()
                                        .filter(|p| {
                                            keys.contains(
                                                p.file_name()
                                                    .unwrap_or_default()
                                                    .to_string_lossy()
                                                    .to_lowercase()
                                                    .as_str(),
                                            )
                                        })
                                        .cloned()
                                        .collect();
                                    cx.notify()
                                }
                            },
                        )))
                        .child(action("全部保留两份", ACCENT).on_click(cx.listener(
                            |this, _, _, cx| {
                                this.files.skip_paste.clear();
                                cx.notify()
                            },
                        )))
                    }),
            )
            .child(
                div()
                    .id("paste-preview")
                    .mx_5()
                    .my_3()
                    .rounded_lg()
                    .bg(palette::ink(0xf6f8fc))
                    .max_h(px(192.))
                    .min_h_0()
                    .overflow_y_scroll()
                    .children(clip.sources.iter().enumerate().map(|(i, p)| {
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .py_2()
                            .text_sm()
                            .id(("conflict", i))
                            .px_3()
                            .child(
                                Icon::default()
                                    .data(FILE)
                                    .size(px(16.))
                                    .text_color(palette::ink(MUTED)),
                            )
                            .when(i + 1 < count, |d| {
                                d.border_b_1().border_color(palette::ink(LINE))
                            })
                            .child(
                                div().flex_1().min_w_0().truncate().child(
                                    p.file_name()
                                        .unwrap_or_default()
                                        .to_string_lossy()
                                        .into_owned(),
                                ),
                            )
                            .when(!same && conflict(p), |d| {
                                let skip = self.files.skip_paste.contains(p);
                                d.children([("跳过", true), ("保留两份", false)].map(
                                    |(label, value)| {
                                        let path = p.clone();
                                        div()
                                            .rounded_lg()
                                            .when(skip == value, |d| d.bg(palette::ink(TINT)))
                                            .child(
                                                action(
                                                    label,
                                                    if skip == value { ACCENT } else { MUTED },
                                                )
                                                .on_click(cx.listener(move |this, _, w, cx| {
                                                    this.invoke(
                                                        Command::SetPasteConflict {
                                                            name: path
                                                                .file_name()
                                                                .unwrap_or_default()
                                                                .to_string_lossy()
                                                                .into_owned(),
                                                            skip: value,
                                                        },
                                                        w,
                                                        cx,
                                                    );
                                                })),
                                            )
                                    },
                                ))
                            })
                    })),
            )
            .child(
                dialog::footer()
                    .when(count > 1, |d| {
                        d.child(
                            div()
                                .flex_1()
                                .text_xs()
                                .text_color(palette::ink(MUTED))
                                .child(format!("已跳过 {} 项", self.files.skip_paste.len())),
                        )
                    })
                    .child(self.cancel_button(cx))
                    .when(!same, |d| {
                        d.child(
                            primary(if self.files.skip_paste.len() == count {
                                "完成"
                            } else if clip.cut {
                                "确认移动"
                            } else {
                                "确认复制"
                            })
                            .on_click(cx.listener(
                                move |this, _, w, cx| {
                                    if this.files.skip_paste.len() == count {
                                        this.dismiss_file_dialog(w, cx);
                                    } else {
                                        this.commit_paste(
                                            if conflicts > 0 {
                                                transfer::Conflict::KeepBoth
                                            } else {
                                                transfer::Conflict::Skip
                                            },
                                            w,
                                            cx,
                                        )
                                    }
                                },
                            )),
                        )
                    }),
            )
    }
    pub(super) fn commit_paste(
        &mut self,
        policy: transfer::Conflict,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let f = &mut self.files;
        if !f.review || f.busy || f.loading {
            return;
        }
        let (Some(mut clip), Some(dir)) = (f.clip.clone(), f.path.clone()) else {
            return;
        };
        if f.merge.checking() {
            return;
        }
        if let Some(plan) = &f.merge.plan {
            if self
                .panels
                .iter()
                .filter_map(|p| p.doc.path.as_ref())
                .any(|path| {
                    plan.entries.iter().any(|e| {
                        f.merge.replace.contains(&e.from)
                            && e.to
                                .to_string_lossy()
                                .eq_ignore_ascii_case(&path.to_string_lossy())
                    })
                })
            {
                self.error = Some("请先关闭将被替换的编辑器文档".into());
                cx.notify();
                return;
            }
        }
        let count = clip.sources.len();
        clip.sources.retain(|p| !f.skip_paste.contains(p));
        if clip.sources.is_empty() {
            return;
        }
        if clip.cut
            && self.panels.iter().any(|p| {
                p.doc
                    .path
                    .as_ref()
                    .is_some_and(|path| clip.sources.iter().any(|root| path.starts_with(root)))
            })
        {
            self.error = Some("请先关闭选中的编辑器文档".into());
            cx.notify();
            return;
        }
        f.review = false;
        f.busy = true;
        f.cancel = Default::default();
        let cancel = f.cancel.clone();
        let generation = f.generation;
        let skip = std::mem::take(&mut f.skip_paste);
        let merge = std::mem::take(&mut f.merge);
        let merged = merge.plan.is_some();
        let skipped = skip.len();
        let cut = clip.cut;
        let target = dir.clone();
        let (tx, rx) = async_channel::bounded(1);
        std::thread::spawn(move || {
            if let Some(plan) = merge.plan {
                let _ = tx.send_blocking(plan.commit(cut, &skip, &merge.replace, &cancel));
                return;
            }
            let _ = tx.send_blocking(transfer::paste(
                if cut {
                    Operation::Move
                } else {
                    Operation::Copy
                },
                &clip.sources,
                &target,
                policy,
                &cancel,
            ));
        });
        cx.notify();
        cx.spawn_in(w, async move |weak, cx| {
            let result = rx
                .recv()
                .await
                .context("粘贴中断，请检查目录")
                .and_then(|r| r);
            let _ = weak.update_in(cx, |this, w, cx| {
                this.files.busy = false;
                if cut && result.is_ok() {
                    this.files.clip = None;
                }
                cx.notify();
                if this.page != Page::Files || this.files.generation != generation {
                    return;
                }
                this.browse(dir, w, cx);
                match result {
                    Ok(n) => {
                        this.message = Some(format!(
                            "已完成 {n} 项 · 跳过 {} 项",
                            if merged { skipped } else { count - n }
                        ))
                    }
                    Err(e) => this.error = Some(e.to_string()),
                }
            });
        })
        .detach()
    }
    pub(in crate::workspace) fn add_visible_directory(
        &mut self,
        child: Option<String>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<()> {
        self.ready_for_names()?;
        let dir = if let Some(name) = child {
            self.matching_files(cx)
                .into_iter()
                .skip(self.files.offset)
                .take(PAGE_SIZE)
                .find(|row| row.folder && row.name == name)
                .context("请指定当前列表中的文件夹")?
                .path
                .clone()
        } else {
            self.files.path.clone().context("请先打开目录")?
        };
        let paths = transfer::picker::selection(vec![dir], true, 1)?;
        self.add_editor_roots(paths, w, cx)
    }
    pub(super) fn background_menu(
        &self,
        cx: &mut Context<Self>,
    ) -> impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + use<> {
        let weak = cx.weak_entity();
        let generation = self.files.generation;
        let folder = self.files.path.clone();
        let paste = self.files.clip.is_some();
        move |mut menu, _, _| {
            let Some(dir) = &folder else { return menu };
            for label in [
                "新建文件夹",
                "新建文件",
                "粘贴",
                "加入编辑器工作区",
                "在此打开 CMD",
                "在资源管理器中打开",
                "复制路径",
                "刷新",
            ] {
                let weak = weak.clone();
                let dir = dir.clone();
                if label == "粘贴" {
                    menu = menu.separator()
                }
                menu = menu.item(
                    PopupMenuItem::new(palette::tr(label))
                        .disabled(label == "粘贴" && !paste)
                        .on_click(move |_, w, cx| {
                            let _ = weak.update(cx, |this, cx| {
                                if this.files.generation != generation
                                    || this.ready_for_names().is_err()
                                {
                                    return;
                                }
                                match label {
                                    "加入编辑器工作区" => this.invoke(
                                        Command::AddFolderToEditor { child: None },
                                        w,
                                        cx,
                                    ),
                                    "在此打开 CMD" => this.project_cmd(dir.clone(), w, cx),
                                    "在资源管理器中打开" => cx.open_with_system(&dir),
                                    "新建文件夹" => this.invoke(
                                        Command::PreviewFileCreate {
                                            directory: true,
                                            name: None,
                                        },
                                        w,
                                        cx,
                                    ),
                                    "新建文件" => this.invoke(
                                        Command::PreviewFileCreate {
                                            directory: false,
                                            name: None,
                                        },
                                        w,
                                        cx,
                                    ),
                                    "粘贴" => this.invoke(Command::PreviewPaste {}, w, cx),
                                    "复制路径" => cx.write_to_clipboard(
                                        ClipboardItem::new_string(dir.display().to_string()),
                                    ),
                                    _ => this.browse(dir.clone(), w, cx),
                                }
                            });
                        }),
                );
            }
            menu
        }
    }
    pub(super) fn file_menu(
        &self,
        path: PathBuf,
        folder: bool,
        cx: &mut Context<Self>,
    ) -> impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + use<> {
        let weak = cx.weak_entity();
        let generation = self.files.generation;
        let pinned = self.files.pinned(&path);
        let mut labels = vec!["打开", "用系统应用打开"];
        #[cfg(windows)]
        if !folder {
            labels.push("打开方式…");
        }
        if !folder && super::office::delimited(&path) {
            labels.push("用代码编辑器打开");
        }
        if folder {
            labels.extend([
                "在新标签中打开",
                "加入编辑器工作区",
                "在此打开 CMD",
                if pinned {
                    "取消收藏"
                } else {
                    "收藏文件夹"
                },
            ]);
        }
        labels.push("压缩为 ZIP");
        if !folder
            && path
                .extension()
                .is_some_and(|s| s.eq_ignore_ascii_case("zip"))
        {
            labels.push("解压 ZIP");
        }
        labels.extend(["复制路径", "剪切", "复制", "重命名", "移入回收站"]);
        move |mut menu, _, _| {
            for &label in &labels {
                if matches!(label, "剪切" | "移入回收站") {
                    menu = menu.separator();
                }
                let path = path.clone();
                let weak = weak.clone();
                menu = menu.item(PopupMenuItem::new(palette::tr(label)).on_click(
                    move |_, w, cx| {
                        let _ = weak.update(cx, |this, cx| {
                            if this.files.generation != generation
                                || this.ready_for_names().is_err()
                            {
                                return;
                            }
                            this.files.picks = Default::default();
                            if !this.files.selected.contains(&path) {
                                this.files.selected.clear();
                                this.files.selected.insert(path.clone());
                            }
                            this.files.confirm_batch = false;
                            let names = this.selected_names();
                            match label {
                                "用代码编辑器打开" => match Document::open(path.clone()) {
                                    Ok(doc) => this.show_doc(doc, w, cx),
                                    Err(e) => {
                                        this.error = Some(e.to_string());
                                        cx.notify();
                                    }
                                },
                                "用系统应用打开" => this.system_open(path.clone(), false, cx),
                                "打开方式…" => this.system_open(path.clone(), true, cx),
                                "打开" => this.open_entry(path.clone(), folder, w, cx),
                                "加入编辑器工作区" => this.invoke(
                                    Command::AddFolderToEditor {
                                        child: Some(
                                            path.file_name()
                                                .unwrap_or_default()
                                                .to_string_lossy()
                                                .into_owned(),
                                        ),
                                    },
                                    w,
                                    cx,
                                ),
                                "在此打开 CMD" => this.project_cmd(path.clone(), w, cx),
                                "在新标签中打开" => {
                                    this.invoke(Command::NewFileTab {}, w, cx);
                                    this.browse(path.clone(), w, cx)
                                }
                                "收藏文件夹" | "取消收藏" => this.invoke(
                                    Command::SetFolderFavorite {
                                        child: Some(
                                            path.file_name()
                                                .unwrap_or_default()
                                                .to_string_lossy()
                                                .into_owned(),
                                        ),
                                        favorite: !pinned,
                                    },
                                    w,
                                    cx,
                                ),
                                "复制路径" => cx.write_to_clipboard(ClipboardItem::new_string(
                                    path.display().to_string(),
                                )),
                                "剪切" | "复制" => this.invoke(
                                    Command::StageFiles {
                                        names,
                                        cut: label == "剪切",
                                    },
                                    w,
                                    cx,
                                ),
                                "压缩为 ZIP" | "解压 ZIP" => this.invoke(
                                    Command::PreviewArchive {
                                        names,
                                        extract: label == "解压 ZIP",
                                    },
                                    w,
                                    cx,
                                ),
                                "重命名" => {
                                    this.invoke(Command::PreviewFileRename { names }, w, cx)
                                }
                                "移入回收站" => {
                                    this.invoke(Command::PreviewRecycle { names }, w, cx)
                                }
                                _ => {}
                            }
                            cx.notify();
                        });
                    },
                ));
            }
            menu
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::FileRow;
    use super::{Page, Store, Workspace};
    use gpui_kit::{
        AppContext, Keystroke, TestAppContext, base::Root, px, size, test::TestWindowExt,
    };

    #[gpui_kit::test]
    fn file_menu_and_paste(cx: &mut TestAppContext) {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("示例.txt");
        std::fs::write(&path, "demo").unwrap();
        cx.update(gpui_kit::init);
        let mut workspace = None;
        let handle = cx.open_window(size(px(1100.), px(740.)), |w, cx| {
            let view = cx.new(|cx| Workspace::new(Store::temporary().unwrap(), w, cx));
            view.update(cx, |this, cx| {
                this.navigate(Page::Files, w, cx);
                this.files.path = Some(temp.path().to_owned());
                this.files.entries = std::fs::read_dir(temp.path())
                    .unwrap()
                    .flatten()
                    .map(FileRow::read)
                    .collect();
            });
            workspace = Some(view.clone());
            Root::new(view, w, cx)
        });
        let view = workspace.unwrap();
        cx.update_window(handle.into(), |_, w, cx| {
            w.render_frame(cx);
            w.click(("file", 0usize), cx);
            assert_eq!(view.read(cx).files.selected.len(), 1);
            w.dispatch_keystroke(Keystroke::parse("ctrl-c").unwrap(), cx);
            assert!(view.read(cx).files.clip.is_some());
            w.dispatch_keystroke(Keystroke::parse("ctrl-v").unwrap(), cx);
            assert!(view.read(cx).files.review);
            w.render_frame(cx);
            w.click("跳过", cx);
            assert_eq!(view.read(cx).files.skip_paste.len(), 1);
            w.click("保留两份", cx);
            assert!(view.read(cx).files.skip_paste.is_empty());
            assert!(w.try_find("file-modal").is_some());
            w.dispatch_keystroke(Keystroke::parse("escape").unwrap(), cx);
            assert!(!view.read(cx).files.review);
            assert!(view.read(cx).file_focus.is_focused(w));
            w.render_frame(cx);
            w.dispatch_keystroke(Keystroke::parse("ctrl-v").unwrap(), cx);
            w.render_frame(cx);
            w.click("取消", cx);
            assert!(!view.read(cx).files.review);
            w.render_frame(cx);
            w.right_click(("file", 0usize), cx);
        })
        .unwrap();
        // GPUI creates the popup in a deferred window callback.
        cx.run_until_parked();
        cx.update_window(handle.into(), |_, w, cx| {
            w.render_frame(cx);
            assert!(w.try_find("popup-menu").is_some());
            w.dispatch_keystroke(Keystroke::parse("escape").unwrap(), cx);
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(handle.into(), |_, w, cx| {
            w.render_frame(cx);
            assert!(w.try_find("popup-menu").is_none());
            w.right_click("file-list", cx);
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(handle.into(), |_, w, cx| {
            w.render_frame(cx);
            assert!(w.try_find("popup-menu").is_some());
        })
        .unwrap();
        assert_eq!(std::fs::read_to_string(path).unwrap(), "demo");
        assert_eq!(std::fs::read_dir(temp.path()).unwrap().count(), 1);
    }
}
