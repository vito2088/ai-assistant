use crate::workspace::appearance as palette;
mod advice;
mod completion;
mod display;
mod mouse;
mod preferences;
mod profiles;
mod recall;
mod remote;
mod repository;
use super::*;
use crate::services::shell::{self, Event, Kind};
use serde_json::{Value, json};
use std::{path::PathBuf, sync::mpsc::SyncSender, time::Instant};

pub(super) struct Sessions {
    pub(super) sidebar: bool,
    pub(super) light: bool,
    display: preferences::Display,
    profiles: profiles::Profiles,
    settings_open: bool,
    launching: bool,
    connect: bool,
    sftp: remote::Remote,
    remote: Entity<InputState>,
    recall: recall::Recall,
    tab_strip: ScrollHandle,
    tabs: Vec<Tab>,
    selected: u64,
    next: u64,
    confirm: Option<u64>,
    folder: Option<PathBuf>,
}
struct Tab {
    id: u64,
    target: String,
    title: String,
    kind: Kind,
    dir: PathBuf,
    repository: repository::Repository,
    draft: completion::Draft,
    history_open: bool,
    completion: completion::Cycle,
    input_seq: u64,
    completing: bool,
    mouse: mouse::Mouse,
    screen: vt100::Parser<shell::Replies>,
    input: SyncSender<shell::Input>,
    line_cycle: completion::LineCycle,
    line_open: bool,
    field: Entity<InputState>,
    started: Instant,
    first: Option<u128>,
    end: Option<String>,
    advice: advice::Advice,
    direct: FocusHandle,
    scroll: ScrollHandle,
}
impl Sessions {
    pub(super) fn rail_tabs(&self) -> impl Iterator<Item = (u64, &str, bool)> {
        self.tabs.iter().map(|t| (t.id, t.title.as_str(), self.selected == t.id))
    }
    pub(super) fn new(store: &Store, w: &mut Window, cx: &mut Context<Workspace>) -> Self {
        Self {
            sidebar: store
                .preference("terminal_sidebar")
                .ok()
                .flatten()
                .as_deref()
                == Some("true"),
            light: store.preference("terminal_light").ok().flatten().as_deref() == Some("true"),
            display: preferences::Display::load(store),
            profiles: profiles::Profiles::new(store, w, cx),
            settings_open: false,
            launching: false,
            connect: false,
            remote: cx
                .new(|cx| InputState::new(w, cx).placeholder(palette::tr("SSH 别名或 user@host"))),
            sftp: Default::default(),
            recall: recall::Recall::load(store),
            tab_strip: ScrollHandle::new(),
            tabs: vec![],
            selected: 0,
            next: 1,
            confirm: None,
            folder: None,
        }
    }
    pub(super) fn status(&self) -> Value {
        json!(
            self.tabs
                .iter()
                .map(|t| json!({"id":t.id,"shell":t.kind.name(),"selection":t.mouse.has_selection(),"mouse":t.screen.screen().mouse_protocol_mode()!=vt100::MouseProtocolMode::None,
            "active":self.selected==t.id,"git":t.repository.summary.is_some(),
            "git_status":t.repository.summary.as_ref().map(|g|json!({"staged":g.staged,"modified":g.modified,"untracked":g.untracked,"conflicts":g.conflicts,"ahead":g.ahead,"behind":g.behind})),
            "history_open":t.history_open,"history_count":self.recall.rows(t.kind).len(),"history_paused":self.recall.paused,
            "advice":t.advice.state(),"completing":t.completing,"first_output_ms":t.first,"ended":t.end.is_some()}))
                .collect::<Vec<_>>()
        )
    }
    fn dir(&self) -> PathBuf {
        self.folder
            .clone()
            .or_else(dirs::home_dir)
            .unwrap_or_else(std::env::temp_dir)
    }
}

