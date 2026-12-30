use super::*;
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};

const KEY: &str = "terminal_profiles_v1";

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Profile {
    id: u64,
    name: String,
    kind: String,
    target: String,
    directory: Option<PathBuf>,
}

impl Profile {
    fn shell(&self) -> Result<Kind> {
        ensure!(
            self.id > 0
                && !self.name.trim().is_empty()
                && self.name.chars().count() <= 48
                && !self.name.chars().any(char::is_control),
            "请输入 1 至 48 字的连接名称"
        );
        if self.kind == "SSH" {
            shell::remote_args(&self.target, true)?;
            ensure!(self.directory.is_none(), "远程档案不能指定本地目录");
            return Ok(Kind::Ssh);
        }
        ensure!(
            self.target.is_empty() && self.directory.as_ref().is_some_and(|d| d.is_absolute()),
            "本地目录无效"
        );
        match self.kind.as_str() {
            "CMD" => Ok(Kind::Cmd),
            "PowerShell" => Ok(Kind::PowerShell),
            _ => anyhow::bail!("连接类型无效"),
        }
    }
    fn detail(&self) -> String {
        self.directory
            .as_ref()
            .map(|d| d.display().to_string())
            .unwrap_or_else(|| self.target.clone())
    }
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Book {
    last: u64,
    items: Vec<Profile>,
}
impl Book {
    fn load(store: &Store) -> Result<Self> {
        let Some(raw) = store.preference(KEY)? else {
            return Ok(Self::default());
        };
        let book: Self = serde_json::from_str(&raw)?;
        let mut ids = std::collections::HashSet::new();
        ensure!(book.items.len() <= 100, "档案过多");
        for row in &book.items {
            row.shell()?;
            ensure!(ids.insert(row.id) && row.id <= book.last, "档案编号无效");
        }
        Ok(book)
    }
    fn find(&self, id: u64) -> Result<&Profile> {
        self.items
            .iter()
            .find(|p| p.id == id)
            .ok_or_else(|| anyhow::anyhow!("连接档案不存在"))
    }
    fn commit(
        &mut self,
        store: &Store,
        id: Option<u64>,
        replacement: Option<Profile>,
    ) -> Result<()> {
        let mut next = self.clone();
        if let Some(id) = id {
            next.find(id)?;
            next.items.retain(|row| row.id != id);
        }
        if let Some(mut row) = replacement {
            ensure!(next.items.len() < 100, "最多保存 100 个连接");
            ensure!(
                !next
                    .items
                    .iter()
                    .any(|item| item.name.eq_ignore_ascii_case(&row.name)),
                "连接名称已使用"
            );
            row.id = if let Some(id) = id {
                id
            } else {
                next.last = next
                    .last
                    .checked_add(1)
                    .ok_or_else(|| anyhow::anyhow!("档案编号用尽"))?;
                next.last
            };
            row.shell()?;
            next.items.push(row);
        }
        store.set_preference(KEY, &serde_json::to_string(&next)?)?;
        *self = next;
        Ok(())
    }
}

pub(super) struct Profiles {
    book: Book,
    failed: bool,
    name: Entity<InputState>,
    query: Entity<InputState>,
    editing: Option<u64>,
    deleting: Option<u64>,
}
impl Profiles {
    pub(super) fn new(store: &Store, w: &mut Window, cx: &mut Context<Workspace>) -> Self {
        let book = Book::load(store);
        let query = cx.new(|cx| InputState::new(w, cx).placeholder("搜索名称、主机或目录"));
        cx.subscribe(&query, |_, _, ev: &InputEvent, cx| {
            if matches!(ev, InputEvent::Change) {
                cx.notify()
            }
        })
        .detach();
        Self {
            failed: book.is_err(),
            book: book.unwrap_or_default(),
            name: cx.new(|cx| InputState::new(w, cx).placeholder("连接名称")),
            query,
            editing: None,
            deleting: None,
        }
    }
}

impl Workspace {
    pub(in crate::workspace) fn terminal_profile_state(&self) -> Value {
        let t = &self.terminals;
        let p = &t.profiles;
        json!({"open":self.page==Page::Terminal && t.connect && !t.sftp.open,
            "font_size":t.display.font_size,"scrollback":t.display.scrollback,
            "sidebar":t.sidebar,"light":t.light,"editing":p.editing,"confirm_delete":p.deleting,
            "failed":p.failed,"items":p.book.items.iter().map(|r|json!({"id":r.id,"shell":r.kind})).collect::<Vec<_>>()})
    }
    pub(in crate::workspace) fn open_terminal_profiles(
        &mut self,
        id: Option<u64>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<()> {
        ensure!(self.page == Page::Terminal, "请先打开终端");
        let t = &mut self.terminals;
        let p = &mut t.profiles;
        let row = id.map(|id| p.book.find(id)).transpose()?;
        t.connect = true;
        t.sftp.open = false;
        p.editing = id;
        p.deleting = None;
        if let Some(row) = row {
            p.name
                .update(cx, |s, cx| s.set_value(row.name.clone(), w, cx));
            t.remote
                .update(cx, |s, cx| s.set_value(row.target.clone(), w, cx));
            if let Some(dir) = &row.directory {
                t.folder = Some(dir.clone());
            }
        } else {
            p.name.update(cx, |s, cx| s.set_value("", w, cx));
        }
        self.error = None;
        cx.notify();
        Ok(())
    }
    fn update_profile(
        &mut self,
        kind: Option<Kind>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<()> {
        let t = &mut self.terminals;
        let directory = t.dir();
        let p = &mut t.profiles;
        ensure!(!p.failed, "档案读取失败，未写入任何更改");
        if let Some(kind) = kind {
            let ssh = kind == Kind::Ssh;
            let row = Profile {
                id: 0,
                name: p.name.read(cx).value().trim().to_string(),
                kind: kind.name().into(),
                target: if ssh {
                    t.remote.read(cx).value().trim().to_string()
                } else {
                    String::new()
                },
                directory: (!ssh).then_some(directory),
            };
            p.book.commit(&self.store, p.editing, Some(row))?;
        } else {
            ensure!(p.deleting.is_some(), "请选择要删除的档案");
            p.book.commit(&self.store, p.deleting, None)?;
        }
        p.query.update(cx, |s, cx| s.set_value("", w, cx));
        self.open_terminal_profiles(None, w, cx)
    }
    fn launch_profile(&mut self, id: u64, w: &mut Window, cx: &mut Context<Self>) -> Result<()> {
        let row = self.terminals.profiles.book.find(id)?.clone();
        let kind = row.shell()?;
        if kind == Kind::Ssh {
            self.terminals
                .remote
                .update(cx, |s, cx| s.set_value(row.target.clone(), w, cx));
        }
        self.start_session(
            kind,
            row.directory.unwrap_or_else(|| self.terminals.dir()),
            row.target,
            row.name,
            w,
            cx,
        );
        Ok(())
    }
    pub(super) fn terminal_shortcut(
        &mut self,
        id: u64,
        key: &Keystroke,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let m = key.modifiers;
        if !m.control || !m.shift || m.alt || m.platform {
            return false;
        }
        let Some(tab) = self.terminals.tabs.iter().find(|t| t.id == id) else {
            return false;
        };
        match key.key.as_str() {
            "t" => self.start_session(
                tab.kind,
                tab.dir.clone(),
                tab.target.clone(),
                tab.title.clone(),
                w,
                cx,
            ),
            "w" => {
                self.terminals.confirm = Some(id);
                cx.notify();
            }
            _ => return false,
        }
        true
    }
    pub(super) fn profile_panel(&self, cx: &mut Context<Self>) -> Div {
        let p = &self.terminals.profiles;
        let query = p.query.read(cx).value().trim().to_lowercase();
        let open = self.terminals.connect;
        let editing = p.editing.is_some();
        let matches = |row: &Profile| {
            format!("{} {} {}", row.name, row.kind, row.detail())
                .to_lowercase()
                .contains(&query)
        };
        div()
            .flex()
            .flex_col()
            .gap_2()
            .border_t_1()
            .border_color(palette::ink(LINE))
            .pt_3()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("已存连接"),
                    )
                    .when(!p.book.items.is_empty(), |d| {
                        d.child(
                            div().min_w_0().flex_1().child(
                                Input::new(&p.query)
                                    .id("terminal-profile-filter")
                                    .cleanable(true),
                            ),
                        )
                    })
                    .when(p.book.items.is_empty(), |d| d.child(div().flex_1()))
                    .when(open, |d| {
                        d.child(action("收起档案", MUTED).on_click(cx.listener(
                            |this, _, w, cx| {
                                this.invoke(Command::OpenTerminalProfiles { id: None }, w, cx);
                                this.terminals.connect = false;
                                this.terminals.launching = this.terminals.selected != 0;
                                cx.notify();
                            },
                        )))
                    })
                    .when(!open, |d| {
                        d.child(action("新建档案", ACCENT).on_click(cx.listener(
                            |this, _, w, cx| {
                                this.invoke(Command::OpenTerminalProfiles { id: None }, w, cx)
                            },
                        )))
                    }),
            )
            .when(open, |d| {
                d.child(
                    div()
                        .id("terminal-profile-save")
                        .flex()
                        .items_center()
                        .gap_1()
                        .flex_wrap()
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(150.))
                                .child(Input::new(&p.name).id("terminal-profile-name")),
                        )
                        .child(div().text_xs().child(if editing {
                            "更新为"
                        } else {
                            "保存为"
                        }))
                        .children([Kind::Ssh, Kind::Cmd, Kind::PowerShell].map(|kind| {
                            action(kind.name(), ACCENT).on_click(cx.listener(
                                move |this, _, w, cx| {
                                    this.error = this
                                        .update_profile(Some(kind), w, cx)
                                        .err()
                                        .map(|e| e.to_string());
                                    cx.notify();
                                },
                            ))
                        }))
                        .when(editing, |d| {
                            d.child(action("取消", MUTED).on_click(cx.listener(
                                |this, _, w, cx| {
                                    this.invoke(Command::OpenTerminalProfiles { id: None }, w, cx)
                                },
                            )))
                        }),
                )
            })
            .when(
                !p.failed && !p.book.items.is_empty() && !p.book.items.iter().any(matches),
                |d| {
                    d.child(
                        div()
                            .text_sm()
                            .text_color(palette::ink(MUTED))
                            .child("没有匹配的连接"),
                    )
                },
            )
            .when(p.failed, |d| {
                d.child(
                    div()
                        .text_color(palette::ink(RED))
                        .child("连接档案读取失败，已暂停写入"),
                )
            })
            .when(!p.failed && p.book.items.is_empty(), |d| {
                d.child(
                    div()
                        .text_sm()
                        .text_color(palette::ink(MUTED))
                        .child("可保存上方的 SSH 地址或本地启动目录，密码不会保存。"),
                )
            })
            .child(div().id("terminal-profile-list").children(
                p.book.items.iter().filter(|row| matches(row)).map(|row| {
                    let id = row.id;
                    let deleting = p.deleting == Some(id);
                    div()
                        .id(("terminal-profile", id))
                        .flex()
                        .items_center()
                        .gap_1()
                        .p_2()
                        .border_b_1()
                        .border_color(palette::ink(LINE))
                        .child(
                            div()
                                .min_w_0()
                                .flex_1()
                                .child(
                                    div()
                                        .text_sm()
                                        .truncate()
                                        .child(format!("{} · {}", row.name, row.kind)),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(palette::ink(MUTED))
                                        .truncate()
                                        .child(row.detail()),
                                ),
                        )
                        .when(!deleting, |d| {
                            d.child(action("连接", ACCENT).on_click(cx.listener(
                                move |this, _, w, cx| {
                                    if let Err(e) = this.launch_profile(id, w, cx) {
                                        this.error = Some(e.to_string());
                                        cx.notify()
                                    }
                                },
                            )))
                            .child(action("编辑", MUTED).on_click(cx.listener(
                                move |this, _, w, cx| {
                                    this.invoke(
                                        Command::OpenTerminalProfiles { id: Some(id) },
                                        w,
                                        cx,
                                    )
                                },
                            )))
                        })
                        .when(deleting, |d| {
                            d.child(action("取消", MUTED).on_click(cx.listener(
                                |this, _, _, cx| {
                                    this.terminals.profiles.deleting = None;
                                    cx.notify()
                                },
                            )))
                        })
                        .child(
                            action(if deleting { "确认删除" } else { "删除" }, RED).on_click(
                                cx.listener(move |this, _, w, cx| {
                                    if deleting && this.terminals.profiles.deleting == Some(id) {
                                        this.error = this
                                            .update_profile(None, w, cx)
                                            .err()
                                            .map(|e| e.to_string());
                                    } else {
                                        this.terminals.profiles.deleting = Some(id);
                                    }
                                    cx.notify();
                                }),
                            ),
                        )
                }),
            ))
    }
}

