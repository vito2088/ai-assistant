use serde::Serialize;
use std::{
    collections::{BTreeMap, HashSet},
    ffi::OsString,
    fs::{self, File, OpenOptions},
    io,
    mem::size_of,
    os::windows::{
        ffi::OsStringExt,
        fs::{MetadataExt, OpenOptionsExt},
        io::AsRawHandle,
    },
    path::{Component, Path, PathBuf, Prefix},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use windows::{
    Win32::{
        Foundation::HANDLE,
        Storage::FileSystem::{
            BY_HANDLE_FILE_INFORMATION, DELETE, FILE_ATTRIBUTE_DIRECTORY,
            FILE_ATTRIBUTE_REPARSE_POINT, FILE_BASIC_INFO, FILE_FLAG_BACKUP_SEMANTICS,
            FILE_FLAG_OPEN_REPARSE_POINT, FILE_ID_INFO, FILE_LIST_DIRECTORY, FILE_NAME_NORMALIZED,
            FILE_READ_ATTRIBUTES, FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE,
            FileBasicInfo, FileIdInfo, GetDiskFreeSpaceExW, GetDriveTypeW,
            GetFileInformationByHandle, GetFileInformationByHandleEx, GetFinalPathNameByHandleW,
            GetLogicalDrives,
        },
        System::{
            Com::CoTaskMemFree, SystemInformation::GetWindowsDirectoryW,
            WindowsProgramming::DRIVE_FIXED,
        },
        UI::Shell::{
            FOLDERID_RecycleBinFolder, SHGetKnownFolderIDList, SHOpenFolderAndSelectItems,
            SHQUERYRBINFO, SHQueryRecycleBinW,
        },
    },
    core::PCWSTR,
};

#[rustfmt::skip]
#[path = "../../../src/windows/tools/disk_cleanup_sources.rs"]
mod rules;
use rules::{Category, ProgramActivity, Scope, Source};
mod sources {
    use super::{Category, Path, Scope, Source, rules};
    pub(super) fn discover(scope: Scope, root: &Path, unreadable: &mut usize) -> Vec<Source> {
        rules::discover(scope, root, unreadable)
            .into_iter()
            .filter(|s| !matches!(s.category, Category::CodexCache | Category::CodexLogs))
            .collect()
    }
}

const MAX_FILES_PER_CATEGORY: usize = 5_000;
const FILETIME_EPOCH_MS: u64 = 11_644_473_600_000;

use super::*;
use serde_json::{Value, json};
include!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/src/windows/tools/disk_cleanup_engine.rs"
));

fn checked_recycle(
    root: &Path,
    candidate: &Candidate,
    cutoff: SystemTime,
    recycle: impl FnOnce(&Path) -> io::Result<()>,
) -> io::Result<bool> {
    let _parents = pinned_parents(root, &candidate.path)?;
    let path = root.join(&candidate.path);
    let file = open_nofollow(&path, false, true)?;
    if identity(&file, &path)?.as_ref() != Some(&candidate.identity)
        || !old_enough(candidate.identity.modified, cutoff)
        || file.metadata()?.permissions().readonly()
        || !candidate.category.eligible(&path)
    {
        return Ok(false);
    }
    // The Windows Shell takes a pathname. Keep each ancestor pinned, re-open
    // without write sharing, and check the final file ID once more at handoff.
    drop(file);
    let pin = OpenOptions::new()
        .access_mode(FILE_READ_ATTRIBUTES.0)
        .share_mode(FILE_SHARE_DELETE.0 | FILE_SHARE_READ.0)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT.0)
        .open(&path)?;
    if identity(&pin, &path)?.as_ref() != Some(&candidate.identity) {
        return Ok(false);
    }
    recycle(&path)?;
    Ok(true)
}

fn remove_file(root: &Path, candidate: &Candidate, cutoff: SystemTime) -> io::Result<bool> {
    checked_recycle(root, candidate, cutoff, |path| {
        crate::services::recycle_file(path).map_err(io::Error::other)
    })
}