impl Workspace {
    pub(super) fn start_shell(&mut self, kind: Kind, w: &mut Window, cx: &mut Context<Self>) {
        let target = if matches!(kind, Kind::Ssh | Kind::Sftp) {
            self.terminals.remote.read(cx).value().trim().to_owned()
        } else {
            String::new()
        };
        self.start_session(
            kind,
            self.terminals.dir(),
            target,
            kind.name().to_owned(),
            w,
            cx,
        );
    }
    fn start_session(
        &mut self,
        kind: Kind,
        dir: PathBuf,
        target: String,
        title: String,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.terminals.sftp.open = false;
        if self.terminals.tabs.len() >= 24 {
            self.error = Some("最多保留 24 个终端，请先关闭其他会话".into());
            cx.notify();
            return;
        }
        let started = Instant::now();
        let pipe = match shell::start(kind, dir.clone(), target.clone()) {
            Ok(p) => p,
            Err(e) => {
                self.error = Some(e.to_string());
                cx.notify();
                return;
            }
        };
        self.terminals.launching = false;
        self.terminals.connect = false;
        let id = self.terminals.next;
        self.terminals.next += 1;
        self.terminals.selected = id;
        self.terminals.confirm = None;
        let field =
            cx.new(|cx| InputState::new(w, cx).placeholder(palette::tr("输入命令，Enter 发送")));
        cx.subscribe_in(&field, w, move |this, field, ev: &InputEvent, w, cx| {
            if matches!(ev, InputEvent::PressEnter { .. })
                && this.terminals.selected == id
                && this.page == Page::Terminal
            {
                let text = field.read(cx).value().to_string();
                if !text.is_empty()
                    && this
                        .terminals
                        .tabs
                        .iter()
                        .find(|t| t.id == id)
                        .is_some_and(|t| {
                            t.draft.line(t.kind, t.screen.screen()).is_some_and(|line| {
                                completion::split_prompt(t.kind, &line)
                                    .is_some_and(|(_, input)| !input.trim().is_empty())
                            })
                        })
                {
                    this.error = Some("终端已有未提交的命令，请先处理后再发送行输入".into());
                    cx.notify();
                    return;
                }
                if this.send_key(id, format!("{text}\r").into_bytes(), cx) {
                    field.update(cx, |s, cx| s.set_value("", w, cx));
                }
            }
        })
        .detach();
        let direct = cx.focus_handle();
        direct.focus(w, cx);
        self.terminals
            .tab_strip
            .scroll_to_item(self.terminals.tabs.len());
        self.terminals.tabs.push(Tab {
            id,
            target,
            title,
            kind,
            dir,
            repository: Default::default(),
            draft: Default::default(),
            history_open: false,
            completion: Default::default(),
            input_seq: 0,
            completing: false,
            mouse: Default::default(),
            screen: shell::parser(&pipe.input, self.terminals.display.scrollback),
            input: pipe.input,
            line_cycle: Default::default(),
            line_open: false,
            field,
            started,
            first: None,
            end: None,
            advice: advice::Advice::new(w, cx),
            direct,
            scroll: ScrollHandle::new(),
        });
        self.error = None;
        cx.notify();
        cx.spawn(async move |weak, cx| {
            let rx = pipe.output;
            while let Ok(first) = rx.recv().await {
                let more = weak
                    .update(cx, |this, cx| {
                        let Some(t) = this.terminals.tabs.iter_mut().find(|t| t.id == id) else {
                            return false;
                        };
                        for event in std::iter::once(first)
                            .chain(std::iter::from_fn(|| rx.try_recv().ok()).take(15))
                        {
                            match event {
                                Event::Output(bytes) => {
                                    t.mouse.clear();
                                    t.screen.process(&bytes);
                                    if t.first.is_none() && !t.screen.screen().contents().is_empty()
                                    {
                                        t.first = Some(t.started.elapsed().as_millis());
                                    }
                                }
                                Event::End(message) => t.end = Some(message),
                            }
                        }
                        if this.page == Page::Terminal && this.terminals.selected == id {
                            t.refresh_repository(cx);
                            cx.notify();
                        }
                        t.end.is_none()
                    })
                    .unwrap_or(false);
                if !more {
                    break;
                }
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(16))
                    .await;
            }
        })
        .detach();
    }

    fn paste_terminal(&mut self, id: u64, w: &mut Window, cx: &mut Context<Self>) {
        let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) else {
            return;
        };
        let line = text.trim_end_matches(['\r', '\n']);
        if line.chars().any(char::is_control) {
            self.error = Some("请逐行粘贴，不可包含控制字符".into());
            cx.notify();
        } else if !line.is_empty()
            && self.send_key(id, line.as_bytes().to_vec(), cx)
            && let Some(tab) = self.terminals.tabs.iter().find(|t| t.id == id)
        {
            tab.direct.focus(w, cx);
        }
    }
    fn send_key(&mut self, id: u64, bytes: Vec<u8>, cx: &mut Context<Self>) -> bool {
        let Some(t) = self.terminals.tabs.iter_mut().find(|t| t.id == id) else {
            return false;
        };
        t.input_seq += 1;
        t.completing = false;
        let local = matches!(t.kind, Kind::Cmd | Kind::PowerShell);
        let bytes = if local && bytes == [9] {
            let edit = t.draft.line(t.kind, t.screen.screen()).and_then(|line| {
                t.completion
                    .tab(t.kind, line, self.terminals.recall.rows(t.kind))
            });
            if let Some(query) = t.completion.lookup.take() {
                t.completing = true;
                let seq = t.input_seq;
                cx.spawn(async move |weak, cx| {
                    let (query, matches) = cx
                        .background_executor()
                        .spawn(async move {
                            let matches =
                                repository::local_directory(std::path::Path::new(&query.dir))
                                    .and_then(|dir| {
                                        dir.ancestors().find(|p| p.join(".git").exists())
                                    })
                                    .and_then(|dir| assistant_core::branch::choices(dir).ok())
                                    .map(|(_, rows)| query.resolve(&rows))
                                    .unwrap_or_default();
                            (query, matches)
                        })
                        .await;
                    let _ = weak.update(cx, |this, cx| {
                        let Some(t) = this
                            .terminals
                            .tabs
                            .iter_mut()
                            .find(|t| t.id == id && t.input_seq == seq)
                        else {
                            return;
                        };
                        t.completing = false;
                        if t.end.is_none()
                            && this.page == Page::Terminal
                            && this.terminals.selected == id
                            && let Some(edit) =
                                t.completion.finish(t.screen.screen(), query, matches)
                        {
                            if edit.len() > 32768 || t.input.try_send(edit.clone().into()).is_err()
                            {
                                this.error = Some("补全失败，请重试".into());
                            } else {
                                t.draft.sent(t.kind, t.screen.screen(), &edit);
                            }
                        }
                        cx.notify();
                    });
                })
                .detach();
                cx.notify();
                return true;
            }
            edit.unwrap_or(bytes)
        } else {
            t.completion = Default::default();
            bytes
        };
        let ok = bytes.len() <= 32768
            && t.end.is_none()
            && t.input.try_send(bytes.clone().into()).is_ok();
        self.error = (!ok).then(|| "输入过长、会话已关闭或繁忙".into());
        if ok {
            if local
                && let Some(command) = t.draft.sent(t.kind, t.screen.screen(), &bytes)
                && self
                    .terminals
                    .recall
                    .remember(t.kind, &command, &self.store)
                    .is_err()
            {
                self.error = Some("命令已发送，保存本地历史失败".into());
            }
            t.screen.screen_mut().set_scrollback(0);
        }
        cx.notify();
        ok
    }

    pub(super) fn project_cmd(&mut self, dir: PathBuf, w: &mut Window, cx: &mut Context<Self>) {
        self.terminals.folder = Some(dir);
        self.navigate(Page::Terminal, w, cx);
        self.start_shell(Kind::Cmd, w, cx);
    }

    pub(super) fn select_terminal(
        &mut self,
        id: u64,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> anyhow::Result<()> {
        anyhow::ensure!(self.editing.is_none(), "请先结束编辑");
        let focus = self
            .terminals
            .tabs
            .iter()
            .find(|t| t.id == id)
            .ok_or_else(|| anyhow::anyhow!("终端会话不存在"))?
            .direct
            .clone();
        if self.page != Page::Terminal {
            self.navigate(Page::Terminal, w, cx);
        }
        self.terminals.selected = id;
        self.terminals.confirm = None;
        self.terminals.sftp.open = false;
        self.terminals.launching = false;
        self.terminals.connect = false;
        if let Some(t) = self.terminals.tabs.iter_mut().find(|t| t.id == id) {
            t.refresh_repository(cx);
        }
        if let Some(index) = self.terminals.tabs.iter().position(|t| t.id == id) {
            self.terminals.tab_strip.scroll_to_item(index);
        }
        focus.focus(w, cx);
        cx.notify();
        Ok(())
    }

    pub(super) fn terminal_view(&self, narrow: bool, cx: &mut Context<Self>) -> Div {
        let panel = self.shell_panel(narrow, cx);
        if narrow
            || self.page != Page::Terminal
            || !self.terminals.sidebar
            || self.terminals.launching
            || self.terminals.connect
            || self.terminals.sftp.open
            || self.terminals.selected == 0
        {
            return panel;
        }
        let sessions =
            div()
                .id("sessions")
                .w(px(174.))
                .flex_shrink_0()
                .h_full()
                .overflow_y_scroll()
                .border_r_1()
                .border_color(palette::ink(LINE))
                .px_2()
                .child(
                    div()
                        .p_2()
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(palette::tr("会话列表")),
                )
                .children(self.terminals.tabs.iter().map(|t| {
                    let id = t.id;
                    let active = self.terminals.selected == id;
                    div()
                        .id(("session", id))
                        .cursor_pointer()
                        .rounded_lg()
                        .p_2()
                        .when(active, |d| {
                            d.bg(palette::ink(TINT)).text_color(palette::ink(ACCENT))
                        })
                        .hover(|d| d.bg(palette::ink(TINT)))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .text_sm()
                                .child(div().size(px(7.)).rounded_full().bg(palette::ink(
                                    if t.end.is_some() { MUTED } else { 0x21a179 },
                                )))
                                .child(
                                    div()
                                        .min_w_0()
                                        .truncate()
                                        .child(format!("{} · {id}", t.title)),
                                ),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(palette::ink(MUTED))
                                .truncate()
                                .child(if !t.target.is_empty() {
                                    t.target.clone()
                                } else {
                                    t.dir
                                        .file_name()
                                        .unwrap_or(t.dir.as_os_str())
                                        .to_string_lossy()
                                        .into_owned()
                                }),
                        )
                        .on_click(cx.listener(move |this, _, w, cx| {
                            this.invoke(Command::SelectTerminal { id }, w, cx)
                        }))
                }));
        div().flex().flex_1().min_h_0().child(sessions).child(panel)
    }

    fn launcher(&self, cx: &mut Context<Self>) -> Div {
        let t = &self.terminals;
        let id = t.selected;
        let body = div()
            .flex()
            .flex_col()
            .gap_3()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .px_5()
            .py_3();
        let remote = div()
            .flex()
            .items_center()
            .gap_1()
            .flex_wrap()
            .child(
                div().flex_1().min_w(px(150.)).child(
                    Input::new(&self.terminals.remote)
                        .id("remote-host")
                        .cleanable(true),
                ),
            )
            .child(
                primary("SSH")
                    .on_click(cx.listener(|this, _, w, cx| this.start_shell(Kind::Ssh, w, cx))),
            )
            .child(
                action(
                    if self.terminals.sftp.open {
                        "返回连接"
                    } else {
                        "远程文件"
                    },
                    ACCENT,
                )
                .on_click(cx.listener(|this, _, _, cx| this.toggle_remote(cx))),
            )
            .child(
                action("SFTP", ACCENT)
                    .on_click(cx.listener(|this, _, w, cx| this.start_shell(Kind::Sftp, w, cx))),
            );
        if t.sftp.open {
            return body.child(remote).child(self.remote_view(cx));
        }
        let settings = t.settings_open;
        let light = t.light;
        let fg = if light { 0x172139 } else { 0xf3f6ff };
        let muted = if light { 0x485772 } else { 0xb6c6e2 };
        let local = div()
            .flex()
            .flex_col()
            .gap_3()
            .rounded_xl()
            .p_4()
            .bg(rgb(if light { 0xeff3fb } else { 0x142035 }))
            .text_color(rgb(fg))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(Icon::new(Glyph::FolderCode).size(px(17.)))
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("本地终端"),
                    )
                    .child(div().flex_1())
                    .child(
                        div()
                            .id("choose-shell-dir")
                            .role(Role::Button)
                            .aria_label("选择目录")
                            .cursor_pointer()
                            .text_sm()
                            .text_color(rgb(muted))
                            .hover(move |s| s.text_color(rgb(fg)))
                            .child(palette::tr("选择目录"))
                            .on_click(cx.listener(|_, _, _, cx| {
                                let picker = cx.prompt_for_paths(PathPromptOptions {
                                    files: false,
                                    directories: true,
                                    multiple: false,
                                    prompt: Some("选择启动目录".into()),
                                });
                                cx.spawn(async move |weak, cx| {
                                    if let Ok(Ok(Some(paths))) = picker.await {
                                        let _ = weak.update(cx, |this, cx| {
                                            this.terminals.folder = paths.into_iter().next();
                                            cx.notify();
                                        });
                                    }
                                })
                                .detach();
                            })),
                    ),
            )
            .child(
                div()
                    .flex()
                    .gap_2()
                    .items_center()
                    .font_family("Consolas")
                    .text_size(px(16.))
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .child(t.dir().display().to_string()),
                    )
                    .child(
                        div()
                            .text_color(rgb(if light { 0x09745c } else { 0x69dfc2 }))
                            .child(">"),
                    )
                    .child(div().w(px(8.)).h(px(16.)).bg(rgb(muted))),
            )
            .child(
                div()
                    .flex()
                    .gap_2()
                    .items_center()
                    .child(primary("PowerShell").on_click(
                        cx.listener(|this, _, w, cx| this.start_shell(Kind::PowerShell, w, cx)),
                    ))
                    .child(
                        div()
                            .id("launch-cmd")
                            .role(Role::Button)
                            .aria_label("CMD")
                            .cursor_pointer()
                            .rounded_lg()
                            .h(px(32.))
                            .px_3()
                            .flex()
                            .items_center()
                            .text_sm()
                            .bg(rgb(if light { 0xdce3ff } else { 0x2b3c59 }))
                            .hover(|s| s.bg(rgb(0x464fc7)).text_color(rgb(0xffffff)))
                            .child("CMD")
                            .on_click(
                                cx.listener(|this, _, w, cx| this.start_shell(Kind::Cmd, w, cx)),
                            ),
                    ),
            );
        let header = div()
            .flex()
            .items_center()
            .gap_2()
            .when(id != 0, |d| {
                d.child(
                    icon_button("返回会话", Glyph::ArrowLeft, MUTED).on_click(cx.listener(
                        move |this, _, w, cx| this.invoke(Command::SelectTerminal { id }, w, cx),
                    )),
                )
            })
            .child(
                div()
                    .flex_1()
                    .text_lg()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(if t.connect {
                        "连接档案"
                    } else {
                        "新建会话"
                    }),
            )
            .child(
                action(
                    if settings {
                        "收起设置"
                    } else {
                        "显示设置"
                    },
                    MUTED,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.terminals.settings_open = !settings;
                    cx.notify()
                })),
            );
        body.child(header)
        .child(div().id("terminal-launcher").flex_1().min_h_0().overflow_y_scroll().child(
            div().flex().flex_col().gap_4().pb_3()
            .when(settings,|d|d.child(div().flex().flex_wrap().items_center().gap_2().bg(palette::ink(0xf6f8fc)).rounded_lg().p_2()
                .child(self.terminal_display_options(cx))
                .child(action(if light {"使用深色终端"}else{"使用浅色终端"},ACCENT)
                    .on_click(cx.listener(move |this,_,w,cx|this.invoke(Command::SetTerminalLight{light:!light},w,cx))))))
            .child(local)
            .child(div().flex().flex_col().gap_2()
                .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child("远程连接"))
                .child(remote)
                .child(div().text_xs().text_color(palette::ink(MUTED))
                .child("首次连接请核对 SHA256 指纹。密钥变化时拒绝连接。远程文件需已信任的主机和密钥登录。")))
            .child(self.profile_panel(cx))))
    }

    pub(super) fn close_shell(&mut self, id: u64, w: &mut Window, cx: &mut Context<Self>) {
        let t = &mut self.terminals;
        let Some(index) = t.tabs.iter().position(|tab| tab.id == id) else {
            return;
        };
        if t.confirm != Some(id) && t.tabs[index].end.is_none() {
            t.confirm = Some(id);
        } else {
            t.tabs.remove(index);
            t.confirm = None;
            t.selected = 0;
            if let Some(next) = t.tabs.get(index).or_else(|| t.tabs.last()) {
                let next = next.id;
                self.invoke(Command::SelectTerminal { id: next }, w, cx);
            }
        }
        cx.notify();
    }

    fn shell_panel(&self, narrow: bool, cx: &mut Context<Self>) -> Div {
        let id = self.terminals.selected;
        let tab = self.terminals.tabs.iter().find(|t| t.id == id);
        let Some(t) = tab.filter(|_| {
            !self.terminals.launching && !self.terminals.connect && !self.terminals.sftp.open
        }) else {
            return self.launcher(cx);
        };
        let expanded = !narrow && self.terminals.sidebar;
        let light = self.terminals.light;
        let background = if light { 0xf8fafc } else { 0x101722 };
        let foreground = if light { 0x1b2d47 } else { 0xdce4ef };
        let chrome = if light { 0xe6ecf5 } else { 0x1c2636 };
        let muted = if light { 0x485772 } else { 0xacbbcf };
        let accent = if light { 0x3258c8 } else { 0x8ebaff };
        let body = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .overflow_hidden()
            .bg(rgb(chrome))
            .text_color(rgb(muted));
        let tabs = div()
            .id("shell-tabs")
            .flex()
            .flex_1()
            .min_w_0()
            .h_full()
            .overflow_x_scroll()
            .track_scroll(&self.terminals.tab_strip)
            .children(self.terminals.tabs.iter().map(|tab| {
                let key = tab.id;
                let active = key == id;
                div()
                    .id(("shell", key))
                    .flex()
                    .items_center()
                    .gap_2()
                    .h_full()
                    .flex_shrink_0()
                    .max_w(px(208.))
                    .px_3()
                    .border_t_2()
                    .border_color(rgb(if active { accent } else { chrome }))
                    .cursor_pointer()
                    .text_sm()
                    .when(active, |d| {
                        d.bg(rgb(background)).text_color(rgb(foreground))
                    })
                    .hover(move |d| d.bg(rgb(background)))
                    .child(
                        div()
                            .size(px(6.))
                            .rounded_full()
                            .bg(rgb(if tab.end.is_some() {
                                muted
                            } else if tab.first.is_none() {
                                0xe5ad50
                            } else {
                                0x29bd90
                            })),
                    )
                    .child(
                        div()
                            .truncate()
                            .min_w_0()
                            .child(format!("{}  {}", tab.title, key)),
                    )
                    .on_click(cx.listener(move |this, _, w, cx| {
                        this.invoke(Command::SelectTerminal { id: key }, w, cx)
                    }))
            }));
        let confirm = self.terminals.confirm == Some(id);
        let toolbar = div()
            .flex()
            .h(px(38.))
            .flex_shrink_0()
            .items_center()
            .gap_1()
            .px_1()
            .when(!narrow, |d| {
                d.child(
                    shell_button(
                        "会话列表",
                        if expanded {
                            Glyph::PanelLeft
                        } else {
                            Glyph::PanelLeftOpen
                        },
                        foreground,
                        background,
                    )
                    .on_click(cx.listener(move |this, _, w, cx| {
                        this.invoke(Command::SetTerminalSidebar { open: !expanded }, w, cx)
                    })),
                )
            })
            .child(tabs)
            .when(!confirm, |d| {
                d.child(
                    shell_button("新建 PowerShell", Glyph::Plus, foreground, background).on_click(
                        cx.listener(|this, _, w, cx| this.start_shell(Kind::PowerShell, w, cx)),
                    ),
                )
                .child(
                    shell_button("其他终端与连接", Glyph::ChevronDown, foreground, background)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.terminals.launching = true;
                            cx.notify()
                        })),
                )
                .child(div().h(px(16.)).w(px(1.)).mx_1().bg(rgb(muted)))
                .child(
                    shell_button("关闭当前会话", Glyph::X, foreground, background)
                        .on_click(cx.listener(move |this, _, w, cx| this.close_shell(id, w, cx))),
                )
            })
            .when(confirm, |d| {
                d.child(shell_text("取消", muted, background).on_click(cx.listener(
                    |this, _, _, cx| {
                        this.terminals.confirm = None;
                        cx.notify()
                    },
                )))
                .child(
                    shell_text("确认结束", if light { RED } else { 0xff9696 }, background)
                        .on_click(cx.listener(move |this, _, w, cx| this.close_shell(id, w, cx))),
                )
            });
        let status = if let Some(end) = &t.end {
            end.clone()
        } else if t.completing {
            "正在查找分支…".into()
        } else if t.first.is_none() {
            "连接中…".into()
        } else if !t.target.is_empty() {
            t.target.clone()
        } else {
            t.repository
                .cwd
                .as_ref()
                .unwrap_or(&t.dir)
                .display()
                .to_string()
        };
        let suggestion = if t.end.is_none() && t.target.is_empty() {
            t.draft.line(t.kind, t.screen.screen()).and_then(|line| {
                let (_, input) = completion::split_prompt(t.kind, &line)?;
                completion::history_matches(input, self.terminals.recall.rows(t.kind))
                    .next()
                    .map(|s| format!("Tab  {s}"))
            })
        } else {
            None
        };
        let font_size = self.terminals.display.font_size as f32;
        let line_height = self.terminals.display.line_height();
        let width = mouse::advance(cx, font_size);
        let old_size = t.screen.screen().size();
        let weak = cx.weak_entity();
        let measure = canvas(
            |_, _, _| (),
            move |bounds, _, window, _| {
                let cols = ((f32::from(bounds.size.width - px(26.)) / width).floor() as u16)
                    .clamp(30, 240);
                let rows = ((f32::from(bounds.size.height - px(26.)) / line_height).floor() as u16)
                    .clamp(5, 120);
                if (rows, cols) != old_size {
                    window.on_next_frame(move |_, cx| {
                        let _ = weak.update(cx, |this, cx| {
                            if let Some(tab) = this.terminals.tabs.iter_mut().find(|t| t.id == id)
                                && tab.screen.screen().size() != (rows, cols)
                                && tab.input.try_send(shell::Input::Resize(rows, cols)).is_ok()
                            {
                                tab.mouse.clear();
                                tab.screen.screen_mut().set_size(rows, cols);
                                cx.notify();
                            }
                        });
                    });
                }
            },
        )
        .absolute()
        .inset_0();
        let focus = t.direct.clone();
        let app_cursor = t.screen.screen().application_cursor();
        use mouse::EventKind::*;
        let screen = div()
            .id(("shell-output", id))
            .flex_1()
            .min_h_0()
            .overflow_y_hidden()
            .overflow_x_scroll()
            .track_scroll(&t.scroll)
            .track_focus(&t.direct)
            .map(|mut d| {
                for (button, code) in [
                    (MouseButton::Left, 0),
                    (MouseButton::Middle, 1),
                    (MouseButton::Right, 2),
                ] {
                    let handle = focus.clone();
                    d = d
                        .on_mouse_down(
                            button,
                            cx.listener(move |this, e: &MouseDownEvent, w, cx| {
                                handle.focus(w, cx);
                                this.terminal_pointer(
                                    id,
                                    e.position,
                                    Down(code),
                                    e.modifiers.shift,
                                    cx,
                                )
                            }),
                        )
                        .on_mouse_up(
                            button,
                            cx.listener(move |this, e: &MouseUpEvent, _, cx| {
                                this.terminal_pointer(
                                    id,
                                    e.position,
                                    Up(code),
                                    e.modifiers.shift,
                                    cx,
                                )
                            }),
                        )
                        .on_mouse_up_out(
                            button,
                            cx.listener(move |this, e: &MouseUpEvent, _, cx| {
                                this.terminal_pointer(
                                    id,
                                    e.position,
                                    Up(code),
                                    e.modifiers.shift,
                                    cx,
                                )
                            }),
                        );
                }
                d
            })
            .on_mouse_move(cx.listener(move |this, e: &MouseMoveEvent, _, cx| {
                this.terminal_pointer(id, e.position, Move, e.modifiers.shift, cx)
            }))
            .on_scroll(cx.listener(move |this, e: &ScrollEvent, _, cx| {
                let y = e.delta.pixel_delta(px(line_height)).y;
                if y != px(0.) {
                    this.terminal_pointer(id, e.position, Wheel(y > px(0.)), e.modifiers.shift, cx)
                }
            }))
            .on_key_down(cx.listener(move |this, event: &KeyDownEvent, w, cx| {
                if this.terminals.selected != id
                    || !this
                        .terminals
                        .tabs
                        .iter()
                        .any(|tab| tab.id == id && tab.direct.is_focused(w) && tab.end.is_none())
                {
                    return;
                }
                let key = &event.keystroke;
                let m = key.modifiers;
                if m.control && !m.alt && !m.platform {
                    let selected = this
                        .terminals
                        .tabs
                        .iter()
                        .any(|t| t.id == id && t.mouse.has_selection());
                    let plain_local = this.terminals.tabs.iter().any(|t| {
                        t.id == id && t.target.is_empty() && !t.screen.screen().alternate_screen()
                    });
                    match key.key.as_str() {
                        "c" if m.shift || selected => {
                            if let Some(tab) =
                                this.terminals.tabs.iter().find(|t| t.id == id && selected)
                            {
                                cx.write_to_clipboard(ClipboardItem::new_string(
                                    tab.mouse.copy(tab.screen.screen()),
                                ));
                            }
                            cx.stop_propagation();
                            w.prevent_default();
                            return;
                        }
                        "v" if m.shift || plain_local => {
                            this.paste_terminal(id, w, cx);
                            cx.stop_propagation();
                            w.prevent_default();
                            return;
                        }
                        "h" if m.shift && plain_local => {
                            this.toggle_history(id, cx);
                            cx.stop_propagation();
                            w.prevent_default();
                            return;
                        }
                        _ => {}
                    }
                }
                if this.terminal_shortcut(id, &event.keystroke, w, cx) {
                    cx.stop_propagation();
                    w.prevent_default();
                    return;
                }
                if let Some(bytes) = display::encode(&event.keystroke, app_cursor) {
                    this.send_key(id, bytes, cx);
                    cx.stop_propagation();
                    w.prevent_default();
                }
            }))
            .border_1()
            .border_color(rgb(background))
            .bg(rgb(background))
            .text_color(rgb(foreground))
            .font_family("Consolas")
            .text_size(px(font_size))
            .relative()
            .p_3()
            .line_height(px(line_height))
            .child(measure)
            .child(
                div()
                    .w(px(old_size.1 as f32 * width))
                    .whitespace_nowrap()
                    .child(display::render(
                        t.screen.screen(),
                        t.mouse.selection(t.screen.screen()),
                        foreground,
                        background,
                    )),
            );
        let local = t.target.is_empty() && t.end.is_none();
        body.child(toolbar)
            .child(screen)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .h(px(32.))
                    .flex_shrink_0()
                    .px_2()
                    .text_xs()
                    .when(local && t.repository.summary.is_some(), |d| {
                        d.child(self.terminal_branch_badge(t, narrow || expanded, cx))
                    })
                    .child(div().flex_1().min_w_0().truncate().map(|d| {
                        if let Some(text) = suggestion {
                            d.text_color(rgb(accent)).child(text)
                        } else {
                            d.child(status)
                        }
                    }))
                    .when(
                        !narrow && !expanded && t.repository.summary.is_none(),
                        |d| {
                            d.child(
                                div()
                                    .mr_2()
                                    .child(format!("{} × {}", old_size.1, old_size.0)),
                            )
                        },
                    )
                    .when(local, |d| {
                        d.child(
                            shell_text(
                                if t.history_open {
                                    "收起历史"
                                } else {
                                    "历史"
                                },
                                accent,
                                background,
                            )
                            .on_click(
                                cx.listener(move |this, _, _, cx| this.toggle_history(id, cx)),
                            ),
                        )
                        .child(self.advice_toggle(t, accent, background, cx))
                        .child(
                            shell_text(
                                if t.line_open {
                                    "收起输入"
                                } else {
                                    "行输入"
                                },
                                accent,
                                background,
                            )
                            .on_click(cx.listener(
                                move |this, _, w, cx| {
                                    if let Some(tab) =
                                        this.terminals.tabs.iter_mut().find(|tab| tab.id == id)
                                    {
                                        tab.line_open = !tab.line_open;
                                        if tab.line_open {
                                            tab.field.update(cx, |s, cx| s.focus(w, cx));
                                        } else {
                                            tab.direct.focus(w, cx);
                                        }
                                        cx.notify();
                                    }
                                },
                            )),
                        )
                    })
                    .child(
                        shell_button(
                            if t.mouse.has_selection() {
                                "复制选区"
                            } else {
                                "复制屏幕"
                            },
                            Glyph::Copy,
                            muted,
                            background,
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if let Some(t) = this.terminals.tabs.iter().find(|t| t.id == id) {
                                cx.write_to_clipboard(ClipboardItem::new_string(
                                    t.mouse.copy(t.screen.screen()),
                                ));
                            }
                        })),
                    )
                    .when(t.end.is_none(), |d| {
                        d.child(
                            shell_button("粘贴单行文本", Glyph::Clipboard, muted, background)
                                .on_click(cx.listener(move |this, _, w, cx| {
                                    this.paste_terminal(id, w, cx)
                                })),
                        )
                    })
                    .children([("上页", true), ("下页", false)].map(|(name, up)| {
                        shell_button(
                            name,
                            if up {
                                Glyph::ChevronUp
                            } else {
                                Glyph::ChevronDown
                            },
                            muted,
                            background,
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if let Some(t) = this.terminals.tabs.iter_mut().find(|t| t.id == id) {
                                t.mouse.clear();
                                let off = t.screen.screen().scrollback();
                                t.screen.screen_mut().set_scrollback(if up {
                                    (off + 20).min(this.terminals.display.scrollback)
                                } else {
                                    off.saturating_sub(20)
                                });
                                cx.notify();
                            }
                        }))
                    })),
            )
            .when(local && t.history_open, |d| {
                d.child(self.recall_panel(t, accent, background, cx))
            })
            .when(local && t.advice.visible(), |d| {
                d.child(
                    div()
                        .bg(palette::surface())
                        .text_color(palette::ink(INK))
                        .pt_2()
                        .child(self.advice_bar(t, cx)),
                )
            })
            .when(local && t.line_open, |d| {
                d.child(
                    div()
                        .id("terminal-entry")
                        .bg(palette::surface())
                        .text_color(palette::ink(INK))
                        .pt_2()
                        .capture_key_down(cx.listener(move |this, e: &KeyDownEvent, w, cx| {
                            if e.keystroke.key == "tab"
                                && e.keystroke.modifiers == Default::default()
                                && this.complete_line_input(id, w, cx)
                            {
                                cx.stop_propagation();
                                w.prevent_default();
                            }
                        }))
                        .on_key_down(cx.listener(move |this, e: &KeyDownEvent, w, cx| {
                            if this.terminals.selected == id
                                && this.terminal_shortcut(id, &e.keystroke, w, cx)
                            {
                                cx.stop_propagation();
                                w.prevent_default();
                            }
                        }))
                        .flex()
                        .items_center()
                        .gap_1()
                        .flex_wrap()
                        .child(
                            div().flex_1().min_w(px(150.)).child(
                                Input::new(&t.field)
                                    .id("shell-input")
                                    .aria_label(palette::tr("终端输入")),
                            ),
                        )
                        .children(
                            [
                                ("↑", "\x1b[A"),
                                ("↓", "\x1b[B"),
                                ("Tab", "\t"),
                                ("Esc", "\x1b"),
                                ("Ctrl+C", "\x03"),
                            ]
                            .map(|(name, key)| {
                                action(name, ACCENT).on_click(cx.listener(move |this, _, w, cx| {
                                    if name == "Tab" {
                                        this.complete_line_input(id, w, cx);
                                        return;
                                    }
                                    this.send_key(id, key.as_bytes().to_vec(), cx);
                                }))
                            }),
                        ),
                )
            })
    }
}

#[cfg(all(test, windows))]
mod integration;

fn shell_button(
    label: &'static str,
    icon: Glyph,
    color: u32,
    hover: u32,
) -> impl StatefulInteractiveElement + IntoElement {
    div()
        .id(label)
        .role(Role::Button)
        .aria_label(label)
        .cursor_pointer()
        .tooltip(move |w, cx| component::tooltip::Tooltip::new(label).build(w, cx))
        .flex()
        .items_center()
        .justify_center()
        .size(px(27.))
        .flex_shrink_0()
        .rounded_md()
        .text_color(rgb(color))
        .hover(move |d| d.bg(rgb(hover)))
        .child(Icon::new(icon).size(px(15.)))
}
fn shell_text(
    label: &'static str,
    color: u32,
    hover: u32,
) -> impl StatefulInteractiveElement + IntoElement {
    div()
        .id(label)
        .role(Role::Button)
        .aria_label(label)
        .cursor_pointer()
        .flex()
        .items_center()
        .h(px(25.))
        .px_2()
        .flex_shrink_0()
        .text_xs()
        .rounded_md()
        .text_color(rgb(color))
        .hover(move |d| d.bg(rgb(hover)))
        .child(palette::tr(label))
}
