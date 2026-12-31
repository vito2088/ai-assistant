use super::*;
use crate::workspace::appearance as palette;
use assistant_core::reminders::Reminder;
use assistant_protocol::ReminderSchedule;
use serde_json::{Value, json};

mod form;
mod view;
use assistant_protocol::{ReminderFilter, ReminderKind};
mod popup;

const SNOOZE_OPTIONS: [(u32, &str); 3] = [(5, "延后5分"), (15, "延后15分"), (30, "延后30分")];

fn snooze_actions(id: i64, cx: &mut Context<Workspace>) -> Div {
    div()
        .flex()
        .items_center()
        .children(SNOOZE_OPTIONS.map(|(minutes, label)| {
            action(label, ACCENT).on_click(cx.listener(move |this, _, w, cx| {
                this.invoke(
                    Command::SnoozeReminder {
                        id,
                        minutes: Some(minutes),
                    },
                    w,
                    cx,
                )
            }))
        }))
}

pub(super) struct Alerts {
    items: Vec<Reminder>,
    search: Entity<InputState>,
    filter: ReminderFilter,
    kind: ReminderKind,
    reset_duration: bool,
    text: Entity<InputState>,
    duration: [Entity<InputState>; 3],
    scheduled: bool,
    date: Entity<DatePickerState>,
    time: Entity<InputState>,
    screen: bool,
    open: bool,
    focus: FocusHandle,
    editing: Option<(i64, ReminderSchedule)>,
    timer: Option<Task<()>>,
    popup: popup::Popup,
}

impl Alerts {
    pub(super) fn new(w: &mut Window, cx: &mut Context<Workspace>) -> Self {
        cx.on_release(|this, cx| this.alerts.popup.close(cx))
            .detach();
        let search = cx.new(|cx| InputState::new(w, cx).placeholder(palette::tr("搜索提醒")));
        cx.subscribe(&search, |_, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        })
        .detach();
        Self {
            search,
            filter: ReminderFilter::All,
            kind: ReminderKind::All,
            reset_duration: false,
            items: vec![],
            timer: None,
            text: cx.new(|cx| InputState::new(w, cx).placeholder(palette::tr("提醒内容"))),
            duration: std::array::from_fn(|_| cx.new(|cx| InputState::new(w, cx).placeholder("0"))),
            scheduled: false,
            screen: true,
            open: false,
            editing: None,
            focus: cx.focus_handle(),
            date: cx.new(|cx| DatePickerState::new(w, cx).date_format("%Y-%m-%d")),
            time: cx.new(|cx| InputState::new(w, cx).placeholder("HH:MM:SS")),
            popup: Default::default(),
        }
    }

    pub(super) fn list(&self) -> Value {
        let now = Utc::now().timestamp();
        Value::Array(self.items.iter().map(|r|{
            let paused = r.paused_seconds.is_some();
            json!({
                "id":r.id,"text":r.text,"at":(!paused).then_some(r.at),
                "kind":if r.scheduled {"scheduled"} else {"countdown"},
                "paused":paused,"due":r.due(now),"acknowledged":r.acknowledged,
                "screen":r.screen,
                "remaining_seconds":if r.acknowledged {0} else {r.paused_seconds.unwrap_or_else(||(r.at-now).max(0))}
            })
        }).collect())
    }
}

fn duration(t: i64) -> String {
    format!("{:02}:{:02}:{:02}", t / 3600, t / 60 % 60, t % 60)
}

impl Workspace {
    pub(super) fn refresh_alerts(&mut self, cx: &mut Context<Self>) -> anyhow::Result<()> {
        self.alerts.items = self.store.reminders()?;
        self.schedule_alert_tick(cx);
        cx.notify();
        Ok(())
    }

    fn schedule_alert_tick(&mut self, cx: &mut Context<Self>) {
        let now = Utc::now().timestamp();
        self.sync_popup(now, cx);
        let pending = self
            .alerts
            .items
            .iter()
            .any(|r| !r.acknowledged && r.paused_seconds.is_none() && r.at > now);
        self.alerts.timer = pending.then(|| {
            cx.spawn(async move |weak, cx| {
                cx.background_executor()
                    .timer(std::time::Duration::from_secs(1))
                    .await;
                let _ = weak.update(cx, |this, cx| {
                    this.schedule_alert_tick(cx);
                    if this.page == Page::Reminders {
                        cx.notify();
                    }
                });
            })
        });
    }

