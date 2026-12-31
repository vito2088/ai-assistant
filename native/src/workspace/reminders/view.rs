use super::*;
use ReminderFilter::*;

const KINDS: [(ReminderKind, &str); 3] = [
    (ReminderKind::All, "全部类型"),
    (ReminderKind::Countdown, "倒计时"),
    (ReminderKind::Scheduled, "指定时间"),
];

const TABS: [(ReminderFilter, &str); 5] = [
    (All, "所有提醒"),
    (Running, "进行中"),
    (Due, "已到时间"),
    (Paused, "已暂停"),
    (Acknowledged, "已处理"),
];

pub(super) struct Results<'a> {
    pub(super) rows: Vec<&'a Reminder>,
    counts: [usize; 5],
    pause: Vec<i64>,
    resume: Vec<i64>,
    due_ids: Vec<i64>,
}

impl Alerts {
    pub(in crate::workspace) fn editing_id(&self, id: i64) -> bool {
        self.editing
            .as_ref()
            .is_some_and(|(current, _)| *current == id)
    }

    pub(super) fn filtered(&self, now: i64, cx: &App) -> Results<'_> {
        let query = self.search.read(cx).value().trim().to_lowercase();
        let mut result = Results {
            rows: vec![],
            counts: [0; 5],
            pause: vec![],
            resume: vec![],
            due_ids: vec![],
        };
        for r in &self.items {
            if self.kind != ReminderKind::All
                && r.scheduled != (self.kind == ReminderKind::Scheduled)
            {
                continue;
            }
            if !query.is_empty() && !r.text.to_lowercase().contains(&query) {
                continue;
            }
            let status = if r.acknowledged {
                Acknowledged
            } else if r.due(now) {
                Due
            } else if r.paused_seconds.is_some() {
                Paused
            } else {
                Running
            };
            result.counts[All as usize] += 1;
            result.counts[status as usize] += 1;
            if self.filter != All && self.filter != status {
                continue;
            }
            result.rows.push(r);
            if status == Due {
                result.due_ids.push(r.id);
            }
            if !r.scheduled {
                match status {
                    Running => result.pause.push(r.id),
                    Paused => result.resume.push(r.id),
                    _ => {}
                }
            }
        }
        result
    }

    pub(in crate::workspace) fn view(&self, cx: &App) -> Value {
        let result = self.filtered(Utc::now().timestamp(), cx);
        let [all, running, due, paused, acknowledged] = result.counts;
        json!({
            "filter": self.filter,
            "kind": self.kind,
            "searching": !self.search.read(cx).value().trim().is_empty(),
            "counts": { "all":all, "running":running, "due":due, "paused":paused, "acknowledged":acknowledged },
            "ids":result.rows.iter().map(|r| r.id).collect::<Vec<_>>(),
            "pausable":result.pause, "resumable":result.resume, "due_ids":result.due_ids
        })
    }
}

impl Workspace {
    pub(in crate::workspace) fn check_due_batch(
        &self,
        ids: &[i64],
        cx: &App,
    ) -> anyhow::Result<()> {
        anyhow::ensure!(
            self.page == Page::Reminders && !self.alerts.open,
            "请先返回提醒列表"
        );
        anyhow::ensure!((1..=500).contains(&ids.len()), "请选择 1 到 500 个提醒");
        let visible = self.alerts.filtered(Utc::now().timestamp(), cx).due_ids;
        anyhow::ensure!(
            ids.iter().all(|id| visible.contains(id)),
            "请重新检查当前筛选中的到期提醒"
        );
        Ok(())
    }

