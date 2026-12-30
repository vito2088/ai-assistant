use super::*;
use crate::workspace::appearance as palette;
use assistant_core::collaboration::TaskSummary;

const GREEN: u32 = 0x18785d;
fn status(phase: &str) -> (&'static str, u32) {
    match phase {
        "writing" => ("起草中", ACCENT),
        "reviewing" => ("复核中", ACCENT),
        "done" => ("已完成", GREEN),
        "failed" => ("失败", RED),
        "stopped" => ("已停止", MUTED),
        _ => ("待分配", MUTED),
    }
}
pub(super) fn small(text: impl Into<SharedString>, color: u32) -> Div {
    div()
        .text_xs()
        .text_color(palette::ink(color))
        .child(text.into())
}
pub(super) fn heading(text: impl Into<SharedString>) -> Div {
    div()
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(palette::ink(INK))
        .truncate()
        .child(text.into())
}
pub(super) fn matches_status(task: &TaskSummary, filter: TaskFilter) -> bool {
    match filter {
        TaskFilter::All => true,
        TaskFilter::Active => running(&task.phase),
        TaskFilter::Failed => task.phase == "failed",
        TaskFilter::Stopped => task.phase == "stopped",
        TaskFilter::Done => task.phase == "done",
    }
}

impl Workspace {
    pub(super) fn match_tasks(&self, cx: &App) -> Vec<(&TaskSummary, &Thread)> {
        let query = self.team.task_query.read(cx).value().trim().to_lowercase();
        let by_id = self
            .team
            .threads
            .iter()
            .map(|t| (t.id, t))
            .collect::<std::collections::HashMap<_, _>>();
        self.team
            .tasks
            .iter()
            .filter_map(|t| {
                let thread = *by_id.get(&t.thread)?;
                if query.is_empty()
                    || format!(
                        "#{} {} {} {} {} {} {}",
                        t.id,
                        t.preview,
                        self.project_name(thread.project),
                        title(thread),
                        t.writer_name.as_deref().unwrap_or_default(),
                        t.reviewer_name.as_deref().unwrap_or_default(),
                        t.model
                    )
                    .to_lowercase()
                    .contains(&query)
                {
                    Some((t, thread))
                } else {
                    None
                }
            })
            .collect()
    }
    fn project_name(&self, id: Option<i64>) -> String {
        let Some(id) = id else {
            return "未关联项目".into();
        };
        self.projects
            .iter()
            .find(|p| p.id == id)
            .and_then(|p| std::path::Path::new(&p.path).file_name())
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| format!("项目 #{id}"))
    }
    pub(in crate::workspace) fn task_board(
        &self,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let matches = self.match_tasks(cx);
        let filter = self.team.task_filter;
        let mut tabs = div().flex().items_center().gap_1();
        for (choice, label) in [
            (TaskFilter::All, "全部"),
            (TaskFilter::Active, "进行中"),
            (TaskFilter::Failed, "失败"),
            (TaskFilter::Stopped, "已停止"),
            (TaskFilter::Done, "已完成"),
        ] {
            let count = matches
                .iter()
                .filter(|(t, _)| matches_status(t, choice))
                .count();
            let active = choice == filter;
            tabs = tabs.child(
                div()
                    .id(("board-filter", choice as usize))
                    .role(Role::Button)
                    .aria_label(label)
                    .cursor_pointer()
                    .text_xs()
                    .px_2()
                    .py_1()
                    .rounded_md()
                    .when(active, |d| {
                        d.bg(palette::ink(TINT))
                            .text_color(palette::ink(ACCENT))
                            .font_weight(FontWeight::SEMIBOLD)
                    })
                    .when(!active, |d| {
                        d.text_color(palette::ink(MUTED))
                            .hover(|s| s.bg(palette::ink(0xf5f7fc)))
                    })
                    .child(format!("{label}  {count}"))
                    .on_click(cx.listener(move |this, _, w, cx| {
                        let text = this.team.task_query.read(cx).value().to_string();
                        this.invoke(
                            Command::Collaboration {
                                action: Op::FilterTasks {
                                    text,
                                    status: choice,
                                },
                            },
                            w,
                            cx,
                        );
                    })),
            );
        }
        let tasks = matches
            .into_iter()
            .filter(|(t, _)| matches_status(t, filter))
            .collect::<Vec<_>>();
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .gap_3()
            .text_sm()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(heading("全部任务").text_lg().flex_1())
                    .child(
                        div().w(px(245.)).child(
                            Input::new(&self.team.task_query)
                                .id("board-query")
                                .aria_label(palette::tr("搜索任务"))
                                .cleanable(true)
                                .prefix(Icon::new(IconName::Search).size(px(14.))),
                        ),
                    )
                    .child(
                        action("返回会话", ACCENT)
                            .on_click(cx.listener(|this, _, w, cx| this.navigate(Page::Ai, w, cx))),
                    ),
            )
            .child(tabs)
            .child(
                div()
                    .id(("task-board", filter as usize))
                    .overflow_y_scroll()
                    .flex_1()
                    .min_h_0()
                    .when(tasks.is_empty(), |d| {
                        d.child(
                            small(
                                if self.team.tasks.is_empty() {
                                    "还没有任务。发送后，可在这里查看所有会话的进度。"
                                } else {
                                    "没有符合条件的任务，可切换状态或清空搜索。"
                                },
                                MUTED,
                            )
                            .py_5(),
                        )
                    })
                    .children(tasks.into_iter().map(|(t, thread)| {
                        let turn = t.id;
                        let (label, tone) = status(&t.phase);
                        let updated = DateTime::<Utc>::from_timestamp_millis(t.changed)
                            .map(|time| {
                                time.with_timezone(&Local).format("%m-%d %H:%M").to_string()
                            })
                            .unwrap_or_default();
                        let origin = t
                            .retry_of
                            .map(|id| format!("  ·  重试自 #{id}"))
                            .unwrap_or_default();
                        div()
                            .id(("board", turn as usize))
                            .flex()
                            .items_center()
                            .gap_3()
                            .px_3()
                            .py_3()
                            .border_b_1()
                            .border_color(palette::ink(LINE))
                            .cursor_pointer()
                            .hover(|s| s.bg(palette::ink(0xf5f7fc)))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .child(heading(t.preview.replace(['\n', '\r'], " ")))
                                    .child(
                                        small(
                                            format!(
                                                "#{turn}{origin}    {}  /  {}    ·    {updated}",
                                                self.project_name(thread.project),
                                                title(thread)
                                            ),
                                            MUTED,
                                        )
                                        .mt_1()
                                        .truncate(),
                                    ),
                            )
                            .child(
                                small(t.member.clone().unwrap_or_else(|| t.model.clone()), MUTED)
                                    .max_w(px(125.))
                                    .truncate(),
                            )
                            .child(small(
                                format!("{label}   {}/{}   ›", t.completed, t.steps),
                                tone,
                            ))
                            .on_click(cx.listener(move |this, _, w, cx| {
                                this.invoke(
                                    Command::Collaboration {
                                        action: Op::Focus { turn },
                                    },
                                    w,
                                    cx,
                                )
                            }))
                    })),
            )
    }
    pub(super) fn visible_threads(&self, cx: &App) -> Vec<&Thread> {
        let query = self.team.query.read(cx).value().trim().to_lowercase();
        self.team
            .threads
            .iter()
            .filter(|t| {
                (!self.team.active_only || running(&t.phase))
                    && format!("{} {}", self.project_name(t.project), title(t))
                        .to_lowercase()
                        .contains(&query)
            })
            .collect()
    }
    fn thread_list(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let team = &self.team;
        let rows = self.visible_threads(cx);
        let mut groups = Vec::new();
        for t in &rows {
            if !groups.contains(&t.project) {
                groups.push(t.project)
            }
        }
        let mut list = div().id("team-list").overflow_y_scroll().flex_1().min_h_0();
        for group in groups {
            list = list.child(
                small(self.project_name(group), MUTED)
                    .truncate()
                    .px_2()
                    .mt_3()
                    .mb_1(),
            );
            for t in rows.iter().filter(|t| t.project == group) {
                let id = t.id;
                let (label, color) = status(&t.phase);
                let detail = if t.steps == 0 {
                    label.to_string()
                } else {
                    format!("{label}   {}/{}", t.completed, t.steps)
                };
                let selected = Some(id) == team.selected;
                list = list.child(
                    div()
                        .id(("thread", id as usize))
                        .role(Role::Button)
                        .aria_label(title(t))
                        .px_2()
                        .py_2()
                        .rounded_lg()
                        .mb_1()
                        .cursor_pointer()
                        .when(selected, |d| d.bg(palette::ink(TINT)))
                        .when(!selected, |d| d.hover(|s| s.bg(palette::ink(0xf3f6fb))))
                        .child(
                            heading(title(t))
                                .when(selected, |d| d.text_color(palette::ink(ACCENT))),
                        )
                        .child(
                            div()
                                .mt_1()
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(small(detail, color))
                                .when(!t.draft.is_empty(), |d| d.child(small("草稿", MUTED))),
                        )
                        .on_click(cx.listener(move |this, _, w, cx| {
                            this.invoke(
                                Command::Collaboration {
                                    action: Op::Select { id },
                                },
                                w,
                                cx,
                            )
                        })),
                );
            }
        }
        let active = team.threads.iter().filter(|s| running(&s.phase)).count();
        div()
            .flex()
            .flex_col()
            .gap_2()
            .pr_3()
            .w(px(188.))
            .flex_shrink_0()
            .border_r_1()
            .border_color(palette::ink(LINE))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(heading("会话"))
                    .child(
                        action("＋ 新会话", ACCENT).on_click(cx.listener(|this, _, w, cx| {
                            if this.projects.is_empty() {
                                this.invoke(
                                    Command::Collaboration {
                                        action: Op::Create {
                                            project: None,
                                            title: None,
                                        },
                                    },
                                    w,
                                    cx,
                                );
                            } else {
                                this.team.choosing = true;
                                cx.notify();
                            }
                        })),
                    ),
            )
            .child(
                Input::new(&team.query)
                    .id("team-search")
                    .aria_label(palette::tr("搜索项目或会话"))
                    .cleanable(true)
                    .prefix(Icon::new(IconName::Search).size(px(14.))),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        action("全部", if team.active_only { MUTED } else { ACCENT }).on_click(
                            cx.listener(|this, _, _, cx| {
                                this.team.active_only = false;
                                cx.notify();
                            }),
                        ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .child(
                                action("进行中", if team.active_only { ACCENT } else { MUTED })
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.team.active_only = true;
                                        cx.notify();
                                    })),
                            )
                            .child(small(active.to_string(), ACCENT).pr_2()),
                    ),
            )
            .child(list.when(rows.is_empty(), |d| {
                d.child(
                    small(
                        if team.threads.is_empty() {
                            "还没有会话"
                        } else {
                            "没有匹配的会话"
                        },
                        MUTED,
                    )
                    .mt_4()
                    .text_center(),
                )
            }))
            .when(team.previous.is_some(), |d| {
                d.child(
                    action("上一会话", ACCENT).on_click(cx.listener(|this, _, w, cx| {
                        this.invoke(
                            Command::Collaboration {
                                action: Op::Previous {},
                            },
                            w,
                            cx,
                        );
                    })),
                )
            })
            .child(
                action("模型设置", MUTED).on_click(cx.listener(|this, _, w, cx| {
                    this.navigate(Page::Browser, w, cx);
                    this.browser.show_settings();
                })),
            )
    }
    fn turn_view(&self, t: &Turn, cx: &mut Context<Self>) -> Div {
        let (label, color) = status(&t.phase);
        let id = t.id;
        let mut row = div()
            .pb_4()
            .mb_3()
            .border_b_1()
            .border_color(palette::ink(LINE))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(small(
                        if let Some(source) = t.retry_of {
                            format!("任务  #{id}   ·   重试自 #{source}")
                        } else {
                            format!("任务  #{id}")
                        },
                        MUTED,
                    ))
                    .child(small(label, color).font_weight(FontWeight::SEMIBOLD)),
            )
            .child(
                div()
                    .my_2()
                    .text_color(palette::ink(INK))
                    .child(t.prompt.clone()),
            );
        for (name, model, text, phase) in [
            ("起草", Some(&t.author), t.answer.as_ref(), "writing"),
            (
                "复核",
                t.reviewer.as_ref(),
                t.feedback.as_ref(),
                "reviewing",
            ),
        ] {
            let Some(model) = model else { continue };
            let assigned = if phase == "writing" {
                &t.writer_name
            } else {
                &t.reviewer_name
            };
            let member = assigned
                .as_ref()
                .map(|name| format!("{name}   ·   {model}"))
                .unwrap_or_else(|| model.clone());
            let (state, tone) = if text.is_some() {
                ("已完成", GREEN)
            } else if t.phase == phase {
                ("处理中", ACCENT)
            } else if running(&t.phase) {
                ("等待起草", MUTED)
            } else {
                ("未完成", MUTED)
            };
            let copy = text.cloned();
            row = row.child(
                div()
                    .mt_2()
                    .p_3()
                    .rounded_lg()
                    .bg(palette::ink(0xf5f7fc))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(heading(name))
                            .child(small(member, MUTED).flex_1().truncate())
                            .child(small(state, tone))
                            .when_some(copy, |d, content| {
                                let preview = content.clone();
                                let save = content.clone();
                                let command = content.clone();
                                d.child(action("另存", MUTED).on_click(cx.listener(
                                    move |this, _, _, cx| this.save_answer(save.clone(), cx),
                                )))
                                .when(
                                    !content.trim().contains(['\n', '\r']) && content.len() <= 1024,
                                    |d| {
                                        d.child(action("审阅命令", MUTED).on_click(cx.listener(
                                            move |this, _, w, cx| {
                                                this.review_answer(&command, w, cx)
                                            },
                                        )))
                                    },
                                )
                                .child(action("预览", ACCENT).on_click(cx.listener(
                                    move |this, _, w, cx| {
                                        this.preview("AI 回复".into(), preview.clone(), w, cx)
                                    },
                                )))
                                .child(
                                    div()
                                        .id((
                                            "copy-result",
                                            (id * 2 + i64::from(phase == "reviewing")) as usize,
                                        ))
                                        .cursor_pointer()
                                        .text_xs()
                                        .text_color(palette::ink(ACCENT))
                                        .child(palette::tr("复制"))
                                        .on_click(cx.listener(move |_, _, _, cx| {
                                            cx.write_to_clipboard(ClipboardItem::new_string(
                                                content.clone(),
                                            ))
                                        })),
                                )
                            }),
                    )
                    .when_some(text, |d, text| d.child(div().mt_2().child(text.clone()))),
            );
        }
        row = row.when_some(t.error.clone(), |d, e| d.child(small(e, RED).mt_2()));
        if matches!(t.phase.as_str(), "failed" | "stopped")
            && let Some(thread) = self.team.current().filter(|thread| !running(&thread.phase))
        {
            let thread_id = thread.id;
            let label = if t.answer.is_some() {
                "仅重试复核"
            } else {
                "重新执行"
            };
            row = row.child(
                div()
                    .mt_2()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .id(("retry", id as usize))
                            .cursor_pointer()
                            .text_sm()
                            .text_color(palette::ink(ACCENT))
                            .child(label)
                            .on_click(cx.listener(move |this, _, w, cx| {
                                this.error = None;
                                this.team.error = this
                                    .start_turn(thread_id, Some(id), false, w, cx)
                                    .err()
                                    .map(|e| e.to_string());
                                cx.notify();
                            })),
                    )
                    .child(small("按当前分工发送，保留原记录", MUTED)),
            );
        }
        row
    }
    pub(in crate::workspace) fn collaboration_view(
        &self,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let team = &self.team;
        let mut body = div().flex_1().min_w_0().flex().flex_col().gap_2();
        if team.choosing || team.current().is_none() {
            let mut choices = div()
                .id("choose-project")
                .overflow_y_scroll()
                .mt_3()
                .flex_1()
                .min_h_0();
            for project in std::iter::once(None).chain(self.projects.iter().map(Some)) {
                let id = project.map(|p| p.id);
                let name = if id.is_none() {
                    "独立会话".into()
                } else {
                    self.project_name(id)
                };
                choices = choices.child(
                    div()
                        .id(("new-in", id.unwrap_or(0) as usize))
                        .cursor_pointer()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .rounded_lg()
                        .p_3()
                        .mb_2()
                        .bg(palette::ink(0xf5f7fc))
                        .hover(|s| s.bg(palette::ink(TINT)))
                        .child(heading(name))
                        .child(
                            small(
                                project
                                    .map(|p| p.path.clone())
                                    .unwrap_or_else(|| "直接开始，不关联项目".into()),
                                MUTED,
                            )
                            .truncate(),
                        )
                        .on_click(cx.listener(move |this, _, w, cx| {
                            this.invoke(
                                Command::Collaboration {
                                    action: Op::Create {
                                        project: id,
                                        title: None,
                                    },
                                },
                                w,
                                cx,
                            )
                        })),
                );
            }
            body = body
                .child(
                    div()
                        .flex()
                        .justify_between()
                        .items_center()
                        .child(heading("从哪里开始？").text_lg())
                        .when(team.selected.is_some(), |d| {
                            d.child(action("返回", MUTED).on_click(cx.listener(
                                |this, _, _, cx| {
                                    this.team.choosing = false;
                                    cx.notify();
                                },
                            )))
                        }),
                )
                .child(small(
                    "项目用于整理会话。AI 只接收当前会话文字，不读取项目文件。",
                    MUTED,
                ))
                .child(choices)
                .child(div().flex().child(action("管理项目", ACCENT).on_click(
                    cx.listener(|this, _, w, cx| this.navigate(Page::Workbench, w, cx)),
                )));
        } else if let Some(thread) = team.current() {
            let id = thread.id;
            let turn = thread.latest.unwrap_or_default();
            let (label, tone) = status(&thread.phase);
            let review = team.review;
            let model = &self.browser.provider.model;
            let progress = if thread.steps == 0 {
                label.to_owned()
            } else {
                format!("{label}   {}/{}", thread.completed, thread.steps)
            };
            let executor = |id| {
                team.member(id)
                    .filter(|m| crate::services::cli::is_cli(&m.model))
            };
            let ready = self.browser.provider.endpoint().is_ok()
                || (executor(thread.writer_id).is_some()
                    && (!review || executor(thread.reviewer_id).is_some()));
            let focus = team.focused;
            let header = div()
                .flex()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(heading(title(thread)).text_base())
                        .child(small(self.project_name(thread.project), MUTED).truncate()),
                )
                .when(focus.is_none(), |d| {
                    d.child(small(progress, tone).font_weight(FontWeight::SEMIBOLD))
                })
                .when(focus.is_some(), |d| {
                    d.child(action("显示全部轮次", ACCENT).on_click(cx.listener(
                        |this, _, _, cx| {
                            this.team.focused = None;
                            cx.notify();
                        },
                    )))
                });
            let progress_bar = div().flex().gap_1().children((0..thread.steps).map(|i| {
                let color = if i < thread.completed {
                    GREEN
                } else if i == thread.completed && running(&thread.phase) {
                    ACCENT
                } else {
                    LINE
                };
                div()
                    .flex_1()
                    .h(px(3.))
                    .rounded_md()
                    .bg(palette::ink(color))
            }));
            let history=div().id(("turns",focus.unwrap_or(turn) as usize)).flex_1().min_h_0().overflow_y_scroll()
                .when(team.turns.is_empty(),|d|d.child(div().py_5().px_3().rounded_lg().bg(palette::ink(0xf5f7fc))
                    .child(heading("分配第一项任务"))
                    .child(small("起草角色先给出方案。开启复核后，第二个角色会检查草稿并给出建议。",MUTED).mt_2())
                    .child(small("只发送当前任务和本会话最近四轮已完成的文字。",MUTED).mt_2())))
                .children(team.turns.iter().filter(|t|focus.is_none_or(|id|id==t.id)).map(|t|self.turn_view(t,cx)));
            let writer_name = team
                .member(thread.writer_id)
                .map(|m| {
                    if crate::services::cli::is_cli(&m.model) {
                        m.model.as_str()
                    } else {
                        m.name.as_str()
                    }
                })
                .unwrap_or(model);
            let default_reviewer = review_model(model);
            let reviewer_name = team
                .member(thread.reviewer_id)
                .map(|m| {
                    if crate::services::cli::is_cli(&m.model) {
                        m.model.as_str()
                    } else {
                        m.name.as_str()
                    }
                })
                .unwrap_or(&default_reviewer);
            let models = if !ready {
                "请先配置模型服务".to_owned()
            } else if review {
                format!("起草  ·  {writer_name}     复核  ·  {reviewer_name}")
            } else {
                format!("起草  ·  {writer_name}")
            };
            let review_toggle = action(
                if review {
                    "✓ 起草后复核"
                } else {
                    "□ 起草后复核"
                },
                if review { ACCENT } else { MUTED },
            )
            .on_click(cx.listener(move |this, _, w, cx| {
                let text = this.team.input.read(cx).value().to_string();
                this.invoke(
                    Command::Collaboration {
                        action: Op::Draft {
                            id,
                            text,
                            review: !review,
                        },
                    },
                    w,
                    cx,
                );
            }));
            let controls = div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    action("添加文本", ACCENT).on_click(cx.listener(move |_, _, w, cx| {
                        let picker = cx.prompt_for_paths(PathPromptOptions {
                            files: true,
                            directories: false,
                            multiple: false,
                            prompt: Some("附加文本到草稿 · 发送时交给模型".into()),
                        });
                        cx.spawn_in(w, async move |weak, cx| {
                            if let Ok(Ok(Some(paths))) = picker.await
                                && let Some(file) = paths.into_iter().next()
                            {
                                let doc = cx
                                    .background_executor()
                                    .spawn(async move {
                                        crate::services::documents::Document::open(file)
                                    })
                                    .await;
                                let _ = weak.update_in(cx, |this, w, cx| {
                                    if this.team.selected != Some(id) || this.page != Page::Ai {
                                        return;
                                    }
                                    let result = doc.and_then(|doc| {
                                        let text = format!(
                                            "{}\n\n附件 · {}\n{}",
                                            this.team.input.read(cx).value(),
                                            doc.name,
                                            doc.text
                                        );
                                        this.team_command(
                                            Op::Draft {
                                                id,
                                                text,
                                                review: this.team.review,
                                            },
                                            w,
                                            cx,
                                        )
                                    });
                                    this.error = result.err().map(|e| e.to_string());
                                    cx.notify()
                                });
                            }
                        })
                        .detach()
                    })),
                )
                .when(thread.roster.len() != 1, |d| d.child(review_toggle))
                .when(thread.roster.len() == 1, |d| {
                    d.child(small("单成员私聊", MUTED))
                })
                .when(running(&thread.phase), |d| {
                    if focus.is_some_and(|i| i != turn) {
                        d.child(action("查看进行中", ACCENT).on_click(cx.listener(
                            move |this, _, w, cx| {
                                this.invoke(
                                    Command::Collaboration {
                                        action: Op::Focus { turn },
                                    },
                                    w,
                                    cx,
                                )
                            },
                        )))
                    } else {
                        d.child(action("停止任务", RED).on_click(cx.listener(
                            move |this, _, w, cx| {
                                this.invoke(
                                    Command::Collaboration {
                                        action: Op::Stop { id, turn },
                                    },
                                    w,
                                    cx,
                                )
                            },
                        )))
                    }
                })
                .when(!running(&thread.phase), |d| {
                    d.child(
                        primary(if ready {
                            "发送任务"
                        } else {
                            "配置模型"
                        })
                        .on_click(cx.listener(move |this, _, w, cx| {
                            if !ready {
                                this.navigate(Page::Browser, w, cx);
                                this.browser.show_settings();
                                return;
                            }
                            this.error = None;
                            this.team.error = this
                                .start_turn(id, None, false, w, cx)
                                .err()
                                .map(|e| e.to_string());
                            cx.notify();
                        })),
                    )
                });
            body = body
                .child(header)
                .when(focus.is_none_or(|i| i == turn), |d| d.child(progress_bar))
                .child(history)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1()
                        .child(
                            small(models, if ready { MUTED } else { RED })
                                .flex_1()
                                .truncate(),
                        )
                        .child(action("分配成员", ACCENT).on_click(
                            cx.listener(|this, _, w, cx| this.navigate(Page::AiMembers, w, cx)),
                        )),
                )
                .child(
                    Textarea::new(&team.input)
                        .aria_label(palette::tr("任务内容"))
                        .h(px(82.)),
                )
                .child(controls);
        }
        div()
            .flex()
            .gap_4()
            .flex_1()
            .min_h_0()
            .text_sm()
            .child(self.thread_list(cx))
            .child(body.when_some(team.error.clone(), |d, e| d.child(small(e, RED))))
    }
}
