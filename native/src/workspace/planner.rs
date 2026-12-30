use super::*;
use crate::workspace::appearance as palette;
use assistant_protocol::TimelinePeriod;
use chrono::Duration;

/// Only interpret leading dates, leaving the original task text intact.
pub(super) fn suggested_day(text: &str, today: NaiveDate) -> Option<NaiveDate> {
    let text = text.trim_start();
    for (prefix, days) in [("今天", 0), ("明天", 1), ("后天", 2)] {
        if text.starts_with(prefix) {
            return today.checked_add_signed(Duration::days(days));
        }
    }
    if let Some(rest) = text.strip_prefix("下周") {
        let weekday = "一二三四五六日".chars().position(|c| rest.starts_with(c))
            .or_else(|| rest.starts_with('天').then_some(6))?;
        let days = 7 - i64::from(today.weekday().num_days_from_monday()) + weekday as i64;
        return today.checked_add_signed(Duration::days(days));
    }
    let prefix = text.get(..10)?;
    if text[10..].starts_with(|c: char| c.is_ascii_digit()) { return None; }
    assistant_core::parse_day(prefix).ok()
}

#[::core::prelude::v1::test]
fn dates_cross_year_and_validate_calendar() {
    let day = NaiveDate::from_ymd_opt(2026, 12, 31).unwrap();
    for (input, days) in [("今天交付", 0), (" 明天下午三点", 1), ("后天", 2), ("下周一例会", 4), ("下周天复盘", 10), ("2027-01-02 评审", 2)] {
        assert_eq!(suggested_day(input, day), Some(day + Duration::days(days)));
    }
    for input in ["", "不确定明天", "2027-02-29", "下周", "2027-01-020"] {
        assert_eq!(suggested_day(input, day), None);
    }
}

pub(super) struct DayCounts {
    pub date: NaiveDate,
    pub pending: usize,
    pub done: usize,
}

impl Workspace {
    pub(super) fn quick_dates(&self, id: i64, cx: &mut Context<Self>) -> Div {
        div().flex().items_center().flex_wrap().gap_1().rounded_lg()
            .bg(palette::ink(TINT))
            .children([("今天", Some(0)), ("明天", Some(1)), ("下周一", Some(7)), ("清除日期", None)]
                .into_iter().map(|(title, offset)| {
                    action(title, if offset.is_some() { ACCENT } else { MUTED })
                        .on_click(cx.listener(move |this, _, w, cx| {
                            let today = Local::now().date_naive();
                            let due = offset.map(|n| {
                                let days = if n == 7 { 7 - i64::from(today.weekday().num_days_from_monday()) } else { n };
                                (today + Duration::days(days)).to_string()
                            }).unwrap_or_default();
                            this.invoke(Command::PlanTodo { id, due: Some(due), starred: None }, w, cx);
                        }))
                }))
            .child(icon_button("收起改期", Glyph::X, MUTED).on_click(cx.listener(|this,_,_,cx| {
                this.quick_date = None;
                cx.notify();
            })))
    }

    pub(super) fn week_counts(&self) -> [DayCounts; 7] {
        let monday = self.day - Duration::days(self.day.weekday().num_days_from_monday() as i64);
        let mut days = std::array::from_fn(|i| DayCounts {
            date: monday + Duration::days(i as i64),
            pending: 0,
            done: 0,
        });
        for entry in &self.todos {
            let Some(date) = entry.due else { continue };
            let offset = (date - monday).num_days();
            if (0..7).contains(&offset) {
                let day = &mut days[offset as usize];
                if entry.done {
                    day.done += 1;
                } else {
                    day.pending += 1;
                }
            }
        }
        days
    }