    pub(in crate::workspace) fn set_reminder_filter(
        &mut self,
        filter: ReminderFilter,
        query: String,
        kind: ReminderKind,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> anyhow::Result<()> {
        anyhow::ensure!(!query.contains(['\n', '\r']), "搜索词请使用单行文字");
        self.alerts.filter = filter;
        self.alerts.kind = kind;
        self.alerts
            .search
            .update(cx, |s, cx| s.set_value(query, w, cx));
        cx.notify();
        Ok(())
    }

    pub(super) fn reminder_toolbar(&self, result: &Results<'_>, cx: &mut Context<Self>) -> Div {
        let mut toolbar = div()
            .flex()
            .items_center()
            .flex_wrap()
            .gap_2()
            .px_2()
            .py_1()
            .child(
                div().flex_1().min_w(px(160.)).max_w(px(320.)).child(
                    Input::new(&self.alerts.search)
                        .id("reminder-search")
                        .cleanable(true)
                        .prefix(Icon::new(Glyph::Search).size(px(15.))),
                ),
            )
            .child(
                div()
                    .id("reminder-kinds")
                    .p_1()
                    .rounded_lg()
                    .bg(palette::ink(0xf5f7fc))
                    .flex_wrap()
                    .flex()
                    .items_center()
                    .children(KINDS.map(|(kind, label)| {
                        let selected = self.alerts.kind == kind;
                        div()
                            .rounded_lg()
                            .when(selected, |d| {
                                d.bg(palette::surface()).font_weight(FontWeight::SEMIBOLD)
                            })
                            .child(
                                action(label, if selected { ACCENT } else { MUTED }).on_click(
                                    cx.listener(move |this, _, _, cx| {
                                        this.alerts.kind = kind;
                                        cx.notify();
                                    }),
                                ),
                            )
                    })),
            )
            .when(
                self.alerts.filter != All
                    || self.alerts.kind != ReminderKind::All
                    || !self.alerts.search.read(cx).value().is_empty(),
                |d| {
                    d.child(
                        action("重置", MUTED).on_click(cx.listener(|this, _, w, cx| {
                            this.invoke(
                                Command::FilterReminders {
                                    filter: All,
                                    kind: ReminderKind::All,
                                    query: String::new(),
                                },
                                w,
                                cx,
                            )
                        })),
                    )
                },
            )
            .child(div().flex_1());
        for (paused, label, ids) in [
            (true, "批量暂停", &result.pause),
            (false, "批量继续", &result.resume),
        ] {
            if ids.is_empty() {
                continue;
            }
            let ids = ids.clone();
            toolbar = toolbar.child(action(label, ACCENT).on_click(cx.listener(
                move |this, _, w, cx| {
                    this.invoke(
                        Command::SetCountdownsPaused {
                            ids: ids.clone(),
                            paused,
                        },
                        w,
                        cx,
                    )
                },
            )));
        }

        div()
            .flex()
            .flex_col()
            .gap_1()
            .flex_shrink_0()
            .child(toolbar)
            .when(result.due_ids.len() > 1, |d| {
                let ids = &result.due_ids;
                if ids.len() > 500 {
                    return d.child(
                        div()
                            .text_sm()
                            .child(palette::tr("到期提醒超过 500 条，请缩小筛选范围")),
                    );
                }
                let confirm = ids.clone();
                d.child(
                    div()
                        .id("batch-due")
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap_1()
                        .rounded_lg()
                        .bg(palette::ink(TINT))
                        .px_2()
                        .py_1()
                        .child(div().text_sm().child(format!(
                            "{} · {}",
                            palette::tr("筛选内已到期"),
                            ids.len()
                        )))
                        .children(SNOOZE_OPTIONS.map(|(minutes, label)| {
                            let batch = ids.clone();
                            action(label, ACCENT).on_click(cx.listener(move |this, _, w, cx| {
                                this.invoke(
                                    Command::SnoozeReminders {
                                        ids: batch.clone(),
                                        minutes,
                                    },
                                    w,
                                    cx,
                                )
                            }))
                        }))
                        .child(action("批量标为已处理", ACCENT).on_click(cx.listener(
                            move |this, _, w, cx| {
                                this.invoke(
                                    Command::AcknowledgeReminders {
                                        ids: confirm.clone(),
                                    },
                                    w,
                                    cx,
                                )
                            },
                        ))),
                )
            })
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_1()
                    .px_2()
                    .pb_2()
                    .border_b_1()
                    .border_color(palette::ink(LINE))
                    .children(TABS.map(|(filter, label)| {
                        let selected = self.alerts.filter == filter;
                        div()
                            .id(label)
                            .flex()
                            .items_center()
                            .px_2()
                            .h(px(30.))
                            .rounded_lg()
                            .cursor_pointer()
                            .text_sm()
                            .text_color(palette::ink(if selected { ACCENT } else { MUTED }))
                            .when(selected, |d| d.bg(palette::ink(TINT)))
                            .hover(|d| d.bg(palette::ink(TINT)))
                            .gap_2()
                            .child(palette::tr(label))
                            .child(
                                div()
                                    .text_xs()
                                    .px_1()
                                    .rounded_md()
                                    .bg(palette::ink(0xf1f5fd))
                                    .child(result.counts[filter as usize].to_string()),
                            )
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.alerts.filter = filter;
                                cx.notify();
                            }))
                    })),
            )
    }
}
