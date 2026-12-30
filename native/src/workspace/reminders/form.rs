use super::*;
use assistant_protocol::ReminderSchedule;
use gpui_kit::component::checkbox::Checkbox;

const PRESETS: [(u32, &str); 5] = [
    (5, "5 分钟"),
    (10, "10 分钟"),
    (15, "15 分钟"),
    (30, "30 分钟"),
    (60, "1 小时"),
];

impl Alerts {
    fn date_time(&self, cx: &App) -> (String, String) {
        let date = self
            .date
            .read(cx)
            .date()
            .start()
            .map(|d| d.to_string())
            .unwrap_or_default();
        let time = self.time.read(cx).value().trim().to_owned();
        (date, time)
    }

    fn schedule(&self, cx: &App) -> anyhow::Result<ReminderSchedule> {
        if self.scheduled {
            let (date, time) = self.date_time(cx);
            return Ok(ReminderSchedule::Scheduled { date, time });
        }
        let mut parts = [0u32; 3];
        for (i, input) in self.duration.iter().enumerate() {
            let value = input.read(cx).value();
            let s = value.trim();
            if s.is_empty() {
                continue;
            }
            parts[i] = s
                .parse::<u32>()
                .map_err(|_| anyhow::anyhow!("请输入有效的小时、分钟和秒"))?;
        }
        let [h, m, s] = parts;
        anyhow::ensure!(
            h <= 8760 && m < 60 && s < 60,
            "小时上限为 8760，分钟和秒应为 0 到 59"
        );
        Ok(ReminderSchedule::Countdown {
            seconds: h * 3600 + m * 60 + s,
        })
    }

    fn fill_duration(&self, seconds: u32, w: &mut Window, cx: &mut Context<Workspace>) {
        let parts = [seconds / 3600, seconds / 60 % 60, seconds % 60];
        for (input, n) in self.duration.iter().zip(parts) {
            input.update(cx, |s, cx| s.set_value(n.to_string(), w, cx));
        }
    }
}

impl Workspace {
    fn set_reminder_time(
        &self,
        day: NaiveDate,
        time: String,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let date = Date::Single(Some(day.to_string().parse().expect("ISO date")));
        self.alerts.date.update(cx, |s, cx| s.set_date(date, w, cx));
        self.alerts
            .time
            .update(cx, |s, cx| s.set_value(time, w, cx));
    }

    fn default_reminder_time(&self, day: NaiveDate, w: &mut Window, cx: &mut Context<Self>) {
        let now = Local::now();
        if day > now.date_naive() {
            self.set_reminder_time(day, "09:00".to_owned(), w, cx);
        } else {
            let next = now + chrono::Duration::minutes(10);
            self.set_reminder_time(next.date_naive(), next.format("%H:%M").to_string(), w, cx);
        }
    }