fn category_name(category: Category) -> &'static str {
    match category {
        Category::Temporary => "临时文件",
        Category::Chrome => "Chrome 缓存",
        Category::Edge => "Edge 缓存",
        Category::Graphics => "图形缓存",
        Category::CodexCache | Category::CodexLogs => "其他",
        Category::ClaudeCodeCache => "Claude 缓存",
        Category::ClaudeCodeLogs => "Claude 日志",
        Category::LargeFiles => "大文件",
    }
}
fn size_text(bytes: u64) -> String {
    if bytes >= 1 << 30 {
        format!("{:.2} GiB", bytes as f64 / 1073741824.)
    } else if bytes >= 1 << 20 {
        format!("{:.1} MiB", bytes as f64 / 1048576.)
    } else {
        format!("{} KiB", bytes.div_ceil(1024))
    }
}
const PAGE: usize = 20;

#[derive(Default)]
pub(in crate::workspace) struct Cleanup {
    pub(in crate::workspace) open: bool,
    drives: Vec<Drive>,
    drive: usize,
    pending: Option<Arc<AtomicBool>>,
    loading: bool,
    pub(in crate::workspace) removing: bool,
    result: Option<(Plan, ScanResult)>,
    finished: Option<RemovalResult>,
    selected: HashSet<usize>,
    category: Option<Category>,
    page: usize,
    reviewing: bool,
    notice: Option<String>,
}
impl Cleanup {
    fn reset(&mut self) {
        if let Some(cancel) = self.pending.take() {
            cancel.store(true, Ordering::Relaxed);
        }
        self.selected.clear();
        self.result = None;
        self.finished = None;
        self.reviewing = false;
        self.category = None;
        self.notice = None;
        self.page = 0;
    }
    pub(in crate::workspace) fn leave(&mut self) {
        self.open = false;
        if !self.removing {
            self.reset();
        }
    }
    fn totals(&self) -> (usize, u64) {
        let Some((_, report)) = &self.result else {
            return (0, 0);
        };
        (
            self.selected.len(),
            self.selected
                .iter()
                .filter_map(|&i| report.files.get(i))
                .map(|f| f.bytes)
                .sum(),
        )
    }
    fn filtered(&self) -> Vec<&FilePreview> {
        let Some((_, report)) = &self.result else {
            return vec![];
        };
        report
            .files
            .iter()
            .filter(|f| self.category.is_none_or(|c| c == f.category))
            .collect()
    }
    fn toggle(&mut self, ids: &[usize]) {
        let Some((_, report)) = &self.result else {
            return;
        };
        if self.reviewing || ids.iter().any(|&id| id >= report.files.len()) {
            return;
        }
        if ids.iter().all(|id| self.selected.contains(id)) {
            for id in ids {
                self.selected.remove(id);
            }
        } else {
            self.selected.extend(ids.iter().copied());
        }
    }
    fn review(&mut self) -> anyhow::Result<()> {
        anyhow::ensure!(
            self.open && self.result.is_some() && !self.selected.is_empty() && !self.reviewing,
            "请先扫描并勾选文件"
        );
        self.reviewing = true;
        Ok(())
    }
}

