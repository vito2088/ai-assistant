use super::*;
use assistant_core::branch::TerminalSummary;

#[derive(Default)]
pub(super) struct Repository {
    pub cwd: Option<PathBuf>,
    pub summary: Option<TerminalSummary>,
    pending: bool,
    revision: u64,
}

// Recognize only an idle local prompt. Never pass output text to a shell.
pub(super) fn directory(kind: Kind, line: &str) -> Option<PathBuf> {
    let dir = line.trim_end().strip_suffix('>')?;
    let raw = match kind {
        Kind::Cmd => dir.strip_prefix("CMD ").unwrap_or(dir),
        Kind::PowerShell => dir.strip_prefix("PS ")?,
        _ => return None,
    };
    if !raw.as_bytes().first()?.is_ascii_alphabetic()
        || !raw.get(1..)?.starts_with(":\\")
        || raw[3..].contains([':', '>', '<', '|', '*', '?', '"', '/'])
        || raw.chars().any(char::is_control)
        || raw[3..].split('\\').any(|s| matches!(s, "." | ".."))
    {
        return None;
    }
    Some(raw.into())
}

pub(super) fn local_directory(dir: &std::path::Path) -> Option<&std::path::Path> {
    #[cfg(windows)]
    {
        use windows_sys::Win32::Storage::FileSystem::GetDriveTypeW;
        let root: Vec<_> = dir.to_str()?.get(..3)?.encode_utf16().chain([0]).collect();
        // DRIVE_FIXED. Ignore network mappings and removable drives.
        if unsafe { GetDriveTypeW(root.as_ptr()) } != 3 {
            return None;
        }
        use std::os::windows::fs::MetadataExt;
        for folder in dir.ancestors().collect::<Vec<_>>().into_iter().rev() {
            let attrs = folder.symlink_metadata().ok()?.file_attributes();
            if attrs & windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT != 0 {
                return None;
            }
        }
    }
    Some(dir)
}

fn summary(dir: &std::path::Path) -> Option<TerminalSummary> {
    assistant_core::branch::terminal_summary(local_directory(dir)?)
}

fn indicators(g: &TerminalSummary, short: bool) -> String {
    let mut parts = vec![];
    if g.conflicts + g.modified + g.staged + g.untracked == 0 {
        parts.push("干净".to_owned())
    }
    for (key, label, n) in [
        ("!", "冲突", g.conflicts),
        ("+", "暂存", g.staged),
        ("~", "修改", g.modified),
        ("?", "未跟踪", g.untracked),
        ("↑", "领先", g.ahead),
        ("↓", "落后", g.behind),
    ] {
        if n > 0 {
            parts.push(if short {
                format!("{key}{n}")
            } else {
                format!("{label} {n}")
            })
        }
    }
    parts.join("  ")
}

impl Workspace {
    pub(in crate::workspace) fn refresh_terminal_git(
        &mut self,
        id: u64,
        cx: &mut Context<Self>,
    ) -> anyhow::Result<()> {
        anyhow::ensure!(
            self.page == Page::Terminal && self.terminals.selected == id,
            "请先选中本地会话"
        );
        let t = self
            .terminals
            .tabs
            .iter_mut()
            .find(|t| t.id == id)
            .ok_or_else(|| anyhow::anyhow!("会话不存在"))?;
        anyhow::ensure!(
            t.end.is_none()
                && matches!(t.kind, Kind::Cmd | Kind::PowerShell)
                && t.repository.cwd.is_some(),
            "无可用的本地终端目录"
        );
        t.queue_repository(cx);
        cx.notify();
        Ok(())
    }