    pub(super) fn reminders_view(&self, cx: &mut Context<Self>) -> Div {
        let now = Utc::now().timestamp();
        let result = self.alerts.filtered(now, cx);
        div()
            .flex()
            .flex_col()
            .gap_2()
            .flex_1()
            .min_h_0()
            .child(
                self.app_heading(Glyph::AlarmClock, "提醒", cx)
                    .child(div().flex_1())
                    .child(primary("新增提醒").on_click(cx.listener(|this, _, w, cx| {
                        this.invoke(Command::OpenReminderDraft { id: None }, w, cx)
                    }))),
            )
            .child(self.reminder_toolbar(&result, cx))
            .when(result.rows.is_empty(), |d| {
                d.child(
                    div()
                        .flex()
                        .flex_1()
                        .flex_col()
                        .gap_2()
                        .items_center()
                        .justify_center()
                        .text_color(palette::ink(MUTED))
                        .child(
                            div()
                                .size(px(56.))
                                .rounded_full()
                                .flex()
                                .items_center()
                                .justify_center()
                                .bg(palette::ink(TINT))
                                .child(
                                    Icon::new(Glyph::AlarmClock)
                                        .size(px(26.))
                                        .text_color(palette::ink(ACCENT)),
                                ),
                        )
                        .child(palette::tr(if self.alerts.items.is_empty() {
                            "还没有提醒"
                        } else {
                            "无匹配提醒"
                        })),
                )
            })
            .child(
                div()
                    .id("reminder-list")
                    .when(result.rows.is_empty(), |d| d.hidden())
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .children(result.rows.into_iter().map(|r| {
                        let screen = r.screen;
                        let id = r.id;
                        let paused = r.paused_seconds.is_some();
                        let due = r.due(now);
                        let status = if r.acknowledged {
                            palette::tr("已处理").to_owned()
                        } else if due {
                            palette::tr("已到时间").to_owned()
                        } else if let Some(t) = r.paused_seconds {
                            format!("{} · {}", palette::tr("已暂停"), duration(t))
                        } else if r.scheduled {
                            DateTime::from_timestamp(r.at, 0)
                                .map(|d| {
                                    d.with_timezone(&Local)
                                        .format("%Y-%m-%d %H:%M:%S")
                                        .to_string()
                                })
                                .unwrap_or_default()
                        } else {
                            duration(r.at - now)
                        };
                        let label = palette::tr(if r.scheduled {
                            "指定时间"
                        } else {
                            "倒计时"
                        });
                        let notification = palette::tr(if r.screen {
                            "屏幕提醒已开启"
                        } else {
                            "仅列表提醒"
                        });
                        let full = r.text.clone();
                        div()
                            .id(("alarm", id as u64))
                            .px_3()
                            .mb_2()
                            .rounded_lg()
                            .border_1()
                            .when(due, |d| d.bg(palette::ink(0xffeeee)))
                            .flex()
                            .flex_col()
                            .gap_1()
                            .py_2()
                            .border_color(palette::ink(LINE))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_3()
                                    .child(
                                        div()
                                            .id(("alert-text", id as u64))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .flex_1()
                                            .min_w_0()
                                            .truncate()
                                            .child(r.text.clone())
                                            .tooltip(move |w, cx| {
                                                component::tooltip::Tooltip::new(full.clone())
                                                    .build(w, cx)
                                            }),
                                    )
                                    .child(
                                        div()
                                            .text_sm()
                                            .text_color(palette::ink(if due {
                                                RED
                                            } else if paused || r.acknowledged {
                                                MUTED
                                            } else {
                                                ACCENT
                                            }))
                                            .child(status),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_wrap()
                                    .items_center()
                                    .gap_1()
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(palette::ink(MUTED))
                                            .child(format!("{label} · {notification}")),
                                    )
                                    .child(div().flex_1())
                                    .when(!r.acknowledged, |d| {
                                        d.child(
                                            action(
                                                if screen {
                                                    "关闭弹窗"
                                                } else {
                                                    "开启弹窗"
                                                },
                                                MUTED,
                                            )
                                            .on_click(
                                                cx.listener(move |this, _, w, cx| {
                                                    this.invoke(
                                                        Command::SetReminderScreen {
                                                            id,
                                                            screen: !screen,
                                                        },
                                                        w,
                                                        cx,
                                                    )
                                                }),
                                            ),
                                        )
                                    })
                                    .child(action("复制提醒", ACCENT).on_click(cx.listener(
                                        move |this, _, w, cx| {
                                            this.invoke(Command::CopyReminderDraft { id }, w, cx)
                                        },
                                    )))
                                    .child(action("编辑", ACCENT).on_click(cx.listener(
                                        move |this, _, w, cx| {
                                            this.invoke(
                                                Command::OpenReminderDraft { id: Some(id) },
                                                w,
                                                cx,
                                            )
                                        },
                                    )))
                                    .when(due, |d| {
                                        d.child(action("知道了", ACCENT).on_click(cx.listener(
                                            move |this, _, w, cx| {
                                                this.invoke(
                                                    Command::AcknowledgeReminder { id },
                                                    w,
                                                    cx,
                                                )
                                            },
                                        )))
                                        .child(snooze_actions(id, cx))
                                    })
                                    .when(!due && !r.scheduled && !r.acknowledged, |d| {
                                        d.child(
                                            action(if paused { "继续" } else { "暂停" }, ACCENT)
                                                .on_click(cx.listener(move |this, _, w, cx| {
                                                    this.invoke(
                                                        Command::SetReminderPaused {
                                                            id,
                                                            paused: !paused,
                                                        },
                                                        w,
                                                        cx,
                                                    )
                                                })),
                                        )
                                    })
                                    .child(
                                        action(
                                            if due || r.acknowledged {
                                                "删除"
                                            } else {
                                                "取消"
                                            },
                                            MUTED,
                                        )
                                        .on_click(
                                            cx.listener(move |this, _, w, cx| {
                                                this.invoke(Command::DeleteReminder { id }, w, cx)
                                            }),
                                        ),
                                    ),
                            )
                    })),
            )
    }
}
