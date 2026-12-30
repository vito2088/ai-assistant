use super::*;
use crate::workspace::appearance as palette;

fn bubble(
    key: usize,
    label: &str,
    body: &str,
    user: bool,
    cx: &mut Context<Workspace>,
) -> impl IntoElement + use<> {
    let copy = body.to_owned();
    div()
        .id(("assistant-message", key))
        .flex()
        .flex_col()
        .gap_1()
        .px_3()
        .py_2()
        .rounded_lg()
        .when(user, |d| d.bg(palette::ink(0xf6f8fc)))
        .flex_shrink_0()
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(palette::ink(if user { MUTED } else { ACCENT }))
                        .child(label.to_owned()),
                )
                .when(!user, |d| {
                    let preview = body.to_owned();
                    d.child(
                        action("预览", ACCENT).on_click(cx.listener(move |this, _, w, cx| {
                            this.preview("AI 回复".into(), preview.clone(), w, cx)
                        })),
                    )
                })
                .child(
                    action("复制", MUTED).on_click(cx.listener(move |_, _, _, cx| {
                        cx.write_to_clipboard(ClipboardItem::new_string(copy.clone()))
                    })),
                ),
        )
        .child(
            div()
                .text_size(px(15.))
                .line_height(px(24.))
                .whitespace_normal()
                .child(body.to_owned()),
        )
}
impl Workspace {
    fn attach_assistant_text(&self, w: &mut Window, cx: &mut Context<Self>) {
        let session = self.assistant.current;
        let picker = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("选择要插入草稿的文本文件，确认发送后才会交给模型".into()),
        });
        cx.spawn_in(w, async move |weak, cx| {
            let Ok(Ok(Some(mut paths))) = picker.await else {
                return;
            };
            let Some(path) = paths.pop() else { return };
            let result = cx
                .background_executor()
                .spawn(async move {
                    let file = crate::services::documents::Document::open(path)?;
                    ensure!(
                        !file.text.trim().is_empty() && file.text.len() <= 47 * 1024,
                        "请选择 47 KiB 内的非空文本文件"
                    );
                    Ok::<_, anyhow::Error>(format!("【{}】\n{}", file.name, file.text))
                })
                .await;
            let _ = weak.update_in(cx, |this, w, cx| {
                if this.page != Page::Assistant
                    || this.assistant.current != session
                    || this.assistant.pending.is_some()
                {
                    return;
                }
                let a = &mut this.assistant;
                a.error = result
                    .and_then(|text| {
                        let mut draft = a.input.read(cx).value().to_string();
                        if !draft.is_empty() {
                            draft.push_str("\n\n");
                        }
                        draft.push_str(&text);
                        ensure!(draft.len() <= 48 * 1024, "合并后的消息超过 48 KiB");
                        a.input.update(cx, |s, cx| s.set_value(draft, w, cx));
                        Ok(())
                    })
                    .err()
                    .map(|e| e.to_string());
                cx.notify()
            });
        })
        .detach();
    }
    fn submit_assistant(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let text = self.assistant.input.read(cx).value().to_string();
        // Only interpret explicit user input. Replies and automation text never enter this path.
        if let Some(line) = text.trim().strip_prefix('/') {
            let (verb, arg) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
            let arg = arg.trim();
            let route = match verb {
                "打开" => match arg {
                    "工作台" => Some(Page::Home),
                    "文件" => Some(Page::Files),
                    "项目" => Some(Page::Workbench),
                    "事项" => Some(Page::All),
                    "日程" => Some(Page::Agenda),
                    "笔记" => Some(Page::Notes),
                    "浏览器" => Some(Page::Browser),
                    "应用" => Some(Page::Tools),
                    "终端" => Some(Page::Terminal),
                    "编辑器" => Some(Page::Editor),
                    "AI 协作" | "AI协作" => Some(Page::Ai),
                    "计算器" => Some(Page::Calculator),
                    "提醒" => Some(Page::Reminders),
                    "设置" => Some(Page::Data),
                    _ => None,
                },
                "事项" if !arg.is_empty() => Some(Page::All),
                "笔记" if !arg.is_empty() => Some(Page::Notes),
                _ => None,
            };
            let Some(page) = route.filter(|p| self.layout.available(*p)) else {
                self.assistant.error =
                    Some("请输入 /打开 功能名、/事项 内容 或 /笔记 内容，并确认功能已启用".into());
                cx.notify();
                return;
            };
            let result = match verb {
                "事项" => self.dispatch(
                    Command::SaveTodo {
                        id: None,
                        text: arg.into(),
                        due: None,
                        starred: None,
                    },
                    w,
                    cx,
                ),
                "笔记" => self.dispatch(
                    Command::SaveNote {
                        id: None,
                        text: arg.into(),
                    },
                    w,
                    cx,
                ),
                _ => Ok(serde_json::Value::Null),
            };
            match result {
                Ok(_) => {
                    self.assistant
                        .input
                        .update(cx, |s, cx| s.set_value("", w, cx));
                    self.assistant.error = None;
                    self.invoke(Command::Navigate { page }, w, cx);
                }
                Err(e) => self.assistant.error = Some(e.to_string()),
            }
            cx.notify();
            return;
        }
        match self.send_assistant(text, cx) {
            Ok(()) => self
                .assistant
                .input
                .update(cx, |s, cx| s.set_value("", w, cx)),
            Err(e) => self.assistant.error = Some(e.to_string()),
        }
        cx.notify();
    }
    fn session_list(&self, cx: &mut Context<Self>) -> Div {
        let a = &self.assistant;
        let query = a.search.read(cx).value().trim().to_lowercase();
        let matches = a
            .sessions
            .iter()
            .filter(|s| query.is_empty() || s.title.to_lowercase().contains(&query))
            .collect::<Vec<_>>();
        div()
            .flex()
            .flex_col()
            .min_h_0()
            .gap_1()
            .px_2()
            .py_2()
            .bg(palette::ink(0xf6f8fc))
            .rounded_lg()
            .child(
                div()
                    .text_xs()
                    .px_2()
                    .py_1()
                    .text_color(palette::ink(MUTED))
                    .child("历史会话"),
            )
            .child(Input::new(&a.search).id("assistant-search").cleanable(true))
            .child(
                div()
                    .id("assistant-sessions")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .when(matches.is_empty(), |d| {
                        d.child(div().p_2().text_sm().child(if query.is_empty() {
                            "暂无历史会话"
                        } else {
                            "未找到匹配会话"
                        }))
                    })
                    .children(matches.into_iter().map(|s| {
                        let session = s.id;
                        div()
                            .id(("assistant-session", session as u64))
                            .cursor_pointer()
                            .rounded_md()
                            .px_2()
                            .py_2()
                            .text_sm()
                            .truncate()
                            .when(session == a.current, |d| {
                                d.bg(palette::ink(TINT)).text_color(palette::ink(ACCENT))
                            })
                            .hover(|d| d.bg(palette::ink(TINT)))
                            .child(if s.title.is_empty() {
                                "新会话".to_string()
                            } else {
                                s.title.clone()
                            })
                            .on_click(cx.listener(move |this, _, w, cx| {
                                this.invoke(Command::AssistantSelect { session }, w, cx)
                            }))
                    })),
            )
    }
    pub(in crate::workspace) fn assistant_view(
        &self,
        _narrow: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let a = &self.assistant;
        let selected = self.models.selected();
        let choices = self.models.choices();
        let current = choices
            .iter()
            .find(|(id, _)| Some(id) == selected.as_ref())
            .map(|v| v.1.clone())
            .unwrap_or_else(|| "尚未选择模型".into());
        let busy = a.pending.is_some();
        let session = a.current;
        let has_more = a
            .sessions
            .iter()
            .find(|s| s.id == session)
            .is_some_and(|s| s.turns > a.rows.len() as i64);
        let toolbar = div()
            .flex()
            .items_center()
            .gap_1()
            .flex_shrink_0()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(current),
            )
            .when(!choices.is_empty() && !busy, |d| {
                d.child(
                    action("切换模型", ACCENT).on_click(cx.listener(|this, _, _, cx| {
                        this.assistant.picking = !this.assistant.picking;
                        cx.notify()
                    })),
                )
            })
            .child(
                action("模型设置", MUTED)
                    .on_click(cx.listener(move |this, _, w, cx| this.open_model_settings(w, cx))),
            )
            .child(
                action(if a.history { "对话" } else { "历史" }, MUTED).on_click(cx.listener(
                    |this, _, _, cx| {
                        this.assistant.history = !this.assistant.history;
                        cx.notify()
                    },
                )),
            )
            .when(!busy, |d| {
                d.child(primary("新会话").on_click(
                    cx.listener(|this, _, w, cx| this.invoke(Command::AssistantNew {}, w, cx)),
                ))
            });
        let mut thread = div()
            .id("assistant-thread")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&a.scroll)
            .when(has_more, |d| {
                d.child(
                    action("加载更早消息", ACCENT).on_click(cx.listener(|this, _, _, cx| {
                        let a = &mut this.assistant;
                        match this
                            .store
                            .exchanges(a.current, a.rows.first().map(|v| v.id))
                        {
                            Ok(mut rows) => {
                                rows.append(&mut a.rows);
                                a.rows = rows;
                            }
                            Err(e) => a.error = Some(e.to_string()),
                        }
                        cx.notify()
                    })),
                )
            })
            .when(a.rows.is_empty() && !busy, |d| {
                d.child(
                    div()
                        .size_full()
                        .flex()
                        .flex_col()
                        .items_center()
                        .justify_center()
                        .gap_3()
                        .child(img(self.logo.clone()).size(px(46.)))
                        .child(
                            div()
                                .text_xl()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child("今天想聊什么？"),
                        )
                        .child(div().text_sm().text_color(palette::ink(MUTED)).child(
                            if selected.is_none() {
                                "先在模型设置中添加服务地址和模型名"
                            } else {
                                "会话保存在本机，与宠物模式共享"
                            },
                        ))
                        .when(selected.is_none(), |d| {
                            d.child(primary("添加模型").on_click(
                                cx.listener(|this, _, w, cx| this.open_model_settings(w, cx)),
                            ))
                        }),
                )
            });
        for (i, row) in a.rows.iter().enumerate() {
            thread = thread
                .child(bubble(i * 2, "你", &row.prompt, true, cx))
                .child(bubble(i * 2 + 1, &row.model, &row.answer, false, cx));
        }
        if let Some(p) = &a.pending {
            let i = a.rows.len() * 2;
            thread = thread
                .child(bubble(i, "你", &p.prompt, true, cx))
                .child(bubble(
                    i + 1,
                    &p.model,
                    if p.answer.is_empty() {
                        "正在等待回复…"
                    } else {
                        &p.answer
                    },
                    false,
                    cx,
                ));
        }
        let composer = div()
            .flex()
            .flex_col()
            .flex_shrink_0()
            .rounded_lg()
            .border_1()
            .border_color(palette::ink(LINE))
            .p_2()
            .gap_1()
            .capture_key_down(cx.listener(|this, e: &KeyDownEvent, w, cx| {
                if e.keystroke.modifiers.control && e.keystroke.key == "enter" {
                    w.prevent_default();
                    cx.stop_propagation();
                    if this.assistant.pending.is_none() {
                        this.submit_assistant(w, cx);
                    }
                }
            }))
            .child(
                div()
                    .text_xs()
                    .text_color(palette::ink(MUTED))
                    .child("本地操作    /打开 文件    /事项 内容    /笔记 内容"),
            )
            .child(Textarea::new(&a.input).aria_label("AI 消息").h(px(64.)))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .when(!busy && !a.confirming, |d| {
                        d.child(action("插入文本文件", ACCENT).on_click(
                            cx.listener(|this, _, w, cx| this.attach_assistant_text(w, cx)),
                        ))
                    })
                    .when(session != 0 && !busy, |d| {
                        d.child(
                            action(
                                if a.confirming {
                                    "确认删除会话"
                                } else {
                                    "删除会话"
                                },
                                if a.confirming { RED } else { MUTED },
                            )
                            .on_click(cx.listener(
                                move |this, _, w, cx| {
                                    if !this.assistant.confirming {
                                        this.assistant.confirming = true;
                                    } else {
                                        let next = this
                                            .assistant
                                            .sessions
                                            .iter()
                                            .find(|s| s.id != session)
                                            .map_or(0, |s| s.id);
                                        let result =
                                            this.store.remove_conversation(session).and_then(
                                                |_| this.assistant.switch(&this.store, next, w, cx),
                                            );
                                        this.assistant.drafts.remove(&session);
                                        if let Err(e) = result {
                                            this.assistant.error = Some(e.to_string())
                                        }
                                    }
                                    cx.notify()
                                },
                            )),
                        )
                    })
                    .when(a.confirming, |d| {
                        d.child(
                            action("取消", MUTED).on_click(cx.listener(|this, _, _, cx| {
                                this.assistant.confirming = false;
                                cx.notify()
                            })),
                        )
                    })
                    .child(div().flex_1())
                    .when(busy, |d| {
                        d.child(action("停止生成", RED).on_click(cx.listener(
                            move |this, _, w, cx| {
                                this.invoke(Command::AssistantStop { session }, w, cx)
                            },
                        )))
                    })
                    .when(!busy, |d| {
                        d.child(
                            primary("发送").on_click(
                                cx.listener(|this, _, w, cx| this.submit_assistant(w, cx)),
                            ),
                        )
                    }),
            );
        div()
            .size_full()
            .min_h_0()
            .flex()
            .flex_col()
            .gap_2()
            .child(toolbar)
            .when(a.picking, |d| {
                d.child(
                    div()
                        .id("assistant-models")
                        .flex()
                        .gap_1()
                        .overflow_x_scroll()
                        .h(px(36.))
                        .flex_shrink_0()
                        .children(choices.into_iter().enumerate().map(|(i, (id, label))| {
                            div()
                                .id(("assistant-model", i))
                                .flex_shrink_0()
                                .cursor_pointer()
                                .rounded_md()
                                .px_2()
                                .py_1()
                                .text_sm()
                                .when(Some(&id) == selected.as_ref(), |d| {
                                    d.bg(palette::ink(TINT)).text_color(palette::ink(ACCENT))
                                })
                                .child(label)
                                .on_click(cx.listener(move |this, _, w, cx| {
                                    this.invoke(
                                        Command::AssistantSelectModel { id: id.clone() },
                                        w,
                                        cx,
                                    )
                                }))
                        })),
                )
            })
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .gap_3()
                    .when(a.history, |d| d.child(self.session_list(cx).flex_1()))
                    .when(!a.history, |d| {
                        d.child(
                            div()
                                .flex()
                                .flex_col()
                                .flex_1()
                                .min_h_0()
                                .min_w_0()
                                .gap_2()
                                .child(thread)
                                .when_some(a.error.clone(), |d, error| {
                                    d.child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .text_sm()
                                            .text_color(palette::ink(RED))
                                            .child(div().flex_1().child(error))
                                            .when_some(a.retry.clone(), |d, prompt| {
                                                d.child(action("重试", ACCENT).on_click(
                                                    cx.listener(move |this, _, _, cx| {
                                                        if let Err(e) =
                                                            this.send_assistant(prompt.clone(), cx)
                                                        {
                                                            this.assistant.error =
                                                                Some(e.to_string());
                                                            cx.notify()
                                                        }
                                                    }),
                                                ))
                                            }),
                                    )
                                })
                                .child(composer),
                        )
                    }),
            )
    }
}
