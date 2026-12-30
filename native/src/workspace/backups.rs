use super::*;
use anyhow::{Result, ensure};
use assistant_core::backup::{Backups, Preview};
use serde_json::{Value, json};
use std::path::PathBuf;

#[derive(Default)]
pub(super) struct BackupUi {
    #[cfg(test)]
    pub(super) show_controls: bool,
    pool: Option<Backups>,
    busy: bool,
    preview: Option<Preview>,
    message: Option<String>,
    failed: bool,
}
enum Operation {
    Manual,
    Export(PathBuf),
    Preview(PathBuf),
    Startup,
}

impl Workspace {
    pub(crate) fn start_backups(&mut self, restored: Result<bool>, cx: &mut Context<Self>) {
        self.backup.pool = self.store.backups();
        match restored {
            Ok(true) => {
                self.backup.message = Some("已恢复备份。恢复前的数据保存在备份目录。".into())
            }
            Err(e) => {
                self.backup.message = Some(format!("恢复失败，请检查或取消待恢复文件。{e}"));
                self.backup.failed = true;
            }
            Ok(false) => {}
        }
        if self.backup.pool.is_some() && !self.backup.failed {
            let _ = self.run_backup(Operation::Startup, cx);
        }
    }
    pub(super) fn backup_state(&self) -> Value {
        let ui = &self.backup;
        json!({"available":ui.pool.is_some(),"busy":ui.busy,"failed":ui.failed,
            "queued":ui.pool.as_ref().is_some_and(Backups::queued),
            "preview":ui.preview.as_ref().map(|p|json!({"todos":p.counts[0],"notes":p.counts[1],"projects":p.counts[2],"reminders":p.counts[3]}))})
    }
    pub(super) fn backup_now(&mut self, cx: &mut Context<Self>) -> Result<()> {
        self.run_backup(Operation::Manual, cx)
    }
    fn run_backup(&mut self, op: Operation, cx: &mut Context<Self>) -> Result<()> {
        let Some(pool) = self.backup.pool.clone() else {
            anyhow::bail!("临时实例不读写用户备份")
        };
        ensure!(!self.backup.busy, "备份任务进行中");
        self.backup.busy = true;
        self.backup.failed = false;
        cx.notify();
        cx.spawn(async move |weak, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    match op {
                        Operation::Manual => pool.manual().map(|_| (Some("备份已保存"), None)),
                        Operation::Startup => pool.startup().map(|_| (None, None)),
                        Operation::Export(path) => {
                            pool.export(&path).map(|_| (Some("已导出数据库"), None))
                        }
                        Operation::Preview(path) => pool
                            .preview(&path)
                            .map(|p| (Some("请核对导入内容"), Some(p))),
                    }
                })
                .await;
            let _ = weak.update(cx, |this, cx| {
                this.backup.busy = false;
                match result {
                    Ok((msg, preview)) => {
                        if let Some(msg) = msg {
                            this.backup.message = Some(msg.into());
                        }
                        if preview.is_some() {
                            this.backup.preview = preview;
                        }
                    }
                    Err(e) => {
                        this.backup.failed = true;
                        this.backup.message = Some(format!("备份操作失败，{e}"));
                    }
                }
                cx.notify()
            });
        })
        .detach();
        Ok(())
    }
    fn choose_backup(&self, export: bool, cx: &mut Context<Self>) {
        let dir = dirs::document_dir().unwrap_or_else(std::env::temp_dir);
        if export {
            let pick = cx.prompt_for_new_path(&dir, Some("assistant-backup.db"));
            cx.spawn(async move |weak, cx| {
                if let Ok(Ok(Some(path))) = pick.await {
                    let _ = weak.update(cx, |this, cx| {
                        if let Err(e) = this.run_backup(Operation::Export(path), cx) {
                            this.error = Some(e.to_string());
                            cx.notify();
                        }
                    });
                }
            })
            .detach();
        } else {
            let pick = cx.prompt_for_paths(PathPromptOptions {
                files: true,
                directories: false,
                multiple: false,
                prompt: Some("选择可信的原生版数据库备份".into()),
            });
            cx.spawn(async move |weak, cx| {
                if let Ok(Ok(Some(mut paths))) = pick.await
                    && let Some(path) = paths.pop()
                {
                    let _ = weak.update(cx, |this, cx| {
                        if let Err(e) = this.run_backup(Operation::Preview(path), cx) {
                            this.error = Some(e.to_string());
                            cx.notify();
                        }
                    });
                }
            })
            .detach();
        }
    }
    fn backup_action(&mut self, label: &str, cx: &mut Context<Self>) -> Result<()> {
        let Some(pool) = self.backup.pool.clone() else {
            anyhow::bail!("临时实例不支持备份")
        };
        ensure!(!self.backup.busy, "备份任务进行中");
        match label {
            "立即备份" => return self.backup_now(cx),
            "打开目录" => {
                std::process::Command::new("explorer.exe")
                    .arg(pool.folder()?)
                    .spawn()?;
            }
            "导出副本" => self.choose_backup(true, cx),
            "导入预览" => self.choose_backup(false, cx),
            "取消导入" => {
                if self.backup.preview.take().is_none() {
                    pool.discard()?;
                }
                self.backup.message = Some("已取消导入".into());
            }
            "确认下次启动恢复" => {
                let Some(p) = self.backup.preview.take() else {
                    anyhow::bail!("请重新预览")
                };
                pool.queue(p)?;
                self.backup.message =
                    Some("下次启动时将替换本机数据库，当前会话仍使用原数据。".into());
            }
            _ => anyhow::bail!("不支持的操作"),
        }
        self.backup.failed = false;
        Ok(())
    }
    pub(super) fn backup_options(&self, cx: &mut Context<Self>) -> Div {
        let ui = &self.backup;
        let queued = ui.pool.as_ref().is_some_and(Backups::queued);
        let mut row = div()
            .flex()
            .flex_col()
            .gap_2()

            .child(
                div()
                    .text_base()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("数据库备份与恢复"),
            );
        let available = ui.pool.is_some();
        #[cfg(test)]
        let available = available || ui.show_controls;
        if !available {
            return row.child("临时实例不会访问个人备份。");
        }
        row=row.child("每天首次启动保留快照，最近 7 份自动备份和手动备份分开保存。副本包含所有模块的数据和设置，请妥善保管。");
        if ui.busy {
            return row.child("正在处理数据库…");
        }
        if let Some(s) = &ui.message {
            row = row.child(
                div()
                    .text_color(palette::ink(if ui.failed { RED } else { ACCENT }))
                    .child(s.clone()),
            );
        }
        let labels: &[&'static str] = if let Some(p) = &ui.preview {
            let [todos, notes, projects, reminders] = p.counts;
            row = row
                .child(format!(
                    "{todos} 条事项 · {notes} 篇笔记 · {projects} 个项目 · {reminders} 条提醒"
                ))
                .child(div().text_color(palette::ink(RED)).child(
                    "恢复会替换整个数据库，包括设置。请仅使用可信副本，恢复前会另存当前数据。",
                ));
            &["取消导入", "确认下次启动恢复"]
        } else if queued {
            row = row.child("已安排在下次启动时恢复。");
            &["取消导入", "打开目录"]
        } else {
            &["立即备份", "打开目录", "导出副本", "导入预览"]
        };
        row.child(
            div()
                .flex()
                .flex_wrap()
                .gap_2()
                .children(labels.iter().map(|&label| {
                    action(
                        label,
                        if label == "确认下次启动恢复" {
                            RED
                        } else {
                            ACCENT
                        },
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if let Err(e) = this.backup_action(label, cx) {
                            this.backup.failed = true;
                            this.backup.message = Some(e.to_string());
                        }
                        cx.notify()
                    }))
                })),
        )
    }
}
