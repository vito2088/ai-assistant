use super::super::{ACCENT, LINE, MUTED, RED, TINT, action};
use super::*;
use assistant_protocol::{BrowserAction as Op, HistoryRange};
use chrono::{DateTime, Local, NaiveDate};
use gpui_kit::{
    component::{Icon, IconName, input::Input},
    prelude::*,
};

fn in_range(range: HistoryRange, today: NaiveDate, date: Option<NaiveDate>) -> bool {
    let days = match range {
        HistoryRange::All => return true,
        HistoryRange::Today => 1,
        HistoryRange::Last7Days => 7,
        HistoryRange::Last30Days => 30,
    };
    date.is_some_and(|date| (0..days).contains(&(today - date).num_days()))
}
const KEY: &str = "browser_visits";
const LIMIT: usize = 300;

#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Visit {
    url: String,
    title: String,
    typed: String,
    time: i64,
}

impl Visit {
    fn label(&self) -> String {
        if self.title.is_empty() {
            self.url.clone()
        } else {
            self.title.clone()
        }
    }
    fn matches(&self, q: &str) -> bool {
        q.is_empty()
            || [&self.title, &self.typed, &self.url]
                .iter()
                .any(|v| v.to_lowercase().contains(q))
    }
}

fn remember(rows: &mut Vec<Visit>, url: &str, title: &str, typed: String) {
    if !allowed(url) || url.chars().count() > 4096 {
        return;
    }
    let mut row = rows
        .iter()
        .position(|v| v.url == url)
        .map(|i| rows.remove(i))
        .unwrap_or_else(|| Visit {
            url: url.into(),
            title: String::new(),
            typed: String::new(),
            time: 0,
        });
    row.time = chrono::Utc::now().timestamp_millis();
    if !title.is_empty() {
        row.title = title.chars().take(120).collect();
    }
    if !typed.is_empty() {
        row.typed = typed.chars().take(4096).collect();
    }
    rows.insert(0, row);
    rows.truncate(LIMIT);
}

pub(super) struct History {
    pub(super) rows: Vec<Visit>,
    pub(super) query: Entity<InputState>,
    pub(super) range: HistoryRange,
    pub(super) clearing: bool,
    pub(super) failed: bool,
    pub(super) suggesting: bool,
    pub(super) selected: Option<usize>,
}

impl History {
    pub(super) fn new(store: &Store, w: &mut Window, cx: &mut Context<Workspace>) -> Self {
        let mut rows = store
            .preference(KEY)
            .ok()
            .flatten()
            .and_then(|raw| serde_json::from_str::<Vec<Visit>>(&raw).ok())
            .unwrap_or_default();
        rows.retain(|row| row.url.chars().count() <= 4096 && allowed(&row.url));
        rows.truncate(LIMIT);
        let query = cx.new(|cx| InputState::new(w, cx).placeholder("搜索历史记录"));
        cx.subscribe(&query, |_, _, _: &InputEvent, cx| cx.notify())
            .detach();
        Self {
            rows,
            query,
            range: HistoryRange::All,
            clearing: false,
            failed: false,
            suggesting: false,
            selected: None,
        }
    }
    pub(super) fn filtered(
        &self,
        cx: &App,
    ) -> impl Iterator<Item = (usize, &Visit, Option<DateTime<Local>>)> {
        let q = self.query.read(cx).value().trim().to_lowercase();
        let today = Local::now().date_naive();
        self.rows.iter().enumerate().filter_map(move |(i, row)| {
            if !row.matches(&q) {
                return None;
            }
            let date = DateTime::from_timestamp_millis(row.time).map(|d| d.with_timezone(&Local));
            in_range(self.range, today, date.map(|d| d.date_naive())).then_some((i, row, date))
        })
    }
    pub(super) fn dismiss(&mut self) {
        self.suggesting = false;
        self.selected = None;
    }
    fn save(&mut self, store: &Store) {
        self.failed = serde_json::to_string(&self.rows)
            .map_err(anyhow::Error::from)
            .and_then(|data| store.set_preference(KEY, &data))
            .is_err();
    }
    pub(super) fn record(&mut self, store: &Store, url: &str, title: &str, typed: String) {
        remember(&mut self.rows, url, title, typed);
        self.clearing = false;
        self.selected = None;
        self.save(store);
    }
    pub(super) fn title(&mut self, store: &Store, url: &str, title: &str) {
        if !title.is_empty()
            && let Some(row) = self
                .rows
                .iter_mut()
                .find(|v| v.url == url && v.title != title)
        {
            row.title = title.to_string();
            self.save(store);
        }
    }
    fn remove(&mut self, store: &Store, url: Option<&str>) {
        let mut rows = self.rows.clone();
        rows.retain(|v| url.is_some_and(|url| v.url != url));
        std::mem::swap(&mut self.rows, &mut rows);
        self.save(store);
        if self.failed {
            self.rows = rows;
        }
        self.clearing = false;
        self.dismiss();
    }
}