impl Workspace {
    pub(in crate::workspace) fn cleanup_state(&self) -> Value {
        let s = &self.utility.cleanup;
        let (selected, bytes) = s.totals();
        json!({"open":s.open && self.page==Page::Tools,"loading":s.loading,"drives":s.drives.len(),
            "scanning":s.pending.is_some(),"reviewing":s.reviewing,"removing":s.removing,
            "candidates":s.result.as_ref().map(|(_,r)|r.files.len()),"selected":selected,"selected_bytes":bytes,
            "removed":s.finished.as_ref().map(|v|v.removed),"failed":s.finished.as_ref().map(|v|v.failed),
            "skipped":s.finished.as_ref().map(|v|v.skipped)})
    }
    pub(in crate::workspace) fn open_cleanup(
        &mut self,
        review: bool,
        cx: &mut Context<Self>,
    ) -> anyhow::Result<Value> {
        anyhow::ensure!(
            self.page == Page::Tools
                && self.layout.feature("diskCleanup")
                && !self.system_apps_visible(),
            "请先打开应用页并启用磁盘管理"
        );
        let s = &mut self.utility.cleanup;
        if review {
            s.review()?;
        } else if !s.open {
            self.utility.power = false;
            s.open = true;
            if !s.removing && !s.loading {
                s.loading = true;
                cx.spawn(async move |weak, cx| {
                    let drives = cx
                        .background_executor()
                        .spawn(async move { list_drives() })
                        .await;
                    let _ = weak.update(cx, |this, cx| {
                        let s = &mut this.utility.cleanup;
                        s.loading = false;
                        match drives {
                            Ok(drives) => {
                                s.drive = drives.iter().position(|d| d.system).unwrap_or_default();
                                s.drives = drives;
                            }
                            Err(e) => s.notice = Some(e),
                        }
                        cx.notify();
                    });
                })
                .detach();
            }
        }
        cx.notify();
        Ok(self.cleanup_state())
    }
    fn scan_cleanup(&mut self, large: bool, cx: &mut Context<Self>) {
        let s = &mut self.utility.cleanup;
        if s.loading || s.removing || s.reviewing || s.pending.is_some() {
            return;
        }
        let Some(drive) = s.drives.get(s.drive).map(|d| d.id.clone()) else {
            return;
        };
        s.reset();
        let cancel = Arc::new(AtomicBool::new(false));
        s.pending = Some(cancel.clone());
        cx.notify();
        cx.spawn(async move |weak, cx| {
            let flag = cancel.clone();
            let result = cx
                .background_executor()
                .spawn(async move {
                    let drive = parse_drive(&drive)?;
                    let locations = if large {
                        vec![(
                            Scope::Drive(drive),
                            Some(PathBuf::from(format!("{}:\\", drive as char))),
                        )]
                    } else {
                        vec![
                            (Scope::Local, dirs::data_local_dir()),
                            (Scope::Roaming, dirs::data_dir()),
                            (Scope::Home, dirs::home_dir()),
                        ]
                    };
                    scan_disk(
                        locations
                            .iter()
                            .filter_map(|(scope, path)| path.as_deref().map(|p| (*scope, p))),
                        drive,
                        &flag,
                    )
                    .map_err(|e| e.to_string())
                })
                .await;
            let _ = weak.update(cx, |this, cx| {
                let s = &mut this.utility.cleanup;
                if !s
                    .pending
                    .as_ref()
                    .is_some_and(|token| Arc::ptr_eq(token, &cancel))
                {
                    return;
                }
                s.pending = None;
                match result {
                    Ok(data) => s.result = Some(data),
                    Err(e) => s.notice = Some(e),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn commit_cleanup(&mut self, cx: &mut Context<Self>) {
        let s = &mut self.utility.cleanup;
        if !s.open
            || !s.reviewing
            || s.selected.is_empty()
            || s.removing
            || self.page != Page::Tools
        {
            return;
        }
        let Some((plan, report)) = s.result.as_ref() else {
            return;
        };
        if s.selected.iter().any(|&i| i >= report.files.len()) {
            return;
        }
        let opened = self
            .panels
            .iter()
            .filter_map(|p| p.doc.path.as_ref())
            .filter_map(|p| p.canonicalize().ok())
            .collect::<Vec<_>>();
        if !opened.is_empty()
            && s.selected.iter().any(|&id| {
                let file = &plan.files[id];
                let Some((root, _)) = plan.roots.get(&file.scope) else {
                    return true;
                };
                let path = root.join(&file.path);
                opened.contains(&path)
            })
        {
            s.notice = Some("请先关闭所选文件的编辑器标签".into());
            cx.notify();
            return;
        }
        let (plan, _) = s.result.take().unwrap();
        let selected = std::mem::take(&mut s.selected);
        s.reviewing = false;
        s.removing = true;
        s.notice = None;
        cx.notify();
        cx.spawn(async move |weak, cx| {
            let (outcome, drives) = cx
                .background_executor()
                .spawn(async move {
                    let mut apps = ProgramActivity::default();
                    let outcome =
                        remove_selected(plan, &selected, |category| apps.block_reason(category));
                    (outcome, list_drives())
                })
                .await;
            let _ = weak.update(cx, |this, cx| {
                let s = &mut this.utility.cleanup;
                s.removing = false;
                s.finished = Some(outcome);
                if let Ok(drives) = drives {
                    let prev = s.drives.get(s.drive).map(|d| d.id.as_str());
                    s.drive = drives
                        .iter()
                        .position(|d| Some(d.id.as_str()) == prev)
                        .unwrap_or_default();
                    s.drives = drives;
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn cleanup_panel(&self, cx: &mut Context<Self>) -> Div {
        let s = &self.utility.cleanup;
        let title = detail_bar()
            .child(
                action("返回应用", MUTED).on_click(cx.listener(|this, _, _, cx| {
                    this.utility.cleanup.leave();
                    cx.notify();
                })),
            )
            .child(div().font_weight(FontWeight::SEMIBOLD).child("磁盘管理"))
            .child(div().flex_1())
            .child(
                action("回收站", ACCENT).on_click(cx.listener(|this, _, _, cx| {
                    if open_recycle_bin().is_err() {
                        this.utility.cleanup.notice = Some("无法打开系统回收站".into());
                        cx.notify()
                    }
                })),
            )
            .child(
                action("存储设置", ACCENT)
                    .on_click(cx.listener(|_, _, _, cx| cx.open_url("ms-settings:storagesense"))),
            );
        let body = div()
            .px_2()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .gap_2()
            .child(title)
            .when_some(s.notice.clone(), |d, msg| {
                d.child(div().text_sm().text_color(palette::ink(RED)).child(msg))
            });
        if s.loading || s.removing {
            return body.child(div().p_4().child(if s.loading {
                "正在读取磁盘容量…"
            } else {
                "正在核验并移入系统回收站…"
            }));
        }
        let Some(current) = s.drives.get(s.drive) else {
            return body.child("未发现可用固定磁盘");
        };
        let body = body
            .when(!s.reviewing, |d| {
                d.child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .p_2()
                        .rounded_lg()
                        .bg(palette::ink(0xf5f7fc))
                        .flex_wrap()
                        .children(s.drives.iter().enumerate().map(|(index, drive)| {
                            let active = index == s.drive;
                            div()
                                .id(("cleanup-drive", index))
                                .cursor_pointer()
                                .rounded_md()
                                .px_3()
                                .py_1()
                                .text_sm()
                                .bg(palette::ink(if active { TINT } else { 0xf6f8fc }))
                                .text_color(palette::ink(if active { ACCENT } else { MUTED }))
                                .child(if drive.system {
                                    format!("{} 系统盘", drive.id)
                                } else {
                                    drive.id.clone()
                                })
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    let s = &mut this.utility.cleanup;
                                    if !s.removing
                                        && !s.reviewing
                                        && index != s.drive
                                        && index < s.drives.len()
                                    {
                                        s.reset();
                                        s.drive = index;
                                        cx.notify();
                                    }
                                }))
                        })),
                )
            })
            .child(
                div()
                    .text_sm()
                    .text_color(palette::ink(MUTED))
                    .child(format!(
                        "{}  可用 {} / {}    ·    回收站 {}",
                        current.id,
                        size_text(current.free_bytes),
                        size_text(current.total_bytes),
                        current
                            .recycle_bytes
                            .map(size_text)
                            .unwrap_or_else(|| "未知".into())
                    )),
            );
        if s.pending.is_some() {
            return body.child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child("正在扫描，文件不会被修改…")
                    .child(
                        action("取消扫描", ACCENT).on_click(cx.listener(|this, _, _, cx| {
                            this.utility.cleanup.reset();
                            cx.notify();
                        })),
                    ),
            );
        }
        let body = body.when(!s.reviewing, |d| {
            d.child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .flex_wrap()
                    .child(
                        primary("扫描可清理文件")
                            .on_click(cx.listener(|this, _, _, cx| this.scan_cleanup(false, cx))),
                    )
                    .child(
                        action("扫描大文件 ≥ 100 MiB", ACCENT)
                            .on_click(cx.listener(|this, _, _, cx| this.scan_cleanup(true, cx))),
                    ),
            )
        });
        if let Some(out) = &s.finished {
            return body
                .child(div().text_sm().child(format!(
                    "已移入回收站 {} 项 · {}    跳过 {} 项    失败 {} 项",
                    out.removed,
                    size_text(out.removed_bytes),
                    out.skipped,
                    out.failed
                )))
                .child(
                    div()
                        .text_sm()
                        .text_color(palette::ink(MUTED))
                        .child("移入回收站后空间仍可能被占用。可在系统回收站还原文件。"),
                )
                .child(
                    div()
                        .id("disk-cleanup-issues")
                        .flex_1()
                        .min_h_0()
                        .overflow_y_scroll()
                        .children(out.issues.iter().take(100).map(|issue| {
                            div()
                                .text_sm()
                                .py_1()
                                .truncate()
                                .child(format!("{} · {}", issue.reason, issue.path))
                        }))
                        .when(out.issues.len() > 100, |d| d.child("仅列出前 100 项问题")),
                );
        }
        let Some((_, report)) = &s.result else {
            return body.child(div().p_4().text_sm().text_color(palette::ink(MUTED)).child("扫描当前用户的临时文件、浏览器和图形缓存、诊断日志。扫描前请退出相关程序。大文件单独扫描，所有项目默认不勾选。"));
        };
        let (count, bytes) = s.totals();
        if s.reviewing {
            let mut groups = BTreeMap::<Category, (usize, u64)>::new();
            for id in &s.selected {
                let f = &report.files[*id];
                let group = groups.entry(f.category).or_default();
                group.0 += 1;
                group.1 += f.bytes;
            }
            return body
                .child(div().font_weight(FontWeight::SEMIBOLD).child(format!(
                    "将 {count} 项（{}）移入系统回收站？",
                    size_text(bytes)
                )))
                .child(
                    div()
                        .text_sm()
                        .text_color(palette::ink(MUTED))
                        .child("文件将从原位置移走。正在使用、已变化或无法安全核验的项目将跳过。"),
                )
                .child(
                    div()
                        .id("cleanup-review")
                        .flex_1()
                        .min_h_0()
                        .overflow_y_scroll()
                        .children(groups.into_iter().map(|(c, (n, b))| {
                            div().text_sm().py_1().child(format!(
                                "{} · {n} 项 · {}",
                                category_name(c),
                                size_text(b)
                            ))
                        }))
                        .children(
                            report
                                .files
                                .iter()
                                .filter(|f| s.selected.contains(&f.id))
                                .take(100)
                                .map(|f| div().text_xs().truncate().child(f.path.clone())),
                        )
                        .when(count > 100, |d| {
                            d.child("仅预览前 100 项，返回列表可逐项查看")
                        }),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_end()
                        .gap_2()
                        .child(action("取消", INK).on_click(cx.listener(|this, _, _, cx| {
                            this.utility.cleanup.reviewing = false;
                            this.utility.cleanup.notice = None;
                            cx.notify()
                        })))
                        .child(
                            action("确认移入回收站", RED)
                                .on_click(cx.listener(|this, _, _, cx| this.commit_cleanup(cx))),
                        ),
                );
        }
        let filtered = s.filtered();
        let pages = filtered.len().div_ceil(PAGE).max(1);
        let ids = filtered.iter().map(|f| f.id).collect::<Vec<_>>();
        let page_ids = ids
            .iter()
            .skip(s.page * PAGE)
            .take(PAGE)
            .copied()
            .collect::<Vec<_>>();
        let mut categories = BTreeMap::<Option<Category>, usize>::new();
        categories.insert(None, report.files.len());
        for file in &report.files {
            *categories.entry(Some(file.category)).or_default() += 1;
        }
        body.child(
            div().flex().gap_1().flex_wrap().items_center().children(
                categories
                    .into_iter()
                    .enumerate()
                    .map(|(i, (category, n))| {
                        let label = category.map(category_name).unwrap_or("全部");
                        div()
                            .id(("disk-category", i))
                            .cursor_pointer()
                            .text_sm()
                            .rounded_md()
                            .px_2()
                            .py_1()
                            .when(s.category == category, |d| {
                                d.text_color(palette::ink(ACCENT)).bg(palette::ink(TINT))
                            })
                            .child(format!("{label} {n}"))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                let s = &mut this.utility.cleanup;
                                s.category = category;
                                s.page = 0;
                                cx.notify()
                            }))
                    }),
            ),
        )
        .child(
            div()
                .text_xs()
                .text_color(palette::ink(MUTED))
                .child(format!(
                    "未能读取 {} 项{}",
                    report.unreadable,
                    if report.truncated {
                        " · 每类仅保留最大的 5000 项"
                    } else {
                        ""
                    }
                )),
        )
        .child(
            div()
                .id("disk-cleanup-files")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .when(filtered.is_empty(), |d| d.child("未找到符合条件的文件"))
                .children(filtered.iter().skip(s.page * PAGE).take(PAGE).map(|f| {
                    let id = f.id;
                    let selected = s.selected.contains(&id);
                    let hint = f.path.clone();
                    div()
                        .id(("disk-file", id))
                        .flex()
                        .items_center()
                        .cursor_pointer()
                        .rounded_md()
                        .p_2()
                        .gap_2()
                        .text_sm()
                        .when(selected, |d| d.bg(palette::ink(TINT)))
                        .hover(|d| d.bg(palette::ink(TINT)))
                        .tooltip(move |w, cx| {
                            component::tooltip::Tooltip::new(hint.clone()).build(w, cx)
                        })
                        .child(div().text_color(palette::ink(ACCENT)).child(if selected {
                            "☑"
                        } else {
                            "☐"
                        }))
                        .child(div().min_w_0().flex_1().truncate().child(f.path.clone()))
                        .child(
                            div()
                                .text_xs()
                                .text_color(palette::ink(MUTED))
                                .child(size_text(f.bytes)),
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.utility.cleanup.toggle(&[id]);
                            cx.notify()
                        }))
                })),
        )
        .child(
            div()
                .flex()
                .gap_1()
                .items_center()
                .flex_wrap()
                .children(
                    [("选本页", page_ids), ("选当前分类", ids)].map(|(label, ids)| {
                        action(label, ACCENT).on_click(cx.listener(move |this, _, _, cx| {
                            this.utility.cleanup.toggle(&ids);
                            cx.notify()
                        }))
                    }),
                )
                .child(div().flex_1())
                .when(s.page > 0, |d| {
                    d.child(
                        action("上一页", ACCENT).on_click(cx.listener(|this, _, _, cx| {
                            let s = &mut this.utility.cleanup;
                            s.page = s.page.saturating_sub(1);
                            cx.notify()
                        })),
                    )
                })
                .child(div().text_sm().child(format!("{} / {pages}", s.page + 1)))
                .when(s.page + 1 < pages, |d| {
                    d.child(action("下一页", ACCENT).on_click(cx.listener(
                        move |this, _, _, cx| {
                            let s = &mut this.utility.cleanup;
                            s.page = (s.page + 1).min(pages - 1);
                            cx.notify()
                        },
                    )))
                }),
        )
        .child(
            div()
                .flex()
                .gap_2()
                .items_center()
                .child(
                    div()
                        .flex_1()
                        .text_sm()
                        .child(format!("已选 {count} 项 · {}", size_text(bytes))),
                )
                .when(count > 0, |d| {
                    d.child(
                        action("清空选择", MUTED).on_click(cx.listener(|this, _, _, cx| {
                            this.utility.cleanup.selected.clear();
                            cx.notify()
                        })),
                    )
                    .child(primary("预览清理").on_click(cx.listener(|this, _, w, cx| {
                        this.invoke(Command::PreviewDiskCleanup {}, w, cx)
                    })))
                }),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::{
        AtomicBool, Cleanup, Duration, File, Scope, SystemTime, checked_recycle, drive_of, fs,
        scan_disk,
    };
    #[test]
    fn cleanup_preview_excludes_recent_and_linked_files_and_rechecks_replacements() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().canonicalize().unwrap();
        let drive = drive_of(&root).unwrap();
        let folder = root.join("Temp");
        fs::create_dir(&folder).unwrap();
        let old = folder.join("keep.tmp");
        let cutoff = SystemTime::now() - Duration::from_secs(86400);
        let make_old = |path: &std::path::Path| {
            fs::write(path, "old").unwrap();
            File::options()
                .write(true)
                .open(path)
                .unwrap()
                .set_modified(cutoff - Duration::from_secs(60))
                .unwrap();
        };
        make_old(&old);
        make_old(&folder.join("note.txt"));
        make_old(&folder.join("linked.temp"));
        fs::hard_link(folder.join("linked.temp"), folder.join("alias.tmp")).unwrap();
        fs::write(folder.join("new.temp"), "recent").unwrap();
        let scan = |cancelled| {
            scan_disk(
                [(Scope::Local, root.as_path())],
                drive,
                &AtomicBool::new(cancelled),
            )
        };
        assert!(scan(true).is_err());
        let result = scan(false).unwrap();
        assert_eq!(result.1.files.len(), 1);
        let mut s = Cleanup {
            open: true,
            result: Some(result),
            ..Default::default()
        };
        assert!(s.review().is_err());
        s.toggle(&[0]);
        assert_eq!(s.totals(), (1, 3));
        s.review().unwrap();
        s.toggle(&[0]);
        assert_eq!(s.totals(), (1, 3));
        assert!(s.review().is_err());
        let candidate = &s.result.as_ref().unwrap().0.files[0];
        assert!(
            checked_recycle(&root, candidate, cutoff, |p| {
                assert_eq!(p, old);
                Ok(())
            })
            .unwrap()
        );
        fs::rename(&old, folder.join("prior.tmp")).unwrap();
        make_old(&old);
        assert!(!checked_recycle(&root, candidate, cutoff, |_| panic!("changed file")).unwrap());
        assert_eq!(fs::read_to_string(old).unwrap(), "old");
        s.leave();
        assert!(s.result.is_none() && s.selected.is_empty() && !s.reviewing);
    }
}
