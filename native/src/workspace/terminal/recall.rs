use super::*;

const KEY: &str = "terminal_recall_v1";
const LIMIT: usize = 100;
const QUICK: &[&str] = &[
    "ls",
    "pwd",
    "git status -sb",
    "git diff",
    "git branch",
    "git log --oneline -10",
];

// Only retain ordinary single-line commands with simple arguments. Do not save
// free-form text, environment assignments, URLs, pipelines or login commands.
fn allowed(line: &str) -> bool {
    if line.is_empty()
        || line.len() > 256
        || line.starts_with(' ')
        || !line
            .chars()
            .all(|c| c.is_alphanumeric() || " ._-/\\:".contains(c))
    {
        return false;
    }
    let lower = line.to_lowercase();
    if [
        "://",
        "password",
        "passwd",
        "secret",
        "token",
        "credential",
        "apikey",
        "api_key",
        "api-key",
        "private",
        "access_key",
        ".env",
        ".ssh",
        "authorization",
        "bearer",
        "ghp_",
        "sk-",
        "--auth",
        "--key",
    ]
    .iter()
    .any(|key| lower.contains(key))
    {
        return false;
    }
    let words = lower.split_whitespace().collect::<Vec<_>>();
    match words.as_slice() {
        [
            "git" | "git.exe",
            "status" | "branch" | "switch" | "checkout" | "diff" | "add" | "restore" | "log"
            | "fetch" | "pull" | "push" | "show" | "worktree" | "rev-parse" | "ls-files" | "rebase"
            | "merge" | "tag",
            ..,
        ] => true,
        [
            "ls" | "dir" | "cd" | "get-childitem" | "set-location" | "mkdir" | "tree" | "where"
            | "which",
            ..,
        ] => true,
        [
            "npm" | "pnpm" | "yarn",
            "run" | "test" | "build" | "dev" | "start" | "install" | "lint",
            ..,
        ] => true,
        ["cargo", "test" | "build" | "fmt" | "check" | "clippy", ..] => true,
        ["pwd" | "cls" | "clear" | "get-location" | "whoami" | "ipconfig" | "hostname"] => true,
        ["node" | "python" | "git" | "npm" | "cargo", "--version"] => true,
        _ => false,
    }
}

#[derive(Default, Clone, serde::Serialize, serde::Deserialize)]
pub(super) struct Recall {
    cmd: Vec<String>,
    powershell: Vec<String>,
    pub(super) paused: bool,
    #[serde(skip)]
    confirm: Option<u64>,
}

impl Recall {
    pub fn load(store: &Store) -> Self {
        let mut data: Self = store
            .preference(KEY)
            .ok()
            .flatten()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        for list in [&mut data.cmd, &mut data.powershell] {
            list.retain(|s| allowed(s));
            list.truncate(LIMIT);
        }
        data
    }
    fn save(&self, store: &Store) -> anyhow::Result<()> {
        store.set_preference(KEY, &serde_json::to_string(self)?)
    }
    pub fn rows(&self, kind: Kind) -> &[String] {
        match kind {
            Kind::Cmd => &self.cmd,
            Kind::PowerShell => &self.powershell,
            _ => &[],
        }
    }
    pub fn remember(&mut self, kind: Kind, line: &str, store: &Store) -> anyhow::Result<()> {
        let line = line.trim_end_matches(' ');
        if self.paused || !allowed(line) {
            return Ok(());
        }
        let rows = match kind {
            Kind::Cmd => &mut self.cmd,
            Kind::PowerShell => &mut self.powershell,
            _ => return Ok(()),
        };
        if rows.first().is_some_and(|s| s == line) {
            return Ok(());
        }
        rows.retain(|s| s != line);
        rows.insert(0, line.into());
        rows.truncate(LIMIT);
        self.save(store)
    }
}