impl Browser {
    fn suggestions(&self, cx: &App) -> Vec<&Visit> {
        let q = self.address.read(cx).value().trim().to_lowercase();
        self.visits
            .rows
            .iter()
            .filter(|row| row.matches(&q))
            .take(6)
            .collect()
    }
}

impl Workspace {
    pub(super) fn address_key(&mut self, e: &KeyDownEvent, w: &mut Window, cx: &mut Context<Self>) {
        let b = &mut self.browser;
        if !b.address.read(cx).focus_handle(cx).is_focused(w)
            || b.address.read(cx).is_composing()
            || b.panel != Panel::None
        {
            return;
        }
        let key = e.keystroke.key.as_str();
        match key {
            "escape" if b.visits.suggesting => b.visits.dismiss(),
            "up" | "down" => {
                let n = b.suggestions(cx).len();
                if n == 0 {
                    return;
                }
                let old = b.visits.selected;
                b.visits.suggesting = true;
                b.visits.selected = Some(if key == "up" {
                    (old.unwrap_or(0) + n - 1) % n
                } else {
                    old.map_or(0, |i| (i + 1) % n)
                });
            }
            "enter" if b.visits.suggesting && b.visits.selected.is_some() => {
                let Some(url) = b
                    .suggestions(cx)
                    .get(b.visits.selected.unwrap())
                    .map(|row| row.url.clone())
                else {
                    return;
                };
                b.open(url, w, cx);
            }
            _ => return,
        }
        w.prevent_default();
        cx.stop_propagation();
        cx.notify();
    }

