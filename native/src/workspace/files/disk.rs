use super::*;
use crate::workspace::appearance as palette;
use std::{
    cmp::Reverse,
    collections::BinaryHeap,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

#[derive(Default)]
pub(super) struct Scan {
    cancel: Arc<AtomicBool>,
    result: Option<Report>,
    filter: usize,
}
impl Drop for Scan {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}
#[derive(Default)]
struct Report {
    count: u64,
    bytes: u64,
    skipped: u64,
    files: Vec<(u64, PathBuf)>,
    logs: Vec<(u64, PathBuf)>,
    temp: Vec<(u64, PathBuf)>,
}
fn inspect(root: PathBuf, cancel: &AtomicBool) -> Report {
    let mut report = Report::default();
    let mut top = BinaryHeap::new();
    let mut logs = BinaryHeap::new();
    let mut temp = BinaryHeap::new();
    let mut pending = vec![root];
    while let Some(path) = pending.pop() {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        let Ok(info) = path.symlink_metadata() else {
            report.skipped += 1;
            continue;
        };
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            if info.file_attributes() & 0x400 != 0 {
                report.skipped += 1;
                continue;
            }
        }
        if info.is_symlink() {
            report.skipped += 1;
            continue;
        }
        if info.is_dir() {
            let Ok(dir) = path.read_dir() else {
                report.skipped += 1;
                continue;
            };
            for entry in dir {
                if cancel.load(Ordering::Relaxed) {
                    break;
                }
                if let Ok(entry) = entry {
                    pending.push(entry.path())
                } else {
                    report.skipped += 1
                }
            }
        } else if info.is_file() {
            report.count += 1;
            report.bytes = report.bytes.saturating_add(info.len());
            let ext = path
                .extension()
                .unwrap_or_default()
                .to_string_lossy()
                .to_lowercase();
            let list = match ext.as_str() {
                "log" => Some(&mut logs),
                "tmp" | "temp" | "bak" | "part" => Some(&mut temp),
                _ => None,
            };
            if let Some(list) = list {
                list.push(Reverse((info.len(), path.clone())));
                if list.len() > 100 {
                    list.pop();
                }
            }
            top.push(Reverse((info.len(), path)));
            if top.len() > 100 {
                top.pop();
            }
        }
    }
    report.temp = temp.into_sorted_vec().into_iter().map(|v| v.0).collect();
    report.logs = logs.into_sorted_vec().into_iter().map(|v| v.0).collect();
    report.files = top.into_sorted_vec().into_iter().map(|v| v.0).collect();
    report
}
impl Files {
    pub(in crate::workspace) fn disk_state(&self) -> serde_json::Value {
        let data = self.scan.as_ref().and_then(|s| s.result.as_ref());
        serde_json::json!({"active":self.scan.is_some(),"running":self.scan.is_some()&&data.is_none(),
            "files":data.map(|r|r.count),"bytes":data.map(|r|r.bytes),"skipped":data.map(|r|r.skipped)})
    }
}
impl Workspace {
    pub(in crate::workspace) fn choose_scan(&self, w: &mut Window, cx: &mut Context<Self>) {
        let picker = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("选择大文件扫描目录".into()),
        });
        cx.spawn_in(w, async move |weak, cx| {
            if let Ok(Ok(Some(paths))) = picker.await
                && let Some(path) = paths.into_iter().next()
            {
                let _ = weak.update_in(cx, |this, w, cx| {
                    if this.files.busy || this.editing.is_some() {
                        this.error = Some("请先完成当前操作".into());
                        cx.notify();
                        return;
                    }
                    this.navigate(Page::Files, w, cx);
                    let scan = Scan::default();
                    let cancel = scan.cancel.clone();
                    this.files.scan = Some(scan);
                    this.files.clear_selection();
                    cx.notify();
                    cx.spawn(async move |weak, cx| {
                        let token = cancel.clone();
                        let report = cx
                            .background_executor()
                            .spawn(async move { inspect(path, &token) })
                            .await;
                        let _ = weak.update(cx, |this, cx| {
                            if let Some(scan) = this.files.scan.as_mut()
                                && Arc::ptr_eq(&cancel, &scan.cancel)
                            {
                                scan.result = Some(report);
                                cx.notify();
                            }
                        });
                    })
                    .detach();
                });
            }
        })
        .detach()
    }
    pub(super) fn scan_view(&self, scan: &Scan, cx: &mut Context<Self>) -> Div {
        let body = div().flex_1().min_h_0().flex().flex_col().gap_2().child(
            crate::workspace::tools::detail_bar()
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(palette::tr("磁盘分析 · 最大的 100 个文件")),
                )
                .child(div().flex_1())
                .child(
                    action("重新选择", ACCENT)
                        .on_click(cx.listener(|this, _, w, cx| this.choose_scan(w, cx))),
                )
                .child(
                    action(
                        if scan.result.is_none() {
                            "停止扫描"
                        } else {
                            "返回文件"
                        },
                        MUTED,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.files.scan = None;
                        cx.notify()
                    })),
                ),
        );
        let Some(report) = &scan.result else {
            return body.child(palette::tr("正在扫描，跳过链接和重解析点…"));
        };
        let rows = match scan.filter {
            1 => &report.logs,
            2 => &report.temp,
            _ => &report.files,
        };
        let body = body.child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .flex_wrap()
                .px_2()
                .py_1()
                .rounded_lg()
                .bg(palette::ink(0xf5f7fc))
                .children(["全部", "日志", "临时与备份"].into_iter().enumerate().map(
                    |(i, label)| {
                        action(label, if scan.filter == i { ACCENT } else { MUTED }).on_click(
                            cx.listener(move |this, _, _, cx| {
                                if let Some(scan) = this.files.scan.as_mut() {
                                    scan.filter = i;
                                    cx.notify()
                                }
                            }),
                        )
                    },
                ))
                .child(format!("{} 项 · 请先检查内容", rows.len())),
        );
        body.child(
            div()
                .text_sm()
                .text_color(palette::ink(MUTED))
                .child(format!(
                    "{} 个文件 · 逻辑大小 {:.2} MiB · 跳过 {} 项",
                    report.count,
                    report.bytes as f64 / 1048576.,
                    report.skipped
                )),
        )
        .child(
            div()
                .id(("disk-results", scan.filter))
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .children(rows.iter().enumerate().map(|(i, (size, path))| {
                    let path = path.clone();
                    div()
                        .id(("disk", i))
                        .py_2()
                        .flex()
                        .items_center()
                        .gap_2()
                        .text_sm()
                        .child(
                            div()
                                .w(px(105.))
                                .text_color(palette::ink(ACCENT))
                                .child(format!("{:.2} MiB", *size as f64 / 1048576.)),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .child(path.display().to_string()),
                        )
                        .child(action("定位", ACCENT).on_click(cx.listener(
                            move |this, _, w, cx| {
                                if let Some(dir) = path.parent() {
                                    this.browse(dir.to_owned(), w, cx);
                                    let query = path
                                        .file_name()
                                        .unwrap_or_default()
                                        .to_string_lossy()
                                        .into_owned();
                                    this.search.update(cx, |s, cx| s.set_value(query, w, cx));
                                }
                            },
                        )))
                })),
        )
    }
}
#[cfg(test)]
mod tests {
    use super::{AtomicBool, inspect};
    #[test]
    fn scan_top_and_cancel() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("nested");
        std::fs::create_dir(&path).unwrap();
        for i in 0..103 {
            std::fs::write(path.join(i.to_string()), vec![0u8; i]).unwrap();
        }
        let report = inspect(temp.path().into(), &AtomicBool::new(false));
        assert_eq!(
            (report.files.len(), report.count, report.bytes),
            (100, 103, 5253)
        );
        assert_eq!(report.files[0].0, 102);
        std::fs::write(path.join("a.LOG"), b"x").unwrap();
        std::fs::write(path.join("b.tmp"), b"").unwrap();
        let report = inspect(path.clone(), &AtomicBool::new(false));
        assert_eq!((report.logs.len(), report.temp.len()), (1, 1));
        assert_eq!(inspect(path, &AtomicBool::new(true)).count, 0);
    }
}