#[cfg(test)]
mod tests {
    use super::{Book, KEY, Kind, Profile, Store};
    use anyhow::Result;
    #[test]
    fn profiles_persist_without_secrets_or_implicit_connections() -> Result<()> {
        let store = Store::temporary()?;
        let mut book = Book::load(&store)?;
        let mut row = Profile {
            id: 0,
            name: "Demo".into(),
            kind: "SSH".into(),
            target: "user@example.invalid:2200".into(),
            directory: None,
        };
        book.commit(&store, None, Some(row.clone()))?;
        assert!(book.commit(&store, None, Some(row.clone())).is_err());
        row.target = "user:secret@host".into();
        assert!(book.commit(&store, Some(1), Some(row.clone())).is_err());
        let raw = store.preference(KEY)?.unwrap();
        assert!(!raw.contains("secret"));
        assert_eq!(
            Book::load(&store)?.find(1)?.target,
            "user@example.invalid:2200"
        );
        row.target = "office".into();
        book.commit(&store, Some(1), Some(row.clone()))?;
        assert_eq!(Book::load(&store)?.find(1)?.target, "office");
        book.commit(&store, Some(1), None)?;
        assert!(book.find(1).is_err());
        row.kind = "CMD".into();
        row.target.clear();
        row.directory = Some(std::env::temp_dir());
        book.commit(&store, None, Some(row))?;
        assert!(Book::load(&store)?.find(2)?.shell()? == Kind::Cmd);
        Ok(())
    }
}