impl Workspace {
    pub(super) fn complete_line_input(
        &mut self,
        id: u64,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(t) = self
            .terminals
            .tabs
            .iter_mut()
            .find(|t| t.id == id && t.line_open && t.end.is_none() && t.target.is_empty())
        else {
            return false;
        };
        let input = t.field.read(cx).value().to_string();
        if input.is_empty() {
            return false;
        }
        let Some(next) = t
            .line_cycle
            .complete_field(&input, self.terminals.recall.rows(t.kind))
        else {
            return false;
        };
        t.field.update(cx, |state, cx| {
            state.set_value(next, w, cx);
            state.focus(w, cx)
        });
        cx.notify();
        true
    }
    pub(super) fn recall_panel(
        &self,
        t: &Tab,
        accent: u32,
        hover: u32,
        cx: &mut Context<Self>,
    ) -> Div {
        let id = t.id;
        let kind = t.kind;
        let book = &self.terminals.recall;
        let rows = book.rows(t.kind);
        let paused = book.paused;
        let confirm = book.confirm == Some(id);
        div()
            .flex()
            .flex_col()
            .gap_1()
            .px_3()
            .pb_2()
            .text_xs()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .flex_wrap()
                    .child(div().mr_2().child("常用"))
                    .children(QUICK.iter().map(|cmd| {
                        shell_text(cmd, accent, hover).on_click(
                            cx.listener(move |this, _, w, cx| this.fill_command(id, cmd, w, cx)),
                        )
                    })),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .child(div().flex_1().child(format!(
                        "{} 历史 · {} 条",
                        t.kind.name(),
                        rows.len()
                    )))
                    .child(
                        shell_text(
                            if paused {
                                "恢复记录"
                            } else {
                                "暂停记录"
                            },
                            accent,
                            hover,
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            let mut book = this.terminals.recall.clone();
                            book.paused = !paused;
                            book.confirm = None;
                            this.apply_recall(book, cx)
                        })),
                    )
                    .when(confirm, |d| {
                        d.child(shell_text("取消", accent, hover).on_click(cx.listener(
                            |this, _, _, cx| {
                                this.terminals.recall.confirm = None;
                                cx.notify()
                            },
                        )))
                    })
                    .when(!rows.is_empty(), |d| {
                        d.child(
                            shell_text(
                                if confirm {
                                    "确认清空"
                                } else {
                                    "清空历史"
                                },
                                accent,
                                hover,
                            )
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    let mut book = this.terminals.recall.clone();
                                    if confirm && book.confirm == Some(id) {
                                        if kind == Kind::Cmd {
                                            book.cmd.clear()
                                        } else {
                                            book.powershell.clear()
                                        }
                                        book.confirm = None;
                                        this.apply_recall(book, cx);
                                    } else {
                                        this.terminals.recall.confirm = Some(id);
                                        cx.notify()
                                    }
                                },
                            )),
                        )
                    }),
            )
            .when(rows.is_empty(), |d| {
                d.child("仅记录部分本地常用命令。输入前缀后按 Tab 补全，点击命令可先编辑。")
            })
            .child(
                div()
                    .id(("terminal-history", id))
                    .max_h(px(112.))
                    .overflow_y_scroll()
                    .children(rows.iter().enumerate().map(|(index, cmd)| {
                        let line = cmd.clone();
                        div()
                            .id(("recall", index))
                            .cursor_pointer()
                            .rounded_md()
                            .px_2()
                            .py_1()
                            .font_family("Consolas")
                            .text_sm()
                            .truncate()
                            .hover(move |d| d.bg(rgb(hover)))
                            .child(line.clone())
                            .on_click(cx.listener(move |this, _, w, cx| {
                                this.fill_command(id, &line, w, cx)
                            }))
                    })),
            )
    }
    fn apply_recall(&mut self, book: Recall, cx: &mut Context<Self>) {
        if book.save(&self.store).is_ok() {
            self.terminals.recall = book
        } else {
            self.error = Some("保存命令历史设置失败".into())
        }
        cx.notify()
    }
    fn fill_command(&mut self, id: u64, line: &str, w: &mut Window, cx: &mut Context<Self>) {
        let Some(t) = self
            .terminals
            .tabs
            .iter_mut()
            .find(|t| t.id == id && t.end.is_none() && t.target.is_empty())
        else {
            return;
        };
        t.line_open = true;
        if !t.field.read(cx).value().is_empty() {
            self.error = Some("请先清空行输入框".into());
        } else {
            t.field.update(cx, |s, cx| {
                s.set_value(line.to_owned(), w, cx);
                s.focus(w, cx)
            });
            t.history_open = false;
            self.terminals.recall.confirm = None;
        }
        cx.notify();
    }
    pub(super) fn toggle_history(&mut self, id: u64, cx: &mut Context<Self>) {
        if let Some(t) = self
            .terminals
            .tabs
            .iter_mut()
            .find(|t| t.id == id && t.target.is_empty())
        {
            t.history_open = !t.history_open;
            self.terminals.recall.confirm = None;
            cx.notify()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Kind, Recall, Store};
    #[::core::prelude::v1::test]
    fn keeps_recent_local_commands_only() -> anyhow::Result<()> {
        let db = Store::temporary()?;
        let mut h = Recall::default();
        for line in [
            "git status",
            "ls",
            "git status",
            "git push https://user:password@host",
            "echo abc",
            "git config user.name abc",
            " cd private",
            "npm run test --token abc",
            "cd .ssh",
            "git status\rdir",
            "git log | more",
        ] {
            h.remember(Kind::Cmd, line, &db)?;
        }
        h.remember(Kind::Ssh, "git status", &db)?;
        h.remember(Kind::Sftp, "ls", &db)?;
        let mut h = Recall::load(&db);
        assert_eq!(h.rows(Kind::Cmd), ["git status", "ls"]);
        assert!(h.rows(Kind::PowerShell).is_empty());
        assert!(h.rows(Kind::Ssh).is_empty());
        h.paused = true;
        h.remember(Kind::Cmd, "pwd", &db)?;
        assert_eq!(h.rows(Kind::Cmd).len(), 2);
        Ok(())
    }
}
