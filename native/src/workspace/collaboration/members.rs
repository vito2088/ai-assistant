use super::ui::{heading, small};
use super::*;
use crate::workspace::appearance as palette;

pub(super) struct MemberEditor {
    open: bool,
    editing: Option<i64>,
    name: Entity<InputState>,
    model: Entity<InputState>,
    instructions: Entity<TextareaState>,
}

impl MemberEditor {
    pub(super) fn new(w: &mut Window, cx: &mut Context<Workspace>) -> Self {
        Self {
            open: false,
            editing: None,
            name: cx.new(|cx| InputState::new(w, cx).placeholder(palette::tr("例如  需求分析师"))),
            model: cx.new(|cx| {
                InputState::new(w, cx).placeholder(palette::tr("留空沿用该步骤的默认模型"))
            }),
            instructions: cx.new(|cx| {
                TextareaState::new(w, cx).rows(4).placeholder(palette::tr(
                    "例如  列出缺失的前提，按影响排序，并给出可验证的验收条件。",
                ))
            }),
        }
    }
    fn load(&mut self, m: Option<&Member>, w: &mut Window, cx: &mut Context<Workspace>) {
        self.editing = m.map(|m| m.id);
        self.name.update(cx, |s, cx| {
            s.set_value(m.map(|m| m.name.clone()).unwrap_or_default(), w, cx)
        });
        self.model.update(cx, |s, cx| {
            s.set_value(m.map(|m| m.model.clone()).unwrap_or_default(), w, cx)
        });
        self.instructions.update(cx, |s, cx| {
            s.set_value(m.map(|m| m.instructions.clone()).unwrap_or_default(), w, cx)
        });
        self.open = true;
        cx.notify();
    }
}