    pub(super) fn terminal_branch_badge(
        &self,
        t: &Tab,
        narrow: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let Some(g) = &t.repository.summary else {
            return div();
        };
        let light = self.terminals.light;
        let id = t.id;
        let color = match (
            g.conflicts > 0,
            g.staged + g.modified + g.untracked > 0,
            light,
        ) {
            (true, _, true) => RED,
            (true, _, false) => 0xff9696,
            (_, true, true) => 0x905700,
            (_, true, false) => 0xf1c27a,
            (_, _, true) => 0x087459,
            _ => 0x71d9b7,
        };
        let details = format!("{}   {} · 点击刷新", g.branch, indicators(g, false));
        div().flex().min_w_0().child(
            div()
                .id("terminal-git")
                .role(Role::Button)
                .aria_label("刷新 Git 状态")
                .tooltip(move |w, cx| {
                    component::tooltip::Tooltip::new(details.clone()).build(w, cx)
                })
                .cursor_pointer()
                .flex()
                .items_center()
                .min_w_0()
                .gap_1()
                .pr_1()
                .child(Icon::new(Glyph::GitBranch).size(px(14.)))
                .child(
                    div()
                        .min_w_0()
                        .max_w(px(if narrow { 100. } else { 180. }))
                        .truncate()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(g.branch.clone()),
                )
                .child(
                    div()
                        .text_color(rgb(color))
                        .whitespace_nowrap()
                        .child(indicators(g, narrow)),
                )
                .on_click(cx.listener(move |this, _, w, cx| {
                    this.invoke(Command::RefreshTerminalGit { id }, w, cx)
                })),
        )
    }
}

impl Tab {
    pub(super) fn refresh_repository(&mut self, cx: &mut Context<Workspace>) {
        if !matches!(self.kind, Kind::Cmd | Kind::PowerShell) || self.end.is_some() {
            return;
        }
        let Some(dir) =
            completion::prompt(self.screen.screen()).and_then(|line| directory(self.kind, &line))
        else {
            return;
        };
        let repo = &mut self.repository;
        if repo.cwd.as_ref() != Some(&dir) {
            repo.cwd = Some(dir);
            repo.summary = None;
        }
        self.queue_repository(cx);
    }
    fn queue_repository(&mut self, cx: &mut Context<Workspace>) {
        let repo = &mut self.repository;
        repo.revision += 1;
        if repo.pending {
            return;
        }
        repo.pending = true;
        let id = self.id;
        cx.spawn(async move |weak, cx| {
            loop {
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(200))
                    .await;
                let Ok(Some((dir, revision))) = weak.update(cx, |this, _| {
                    let t = this.terminals.tabs.iter_mut().find(|t| t.id == id)?;
                    if t.end.is_some()
                        || this.terminals.selected != id
                        || this.page != Page::Terminal
                    {
                        t.repository.pending = false;
                        return None;
                    }
                    Some((t.repository.cwd.clone()?, t.repository.revision))
                }) else {
                    break;
                };
                let result = cx
                    .background_executor()
                    .spawn(async move { summary(&dir) })
                    .await;
                if weak
                    .update(cx, |this, cx| {
                        let Some(t) = this.terminals.tabs.iter_mut().find(|t| t.id == id) else {
                            return false;
                        };
                        if t.repository.revision != revision {
                            return true;
                        }
                        t.repository.pending = false;
                        t.repository.summary = result;
                        cx.notify();
                        false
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
}

#[cfg(test)]
mod tests {
    use super::{Kind, directory};
    #[::core::prelude::v1::test]
    fn only_idle_local_prompts() {
        assert_eq!(
            directory(Kind::Cmd, r"C:\代码\测试 项目>")
                .unwrap()
                .to_str(),
            Some(r"C:\代码\测试 项目")
        );
        assert_eq!(
            directory(Kind::PowerShell, r"PS D:\src> ")
                .unwrap()
                .to_str(),
            Some(r"D:\src")
        );
        for s in [
            r"\\host\share>",
            r"C:\src>echo hi",
            r"C:\src\..>",
            r"C:\src>foo>",
            r"/tmp>",
        ] {
            assert!(directory(Kind::Cmd, s).is_none());
        }
        assert!(directory(Kind::Ssh, r"C:\src>").is_none());
    }
}