    pub(super) fn address_suggestions(&self, cx: &mut Context<Self>) -> Option<Stateful<Div>> {
        let b = &self.browser;
        let rows = b.suggestions(cx);
        if rows.is_empty() {
            return None;
        }
        let mut panel = div()
            .id("address-suggestions")
            .absolute()
            .top_full()
            .mt_1()
            .left_0()
            .right_0()
            .bg(palette::surface())
            .border_1()
            .border_color(palette::ink(super::super::LINE))
            .p_1()
            .occlude()
            .max_h(px(206.))
            .overflow_y_scroll()
            .flex_shrink_0();
        for (i, row) in rows.into_iter().enumerate() {
            let url = row.url.clone();
            panel = panel.child(
                div()
                    .id(("suggestion", i))
                    .px_2()
                    .py_1()
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .gap_2()
                    .rounded_md()
                    .hover(|d| d.bg(palette::ink(TINT)))
                    .when(b.visits.selected == Some(i), |d| d.bg(palette::ink(TINT)))
                    .child(div().flex_1().truncate().text_sm().child(row.label()))
                    .child(
                        div()
                            .flex_1()
                            .truncate()
                            .text_xs()
                            .text_color(palette::ink(MUTED))
                            .child(url.clone()),
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, w, cx| {
                            w.prevent_default();
                            this.browser.open(url.clone(), w, cx);
                        }),
                    ),
            );
        }
        Some(panel)
    }

    pub(super) fn recent_sites(&self, cx: &mut Context<Self>) -> Div {
        let rows = &self.browser.visits.rows;
        let mut seen = std::collections::HashSet::new();
        let mut cards = div().flex().flex_wrap().gap_2();
        for row in rows
            .iter()
            .filter(|v| !v.typed.is_empty())
            .chain(rows.iter().filter(|v| v.typed.is_empty()))
        {
            let Ok(url) = Url::parse(&row.url) else {
                continue;
            };
            let host = url
                .host_str()
                .unwrap_or_default()
                .trim_start_matches("www.")
                .to_owned();
            if !seen.insert(host.clone()) {
                continue;
            }
            let target = row.url.clone();
            cards = cards.child(
                div()
                    .id(("recent", seen.len()))
                    .w(px(202.))
                    .max_w_full()
                    .flex()
                    .items_center()
                    .gap_2()
                    .border_1()
                    .border_color(palette::ink(LINE))
                    .px_2()
                    .py_2()
                    .rounded_lg()
                    .cursor_pointer()
                    .bg(palette::surface())
                    .child(super::ui::site_mark(&host))
                    .hover(|d| d.bg(palette::ink(TINT)))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(div().truncate().text_sm().child(row.label()))
                            .child(
                                div()
                                    .truncate()
                                    .text_xs()
                                    .text_color(palette::ink(MUTED))
                                    .child(host),
                            ),
                    )
                    .on_click(
                        cx.listener(move |this, _, w, cx| this.browser.open(target.clone(), w, cx)),
                    ),
            );
            if seen.len() == 8 {
                break;
            }
        }
        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .flex()
                    .items_center()
                    .justify_between()
                    .child("最近访问")
                    .child(action("查看全部历史", ACCENT).on_click(
                        cx.listener(|this, _, w, cx| this.run_browser(Op::History {}, w, cx)),
                    )),
            )
            .child(cards)
    }

    pub(super) fn history_panel(&self, cx: &mut Context<Self>) -> Div {
        let h = &self.browser.visits;
        let mut list = div()
            .id("visit-history")
            .min_h_0()
            .flex_1()
            .overflow_y_scroll();
        let mut found = 0;
        let mut previous = None;
        let today = Local::now().date_naive();
        for (i, row, timestamp) in h.filtered(cx) {
            let day = timestamp.map(|date| date.date_naive());
            if found == 0 || previous != day {
                previous = day;
                let label = day
                    .map(|d| match (today - d).num_days() {
                        0 => format!("今天  ·  {d}"),
                        1 => format!("昨天  ·  {d}"),
                        _ => d.to_string(),
                    })
                    .unwrap_or_else(|| palette::tr("未知日期").to_string());
                list = list.child(
                    div()
                        .mt_3()
                        .py_2()
                        .text_color(palette::ink(MUTED))
                        .px_2()
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(label),
                );
            }
            found += 1;
            let url = row.url.clone();
            let remove = row.url.clone();
            let date = timestamp
                .map(|date| date.format("%H:%M").to_string())
                .unwrap_or_default();
            list = list.child(
                div()
                    .id(("visit", i))
                    .flex()
                    .items_center()
                    .gap_2()
                    .pr_2()
                    .bg(palette::surface())
                    .rounded_lg()
                    .mb_1()
                    .hover(|d| d.bg(palette::ink(TINT)))
                    .child(
                        div()
                            .id("visit-url")
                            .flex()
                            .items_center()
                            .gap_3()
                            .flex_1()
                            .min_w_0()
                            .cursor_pointer()
                            .p_2()
                            .child(
                                div()
                                    .w(px(44.))
                                    .flex_shrink_0()
                                    .text_xs()
                                    .text_color(palette::ink(MUTED))
                                    .child(date),
                            )
                            .child(super::ui::site_mark(
                                Url::parse(&url)
                                    .ok()
                                    .and_then(|u| u.host_str().map(str::to_owned))
                                    .as_deref()
                                    .unwrap_or_default(),
                            ))
                            .child(
                                div()
                                    .min_w_0()
                                    .flex_1()
                                    .child(
                                        div()
                                            .truncate()
                                            .text_sm()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child(row.label()),
                                    )
                                    .child(
                                        div()
                                            .truncate()
                                            .text_xs()
                                            .text_color(palette::ink(MUTED))
                                            .child(url.clone()),
                                    ),
                            )
                            .on_click(cx.listener(move |this, _, w, cx| {
                                this.browser.open(url.clone(), w, cx)
                            })),
                    )
                    .child(
                        action("移除", MUTED).on_click(cx.listener(move |this, _, _, cx| {
                            this.browser.visits.remove(&this.store, Some(&remove));
                            cx.notify();
                        })),
                    ),
            );
        }
        if found == 0 {
            list = list.child(
                div()
                    .mt_5()
                    .p_5()
                    .rounded_xl()
                    .bg(palette::surface())
                    .text_center()
                    .text_color(palette::ink(MUTED))
                    .text_sm()
                    .child(if h.rows.is_empty() {
                        "暂无历史记录"
                    } else {
                        "没有匹配的记录，试试其他关键词或时间范围"
                    }),
            );
        }
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .bg(palette::ink(0xf6f8fc))
            .items_center()
            .p_4()
            .child(
                div()
                    .w_full()
                    .max_w(px(840.))
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .flex_1()
                                    .text_xl()
                                    .font_weight(FontWeight::BOLD)
                                    .child("浏览历史"),
                            )
                            .when(!h.rows.is_empty() && !h.clearing, |d| {
                                d.child(action("清空历史记录", RED).on_click(cx.listener(
                                    |this, _, w, cx| {
                                        this.run_browser(Op::PromptClearHistory {}, w, cx)
                                    },
                                )))
                            })
                            .child(action("返回网页", ACCENT).on_click(cx.listener(
                                |this, _, w, cx| this.run_browser(Op::History {}, w, cx),
                            ))),
                    )
                    .when(h.failed, |d| {
                        d.child(
                            div()
                                .text_xs()
                                .text_color(palette::ink(RED))
                                .child("无法保存历史记录的更改"),
                        )
                    })
                    .when(h.clearing, |d| {
                        d.child(
                            div()
                                .flex()
                                .flex_wrap()
                                .items_center()
                                .gap_2()
                                .text_sm()
                                .child("清空全部访问记录和地址建议？书签会保留。")
                                .child(action("取消", MUTED).on_click(cx.listener(
                                    |this, _, _, cx| {
                                        this.browser.visits.clearing = false;
                                        cx.notify();
                                    },
                                )))
                                .child(action("确认清空", RED).on_click(cx.listener(
                                    |this, _, _, cx| {
                                        if this.browser.visits.clearing {
                                            this.browser.visits.remove(&this.store, None);
                                            cx.notify();
                                        }
                                    },
                                ))),
                        )
                    })
                    .when(!h.clearing, |d| {
                        let ranges = [
                            (HistoryRange::All, "全部时间"),
                            (HistoryRange::Today, "今天"),
                            (HistoryRange::Last7Days, "近 7 天"),
                            (HistoryRange::Last30Days, "近 30 天"),
                        ];
                        d.child(
                            Input::new(&h.query)
                                .id("visit-query")
                                .prefix(Icon::new(IconName::Search).size(px(16.)))
                                .cleanable(true),
                        )
                        .child(
                            div()
                                .id("visit-ranges")
                                .flex()
                                .flex_wrap()
                                .items_center()
                                .gap_1()
                                .children(ranges.map(|(range, label)| {
                                    let selected = h.range == range;
                                    div()
                                        .rounded_lg()
                                        .when(selected, |d| d.bg(palette::ink(TINT)))
                                        .child(
                                            action(label, if selected { ACCENT } else { MUTED })
                                                .on_click(cx.listener(move |this, _, w, cx| {
                                                    this.run_browser(
                                                        Op::FilterHistory { range },
                                                        w,
                                                        cx,
                                                    )
                                                })),
                                        )
                                }))
                                .child(div().flex_1())
                                .child(
                                    div()
                                        .text_sm()
                                        .text_color(palette::ink(MUTED))
                                        .child(format!("{found} / {}", h.rows.len())),
                                ),
                        )
                        .child(list)
                    }),
            )
    }
}