impl Workspace {
    fn member_form(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let form = &self.team.editor;
        let edit = form.editing;
        div()
            .flex()
            .flex_col()
            .flex_1()
            .gap_3()
            .min_h_0()
            .text_sm()
            .child(
                heading(if edit.is_some() {
                    "编辑 AI 成员"
                } else {
                    "新建 AI 成员"
                })
                .text_lg(),
            )
            .child(
                div()
                    .id("member-fields")
                    .overflow_y_scroll()
                    .flex_1()
                    .min_h_0()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .py_2()
                            .child(heading("成员名称"))
                            .child(
                                Input::new(&form.name)
                                    .id("member-name")
                                    .aria_label(palette::tr("成员名称")),
                            )
                            .child(heading("模型 ID").mt_2())
                            .child(div().flex().gap_2().items_center().children([("默认 API",""),("Claude CLI","cli:claude")].map(|(label,model)|action(label,ACCENT).on_click(cx.listener(move|this,_,w,cx|{
                                this.team.editor.model.update(cx,|s,cx|s.set_value(model,w,cx));cx.notify()
                            })))))
                            .child(
                                Input::new(&form.model)
                                    .id("member-model")
                                    .aria_label(palette::tr("模型 ID")),
                            )
                            .child(small(
                                "API 填模型 ID。CLI 使用本机登录账号，可能产生费用，任务和最近四轮文字会发给对应服务。",
                                MUTED,
                            ))
                            .child(heading("角色说明").mt_2())
                            .child(
                                Textarea::new(&form.instructions)
                                    .aria_label(palette::tr("角色说明"))
                                    .h(px(108.)),
                            )
                            .child(small(
                                "仅在该成员参与的步骤中发送。修改会应用到后续任务。",
                                MUTED,
                            )),
                    ),
            )
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        action("取消", MUTED).on_click(cx.listener(|this, _, _, cx| {
                            this.team.editor.open = false;
                            this.error = None;
                            cx.notify();
                        })),
                    )
                    .child(
                        primary("保存成员").on_click(cx.listener(move |this, _, w, cx| {
                            let fields = &this.team.editor;
                            let op = Op::SaveMember {
                                id: edit,
                                name: fields.name.read(cx).value().to_string(),
                                model: fields.model.read(cx).value().to_string(),
                                instructions: fields.instructions.read(cx).value().to_string(),
                            };
                            match this.team_command(op, w, cx) {
                                Ok(_) => this.team.editor.open = false,
                                Err(e) => this.error = Some(e.to_string()),
                            }
                            cx.notify();
                        })),
                    ),
            )
    }

    fn role_button(
        &self,
        thread: &Thread,
        m: Option<i64>,
        review: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let selected = if review {
            thread.reviewer_id == m && thread.review
        } else {
            thread.writer_id == m
        };
        let label = match (review, selected) {
            (true, true) => "✓ 复核",
            (true, false) => "选为复核",
            (false, true) => "✓ 起草",
            (false, false) => "选为起草",
        };
        let id = thread.id;
        let writer = if review { thread.writer_id } else { m };
        let reviewer = if review {
            m
        } else if !thread.roster.is_empty() && thread.reviewer_id == m {
            thread.writer_id
        } else {
            thread.reviewer_id
        };
        let enabled = if review { !selected } else { thread.review };
        div()
            .id((
                if review {
                    "member-review"
                } else {
                    "member-write"
                },
                m.unwrap_or_default() as usize,
            ))
            .role(Role::Button)
            .aria_label(label)
            .cursor_pointer()
            .flex()
            .items_center()
            .justify_center()
            .h(px(30.))
            .w(px(76.))
            .rounded_md()
            .text_xs()
            .bg(palette::ink(if selected { TINT } else { 0xf3f5fa }))
            .text_color(palette::ink(if selected { ACCENT } else { MUTED }))
            .hover(|s| s.bg(palette::ink(0xdce3ff)))
            .child(label)
            .on_click(cx.listener(move |this, _, w, cx| {
                this.invoke(
                    Command::Collaboration {
                        action: Op::Assign {
                            id,
                            writer,
                            reviewer,
                            review: enabled,
                        },
                    },
                    w,
                    cx,
                );
            }))
    }

    pub(in crate::workspace) fn member_view(&self, cx: &mut Context<Self>) -> AnyElement {
        let team = &self.team;
        if team.editor.open {
            return self.member_form(cx).into_any_element();
        }
        let current = team.current();
        let mut list = div()
            .id("member-roster")
            .min_h_0()
            .flex_1()
            .overflow_y_scroll();
        for member in std::iter::once(None).chain(team.members.iter().map(Some)) {
            let id = member.map(|m| m.id);
            let name = member.map(|m| m.name.as_str()).unwrap_or("默认模型");
            let model = member
                .map(|m| m.model.as_str())
                .filter(|s| !s.is_empty())
                .unwrap_or("沿用默认配置");
            let mark = if member.is_some() {
                name.chars().next().unwrap().to_string()
            } else {
                "AI".into()
            };
            list = list.child(
                div()
                    .flex()
                    .items_center()
                    .py_3()
                    .gap_2()
                    .border_b_1()
                    .border_color(palette::ink(LINE))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded_lg()
                            .bg(palette::ink(TINT))
                            .text_color(palette::ink(ACCENT))
                            .size(px(36.))
                            .flex_shrink_0()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(mark),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(heading(name.to_string()))
                            .child(small(model.to_string(), MUTED).truncate().mt_1())
                            .when_some(
                                current.filter(|t| id.is_some_and(|i| t.roster.contains(&i))),
                                |d, t| {
                                    let member = id.unwrap();
                                    let room = t.id;
                                    let share = self.shares_history(room, id);
                                    d.child(
                                        action(
                                            if share {
                                                "历史可见 · 点击限制"
                                            } else {
                                                "仅本轮 · 点击共享历史"
                                            },
                                            MUTED,
                                        )
                                        .on_click(
                                            cx.listener(move |this, _, _, cx| {
                                                this.team.error = this
                                                    .store
                                                    .set_preference(
                                                        &format!("room_history_{room}_{member}"),
                                                        if share { "false" } else { "true" },
                                                    )
                                                    .err()
                                                    .map(|e| e.to_string());
                                                cx.notify()
                                            }),
                                        ),
                                    )
                                },
                            ),
                    )
                    .when_some(id, |d, id| {
                        let selected = team.room_members.contains(&id);
                        d.child(
                            div()
                                .id(("contact-actions", id as usize))
                                .flex()
                                .gap_1()
                                .child(action("私聊", ACCENT).on_click(cx.listener(
                                    move |this, _, w, cx| {
                                        this.invoke(
                                            Command::Collaboration {
                                                action: Op::CreateRoom {
                                                    members: vec![id],
                                                    title: None,
                                                },
                                            },
                                            w,
                                            cx,
                                        )
                                    },
                                )))
                                .child(
                                    action(
                                        if selected { "已选" } else { "选入群组" },
                                        if selected { ACCENT } else { MUTED },
                                    )
                                    .on_click(cx.listener(
                                        move |this, _, _, cx| {
                                            if selected {
                                                this.team.room_members.retain(|m| *m != id)
                                            } else if this.team.room_members.len() < 16 {
                                                this.team.room_members.push(id)
                                            }
                                            cx.notify()
                                        },
                                    )),
                                ),
                        )
                    })
                    .when_some(
                        current.filter(|t| {
                            t.roster.is_empty()
                                || t.roster.len() > 1 && id.is_some_and(|v| t.roster.contains(&v))
                        }),
                        |d, thread| {
                            d.child(self.role_button(thread, id, false, cx))
                                .when(thread.roster.is_empty() || thread.writer_id != id, |d| {
                                    d.child(self.role_button(thread, id, true, cx))
                                })
                        },
                    )
                    .child(div().w(px(44.)).when_some(id, |d, id| {
                        d.child(
                            div()
                                .id(("edit-member", id as usize))
                                .text_color(palette::ink(ACCENT))
                                .cursor_pointer()
                                .text_center()
                                .text_xs()
                                .py_2()
                                .child(palette::tr("编辑"))
                                .on_click(cx.listener(move |this, _, w, cx| {
                                    let member = this.team.member(Some(id)).cloned();
                                    this.team.editor.load(member.as_ref(), w, cx);
                                })),
                        )
                    })),
            );
        }
        div()
            .flex_1()
            .flex()
            .flex_col()
            .min_h_0()
            .gap_3()
            .text_sm()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        heading(format!("我的成员  ·  {}", team.members.len()))
                            .flex_1()
                            .text_lg(),
                    )
                    .child(
                        action("返回会话", MUTED)
                            .on_click(cx.listener(|this, _, w, cx| this.navigate(Page::Ai, w, cx))),
                    )
                    .child(primary("＋ 添加成员").on_click(
                        cx.listener(|this, _, w, cx| this.team.editor.load(None, w, cx)),
                    )),
            )
            .child(
                div()
                    .bg(palette::ink(0xf4f6fd))
                    .rounded_lg()
                    .p_3()
                    .child(heading(
                        current
                            .map(|t| format!("当前会话   /   {}", title(t)))
                            .unwrap_or_else(|| "先添加成员，再创建会话分配任务".into()),
                    ))
                    .child(
                        small(
                            if current.is_some() {
                                "分工按会话保存。选择复核成员会开启第二次调用，再次点击可关闭。"
                            } else {
                                "成员可以使用不同的模型和角色说明，支持 API 和本机 CLI。"
                            },
                            MUTED,
                        )
                        .mt_1(),
                    ),
            )
            .when(!team.room_members.is_empty(), |d| {
                d.child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(small(
                            format!("已选 {} 人 · 前两位依次起草、复核", team.room_members.len()),
                            MUTED,
                        ))
                        .when(team.room_members.len() >= 2, |d| {
                            d.child(action("创建群组", ACCENT).on_click(cx.listener(
                                |this, _, w, cx| {
                                    this.invoke(
                                        Command::Collaboration {
                                            action: Op::CreateRoom {
                                                members: this.team.room_members.clone(),
                                                title: None,
                                            },
                                        },
                                        w,
                                        cx,
                                    )
                                },
                            )))
                        })
                        .child(
                            action("清空", MUTED).on_click(cx.listener(|this, _, _, cx| {
                                this.team.room_members.clear();
                                cx.notify()
                            })),
                        ),
                )
            })
            .child(list)
            .when(team.members.is_empty(), |d| {
                d.child(small(
                    "添加成员后，可以分别指定起草和复核所用的模型与工作要求。",
                    MUTED,
                ))
            })
            .into_any_element()
    }
}
