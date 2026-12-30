use super::*;
use crate::workspace::appearance as palette;
use crate::workspace::provider;

pub(super) struct Advice {
    prompt: Entity<InputState>,
    expanded: bool,
    busy: bool,
    pending: Option<Proposal>,
}
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Proposal {
    command: String,
    explanation: String,
}
fn parse(raw: &str) -> anyhow::Result<Proposal> {
    let proposal: Proposal = serde_json::from_str(raw.trim())?;
    let cmd = &proposal.command;
    anyhow::ensure!(
        !cmd.trim().is_empty()
            && cmd.len() <= 1024
            && !cmd
                .chars()
                .any(|c| c.is_control()
                    || matches!(c,'\u{2028}'..='\u{202e}'|'\u{2066}'..='\u{2069}')),
        "只接受不含控制字符的单行命令"
    );
    anyhow::ensure!(proposal.explanation.chars().count() <= 600, "说明过长");
    Ok(proposal)
}
impl Advice {
    pub(super) fn new(w: &mut Window, cx: &mut Context<Workspace>) -> Self {
        Self {
            expanded: false,
            busy: false,
            pending: None,
            prompt: cx.new(|cx| {
                InputState::new(w, cx)
                    .placeholder(palette::tr("需求发给模型，仅附 Shell 类型，不含屏幕输出"))
            }),
        }
    }
    pub(super) fn visible(&self) -> bool {
        self.expanded || self.pending.is_some() || self.busy
    }
    pub(super) fn state(&self) -> Value {
        json!({"busy":self.busy,"pending":self.pending.is_some()})
    }
}
impl Workspace {
    pub(in crate::workspace) fn review_answer(
        &mut self,
        text: &str,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let result=parse(&json!({"command":text.trim(),"explanation":"来自 AI 协作，执行前请核对命令、当前目录和 Shell。"}).to_string());
        let Ok(proposal) = result else {
            self.error = Some("不能发送含控制字符的命令".into());
            cx.notify();
            return;
        };
        let Some(t) = self.terminals.tabs.iter_mut().find(|t| {
            t.id == self.terminals.selected
                && t.end.is_none()
                && matches!(t.kind, Kind::Cmd | Kind::PowerShell)
        }) else {
            self.error = Some("请先打开并选中一个本地 CMD 或 PowerShell".into());
            cx.notify();
            return;
        };
        if t.advice.pending.is_some() || t.advice.busy {
            self.error = Some("请先处理当前终端建议".into());
            cx.notify();
            return;
        }
        t.advice.pending = Some(proposal);
        self.terminals.sftp.open = false;
        self.terminals.launching = false;
        self.terminals.connect = false;
        self.navigate(Page::Terminal, w, cx)
    }
    fn suggest(&mut self, id: u64, cx: &mut Context<Self>) {
        let Some(t) = self
            .terminals
            .tabs
            .iter_mut()
            .find(|t| t.id == id && t.end.is_none())
        else {
            return;
        };
        if t.advice.busy {
            return;
        }
        let prompt = t.advice.prompt.read(cx).value().trim().to_string();
        if prompt.is_empty() || prompt.len() > 4096 {
            self.error = Some("请填写简短需求（最多 4096 字节）".into());
            cx.notify();
            return;
        }
        let provider = self.browser.provider.clone();
        if let Err(e) = provider.endpoint() {
            self.error = Some(e.to_string());
            cx.notify();
            return;
        }
        self.error = None;
        let system = format!(
            "为 {} 提供一条命令，只返回 JSON，command 是单行命令，explanation 用中文简述作用和风险。不要使用控制字符。",
            t.kind.name()
        );
        t.advice.busy = true;
        let (tx, rx) = async_channel::bounded(1);
        let original = prompt.clone();
        std::thread::spawn(move || {
            let result = provider::complete(
                provider,
                json!([{"role":"system","content":system},{"role":"user","content":prompt}]),
            )
            .and_then(|s| parse(&s));
            let _ = tx.send_blocking(result);
        });
        cx.spawn(async move |weak, cx| {
            let result = rx
                .recv()
                .await
                .unwrap_or_else(|_| Err(anyhow::anyhow!("模型连接中断")));
            let _ = weak.update(cx, |this, cx| {
                if let Some(t) = this.terminals.tabs.iter_mut().find(|t| t.id == id) {
                    t.advice.busy = false;
                    if t.end.is_none() && t.advice.prompt.read(cx).value().trim() == original {
                        match result {
                            Ok(p) => t.advice.pending = Some(p),
                            Err(e)
                                if this.page == Page::Terminal && this.terminals.selected == id =>
                            {
                                this.error = Some(format!("建议不可用 · {e}"))
                            }
                            _ => {}
                        }
                    }
                    cx.notify()
                }
            });
        })
        .detach();
        cx.notify()
    }
    pub(super) fn advice_toggle(
        &self,
        t: &Tab,
        accent: u32,
        background: u32,
        cx: &mut Context<Self>,
    ) -> Div {
        let id = t.id;
        div().when(!t.advice.busy && t.advice.pending.is_none(), |d| {
            d.child(
                shell_text(
                    if t.advice.expanded {
                        "收起建议"
                    } else {
                        "AI 建议"
                    },
                    accent,
                    background,
                )
                .on_click(cx.listener(move |this, _, w, cx| {
                    if let Some(t) = this.terminals.tabs.iter_mut().find(|t| t.id == id) {
                        t.advice.expanded = !t.advice.expanded;
                        if t.advice.expanded {
                            t.advice.prompt.update(cx, |s, cx| s.focus(w, cx));
                        } else {
                            t.direct.focus(w, cx);
                        }
                        cx.notify();
                    }
                })),
            )
        })
    }
    pub(super) fn advice_bar(&self, t: &Tab, cx: &mut Context<Self>) -> Div {
        let id = t.id;
        let bar = div().flex().flex_col().gap_1();
        if t.end.is_some() || !matches!(t.kind, Kind::Cmd | Kind::PowerShell) {
            return bar;
        }
        if let Some(p) = &t.advice.pending {
            return bar
                .child(
                    div()
                        .id("command-review")
                        .max_h(px(110.))
                        .overflow_y_scroll()
                        .text_sm()
                        .rounded_md()
                        .bg(palette::ink(TINT))
                        .p_2()
                        .child(div().font_family("Consolas").child(p.command.clone()))
                        .child(
                            div()
                                .text_color(palette::ink(MUTED))
                                .child(p.explanation.clone()),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(action("放弃", MUTED).on_click(cx.listener(
                            move |this, _, _, cx| {
                                if let Some(t) = this.terminals.tabs.iter_mut().find(|t| t.id == id)
                                {
                                    t.advice.pending = None;
                                    cx.notify()
                                }
                            },
                        )))
                        .child(action("填入命令框，回车执行", ACCENT).on_click(cx.listener(
                            move |this, _, w, cx| {
                                if let Some(t) = this
                                    .terminals
                                    .tabs
                                    .iter_mut()
                                    .find(|t| t.id == id && t.end.is_none())
                                {
                                    t.line_open = true;
                                    if !t.field.read(cx).value().is_empty() {
                                        this.error = Some("请先清空下方命令框".into());
                                        cx.notify();
                                        return;
                                    }
                                    let Some(p) = t.advice.pending.take() else {
                                        return;
                                    };
                                    t.field.update(cx, |s, cx| {
                                        s.set_value(p.command, w, cx);
                                        s.focus(w, cx)
                                    });
                                    cx.notify()
                                }
                            },
                        ))),
                );
        }
        bar.child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(
                    action(
                        if t.advice.busy {
                            "正在请求…"
                        } else {
                            "生成建议"
                        },
                        ACCENT,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| this.suggest(id, cx))),
                )
                .child(
                    div().flex_1().min_w_0().child(
                        Input::new(&t.advice.prompt)
                            .id("terminal-request")
                            .cleanable(true),
                    ),
                ),
        )
    }
}
#[cfg(test)]
mod tests {
    use super::parse;
    #[test]
    fn only_reviewable_text() {
        assert!(parse(r#"{"command":"dir","explanation":"列出文件"}"#).is_ok());
        assert!(parse(r#"{"command":"dir\ncd","explanation":"no"}"#).is_err());
        assert!(parse(r#"{"command":"dir","explanation":"","execute":true}"#).is_err());
    }
}
