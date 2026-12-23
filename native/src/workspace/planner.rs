use super::*;
use chrono::Duration;

impl Workspace {
    pub(super) fn visible(&self, cx: &App) -> Vec<&Entry> {
        let query = self.search.read(cx).value().trim().to_lowercase();
        let today = Local::now().date_naive();
        self.entries()
            .iter()
            .filter(|e| {
                let included = match self.page {
                    Page::Open => !e.done,
                    Page::Done => e.done,
                    Page::Agenda => e.due == Some(self.day),
                    Page::Starred => e.starred,
                    Page::Overdue => !e.done && e.due.is_some_and(|d| d < today),
                    Page::All | Page::Notes => true,
                    _ => false,
                };
                included && (query.is_empty() || e.body.to_lowercase().contains(&query))
            })
            .collect()
    }

    pub(super) fn set_date(&self, day: Option<NaiveDate>, w: &mut Window, cx: &mut Context<Self>) {
        let date = Date::Single(day.map(|d| d.to_string().parse().expect("ISO date")));
        self.due.update(cx, |s, cx| s.set_date(date, w, cx));
    }

    pub(super) fn reset_date(&self, w: &mut Window, cx: &mut Context<Self>) {
        self.set_date((self.page == Page::Agenda).then_some(self.day), w, cx);
    }

    pub(super) fn week(&self, cx: &mut Context<Self>) -> Div {
        let today = Local::now().date_naive();
        let monday = self.day - Duration::days(self.day.weekday().num_days_from_monday() as i64);
        let step = |name: &'static str, days: i64, icon: Glyph| {
            let date = (self.day + Duration::days(days)).to_string();
            icon_button(name, icon, MUTED).on_click(cx.listener(move |this, _, w, cx| {
                this.invoke(Command::SelectDay { date: date.clone() }, w, cx)
            }))
        };
        div()
            .flex()
            .items_center()
            .gap_1()
            .mt_3()
            .flex_shrink_0()
            .child(step("上一周", -7, Glyph::ChevronLeft))
            .children(
                ["一", "二", "三", "四", "五", "六", "日"]
                    .into_iter()
                    .enumerate()
                    .map(|(i, weekday)| {
                        let date = monday + Duration::days(i as i64);
                        let selected = date == self.day;
                        let pending = self.todos.iter().any(|e| !e.done && e.due == Some(date));
                        div()
                            .id(("weekday", i))
                            .role(Role::Button)
                            .test_support()
                            .aria_label(date.to_string())
                            .flex_1()
                            .cursor_pointer()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .items_center()
                            .py_1()
                            .rounded_lg()
                            .when(selected, |d| d.bg(rgb(ACCENT)).text_color(rgb(0xffffff)))
                            .when(!selected, |d| {
                                d.bg(rgb(0xf6f8fc)).hover(|s| s.bg(rgb(TINT)))
                            })
                            .child(div().text_xs().child(if date == today {
                                "今天".to_string()
                            } else {
                                format!("周{weekday}")
                            }))
                            .child(
                                div()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(date.day().to_string()),
                            )
                            .child(div().size(px(4.)).rounded_full().when(pending, |d| {
                                d.bg(rgb(if selected { 0xffffff } else { ACCENT }))
                            }))
                            .on_click(cx.listener(move |this, _, w, cx| {
                                this.invoke(
                                    Command::SelectDay {
                                        date: date.to_string(),
                                    },
                                    w,
                                    cx,
                                )
                            }))
                    }),
            )
            .child(step("下一周", 7, Glyph::ChevronRight))
            .child(
                action("今天", ACCENT).on_click(cx.listener(|this, _, w, cx| {
                    this.invoke(Command::Navigate { page: Page::Agenda }, w, cx)
                })),
            )
    }
}

pub(super) fn due_badge(date: NaiveDate, done: bool) -> Div {
    let today = Local::now().date_naive();
    let overdue = date < today && !done;
    let (fg, bg) = if done {
        (MUTED, 0xf2f4f8)
    } else if overdue {
        (RED, 0xffeef0)
    } else if date == today {
        (ACCENT, TINT)
    } else {
        (0x207965, 0xe7f7f0)
    };
    let label = if date == today {
        "今天".into()
    } else if date == today + Duration::days(1) {
        "明天".into()
    } else {
        let day = date.format(if date.year() == today.year() {
            "%m/%d"
        } else {
            "%Y/%m/%d"
        });
        format!("{}{day}", if overdue { "逾期 " } else { "" })
    };
    div()
        .flex()
        .items_center()
        .gap_1()
        .text_xs()
        .text_color(rgb(fg))
        .bg(rgb(bg))
        .px_2()
        .py(px(2.))
        .rounded_md()
        .child(Icon::new(Glyph::Calendar).size(px(12.)))
        .child(label)
}