    pub(in crate::workspace) fn prepare_reminder(
        &mut self,
        text: String,
        day: NaiveDate,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> anyhow::Result<()> {
        anyhow::ensure!(
            !text.trim().is_empty() && text.chars().count() <= 200,
            "提醒内容限 1 到 200 个字符，请手动填写"
        );
        self.open_reminder_draft(None, w, cx)?;
        self.default_reminder_time(day, w, cx);
        self.alerts
            .text
            .update(cx, |s, cx| s.set_value(text, w, cx));
        self.alerts.scheduled = true;
        Ok(())
    }

    pub(in crate::workspace) fn copy_reminder_draft(
        &mut self,
        id: i64,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> anyhow::Result<()> {
        let expired = self
            .alerts
            .items
            .iter()
            .any(|r| r.id == id && (r.acknowledged || r.due(Utc::now().timestamp())));
        self.open_reminder_draft(Some(id), w, cx)?;
        self.alerts.editing = None;
        if expired {
            self.alerts.scheduled = false;
            self.alerts.fill_duration(300, w, cx);
        }
        Ok(())
    }

    pub(in crate::workspace) fn set_reminder_preset(
        &mut self,
        minutes: u32,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> anyhow::Result<()> {
        anyhow::ensure!(
            self.alerts.open && !self.alerts.scheduled,
            "请先打开倒计时草稿"
        );
        anyhow::ensure!(
            PRESETS.iter().any(|&(m, _)| m == minutes),
            "不支持该倒计时时长"
        );
        self.alerts.fill_duration(minutes * 60, w, cx);
        self.alerts.reset_duration = true;
        cx.notify();
        Ok(())
    }

    pub(in crate::workspace) fn open_reminder_draft(
        &mut self,
        id: Option<i64>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> anyhow::Result<()> {
        anyhow::ensure!(!self.alerts.open, "已有提醒草稿，请先保存或取消");
        let mut text = String::new();
        let mut duration = 300;
        let mut scheduled = false;
        let mut screen = true;
        let mut date = None;
        if let Some(id) = id {
            let r = self
                .alerts
                .items
                .iter()
                .find(|r| r.id == id)
                .ok_or_else(|| anyhow::anyhow!("提醒已移除"))?;
            text = r.text.clone();
            scheduled = r.scheduled;
            screen = r.screen;
            if scheduled {
                let at = DateTime::from_timestamp(r.at, 0)
                    .ok_or_else(|| anyhow::anyhow!("提醒时间无效"))?
                    .with_timezone(&Local);
                date = Some((at.date_naive(), at.format("%H:%M:%S").to_string()));
            } else {
                duration = r
                    .paused_seconds
                    .unwrap_or_else(|| r.at - Utc::now().timestamp())
                    .clamp(1, 31_536_000) as u32;
            }
        }
        self.alerts.scheduled = scheduled;
        self.alerts.screen = screen;
        self.alerts.fill_duration(duration, w, cx);
        if let Some((day, time)) = date {
            self.set_reminder_time(day, time, w, cx);
        } else {
            self.default_reminder_time(Local::now().date_naive(), w, cx);
        }
        self.alerts.editing = if let Some(id) = id {
            Some((id, self.alerts.schedule(cx)?))
        } else {
            None
        };
        self.alerts.reset_duration = false;
        self.alerts.open = true;
        self.error = None;
        self.alerts.text.update(cx, |s, cx| {
            s.set_value(text, w, cx);
            s.focus(w, cx);
        });
        cx.notify();
        Ok(())
    }

    pub(in crate::workspace) fn reminder_draft(&self, cx: &App) -> Value {
        let scheduled = self.alerts.scheduled;
        let (date, time) = self.alerts.date_time(cx);
        let format = if time.len() == 8 { "%H:%M:%S" } else { "%H:%M" };
        let valid = chrono::NaiveTime::parse_from_str(&time, format)
            .is_ok_and(|v| v.format(format).to_string() == time);
        json!({
            "kind": if scheduled { "scheduled" } else { "countdown" },
            "date": (scheduled && !date.is_empty()).then_some(date),
            "time": (scheduled && valid).then_some(time),
            "has_text": !self.alerts.text.read(cx).value().is_empty(),
        })
    }

    pub(in crate::workspace) fn cancel_reminder_draft(
        &mut self,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.alerts.text.update(cx, |s, cx| s.set_value("", w, cx));
        self.alerts.open = false;
        self.alerts.editing = None;
        self.alerts.scheduled = false;
        self.error = None;
        cx.notify();
    }

    fn submit_reminder(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let result = self.alerts.schedule(cx).and_then(|schedule| {
            let text = self.alerts.text.read(cx).value().to_string();
            let (id, schedule) = match &self.alerts.editing {
                Some((id, old)) => (
                    Some(*id),
                    (&schedule != old || (self.alerts.reset_duration && !self.alerts.scheduled))
                        .then_some(schedule),
                ),
                None => (None, Some(schedule)),
            };
            self.dispatch(
                Command::SaveReminder {
                    id,
                    text,
                    screen: self.alerts.screen,
                    schedule,
                },
                w,
                cx,
            )
        });
        match result {
            Ok(_) => self.cancel_reminder_draft(w, cx),
            Err(e) => {
                self.error = Some(e.to_string());
                cx.notify();
            }
        }
    }

    pub(in crate::workspace) fn reminder_dialog(
        &self,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if !self.alerts.open {
            return None;
        }
        let scheduled = self.alerts.scheduled;
        let editing = self.alerts.editing.is_some();
        let body = div()
            .id("reminder-form")
            .overflow_y_scroll()
            .min_h_0()
            .p_4()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div().flex().items_center().gap_2().children(
                    [(false, "倒计时"), (true, "指定时间")]
                        .into_iter()
                        .map(|(mode, label)| {
                            let selected = scheduled == mode;
                            div()
                                .rounded_lg()
                                .when(selected, |d| d.bg(palette::ink(TINT)))
                                .child(
                                    action(label, if selected { ACCENT } else { MUTED }).on_click(
                                        cx.listener(move |this, _, _, cx| {
                                            this.alerts.scheduled = mode;
                                            this.error = None;
                                            cx.notify();
                                        }),
                                    ),
                                )
                        }),
                ),
            )
            .child(Input::new(&self.alerts.text).id("reminder-text"))
            .when(scheduled, |d| {
                d.child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            div().w(px(162.)).child(
                                DatePicker::new(&self.alerts.date)
                                    .placeholder(palette::tr("计划日期"))
                                    .accessibility_label("提醒日期"),
                            ),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .child(Input::new(&self.alerts.time).id("reminder-time")),
                        ),
                )
            })
            .when(!scheduled, |d| {
                d.child(
                    div().flex().gap_3().children(
                        [
                            ("reminder-hours", "小时"),
                            ("reminder-minutes", "分钟"),
                            ("reminder-seconds", "秒"),
                        ]
                        .into_iter()
                        .enumerate()
                        .map(|(i, (id, label))| {
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(palette::ink(MUTED))
                                        .child(palette::tr(label)),
                                )
                                .child(Input::new(&self.alerts.duration[i]).id(id))
                        }),
                    ),
                )
            })
            .when(!scheduled, |d| {
                d.child(
                    div()
                        .flex()
                        .flex_wrap()
                        .children(PRESETS.map(|(minutes, label)| {
                            action(label, ACCENT).on_click(cx.listener(move |this, _, w, cx| {
                                this.invoke(Command::SetReminderPreset { minutes }, w, cx)
                            }))
                        })),
                )
            })
            .child(
                Checkbox::new("reminder-screen")
                    .checked(self.alerts.screen)
                    .label(palette::tr("屏幕弹窗提醒"))
                    .on_change(cx.listener(|this, checked: &bool, _, cx| {
                        this.alerts.screen = *checked;
                        cx.notify();
                    })),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(palette::ink(MUTED))
                    .child(palette::tr(
                        "到点后在屏幕顶部约 100px 处显示横条提醒；关闭后仅在列表中标记到点。",
                    )),
            )
            .when_some(self.error.clone(), |d, e| {
                d.child(div().text_sm().text_color(palette::ink(RED)).child(e))
            });
        Some(
            div()
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .bg(gpui::rgba(0x101a343f))
                .occlude()
                .id("reminder-modal")
                .track_focus(&self.alerts.focus)
                .on_key_down(cx.listener(|this, e: &KeyDownEvent, w, cx| {
                    if e.keystroke.key == "escape" {
                        this.cancel_reminder_draft(w, cx);
                        cx.stop_propagation();
                        w.prevent_default();
                    }
                }))
                .child(
                    div()
                        .w(px(442.))
                        .max_w(relative(0.94))
                        .max_h(relative(0.96))
                        .flex()
                        .flex_col()
                        .rounded_xl()
                        .shadow_lg()
                        .overflow_hidden()
                        .bg(palette::surface())
                        .border_1()
                        .border_color(palette::ink(LINE))
                        .child(
                            div()
                                .px_4()
                                .py_3()
                                .border_b_1()
                                .border_color(palette::ink(LINE))
                                .child(palette::tr(if editing {
                                    "编辑提醒"
                                } else {
                                    "新增提醒"
                                })),
                        )
                        .child(body)
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_end()
                                .gap_2()
                                .px_4()
                                .py_3()
                                .border_t_1()
                                .border_color(palette::ink(LINE))
                                .bg(palette::ink(0xf6f8fc))
                                .child(action("取消", MUTED).on_click(
                                    cx.listener(|this, _, w, cx| this.cancel_reminder_draft(w, cx)),
                                ))
                                .child(
                                    primary(if editing {
                                        "保存修改"
                                    } else if scheduled {
                                        "添加提醒"
                                    } else {
                                        "开始倒计时"
                                    })
                                    .on_click(
                                        cx.listener(|this, _, w, cx| this.submit_reminder(w, cx)),
                                    ),
                                ),
                        ),
                )
                .into_any_element(),
        )
    }
}
