use super::*;
use anyhow::{Result, ensure};
use transfer::archive;

impl Files {
    pub(in crate::workspace) fn archive_state(&self) -> serde_json::Value {
        serde_json::json!({"preview":self.archive.is_some(),"extract":self.archive,"count":if self.archive.is_some(){self.selected.len()}else{0},"running":self.archiving,"completed":self.archive_completed,"total":self.archive_total,"failed":self.archive_failed,"bytes":self.archive_bytes,"total_bytes":self.archive_size,"cancelled":self.archive_cancelled})
    }
    pub(in crate::workspace) fn cancel_archive(
        &mut self,
        cx: &mut Context<Workspace>,
    ) -> Result<()> {
        if self.archiving {
            self.cancel
                .store(true, std::sync::atomic::Ordering::Relaxed);
            cx.notify();
            return Ok(());
        }
        ensure!(self.archive.take().is_some(), "没有 ZIP 预览");
        self.selected.clear();
        self.archive_total = 0;
        cx.notify();
        Ok(())
    }
}
impl Workspace {
    pub(in crate::workspace) fn preview_archive(
        &mut self,
        names: Vec<String>,
        extract: bool,
        cx: &mut Context<Self>,
    ) -> Result<()> {
        self.ready_for_names()?;
        let set = names.iter().collect::<std::collections::HashSet<_>>();
        let selected = self
            .files
            .entries
            .iter()
            .filter(|r| set.contains(&r.name) && (!extract || !r.folder))
            .map(|r| r.path.clone())
            .collect::<std::collections::BTreeSet<_>>();
        ensure!(
            !selected.is_empty() && selected.len() == names.len() && set.len() == names.len(),
            "存在无效或重复的文件名"
        );
        let mut targets = std::collections::HashSet::new();
        for p in &selected {
            let out = archive::destination(p, extract)?;
            ensure!(
                targets.insert(out.to_string_lossy().to_lowercase()),
                "输出名称重复"
            );
        }
        self.files.clear_selection();
        self.files.selected = selected;
        self.files.archive = Some(extract);
        self.files.archive_completed = 0;
        self.files.archive_total = self.files.selected.len();
        self.files.archive_failed = false;
        self.files.archive_cancelled = false;
        self.files.archive_size = None;
        self.files.archive_bytes = 0;
        self.error = None;
        self.message = None;
        cx.notify();
        Ok(())
    }
    pub(super) fn archive_panel(&self, extract: bool, cx: &mut Context<Self>) -> Div {
        let keys = self
            .files
            .entries
            .iter()
            .map(|r| r.key.as_str())
            .collect::<std::collections::HashSet<_>>();
        let mut conflict = false;
        let mut list = div()
            .id("zip-list")
            .max_h(px(210.))
            .min_h_0()
            .overflow_y_scroll();
        for path in &self.files.selected {
            let Ok(dest) = archive::destination(path, extract) else {
                continue;
            };
            let name = dest.file_name().unwrap_or_default().to_string_lossy();
            let taken = keys.contains(name.to_lowercase().as_str());
            conflict |= taken;
            list = list.child(
                div()
                    .flex()
                    .gap_2()
                    .items_center()
                    .border_b_1()
                    .border_color(palette::ink(LINE))
                    .py_2()
                    .text_sm()
                    .child(
                        div().flex_1().min_w_0().truncate().child(
                            path.file_name()
                                .unwrap_or_default()
                                .to_string_lossy()
                                .into_owned(),
                        ),
                    )
                    .child("→")
                    .child(div().flex_1().min_w_0().truncate().child(name.into_owned()))
                    .when(taken, |d| {
                        d.child(
                            div()
                                .text_color(palette::ink(RED))
                                .child(palette::tr("目标已存在")),
                        )
                    }),
            );
        }
        let path = self.files.path.as_ref().unwrap().display().to_string();
        div()
            .flex()
            .flex_col()
            .min_h_0()
            .gap_3()
            .child(
                div()
                    .px_5()
                    .pt_4()
                    .text_lg()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(palette::tr(if extract {
                        "解压 ZIP"
                    } else {
                        "压缩为 ZIP"
                    })),
            )
            .child(
                div()
                    .px_5()
                    .text_sm()
                    .truncate()
                    .text_color(palette::ink(MUTED))
                    .child(path.clone())
                    .id("archive-path")
                    .tooltip(move |w, cx| {
                        component::tooltip::Tooltip::new(path.clone()).build(w, cx)
                    }),
            )
            .child(list.mx_5())
            .child(
                dialog::footer()
                    .child(self.cancel_button(cx))
                    .when(!conflict, |d| {
                        d.child(
                            primary(if extract { "解压" } else { "压缩" })
                                .on_click(cx.listener(|this, _, w, cx| this.run_archive(w, cx))),
                        )
                    }),
            )
    }
    fn run_archive(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let f = &mut self.files;
        if f.busy || f.loading {
            return;
        }
        let (Some(extract), Some(folder)) = (f.archive.take(), f.path.clone()) else {
            return;
        };
        let sources = std::mem::take(&mut f.selected);
        let total = sources.len();
        let generation = f.generation;
        f.busy = true;
        f.archiving = true;
        f.cancel = Default::default();
        let cancel = f.cancel.clone();
        enum Update {
            Progress(u64, u64, usize),
            Failure(anyhow::Error, u64),
        }
        let (tx, rx) = async_channel::bounded(4);
        cx.background_executor()
            .spawn(async move {
                let mut done = 0u64;
                let worker: Result<()> = async {
                    let size = sources.iter().try_fold(0u64, |sum, p| -> Result<u64> {
                        sum.checked_add(archive::measure(p, extract, &cancel)?)
                            .ok_or_else(|| anyhow::anyhow!("文件总大小溢出"))
                    })?;

                    let mut last = std::time::Instant::now();
                    tx.send(Update::Progress(0, size, 0)).await?;
                    for (index, path) in sources.into_iter().enumerate() {
                        archive::run_with_progress(&path, extract, &cancel, &mut |n| {
                            done = done.saturating_add(n);
                            if last.elapsed().as_millis() >= 80 {
                                let _ = tx.try_send(Update::Progress(done, size, index));
                                last = std::time::Instant::now();
                            }
                        })?;
                        tx.send(Update::Progress(done, size, index + 1)).await?;
                    }
                    Ok(())
                }
                .await;
                if let Err(e) = worker {
                    let _ = tx.send(Update::Failure(e, done)).await;
                }
            })
            .detach();
        cx.notify();
        cx.spawn_in(w, async move |weak, cx| {
            let mut count = 0;
            let mut error = None;
            let mut cancelled = false;
            let mut interrupted_bytes = None;
            while let Ok(update) = rx.recv().await {
                match update {
                    Update::Failure(e, bytes) => {
                        interrupted_bytes = Some(bytes);
                        cancelled = e.is::<transfer::Cancelled>();
                        error = Some(e.to_string());
                        break;
                    }
                    Update::Progress(bytes, size, n) => {
                        count = n;
                        if weak
                            .update(cx, |this, cx| {
                                this.files.archive_completed = count;
                                this.files.archive_bytes = bytes;
                                this.files.archive_size = Some(size);
                                cx.notify();
                            })
                            .is_err()
                        {
                            return;
                        }
                    }
                }
            }
            if count != total && error.is_none() {
                error = Some("ZIP 操作中断，请检查目录".into());
            }
            let _ = weak.update_in(cx, |this, w, cx| {
                this.files.busy = false;
                this.files.archiving = false;
                if let Some(n) = interrupted_bytes {
                    this.files.archive_bytes = n;
                }
                this.files.archive_cancelled = cancelled;
                this.files.archive_failed = error.is_some() && !this.files.archive_cancelled;
                cx.notify();
                if this.files.generation == generation && this.page == Page::Files {
                    this.browse(folder, w, cx);
                    this.message = Some(if cancelled {
                        format!("已停止 · 已完成 {count} 项")
                    } else {
                        format!("已完成 {count} 项")
                    });
                    this.error = if cancelled { None } else { error };
                }
            });
        })
        .detach()
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::{Command, FileRow, Page, Store, Workspace};
    use gpui_kit::{AppContext, TestAppContext, base::Root, px, size, test::TestWindowExt};
    #[gpui_kit::test]
    fn zip_status_and_stop(cx: &mut TestAppContext) {
        let temp = tempfile::tempdir().unwrap();
        std::fs::write(temp.path().join("data"), vec![0; 1048576]).unwrap();
        cx.update(gpui_kit::init);
        let mut workspace = None;
        let window = cx.open_window(size(px(1024.), px(720.)), |w, cx| {
            let view = cx.new(|cx| Workspace::new(Store::temporary().unwrap(), w, cx));
            view.update(cx, |this, cx| {
                this.navigate(Page::Files, w, cx);
                this.files.path = Some(temp.path().to_owned());
                this.files.entries = temp
                    .path()
                    .read_dir()
                    .unwrap()
                    .flatten()
                    .map(FileRow::read)
                    .collect();
            });
            workspace = Some(view.clone());
            Root::new(view, w, cx)
        });
        let view = workspace.unwrap();
        for stop in [true, false] {
            cx.update_window(window.into(), |_, w, cx| {
                view.update(cx, |this, cx| {
                    this.dispatch(
                        Command::PreviewArchive {
                            names: vec!["data".into()],
                            extract: false,
                        },
                        w,
                        cx,
                    )
                    .unwrap();
                });
                w.render_frame(cx);
                if stop {
                    view.update(cx, |this, cx| {
                        this.run_archive(w, cx);
                        assert!(this.files.archiving);
                        this.dispatch(Command::CancelArchive {}, w, cx).unwrap();
                    });
                } else {
                    w.click("压缩", cx);
                }
            })
            .unwrap();
            cx.run_until_parked();
            cx.update(|cx| {
                let state = view.read(cx).files.archive_state();
                assert_eq!(state["running"], false);
                assert_eq!(state["failed"], false);
                assert_eq!(state["cancelled"], stop);
                assert_eq!(temp.path().join("data.zip").exists(), !stop);
                if !stop {
                    assert_eq!(state["bytes"], 1048576);
                    assert_eq!(state["total_bytes"], 1048576);
                }
            });
        }
    }
}
