use super::*;
use crate::services::chat::{self, Control, Message};
use crate::services::codex;
use crate::workspace::appearance as palette;
use std::collections::VecDeque;
#[derive(Default)]
struct Earlier {
    token: Option<uuid::Uuid>,
    pages: codex::Pages,
    recent: Option<(codex::Pages, String, Vec<Arc<Image>>)>,
    images: Vec<Arc<Image>>,
    text: String,
    show: bool,
    error: bool,
}

pub(super) struct Chat {
    pub(super) open: bool,
    input: Entity<TextareaState>,
    thread: Option<String>,
    folder: Option<PathBuf>,
    control: Option<tokio::sync::mpsc::Sender<Control>>,
    messages: Vec<(String, String, String)>,
    approvals: VecDeque<Value>,
    images: Vec<(String, String)>,
    status: String,
    scroll: ScrollHandle,
    follow: bool,
    started: bool,
    earlier: Earlier,
}
impl Chat {
    pub(super) fn new(w: &mut Window, cx: &mut Context<Workspace>) -> Self {
        Self {
            open: false,
            input: cx.new(|cx| {
                TextareaState::new(w, cx)
                    .rows(3)
                    .placeholder(palette::tr("输入消息，点击发送。运行中可追加指示。"))
            }),
            thread: None,
            folder: None,
            control: None,
            messages: vec![],
            approvals: Default::default(),
            images: vec![],
            status: "使用本机 Codex · 只读沙箱 · 按请求审批".into(),
            scroll: ScrollHandle::new(),
            follow: true,
            started: false,
            earlier: Earlier::default(),
        }
    }
    fn push(&mut self, kind: &str, text: String) {
        self.messages.push((String::new(), kind.to_string(), text));
        if self.messages.len() > 200 {
            self.messages.remove(0);
        }
    }
    fn event(&mut self, e: Value) {
        let s = |k: &str| e[k].as_str().unwrap_or("").to_owned();
        match s("type").as_str() {
            "session" => {
                self.thread = Some(s("threadId"));
                self.status = format!("{} · 连接成功", s("model"))
            }
            "started" => {
                self.started = true;
                self.status = "正在处理…".into()
            }
            "approval" => self.approvals.push_back(e),
            "steered" => {
                if e["error"].is_null() {
                    self.push("我", s("text"))
                } else {
                    self.push("追加失败", s("error"))
                }
            }
            "activity" => self.status = format!("正在执行 · {}", s("text")),
            "unsupported" => self.push("未支持的请求", s("name")),
            "delta" | "item" => {
                let delta = e["type"] == "delta";
                let item = if delta { &e } else { &e["item"] };
                let id = item["id"].as_str().unwrap_or("");
                let (label, text) = match item["type"].as_str() {
                    Some("fileChange") => (
                        "文件变更",
                        item["changes"]
                            .as_array()
                            .into_iter()
                            .flatten()
                            .map(|v| {
                                format!(
                                    "{}\n{}",
                                    v["path"].as_str().unwrap_or(""),
                                    v["diff"].as_str().unwrap_or("")
                                )
                            })
                            .collect::<Vec<_>>()
                            .join("\n"),
                    ),
                    Some("plan") => ("计划", item["text"].as_str().unwrap_or("").into()),
                    _ => ("Codex", item["text"].as_str().unwrap_or("").into()),
                };
                if let Some(row) = self
                    .messages
                    .iter_mut()
                    .rev()
                    .find(|r| !id.is_empty() && r.0 == id)
                {
                    if delta {
                        row.2.push_str(&text)
                    } else {
                        row.2 = text
                    }
                } else {
                    self.push(label, text);
                    self.messages.last_mut().unwrap().0 = id.into();
                }
                self.status = "正在回复…".into();
            }
            "end" => {
                self.control = None;
                self.approvals.clear();
                self.started = false;
                self.status = if e["error"].is_null() {
                    "已完成".into()
                } else {
                    self.push("提示", s("error"));
                    "已结束".into()
                };
            }
            _ => {}
        }
        if self.follow {
            self.scroll.scroll_to_bottom()
        }
    }
}
impl Workspace {
    pub(in crate::workspace) fn chat_state(&self) -> Value {
        let c = &self.terminals.chat;
        json!({"open":self.page==Page::Codex && c.open,"running":c.control.is_some(),"messages":c.messages.len(),"attachments":c.images.len(),"pending_approvals":c.approvals.len(),"history_loading":c.earlier.token.is_some(),"history_page":c.earlier.show.then(||c.earlier.pages.number())})
    }
    pub(super) fn show_chat(
        &mut self,
        thread: Option<crate::services::codex::Thread>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.invalidate_history_request();
        self.terminals.history.open = false;
        let c = &mut self.terminals.chat;
        c.open = true;
        if let Some(t) = thread {
            if c.thread.as_ref() != Some(&t.id) {
                if c.control.is_some()
                    || !c.messages.is_empty()
                    || !c.input.read(cx).value().is_empty()
                    || !c.images.is_empty()
                {
                    self.error = Some("请先结束当前对话并点击新对话，再从最近会话继续".into());
                    cx.notify();
                    return;
                }
                *c = Chat::new(w, cx);
                c.open = true;
                c.thread = Some(t.id);
                c.folder = Some(t.dir);
                c.status = format!("续聊 · {}", t.title);
                self.earlier_messages(Default::default(), cx);
            }
        }
        self.error = None;
        cx.notify()
    }
    fn earlier_messages(&mut self, mut pages: codex::Pages, cx: &mut Context<Self>) {
        let c = &mut self.terminals.chat;
        let Some(id) = c.thread.clone() else { return };
        if c.earlier.token.is_some() {
            return;
        }
        // Preserve the pre-resume boundary when paging back after new turns.
        if pages.number() == 1
            && let Some((first, text, images)) = c.earlier.recent.clone()
        {
            c.earlier.pages = first;
            c.earlier.text = text;
            c.earlier.images = images;
            c.earlier.error = false;
            c.scroll.set_offset(Default::default());
            cx.notify();
            return;
        }
        let token = uuid::Uuid::new_v4();
        c.earlier.token = Some(token);
        c.earlier.show = true;
        let cursor = pages.cursor();
        cx.notify();
        cx.spawn(async move |weak, cx| {
            let response = cx
                .background_executor()
                .spawn(async move {
                    let data = codex::read(Some(id), cursor)?;
                    pages.received(&data);
                    codex::history(data, true).map(|(text, images)| (pages, text, images))
                })
                .await;
            let _ = weak.update(cx, |this, cx| {
                let c = &mut this.terminals.chat;
                if c.earlier.token != Some(token) {
                    return;
                }
                c.earlier.token = None;
                match response {
                    Ok((pages, text, images)) => {
                        c.earlier.images = images
                            .into_iter()
                            .map(|bytes| Arc::new(Image::from_bytes(ImageFormat::Png, bytes)))
                            .collect();
                        c.earlier.text = if text.is_empty() {
                            "没有历史文字消息".to_owned()
                        } else {
                            text
                        };
                        if pages.number() == 1 {
                            c.earlier.recent = Some((
                                pages.clone(),
                                c.earlier.text.clone(),
                                c.earlier.images.clone(),
                            ));
                        }
                        c.earlier.pages = pages;
                        c.earlier.error = false;
                        if c.messages.is_empty() && c.earlier.pages.number() == 1 {
                            c.scroll.scroll_to_bottom()
                        } else {
                            c.scroll.set_offset(Default::default())
                        }
                    }
                    Err(_) => {
                        c.earlier.error = true;
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
    fn earlier_bar(&self, cx: &mut Context<Self>) -> Div {
        let h = &self.terminals.chat.earlier;
        let mut row = div()
            .flex()
            .items_center()
            .gap_2()
            .text_xs()
            .text_color(palette::ink(MUTED));
        if !h.show {
            return row;
        }
        if h.token.is_some() {
            return row.child(palette::tr("正在读取会话历史…"));
        }
        if h.error {
            row =
                row.child(palette::tr("读取失败"))
                    .child(action("重读最近记录", ACCENT).on_click(
                        cx.listener(|this, _, _, cx| this.earlier_messages(Default::default(), cx)),
                    ));
        }
        row = row.child(format!("会话历史 · 第 {} 页", h.pages.number()));
        for (label, older) in [("更早", true), ("更新", false)] {
            if let Some(page) = h.pages.step(older) {
                row = row.child(action(label, ACCENT).on_click(
                    cx.listener(move |this, _, _, cx| this.earlier_messages(page.clone(), cx)),
                ));
            }
        }
        row
    }
    fn send_chat(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let folder = self.terminals.dir();
        let c = &mut self.terminals.chat;
        if c.earlier.token.is_some() && c.earlier.recent.is_none() {
            self.error = Some("正在载入最近记录，请稍后再发送".into());
            cx.notify();
            return;
        }
        let text = c.input.read(cx).value().trim().to_owned();
        if text.is_empty() || text.len() > 96000 {
            self.error = Some("请输入 1 至 96000 字节的消息".into());
            cx.notify();
            return;
        }
        if let Some(control) = &c.control {
            if !c.started || control.try_send(Control::Steer { text }).is_err() {
                self.error = Some("尚不能追加，请稍后再试".into());
                cx.notify();
                return;
            }
        } else {
            let folder = c.folder.clone().unwrap_or(folder);
            let msg = Message {
                thread_id: c.thread.clone(),
                cwd: folder.to_string_lossy().into_owned(),
                text: text.clone(),
                images: c.images.iter().map(|i| i.1.clone()).collect(),
            };
            let run = match chat::start(msg) {
                Ok(r) => r,
                Err(e) => {
                    self.error = Some(e);
                    cx.notify();
                    return;
                }
            };
            c.folder = Some(folder);
            c.control = Some(run.control);
            c.status = "正在连接 Codex…".into();
            let names = c
                .images
                .drain(..)
                .map(|i| i.0)
                .collect::<Vec<_>>()
                .join("、");
            c.push(
                "我",
                if names.is_empty() {
                    text
                } else {
                    format!("{text}\n附件 · {names}")
                },
            );
            c.follow = true;
            c.scroll.scroll_to_bottom();
            cx.spawn(async move |weak, cx| {
                let rx = run.events;
                while let Ok(first) = rx.recv().await {
                    let more = weak
                        .update(cx, |this, cx| {
                            let c = &mut this.terminals.chat;
                            for event in std::iter::once(first)
                                .chain(std::iter::from_fn(|| rx.try_recv().ok()).take(63))
                            {
                                c.event(event)
                            }
                            cx.notify();
                            c.control.is_some()
                        })
                        .unwrap_or(false);
                    if !more {
                        return;
                    }
                }
                let _ = weak.update(cx, |this, cx| {
                    this.terminals
                        .chat
                        .event(json!({"type":"end","error":"对话进程已断开"}));
                    cx.notify()
                });
            })
            .detach();
        }
        self.error = None;
        self.terminals
            .chat
            .input
            .update(cx, |s, cx| s.set_value("", w, cx));
        cx.notify();
    }
    fn attach_chat(&mut self, cx: &mut Context<Self>) {
        let picker = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: Some("选择图片 · 发送后交给 Codex".into()),
        });
        cx.spawn(async move |weak, cx| {
            if let Ok(Ok(Some(paths))) = picker.await {
                let _ = weak.update(cx, |this, cx| {
                    let c = &mut this.terminals.chat;
                    if c.control.is_some() {
                        return;
                    }
                    for path in paths {
                        if c.images.len() >= 4 {
                            this.error = Some("最多 4 张图片".into());
                            break;
                        }
                        match chat::attachment(&path) {
                            Ok(url) => c.images.push((
                                path.file_name()
                                    .unwrap_or_default()
                                    .to_string_lossy()
                                    .into_owned(),
                                url,
                            )),
                            Err(e) => {
                                this.error = Some(e);
                                break;
                            }
                        }
                    }
                    cx.notify()
                });
            }
        })
        .detach()
    }
    pub(super) fn chat_view(&self, cx: &mut Context<Self>) -> Div {
        let c = &self.terminals.chat;
        let running = c.control.is_some();
        let dir = c.folder.clone().unwrap_or_else(|| self.terminals.dir());
        let mut body=div().flex().flex_col().flex_1().min_h_0().gap_2().text_sm()
            .child(div().flex().items_center().gap_2()
                .child(div().flex_1().min_w_0().truncate().text_color(palette::ink(MUTED)).child(format!("{} · {}",dir.display(),c.status)))
                .when(!running,|d|d.child(action("新对话",ACCENT).on_click(cx.listener(|this,_,w,cx|{
                    let c=&mut this.terminals.chat;
                    if !c.input.read(cx).value().is_empty()||!c.images.is_empty(){
                        this.error=Some("请先处理未发送的消息或图片".into())
                    }else{
                        *c=Chat::new(w,cx);c.open=true;this.error=None
                    }
                    cx.notify()
                }))))
                .child(action(if c.follow{"暂停跟随"}else{"跟随回复"},MUTED).on_click(cx.listener(|this,_,_,cx|{
                    let c=&mut this.terminals.chat;c.follow=!c.follow;if c.follow{c.scroll.scroll_to_bottom()}cx.notify()
                }))))
            .when(c.earlier.show,|d|d.child(self.earlier_bar(cx)))
            .child(div().id("chat-messages").flex_1().min_h_0().overflow_y_scroll().track_scroll(&c.scroll)
                .when(!c.earlier.text.is_empty(),|d|d.child(div().p_3().rounded_lg().mb_2().bg(palette::ink(0xf6f8fc)).child(c.earlier.text.clone())))
                .children(c.earlier.images.iter().enumerate().map(|(i,image)|div().mb_2().child(format!("图片 {}",i+1)).child(img(image.clone()).h(px(196.)).w_full().object_fit(ObjectFit::Contain))))
                .when(c.messages.is_empty(),|d|d.child(div().p_4().text_color(palette::ink(MUTED)).child(palette::tr("发送会调用本机 Codex 账户，可能产生费用。请先核对工作目录。可在最近会话中预览历史。"))))
                .children(c.messages.iter().enumerate().map(|(i,(_,kind,text))|{
                    let copy=text.clone();
                    div().id(("chat-message",i)).mb_2().rounded_lg().p_3().bg(palette::ink(if kind=="我"{TINT}else{0xf6f8fc}))
                        .child(div().flex().items_center().justify_between().child(div().text_color(palette::ink(ACCENT)).child(kind.clone()))
                            .child(action("复制",MUTED).on_click(cx.listener(move|_,_,_,cx|cx.write_to_clipboard(ClipboardItem::new_string(copy.clone()))))))
                        .child(text.clone())
                })));
        if let Some(req) = c.approvals.front() {
            let detail = if req["file"] == true {
                format!(
                    "文件变更 · {}",
                    req["root"].as_str().unwrap_or("当前工作区")
                )
            } else {
                format!(
                    "执行命令 · {}\n{}",
                    req["cwd"].as_str().unwrap_or(""),
                    req["command"].as_str().unwrap_or("未提供命令")
                )
            };
            let can_allow =
                req["file"] == true || req["command"].as_str().is_some_and(|s| !s.is_empty());
            body = body.child(
                div()
                    .rounded_lg()
                    .p_2()
                    .bg(palette::ink(0xfff4de))
                    .child(
                        div()
                            .id("approval-details")
                            .max_h(px(120.))
                            .overflow_y_scroll()
                            .child(format!(
                                "{detail}\n{}",
                                req["reason"].as_str().unwrap_or("")
                            )),
                    )
                    .child(
                        div().flex().gap_2().children(
                            [("拒绝", false), ("本次允许", true)]
                                .into_iter()
                                .filter(|(_, allow)| !*allow || can_allow)
                                .map(|(label, allow)| {
                                    let key = req["key"].as_str().unwrap_or("").to_owned();
                                    action(label, if allow { RED } else { ACCENT }).on_click(
                                        cx.listener(move |this, _, _, cx| {
                                            let c = &mut this.terminals.chat;
                                            if c.approvals.front().is_some_and(|r| r["key"] == key)
                                                && c.control.as_ref().is_some_and(|tx| {
                                                    tx.try_send(Control::Decide {
                                                        key: key.clone(),
                                                        allow,
                                                    })
                                                    .is_ok()
                                                })
                                            {
                                                c.approvals.pop_front();
                                            }
                                            cx.notify()
                                        }),
                                    )
                                }),
                        ),
                    ),
            );
        }
        body.when(!c.images.is_empty(), |d| {
            d.child(
                div()
                    .flex()
                    .items_center()
                    .child(
                        div().flex_1().min_w_0().truncate().child(
                            c.images
                                .iter()
                                .map(|i| i.0.as_str())
                                .collect::<Vec<_>>()
                                .join("、"),
                        ),
                    )
                    .child(
                        action("清空图片", RED).on_click(cx.listener(|this, _, _, cx| {
                            this.terminals.chat.images.clear();
                            cx.notify()
                        })),
                    ),
            )
        })
        .child(
            Textarea::new(&c.input)
                .aria_label(palette::tr("Codex 消息"))
                .h(px(70.)),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .when(!running, |d| {
                    d.child(
                        action("添加图片", MUTED)
                            .on_click(cx.listener(|this, _, _, cx| this.attach_chat(cx))),
                    )
                })
                .child(
                    div()
                        .flex_1()
                        .text_xs()
                        .text_color(palette::ink(MUTED))
                        .child(palette::tr("只读沙箱 · 需要时逐次审批")),
                )
                .when(running, |d| {
                    d.child(action("停止", RED).on_click(cx.listener(|this, _, _, cx| {
                        if let Some(tx) = &this.terminals.chat.control {
                            let _ = tx.try_send(Control::Stop);
                        }
                        cx.notify()
                    })))
                })
                .child(
                    primary(if running { "追加指示" } else { "发送" })
                        .on_click(cx.listener(|this, _, w, cx| this.send_chat(w, cx))),
                ),
        )
    }
}