#[cfg(test)]
mod regression_tests {
    use super::{HistoryRange::*, NaiveDate, in_range};
    #[test]
    fn history_ranges_include_today_and_use_calendar_days() {
        let today = NaiveDate::from_ymd_opt(2026, 1, 2).unwrap();
        let ago = |n| Some(today - chrono::Duration::days(n));
        for (range, days) in [(Today, 1), (Last7Days, 7), (Last30Days, 30)] {
            assert!(in_range(range, today, ago(0)));
            assert!(in_range(range, today, ago(days - 1)));
            assert!(!in_range(range, today, ago(days)));
            assert!(!in_range(range, today, ago(-1)));
            assert!(!in_range(range, today, None));
        }
        assert!(in_range(All, today, None));
    }
    use super::{KEY, Op, Store, Workspace, remember};
    use gpui_kit::{AppContext, TestAppContext, px, size};
    #[test]
    fn history_limits_deduplicates_and_rejects_credential_urls() {
        let mut rows = vec![];
        for i in 0..301 {
            remember(
                &mut rows,
                &format!("https://example.org/{i}"),
                "demo",
                String::new(),
            );
        }
        remember(
            &mut rows,
            "https://name:pass@example.org",
            "ignore",
            String::new(),
        );
        remember(
            &mut rows,
            "https://example.org/1",
            "example",
            "Search".into(),
        );
        remember(&mut rows, "https://example.org/1", "", String::new());
        assert_eq!(rows.len(), 300);
        assert!(rows[0].matches("search"));
        assert_eq!(rows[0].label(), "example");
        assert!(!rows.iter().any(|r| r.url.contains('@')));
    }

