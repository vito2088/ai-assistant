use super::*;
use crate::services::remote::{self, Job};
use crate::workspace::appearance as palette;
use std::sync::Arc;

enum Edit {
    Rename(String, Entity<InputState>),
    Remove(String),
    Mkdir(Entity<InputState>),
}
#[derive(Default)]
pub(super) struct Remote {
    pub(super) open: bool,
    busy: bool,
    progress: Option<Arc<remote::Progress>>,
    edit: Option<Edit>,
    offset: usize,
    host: String,
    path: String,
    rows: Vec<remote::Entry>,
    status: String,
}
impl Workspace {
    pub(in crate::workspace) fn remote_state(&self) -> Value {
        let r = &self.terminals.sftp;
        let transfer = r.progress.as_ref().map(|p| {
            let (done, total) = p.bytes();
            json!({"done":done,"total":total,"cancelling":p.cancelling()})
        });
        json!({"open":r.open && self.page==Page::Terminal,"busy":r.busy,"items":r.rows.len(),"offset":r.offset,"confirming":matches!(r.edit,Some(Edit::Remove(_))),"transfer":transfer})
    }
    fn remote_job(&mut self, host: String, path: String, job: Job, cx: &mut Context<Self>) {
        let state = &mut self.terminals.sftp;
        if state.busy {
            return;
        }
        state.edit = None;
        state.busy = true;
        state.status = "正在连接…".into();
        let refresh = matches!(
            job,
            Job::Upload(_) | Job::Rename(..) | Job::Remove(_) | Job::Mkdir(_)
        );
        let list = matches!(job, Job::List);
        let total = match &job {
            Job::Download(name, _) => state
                .rows
                .iter()
                .find(|r| &r.name == name)
                .map_or(0, |r| r.size),
            _ => 0,
        };
        let progress = Arc::new(remote::Progress::new(matches!(job, Job::Upload(_)), total));
        if matches!(job, Job::Upload(_) | Job::Download(..)) {
            state.progress = Some(progress.clone());
            let watch = progress.clone();
            cx.spawn(async move |weak, cx| {
                let mut last = watch.bytes();
                loop {
                    cx.background_executor()
                        .timer(std::time::Duration::from_millis(150))
                        .await;
                    if weak
                        .update(cx, |this, cx| {
                            let r = &this.terminals.sftp;
                            if !r.progress.as_ref().is_some_and(|p| Arc::ptr_eq(&watch, p)) {
                                return false;
                            }
                            if r.open && watch.bytes() != last {
                                last = watch.bytes();
                                cx.notify();
                            }
                            true
                        })
                        .ok()
                        != Some(true)
                    {
                        break;
                    }
                }
            })
            .detach();
        }
        let (tx, rx) = async_channel::bounded(1);
        std::thread::spawn(move || {
            let result = remote::execute(&host, &path, job, &progress);
            let _ = tx.send_blocking((host, path, result));
        });
        cx.spawn(async move |weak, cx| {
            let result = rx.recv().await;
            let _ = weak.update(cx, |this, cx| {
                let r = &mut this.terminals.sftp;
                r.busy = false;
                r.progress = None;
                cx.notify();
                let Ok((host, path, result)) = result else {
                    r.status = "连接中断".into();
                    return;
                };
                match result {
                    Err(e) => r.status = format!("{e}"),
                    Ok(rows) if list => {
                        r.offset = 0;
                        r.host = host;
                        r.path = path;
                        r.rows = rows;
                        r.status = format!("{} 项", r.rows.len())
                    }
                    Ok(_) if refresh => {
                        r.rows.clear();
                        r.offset = 0;
                        this.remote_job(host, path, Job::List, cx)
                    }
                    Ok(_) => r.status = "下载完成".into(),
                }
            });
        })
        .detach();
        cx.notify()
    }
    pub(super) fn toggle_remote(&mut self, cx: &mut Context<Self>) {
        let r = &mut self.terminals.sftp;
        r.edit = None;
        r.open = !r.open;
        if r.open && !r.busy {
            let host = self.terminals.remote.read(cx).value().trim().to_owned();
            if host != r.host {
                r.host.clear();
                r.path.clear();
                r.rows.clear()
            }
            self.remote_job(host, ".".into(), Job::List, cx)
        }
        cx.notify()
    }
    fn transfer_remote(&self, download: Option<String>, cx: &mut Context<Self>) {
        let r = &self.terminals.sftp;
        if r.busy {
            return;
        }
        let host = r.host.clone();
        let path = r.path.clone();
        if let Some(name) = download {
            let dir = dirs::download_dir()
                .or_else(dirs::home_dir)
                .unwrap_or_else(std::env::temp_dir);
            let picker = cx.prompt_for_new_path(&dir, Some(&name));
            cx.spawn(async move |weak, cx| {
                if let Ok(Ok(Some(target))) = picker.await {
                    let _ = weak.update(cx, |this, cx| {
                        this.remote_job(host, path, Job::Download(name, target), cx)
                    });
                }
            })
            .detach();
        } else {
            let picker = cx.prompt_for_paths(PathPromptOptions {
                files: true,
                directories: false,
                multiple: false,
                prompt: Some(format!("上传到 {host} · {path}").into()),
            });
            cx.spawn(async move |weak, cx| {
                if let Ok(Ok(Some(paths))) = picker.await
                    && let Some(source) = paths.into_iter().next()
                {
                    let _ = weak.update(cx, |this, cx| {
                        this.remote_job(host, path, Job::Upload(source), cx)
                    });
                }
            })
            .detach();
        }
    }
    fn remote_edit(&self, e: &Edit, cx: &Context<Self>) -> Div {
        let mut row = div()
            .flex()
            .items_center()
            .gap_2()
            .p_2()
            .rounded_lg()
            .bg(palette::ink(TINT));
        match e {
            Edit::Remove(name) => {
                row = row.child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_color(palette::ink(RED))
                        .child(format!("永久删除远程文件 {name}？无法撤销。")),
                )
            }
            Edit::Rename(_, field) | Edit::Mkdir(field) => {
                row = row.child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(Input::new(field).id("remote-name")),
                )
            }
        }
        row.child(
            action(
                if matches!(e, Edit::Remove(_)) {
                    "确认删除"
                } else {
                    "确定"
                },
                if matches!(e, Edit::Remove(_)) {
                    RED
                } else {
                    ACCENT
                },
            )
            .on_click(cx.listener(|this, _, _, cx| {
                let r = &this.terminals.sftp;
                if !r.open || r.busy {
                    return;
                }
                let job = match &r.edit {
                    Some(Edit::Remove(name)) => Job::Remove(name.clone()),
                    Some(Edit::Rename(name, field)) => {
                        Job::Rename(name.clone(), field.read(cx).value().to_string())
                    }
                    Some(Edit::Mkdir(field)) => Job::Mkdir(field.read(cx).value().to_string()),
                    None => return,
                };
                this.remote_job(r.host.clone(), r.path.clone(), job, cx)
            })),
        )
        .child(
            action("取消", MUTED).on_click(cx.listener(|this, _, _, cx| {
                this.terminals.sftp.edit = None;
                cx.notify()
            })),
        )
    }
    pub(super) fn remote_view(&self, cx: &mut Context<Self>) -> Div {
        let r = &self.terminals.sftp;
        let list = |label, path: String| {
            let host = r.host.clone();
            action(label, ACCENT).on_click(cx.listener(move |this, _, _, cx| {
                this.remote_job(host.clone(), path.clone(), Job::List, cx)
            }))
        };
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .gap_2()
            .text_sm()
            .child(
                div()
                    .flex()
                    .gap_2()
                    .items_center()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .child(format!("{}  ·  {}", r.host, r.path)),
                    )
                    .when_some(r.progress.as_ref().filter(|p| !p.cancelling()), |d, p| {
                        let p = p.clone();
                        d.child(action("取消传输", RED).on_click(cx.listener(
                            move |_, _, _, cx| {
                                p.cancel();
                                cx.notify();
                            },
                        )))
                    })
                    .when(!r.busy && !r.host.is_empty(), |d| {
                        d.when_some(r.path.rsplit_once('/'), |d, (parent, _)| {
                            d.child(list("上一级", parent.to_owned()))
                        })
                        .child(list("刷新", r.path.clone()))
                        .child(
                            action("新目录", ACCENT).on_click(cx.listener(|this, _, w, cx| {
                                this.terminals.sftp.edit = Some(Edit::Mkdir(cx.new(|cx| {
                                    InputState::new(w, cx).placeholder(palette::tr("目录名称"))
                                })));
                                cx.notify()
                            })),
                        )
                        .child(
                            primary("上传文件").on_click(
                                cx.listener(|this, _, _, cx| this.transfer_remote(None, cx)),
                            ),
                        )
                    }),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(palette::ink(MUTED))
                    .child(match &r.progress {
                        None => r.status.clone(),
                        Some(p) if p.cancelling() => "正在取消…".into(),
                        Some(p) => {
                            let (done, total) = p.bytes();
                            let kind = p.direction();
                            if total == 0 {
                                format!("{kind} · {done} 字节")
                            } else {
                                format!(
                                    "{kind} · {:.0}% · {done} / {total} 字节",
                                    (done as f64 / total as f64).min(1.) * 100.
                                )
                            }
                        }
                    }),
            )
            .when_some(r.edit.as_ref(), |d, e| d.child(self.remote_edit(e, cx)))
            .when(r.rows.len() > 100, |d| {
                d.child(
                    div()
                        .flex()
                        .gap_2()
                        .items_center()
                        .child(format!("第 {} 页", r.offset / 100 + 1))
                        .when(r.offset > 0, |d| {
                            d.child(action("上页", ACCENT).on_click(cx.listener(
                                |this, _, _, cx| {
                                    let r = &mut this.terminals.sftp;
                                    r.offset = r.offset.saturating_sub(100);
                                    r.edit = None;
                                    cx.notify()
                                },
                            )))
                        })
                        .when(r.offset + 100 < r.rows.len(), |d| {
                            d.child(action("下页", ACCENT).on_click(cx.listener(
                                |this, _, _, cx| {
                                    let r = &mut this.terminals.sftp;
                                    r.offset += 100;
                                    r.edit = None;
                                    cx.notify()
                                },
                            )))
                        }),
                )
            })
            .child(
                div()
                    .id(("remote-files", r.offset))
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .children(r.rows.iter().enumerate().skip(r.offset).take(100).map(
                        |(i, row)| {
                            let name = row.name.clone();
                            div()
                                .id(("remote-row", i))
                                .flex()
                                .items_center()
                                .py_1()
                                .px_2()
                                .gap_2()
                                .rounded_lg()
                                .hover(|s| s.bg(palette::ink(TINT)))
                                .child(div().flex_1().min_w_0().truncate().child(row.name.clone()))
                                .when(!r.busy, |d| {
                                    let old = row.name.clone();
                                    let remove = old.clone();
                                    d.child(action("改名", ACCENT).on_click(cx.listener(
                                        move |this, _, w, cx| {
                                            let field = cx.new(|cx| InputState::new(w, cx));
                                            field.update(cx, |s, cx| {
                                                s.set_value(old.clone(), w, cx)
                                            });
                                            this.terminals.sftp.edit =
                                                Some(Edit::Rename(old.clone(), field));
                                            cx.notify()
                                        },
                                    )))
                                    .when(!row.dir, |d| {
                                        d.child(action("删除", RED).on_click(cx.listener(
                                            move |this, _, _, cx| {
                                                this.terminals.sftp.edit =
                                                    Some(Edit::Remove(remove.clone()));
                                                cx.notify()
                                            },
                                        )))
                                    })
                                })
                                .when(row.dir, |d| {
                                    d.child(list("打开目录", format!("{}/{}", r.path, row.name)))
                                })
                                .when(!row.dir, |d| {
                                    d.child(
                                        div()
                                            .text_xs()
                                            .text_color(palette::ink(MUTED))
                                            .child(format!("{} B", row.size)),
                                    )
                                    .child(
                                        action("下载", ACCENT).on_click(cx.listener(
                                            move |this, _, _, cx| {
                                                this.transfer_remote(Some(name.clone()), cx)
                                            },
                                        )),
                                    )
                                })
                        },
                    )),
            )
    }
}