    fn matching_entries(&self, cx: &App) -> Vec<&Entry> {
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
                let matches_tag = match self.details.filter.as_deref() {
                    None => true,
                    Some("") => e.labels.is_empty(),
                    Some(tag) => e
                        .labels
                        .split_whitespace()
                        .any(|name| name.strip_prefix('#') == Some(tag)),
                };
                included
                    && matches_tag
                    && (query.is_empty()
                        || if let Some(category) = query.strip_prefix('@') {
                            e.category.to_lowercase() == category
                        } else if query.starts_with('#') && query.len() > 1 {
                            e.tags().iter().any(|tag| tag.to_lowercase() == query)
                        } else {
                            e.body.to_lowercase().contains(&query)
                        })
            })
            .collect()
    }

    pub(super) fn timeline_active(&self) -> bool {
        self.page.kind() == Kind::Todo && self.details.timeline != TimelinePeriod::None
    }

    fn timeline_groups(&self, cx: &App) -> Vec<(String, Vec<&Entry>)> {
        let rows = self.matching_entries(cx);
        if !self.timeline_active() {
            return vec![(String::new(), rows)];
        }
        let mut groups = std::collections::BTreeMap::<Option<NaiveDate>, Vec<&Entry>>::new();
        let mut periods = std::collections::HashMap::<i64, Option<NaiveDate>>::new();
        for e in rows {
            // Keep visible subtrees together even if a child has its own due date.
            let period = e
                .parent
                .and_then(|p| periods.get(&p).copied())
                .unwrap_or_else(|| {
                    let day = e.due.or_else(|| {
                        DateTime::<Utc>::from_timestamp_millis(e.time)
                            .map(|d| d.with_timezone(&Local).date_naive())
                    });
                    day.and_then(|d| match self.details.timeline {
                        TimelinePeriod::Week => d.checked_sub_signed(Duration::days(
                            d.weekday().num_days_from_monday() as i64,
                        )),
                        TimelinePeriod::Month => d.with_day(1),
                        _ => Some(d),
                    })
                });
            periods.insert(e.id, period);
            groups.entry(period).or_default().push(e);
        }
        groups
            .into_iter()
            .rev()
            .map(|(start, rows)| {
                let label = match start {
                    None => palette::tr("日期未知").to_owned(),
                    Some(d) => match self.details.timeline {
                        TimelinePeriod::Week => format!("{d} – {}", d + Duration::days(6)),
                        TimelinePeriod::Month => d.format("%Y-%m").to_string(),
                        _ => d.to_string(),
                    },
                };
                (label, rows)
            })
            .collect()
    }

    pub(super) fn visible(&self, cx: &App) -> Vec<&Entry> {
        if !self.timeline_active() {
            return self.matching_entries(cx);
        }
        self.timeline_groups(cx)
            .into_iter()
            .flat_map(|(_, rows)| rows)
            .collect()
    }

    pub(super) fn timeline_state(&self, cx: &App) -> serde_json::Value {
        let groups=self.timeline_groups(cx).into_iter().map(|(date,rows)|
            serde_json::json!({"label":date,"ids":rows.iter().map(|e|e.id).collect::<Vec<_>>()})
        ).collect::<Vec<_>>();
        serde_json::json!({"period":self.details.timeline,"groups":groups})
    }

    pub(super) fn timeline_bar(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.timeline_active() {
            return None;
        }
        let mut index = 0;
        Some(
            div()
                .id("timeline-bar")
                .flex()
                .items_center()
                .gap_2()
                .h(px(30.))
                .overflow_x_scroll()
                .children(self.timeline_groups(cx).into_iter().enumerate().map(
                    |(i, (date, rows))| {
                        let target = index;
                        index += rows.len() + 1;
                        div()
                            .id(("timeline-jump", i))
                            .cursor_pointer()
                            .flex_shrink_0()
                            .px_2()
                            .py_1()
                            .rounded_md()
                            .text_xs()
                            .text_color(palette::ink(ACCENT))
                            .bg(palette::ink(TINT))
                            .child(date)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.details.scroll.scroll_to_top_of_item(target);
                                cx.notify();
                            }))
                    },
                ))
                .into_any_element(),
        )
    }

    pub(super) fn timeline_rows(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut out = Vec::new();
        for (date, rows) in self.timeline_groups(cx) {
            if !date.is_empty() {
                out.push(
                    div()
                        .text_sm()
                        .py_2()
                        .px_2()
                        .bg(palette::ink(0xf6f8fc))
                        .text_color(palette::ink(MUTED))
                        .child(format!("{date} · {}", rows.len()))
                        .into_any_element(),
                );
            }
            out.extend(rows.into_iter().map(|e| self.row(e, cx).into_any_element()));
        }
        out
    }

    pub(super) fn set_date(&self, day: Option<NaiveDate>, w: &mut Window, cx: &mut Context<Self>) {
        let date = Date::Single(day.map(|d| d.to_string().parse().expect("ISO date")));
        self.due.update(cx, |s, cx| s.set_date(date, w, cx));
    }

    pub(super) fn reset_date(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.manual_due = self.page == Page::Agenda;
        self.set_date((self.page == Page::Agenda).then_some(self.day), w, cx);
    }

    pub(super) fn week(&self, cx: &mut Context<Self>) -> Div {
        let today = Local::now().date_naive();
        let counts = self.week_counts();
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
                        let DayCounts {
                            date,
                            pending,
                            done,
                        } = counts[i];
                        let selected = date == self.day;
                        let valid = date.year() <= 9999;
                        let label = match (pending, done) {
                            (0, 0) => String::new(),
                            (0, _) => "已完成".into(),
                            (100.., _) => "99+ 项".into(),
                            _ => format!("{pending} 项"),
                        };
                        div()
                            .id(("weekday", i))
                            .role(Role::Button)
                            .test_support()
                            .aria_label(format!("{date}，待办 {pending} 项，已完成 {done} 项"))
                            .flex_1()
                            .when(valid, |d| d.cursor_pointer())
                            .when(!valid, |d| d.opacity(0.4))
                            .flex()
                            .flex_col()
                            .items_center()
                            .py_1()
                            .rounded_lg()
                            .when(selected, |d| {
                                d.bg(palette::ink(ACCENT)).text_color(palette::surface())
                            })
                            .when(!selected, |d| {
                                d.bg(palette::ink(0xf6f8fc))
                                    .hover(|s| s.bg(palette::ink(TINT)))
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
                            .child(
                                div()
                                    .text_xs()
                                    .h(px(16.))
                                    .line_height(px(16.))
                                    .when(!selected, |d| {
                                        d.text_color(palette::ink(if pending > 0 {
                                            ACCENT
                                        } else {
                                            MUTED
                                        }))
                                    })
                                    .child(label),
                            )
                            .when(
                                valid && !selected && !self.details.batch && self.editing.is_none(),
                                |d| {
                                    d.drag_over::<details::Drag>(|style, _, _, _| {
                                        style
                                            .bg(palette::ink(TINT))
                                            .border_1()
                                            .border_color(palette::ink(ACCENT))
                                    })
                                    .on_drop(cx.listener(
                                        move |this, drag: &details::Drag, w, cx| {
                                            if drag.kind == Kind::Todo
                                                && this.page == Page::Agenda
                                                && this.todos.iter().any(|e| {
                                                    e.id == drag.id && e.due == Some(this.day)
                                                })
                                            {
                                                this.invoke(
                                                    Command::PlanTodo {
                                                        id: drag.id,
                                                        due: Some(date.to_string()),
                                                        starred: None,
                                                    },
                                                    w,
                                                    cx,
                                                );
                                            }
                                        },
                                    ))
                                },
                            )
                            .when(valid, |d| {
                                d.on_click(cx.listener(move |this, _, w, cx| {
                                    this.invoke(
                                        Command::SelectDay {
                                            date: date.to_string(),
                                        },
                                        w,
                                        cx,
                                    )
                                }))
                            })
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
        .text_color(palette::ink(fg))
        .bg(palette::ink(bg))
        .px_2()
        .py(px(2.))
        .rounded_md()
        .child(Icon::new(Glyph::Calendar).size(px(12.)))
        .child(label)
}