    #[gpui_kit::test]
    fn history_clear_needs_confirmation_and_keeps_bookmarks(cx: &mut TestAppContext) {
        use gpui_kit::{base::Root, test::TestWindowExt};
        cx.update(gpui_kit::init);
        let mut workspace = None;
        let handle = cx.open_window(size(px(760.), px(540.)), |w, cx| {
            let store = Store::temporary().unwrap();
            store
            .set_preference(
                KEY,
                r#"[{"title":"Local","url":"https://example.org/","typed":"example","time":100}]"#,
            )
            .unwrap();
            let view = cx.new(|cx| Workspace::new(store, w, cx));
            workspace = Some(view.clone());
            Root::new(view, w, cx)
        });
        let view = workspace.unwrap();
        cx.update_window(handle.into(), |_, w, cx| {
            w.render_frame(cx);
            w.click("浏览器", cx);
            view.update(cx, |this, cx| {
                this.browser_command(
                    Op::CreateBookmarkFolder {
                        name: "demo".into(),
                    },
                    w,
                    cx,
                )
                .unwrap();
                assert!(
                    this.browser_command(
                        Op::CreateBookmarkFolder {
                            name: "demo".into()
                        },
                        w,
                        cx
                    )
                    .is_err()
                );
                this.browser_command(Op::BookmarkPosition { sidebar: true }, w, cx)
                    .unwrap();
                let result = this.browser_command(Op::HistoryState {}, w, cx).unwrap();
                assert_eq!(result["total"], 1);
                assert!(!result.to_string().contains("example"));
                assert!(
                    this.browser_command(Op::PromptClearHistory {}, w, cx)
                        .is_err()
                );
            });
            w.render_frame(cx);
            w.click("历史", cx);
            w.render_frame(cx);
            w.click("近 7 天", cx);
            assert_eq!(view.read(cx).browser.visits.range, Last7Days);
            assert_eq!(view.read(cx).browser.visits.filtered(cx).count(), 0);
            w.render_frame(cx);
            w.click("全部时间", cx);
            assert_eq!(view.read(cx).browser.visits.filtered(cx).count(), 1);
            w.render_frame(cx);
            w.click("清空历史记录", cx);
            w.render_frame(cx);
            w.click("取消", cx);
            assert_eq!(view.read(cx).browser.visits.rows.len(), 1);
            w.render_frame(cx);
            w.click("清空历史记录", cx);
            w.render_frame(cx);
            w.click("确认清空", cx);
            let app = view.read(cx);
            assert!(app.browser.visits.rows.is_empty());
            assert_eq!(app.store.preference(KEY).unwrap().as_deref(), Some("[]"));
            assert_eq!(app.browser.prefs.folders, ["demo"]);
        })
        .unwrap();
    }
}
