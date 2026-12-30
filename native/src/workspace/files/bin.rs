use super::*;
use crate::services::recycle_bin::{self, RecycledItem};
#[derive(Default)]
pub(super) struct Bin {
    pub(super) open: bool,
    pub(super) query: String,
    pub(super) pending: Option<RecycledItem>,
    rows: Vec<RecycledItem>,
    request: Option<Arc<()>>,
    failure: Option<String>,
}
impl Bin {
    fn matches(&self, query: &str) -> Vec<(usize, &RecycledItem)> {
        self.rows
            .iter()
            .enumerate()
            .filter(|(_, row)| query.is_empty() || row.name.to_lowercase().contains(query))
            .collect()
    }
    fn can_empty(&self, query: &str) -> bool {
        self.open
            && self.request.is_none()
            && self.pending.is_none()
            && query.trim().is_empty()
            && !self.rows.is_empty()
    }
}
impl Workspace {
    #[cfg(windows)]
    pub(in crate::workspace) fn bin_command(
        &mut self,
        cmd: Command,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> anyhow::Result<serde_json::Value> {
        use anyhow::ensure;
        match cmd {
            Command::OpenRecycleBin {} => {
                self.ready_for_names()?;
                self.files.clear_selection();
                self.files.bin.open = true;
                self.files.bin.query = self.search.read(cx).value().to_string();
                self.search.update(cx, |s, cx| s.set_value("", w, cx));
                self.load_bin(None, cx);
            }
            Command::RefreshRecycleBin {} | Command::CloseRecycleBin {} => {
                let bin = &self.files.bin;
                ensure!(
                    self.page == Page::Files && bin.open && bin.pending.is_none(),
                    "请先返回回收站列表"
                );
                if matches!(cmd, Command::CloseRecycleBin {}) {
                    self.close_bin(w, cx);
                } else {
                    ensure!(bin.request.is_none(), "正在读取回收站");
                    self.load_bin(None, cx);
                }
            }
            Command::RecycleBinState {} => (),
            _ => anyhow::bail!("无效的回收站操作"),
        }
        let b = &self.files.bin;
        let query = self.search.read(cx).value().trim().to_lowercase();
        Ok(
            serde_json::json!({"open":b.open,"loading":b.request.is_some(),"count":b.rows.len(),"matched":b.matches(&query).len(),"confirming":b.pending.is_some(),"failed":b.failure.is_some()}),
        )
    }
    pub(super) fn close_bin(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let old = std::mem::take(&mut self.files.bin);
        self.files.offset = 0;
        if let Some(path) = self.files.path.clone() {
            self.browse(path, w, cx);
        }
        self.search
            .update(cx, |s, cx| s.set_value(old.query, w, cx));
        self.file_focus.focus(w, cx);
        cx.notify();
    }
    #[cfg(windows)]
    fn load_bin(&mut self, operation: Option<(isize, Option<String>)>, cx: &mut Context<Self>) {
        let token = Arc::new(());
        self.files.bin.request = Some(token.clone());
        self.files.bin.failure = None;
        self.files.bin.rows.clear();
        self.files.offset = 0;
        self.error = None;
        self.message = None;
        cx.notify();
        let (tx, rx) = async_channel::bounded(1);
        std::thread::spawn(move || {
            let error = operation.and_then(|(owner, id)| recycle_bin::modify(owner, id).err());
            let _ = tx.send_blocking((error, recycle_bin::list()));
        });
        cx.spawn(async move |weak, cx| {
            let result = rx.recv().await;
            let _ = weak.update(cx, |this, cx| {
                let b = &mut this.files.bin;
                if !b.request.as_ref().is_some_and(|v| Arc::ptr_eq(v, &token)) {
                    return;
                }
                b.request = None;
                match result {
                    Ok((error, Ok(rows))) => {
                        b.rows = rows;
                        this.error = error;
                    }
                    Ok((_, Err(e))) => b.failure = Some(e),
                    Err(_) => b.failure = Some("回收站读取中断，请刷新重试".into()),
                }
                cx.notify();
            });
        })
        .detach();
    }
    fn perform_bin_action(&mut self, empty: bool, w: &mut Window, cx: &mut Context<Self>) {
        #[cfg(windows)]
        {
            use raw_window_handle::{HasWindowHandle, RawWindowHandle};
            let b = &mut self.files.bin;
            if !b.open || b.request.is_some() {
                return;
            }
            let id = if empty {
                if !b.can_empty(&self.search.read(cx).value()) {
                    return;
                }
                None
            } else {
                let Some(id) = b.pending.as_ref().and_then(|r| r.id.clone()) else {
                    return;
                };
                Some(id)
            };
            let Some(RawWindowHandle::Win32(handle)) =
                HasWindowHandle::window_handle(w).ok().map(|h| h.as_raw())
            else {
                self.error = Some("无法取得窗口句柄".into());
                cx.notify();
                return;
            };
            b.pending = None;
            self.file_focus.focus(w, cx);
            self.load_bin(Some((handle.hwnd.get(), id)), cx);
        }
    }
    pub(super) fn bin_link(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("recycle-bin")
            .test_support()
            .flex()
            .flex_shrink_0()
            .items_center()
            .gap_2()
            .p_2()
            .rounded_lg()
            .cursor_pointer()
            .text_sm()
            .hover(|d| d.bg(palette::ink(TINT)))
            .when(self.files.bin.open, |d| {
                d.bg(palette::ink(TINT)).text_color(palette::ink(ACCENT))
            })
            .child(Icon::new(Glyph::Trash).size(px(16.)))
            .child("回收站")
            .on_click(cx.listener(|this, _, w, cx| {
                if !this.files.bin.open {
                    this.invoke(Command::OpenRecycleBin {}, w, cx)
                }
            }))
    }
    pub(super) fn restore_panel(&self, row: &RecycledItem, cx: &mut Context<Self>) -> Div {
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
                            .text_lg()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("还原到原位置？"),
                    )
                    .child(
                        div()
                            .id("restore-name")
                            .truncate()
                            .tooltip({
                                let name = row.name.clone();
                                move |w, cx| {
                                    component::tooltip::Tooltip::new(name.clone()).build(w, cx)
                                }
                            })
                            .child(row.name.clone()),
                    )
                    .child(
                        div().text_sm().text_color(palette::ink(MUTED)).child(
                            row.original_location
                                .clone()
                                .unwrap_or_else(|| "由 Windows 确定原位置".into()),
                        ),
                    ),
            )
            .child(
                dialog::footer().child(self.cancel_button(cx)).child(
                    primary("确认还原").on_click(
                        cx.listener(|this, _, w, cx| this.perform_bin_action(false, w, cx)),
                    ),
                ),
            )
    }
    pub(super) fn bin_panel(&self, cx: &mut Context<Self>) -> Div {
        let b = &self.files.bin;
        let query = self.search.read(cx).value().trim().to_lowercase();
        let items = b.matches(&query);
        let total = items.len();
        let status = if b.request.is_some() {
            "正在读取回收站…"
        } else if let Some(e) = &b.failure {
            e.as_str()
        } else if !query.is_empty() {
            "未找到匹配的项目"
        } else {
            "回收站为空"
        };
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .gap_2()
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .child(
                        action("返回文件", MUTED).on_click(cx.listener(|this, _, w, cx| {
                            this.invoke(Command::CloseRecycleBin {}, w, cx)
                        })),
                    )
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(format!("回收站 · {total}")),
                    )
                    .child(div().flex_1())
                    .child(action("打开系统回收站", ACCENT).on_click(cx.listener(
                        |this, _, _, cx| {
                            if let Err(e) = std::process::Command::new("explorer.exe")
                                .arg("shell:RecycleBinFolder")
                                .spawn()
                            {
                                this.error = Some(e.to_string());
                                cx.notify();
                            }
                        },
                    )))
                    .when(b.request.is_none(), |d| {
                        d.child(
                            action("刷新", MUTED).on_click(cx.listener(|this, _, w, cx| {
                                this.invoke(Command::RefreshRecycleBin {}, w, cx)
                            })),
                        )
                    })
                    .when(b.can_empty(&query), |d| {
                        d.child(action("清空回收站", RED).on_click(
                            cx.listener(|this, _, w, cx| this.perform_bin_action(true, w, cx)),
                        ))
                    }),
            )
            .child(Input::new(&self.search).cleanable(true))
            .when(total > PAGE_SIZE, |d| d.child(self.file_pages(total, cx)))
            .when(total == 0, |d| {
                d.child(
                    div()
                        .flex_1()
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_color(palette::ink(MUTED))
                        .child(status.to_owned()),
                )
            })
            .child(
                div()
                    .id(("bin-rows", self.files.offset))
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .children(
                        items
                            .into_iter()
                            .skip(self.files.offset)
                            .take(PAGE_SIZE)
                            .map(|(i, row)| {
                                let path = row
                                    .original_location
                                    .clone()
                                    .unwrap_or_else(|| "原位置未知".into());
                                let date = row
                                    .deleted_at
                                    .and_then(|t| chrono::DateTime::from_timestamp_millis(t as i64))
                                    .map(|d| {
                                        d.with_timezone(&chrono::Local)
                                            .format("%Y-%m-%d %H:%M")
                                            .to_string()
                                    })
                                    .unwrap_or_else(|| "时间未知".into());
                                let full = format!("{}\n{}", row.name, path);
                                div()
                                    .id(("bin-row", i))
                                    .flex()
                                    .items_center()
                                    .gap_3()
                                    .py_2()
                                    .px_2()
                                    .rounded_lg()
                                    .hover(|d| d.bg(palette::ink(TINT)))
                                    .tooltip(move |w, cx| {
                                        component::tooltip::Tooltip::new(full.clone()).build(w, cx)
                                    })
                                    .child(
                                        Icon::default()
                                            .data(if row.directory { FOLDER } else { FILE })
                                            .size(px(20.)),
                                    )
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .child(
                                                div().truncate().text_sm().child(row.name.clone()),
                                            )
                                            .child(
                                                div()
                                                    .truncate()
                                                    .text_xs()
                                                    .text_color(palette::ink(MUTED))
                                                    .child(path),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(palette::ink(MUTED))
                                            .child(div().child(format!("删除于 {date}")))
                                            .child(div().child(listing::size_label(row.size))),
                                    )
                                    .when(row.id.is_some(), |d| {
                                        let id = row.id.clone();
                                        d.child(action("还原", ACCENT).on_click(cx.listener(
                                            move |this, _, w, cx| {
                                                let b = &mut this.files.bin;
                                                let Some(item) =
                                                    b.rows.get(i).filter(|row| row.id == id)
                                                else {
                                                    return;
                                                };
                                                b.pending = Some(item.clone());
                                                this.error = None;
                                                this.file_dialog_focus.focus(w, cx);
                                                cx.notify();
                                            },
                                        )))
                                    })
                                    .when(row.id.is_none(), |d| {
                                        d.child(div().text_xs().child("请在系统中还原"))
                                    })
                            }),
                    ),
            )
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::{Command, Page, RecycledItem, Store, Workspace};
    use gpui_kit::{
        AppContext, Keystroke, TestAppContext, base::Root, px, size, test::TestWindowExt,
    };
    #[gpui_kit::test]
    fn recycle_review(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        let mut workspace = None;
        let handle = cx.open_window(size(px(1100.), px(740.)), |w, cx| {
            let view = cx.new(|cx| Workspace::new(Store::temporary().unwrap(), w, cx));
            view.update(cx, |this, cx| {
                this.navigate(Page::Files, w, cx);
                let b = &mut this.files.bin;
                b.open = true;
                b.query = "之前的搜索".into();
                for name in ["示例.txt", "Photo.png"] {
                    b.rows.push(RecycledItem {
                        id: Some(name.into()),
                        name: name.into(),
                        directory: false,
                        original_location: Some("示例位置".into()),
                        deleted_at: Some(12345678),
                        size: Some(32),
                    });
                }
                assert!(b.can_empty(""));
                this.search.update(cx, |s, cx| s.set_value("PHOTO", w, cx));
            });
            workspace = Some(view.clone());
            Root::new(view, w, cx)
        });
        let view = workspace.unwrap();
        cx.update_window(handle.into(), |_, w, cx| {
            w.render_frame(cx);
            assert!(w.try_find("清空回收站").is_none());
            view.update(cx, |this, cx| {
                let state = this.dispatch(Command::RecycleBinState {}, w, cx).unwrap();
                assert_eq!(state["matched"], 1);
                assert!(!state.to_string().contains("Photo"));
                assert_eq!(this.visible_files(cx), serde_json::json!([]));
                assert!(this.ready_for_names().is_err());
            });
            w.click("还原", cx);
            w.render_frame(cx);
            assert!(w.try_find("file-modal").is_some());
            assert_eq!(
                view.read(cx).files.bin.pending.as_ref().unwrap().name,
                "Photo.png"
            );
            w.dispatch_keystroke(Keystroke::parse("escape").unwrap(), cx);
            assert!(view.read(cx).files.bin.pending.is_none());
            w.render_frame(cx);
            w.click("返回文件", cx);
            assert!(!view.read(cx).files.bin.open);
            assert_eq!(view.read(cx).search.read(cx).value().as_str(), "之前的搜索");
        })
        .unwrap();
    }
}
