use super::super::{ACCENT, INK, LINE, MUTED, TINT, action, primary};
use super::*;
use crate::workspace::appearance as palette;
use assistant_protocol::BrowserAction as Op;
use gpui_kit::base::ElementExt as _;
use gpui_kit::{
    component::{Icon, IconName, input::Input},
    prelude::*,
};
use webview::dpi::{PhysicalPosition, PhysicalSize};

type MenuBounds = Rc<std::cell::Cell<Option<Bounds<Pixels>>>>;

pub(super) fn site_mark(host: &str) -> Div {
    let initial = host
        .trim_start_matches("www.")
        .chars()
        .next()
        .unwrap_or('·')
        .to_ascii_uppercase();
    div()
        .flex()
        .items_center()
        .justify_center()
        .flex_shrink_0()
        .size(px(32.))
        .rounded_lg()
        .bg(palette::ink(TINT))
        .text_color(palette::ink(ACCENT))
        .font_weight(FontWeight::SEMIBOLD)
        .text_sm()
        .child(initial.to_string())
}

fn settings_card(title: &'static str, icon: IconName) -> Div {
    div()
        .mt_3()
        .p_3()
        .rounded_xl()
        .border_1()
        .border_color(palette::ink(LINE))
        .bg(palette::surface())
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .mb_2()
                .font_weight(FontWeight::SEMIBOLD)
                .child(
                    Icon::new(icon)
                        .size(px(17.))
                        .text_color(palette::ink(ACCENT)),
                )
                .child(palette::tr(title)),
        )
}

fn setting_row(label: &'static str) -> Div {
    div()
        .flex()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap_1()
        .py_1()
        .text_sm()
        .child(palette::tr(label))
}

fn options() -> Div {
    div()
        .flex()
        .flex_wrap()
        .gap_1()
        .p(px(3.))
        .rounded_lg()
        .bg(palette::ink(0xf1f4fa))
}

fn choice(label: &'static str, selected: bool) -> impl StatefulInteractiveElement + IntoElement {
    action(label, if selected { ACCENT } else { MUTED })
        .h(px(26.))
        .px_3()
        .when(selected, |d| {
            d.bg(palette::surface()).font_weight(FontWeight::SEMIBOLD)
        })
}

fn tool(
    name: &'static str,
    icon: IconName,
    active: bool,
) -> impl StatefulInteractiveElement + IntoElement {
    div()
        .id(name)
        .role(Role::Button)
        .test_support()
        .aria_label(name)
        .tooltip(move |w, cx| component::tooltip::Tooltip::new(name).build(w, cx))
        .flex()
        .items_center()
        .justify_center()
        .size(px(30.))
        .flex_shrink_0()
        .rounded_lg()
        .cursor_pointer()
        .text_color(palette::ink(if active { ACCENT } else { MUTED }))
        .when(active, |d| d.bg(palette::ink(TINT)))
        .hover(|s| s.bg(palette::ink(TINT)))
        .child(Icon::new(icon).size(px(17.)))
}

impl Workspace {
    pub(super) fn run_browser(&mut self, action: Op, w: &mut Window, cx: &mut Context<Self>) {
        if let Err(e) = self.browser_command(action, w, cx) {
            self.browser.status = e.to_string();
            cx.notify();
        }
    }
    fn tab_bar(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let b = &self.browser;
        let vertical = b.prefs.vertical;
        let tabs = b.tabs.iter().enumerate().map(|(i, tab)| {
            let active = b.active == i;
            let id = tab.id;
            let title = tab.title.clone();
            div()
                .id(("tab", tab.id))
                .flex()
                .items_center()
                .h(px(if b.prefs.compact { 30. } else { 36. }))
                .gap_1()
                .pl_2()
                .child(Icon::new(IconName::Globe).size(px(14.)))
                .flex_shrink_0()
                .rounded_lg()
                .when(active, |d| {
                    d.bg(palette::surface())
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(palette::ink(ACCENT))
                })
                .when(!active, |d| d.hover(|s| s.bg(palette::ink(0xe8edf5))))
                .child(
                    div()
                        .id("select")
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_sm()
                        .cursor_pointer()
                        .tooltip(move |w, cx| {
                            component::tooltip::Tooltip::new(title.clone()).build(w, cx)
                        })
                        .child(if tab.loading {
                            format!("… {}", tab.title)
                        } else {
                            tab.title.clone()
                        })
                        .on_click(cx.listener(move |this, _, w, cx| {
                            this.run_browser(Op::Select { id }, w, cx)
                        })),
                )
                .child(tool("关闭标签", IconName::Close, false).on_click(
                    cx.listener(move |this, _, w, cx| this.run_browser(Op::Close { id }, w, cx)),
                ))
                .w(px(if b.prefs.compact { 124. } else { 166. }))
        });
        div()
            .flex()
            .flex_shrink_0()
            .gap_1()
            .bg(palette::ink(0xedf1f8))
            .p_1()
            .when(vertical, |d| d.flex_col().h_full())
            .when(!vertical, |d| d.items_center().w_full())
            .child(
                tool("新建标签", IconName::Plus, false)
                    .on_click(cx.listener(|this, _, w, cx| this.run_browser(Op::NewTab {}, w, cx))),
            )
            .child(
                div()
                    .id("tabs")
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .gap_1()
                    .when(vertical, |d| d.flex_col().overflow_y_scroll())
                    .when(!vertical, |d| d.overflow_x_scroll())
                    .children(tabs),
            )
    }

    fn toolbar(&self, menu: MenuBounds, cx: &mut Context<Self>) -> Div {
        let b = &self.browser;
        let starred = b.prefs.bookmarks.iter().any(|l| l.url == b.tab().url);
        let mut bar = div()
            .flex()
            .flex_shrink_0()
            .w_full()
            .items_center()
            .gap_1()
            .px_2()
            .bg(palette::surface())
            .py(px(if b.prefs.compact { 3. } else { 8. }));
        for (name, icon, op) in [
            ("后退", IconName::ArrowLeft, Op::Back {}),
            ("前进", IconName::ArrowRight, Op::Forward {}),
            ("刷新", IconName::RefreshCw, Op::Reload {}),
        ] {
            bar =
                bar.child(tool(name, icon, false).on_click(
                    cx.listener(move |this, _, w, cx| this.run_browser(op.clone(), w, cx)),
                ));
        }
        bar.child(
            action("主页", MUTED).on_click(cx.listener(|this, _, w, cx| {
                this.run_browser(Op::Home {}, w, cx);
            })),
        )
        .child(
            div()
                .id("address-wrap")
                .relative()
                .flex_1()
                .min_w_0()
                .capture_key_down(
                    cx.listener(|this, e: &KeyDownEvent, w, cx| this.address_key(e, w, cx)),
                )
                .child(
                    Input::new(&b.address)
                        .id("address")
                        .prefix(Icon::new(IconName::Search).size(px(15.)))
                        .aria_label(palette::tr("地址栏"))
                        .cleanable(true),
                )
                .when(b.panel == Panel::None && b.visits.suggesting, |d| {
                    d.when_some(self.address_suggestions(cx), |d, panel| {
                        d.child(deferred(
                            // on_prepaint measures the padding box, inside the one-pixel border.
                            panel.on_prepaint(move |bounds, _, _| {
                                menu.set(Some(bounds.dilate(px(1.))))
                            }),
                        ))
                    })
                }),
        )
        .child(
            tool("访问", IconName::ChevronRight, false)
                .on_click(cx.listener(|this, _, w, cx| this.browser.go(w, cx))),
        )
        .child(
            tool(
                "收藏",
                if starred {
                    IconName::StarFill
                } else {
                    IconName::Star
                },
                starred,
            )
            .on_click(cx.listener(|this, _, w, cx| this.run_browser(Op::ToggleBookmark {}, w, cx))),
        )
        .child(
            action(
                "页面 AI",
                if b.panel == Panel::Assistant {
                    ACCENT
                } else {
                    MUTED
                },
            )
            .on_click(cx.listener(|this, _, _, cx| {
                let b = &mut this.browser;
                if b.panel == Panel::Assistant {
                    b.panel = Panel::None;
                    b.invalidate();
                } else {
                    b.capture();
                }
                cx.notify();
            })),
        )
        .child(
            action(
                "历史",
                if b.panel == Panel::History {
                    ACCENT
                } else {
                    MUTED
                },
            )
            .on_click(cx.listener(|this, _, w, cx| this.run_browser(Op::History {}, w, cx))),
        )
        .child(
            tool("定制浏览器", IconName::Settings, b.panel == Panel::Settings)
                .on_click(cx.listener(|this, _, w, cx| this.run_browser(Op::Settings {}, w, cx))),
        )
    }

    fn bookmarks(&self, manage: bool, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let entries =
            self.browser
                .prefs
                .bookmarks
                .iter()
                .enumerate()
                .filter(|(_, l)| {
                    manage
                        || self
                            .browser
                            .active_folder
                            .as_ref()
                            .is_none_or(|f| *f == l.folder)
                })
                .map(|(i, link)| {
                    let target = link.url.clone();
                    let rename = link.url.clone();
                    let url = link.url.clone();
                    div()
                        .id(("bookmark", i))
                        .flex()
                        .when(manage, |d| d.flex_wrap())
                        .items_center()
                        .gap_1()
                        .flex_shrink_0()
                        .child(
                            div()
                                .id("open")
                                .flex()
                                .cursor_pointer()
                                .text_sm()
                                .gap_1()
                                .items_center()
                                .max_w(px(if manage { 280. } else { 146. }))
                                .rounded_md()
                                .p_1()
                                .hover(|s| s.bg(palette::ink(TINT)))
                                .child(
                                    Icon::new(IconName::Globe)
                                        .size(px(14.))
                                        .text_color(palette::ink(MUTED)),
                                )
                                .child(div().truncate().child(
                                    if manage && !link.folder.is_empty() {
                                        format!("[{}] {}", link.folder, link.label)
                                    } else {
                                        link.label.clone()
                                    },
                                ))
                                .on_click(cx.listener(move |this, _, w, cx| {
                                    this.browser.open(url.clone(), w, cx)
                                })),
                        )
                        .when(manage, |d| {
                            d.child(action("移入", ACCENT).on_click(cx.listener(
                                move |this, _, w, cx| {
                                    let folder = this.browser.folder.read(cx).value().to_string();
                                    this.run_browser(
                                        Op::MoveBookmark {
                                            url: target.clone(),
                                            folder,
                                        },
                                        w,
                                        cx,
                                    )
                                },
                            )))
                            .child(action("改名", ACCENT).on_click(cx.listener(
                                move |this, _, w, cx| {
                                    let title =
                                        this.browser.bookmark_title.read(cx).value().to_string();
                                    this.run_browser(
                                        Op::RenameBookmark {
                                            url: rename.clone(),
                                            title,
                                        },
                                        w,
                                        cx,
                                    )
                                },
                            )))
                            .child(action("置顶", ACCENT).on_click(cx.listener(
                                move |this, _, _, cx| {
                                    let links = &mut this.browser.prefs.bookmarks;
                                    let top = links.remove(i);
                                    links.insert(0, top);
                                    this.save_browser(cx);
                                },
                            )))
                            .child(action("移除", MUTED).on_click(cx.listener(
                                move |this, _, _, cx| {
                                    this.browser.active_folder = None;
                                    this.browser.prefs.bookmarks.remove(i);
                                    this.save_browser(cx);
                                },
                            )))
                        })
                });
        div()
            .id(if manage { "manage" } else { "bookmarks" })
            .flex()
            .gap_2()
            .px_2()
            .flex_shrink_0()
            .when(manage, |d| d.flex_col())
            .when(!manage && self.browser.prefs.sidebar_bookmarks, |d| {
                d.flex_col()
                    .w(px(142.))
                    .h_full()
                    .overflow_y_scroll()
                    .py_2()
                    .border_r_1()
                    .border_color(palette::ink(LINE))
            })
            .when(!manage && !self.browser.prefs.sidebar_bookmarks, |d| {
                d.w_full()
                    .h(px(35.))
                    .items_center()
                    .overflow_x_scroll()
                    .border_b_1()
                    .border_color(palette::ink(LINE))
            })
            .when(!manage, |d| {
                let folders = self
                    .browser
                    .prefs
                    .bookmarks
                    .iter()
                    .filter(|l| !l.folder.is_empty())
                    .map(|l| l.folder.clone())
                    .chain(self.browser.prefs.folders.iter().cloned())
                    .collect::<std::collections::BTreeSet<_>>();
                d.children(folders.into_iter().enumerate().map(|(i, name)| {
                    let active = self.browser.active_folder.as_ref() == Some(&name);
                    div()
                        .id(("folder", i))
                        .text_xs()
                        .rounded_md()
                        .px_2()
                        .py_1()
                        .flex_shrink_0()
                        .cursor_pointer()
                        .bg(palette::ink(if active { ACCENT } else { TINT }))
                        .text_color(palette::ink(if active { 0xffffff } else { ACCENT }))
                        .child(format!("▸ {name}"))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.browser.active_folder = (!active).then(|| name.clone());
                            cx.notify()
                        }))
                }))
            })
            .children(entries)
    }

    fn settings(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let b = &self.browser;
        let p = &b.prefs;
        let frame = div()
            .id("settings")
            .bg(palette::ink(0xf6f8fc))
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .p_4();
        let panel = div().w_full().max_w(px(740.)).mx_auto().child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .font_weight(FontWeight::BOLD)
                        .text_xl()
                        .child(palette::tr("定制浏览器")),
                )
                .child(action("返回网页", ACCENT).on_click(
                    cx.listener(|this, _, w, cx| this.run_browser(Op::Settings {}, w, cx)),
                )),
        );
        let mut appearance = settings_card("外观与布局", IconName::Settings);
        for (key, label, values, current) in [
            (0usize, "标签栏位置", ["顶部", "左侧"], p.vertical),
            (1, "界面密度", ["标准", "紧凑"], p.compact),
            (2, "书签栏", ["显示", "隐藏"], p.hide_bookmarks),
        ] {
            appearance = appearance.child(setting_row(label).id(("pref", key)).child(
                options().children(values.into_iter().enumerate().map(|(i, value)| {
                    let enabled = i == 1;
                    choice(value, current == enabled).on_click(cx.listener(
                        move |this, _, w, cx| {
                            this.run_browser(
                                Op::Configure {
                                    vertical: (key == 0).then_some(enabled),
                                    compact: (key == 1).then_some(enabled),
                                    hide_bookmarks: (key == 2).then_some(enabled),
                                    engine: None,
                                    home: None,
                                },
                                w,
                                cx,
                            )
                        },
                    ))
                })),
            ));
        }
        let zoom = p.zoom.unwrap_or(100).clamp(50, 200);
        let appearance = appearance.child(
            setting_row("网页缩放").child(
                options()
                    .child(action("−", ACCENT).h(px(26.)).on_click(cx.listener(
                        move |this, _, w, cx| {
                            this.run_browser(
                                Op::Zoom {
                                    percent: zoom.saturating_sub(10).max(50),
                                },
                                w,
                                cx,
                            )
                        },
                    )))
                    .child(
                        div()
                            .w(px(54.))
                            .flex()
                            .justify_center()
                            .items_center()
                            .child(format!("{zoom}%")),
                    )
                    .child(action("+", ACCENT).h(px(26.)).on_click(cx.listener(
                        move |this, _, w, cx| {
                            this.run_browser(
                                Op::Zoom {
                                    percent: (zoom + 10).min(200),
                                },
                                w,
                                cx,
                            )
                        },
                    )))
                    .child(action("重置", MUTED).h(px(26.)).on_click(cx.listener(
                        |this, _, w, cx| this.run_browser(Op::Zoom { percent: 100 }, w, cx),
                    ))),
            ),
        );
        let home = settings_card("搜索与主页", IconName::Search)
            .child(setting_row("默认搜索引擎").child(options().children(
                ENGINES.iter().enumerate().map(|(i, &(label, _))| {
                    choice(label, i == p.engine % ENGINES.len()).on_click(cx.listener(
                        move |this, _, w, cx| {
                            this.run_browser(
                                Op::Configure {
                                    engine: Some(i),
                                    vertical: None,
                                    compact: None,
                                    hide_bookmarks: None,
                                    home: None,
                                },
                                w,
                                cx,
                            )
                        },
                    ))
                }),
            )))
            .child(
                div()
                    .mt_2()
                    .mb_1()
                    .text_sm()
                    .child(palette::tr("新标签页网址")),
            )
            .child(
                div()
                    .flex()
                    .gap_2()
                    .items_center()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(Input::new(&b.home).id("home-url").cleanable(true)),
                    )
                    .child(primary("保存主页").on_click(cx.listener(|this, _, w, cx| {
                        let home = Some(this.browser.home.read(cx).value().to_string());
                        this.browser.status = "主页已更新".into();
                        this.run_browser(
                            Op::Configure {
                                vertical: None,
                                compact: None,
                                hide_bookmarks: None,
                                engine: None,
                                home,
                            },
                            w,
                            cx,
                        );
                    }))),
            );
        let ai=settings_card("页面 AI", IconName::Globe)
            .child(
                div()
                    .text_xs()
                    .text_color(palette::ink(MUTED))
                    .mb_2()
                    .child(palette::tr(
                        "配置仅本次运行有效。使用兼容 OpenAI 的服务，每次应用时需重新输入密钥，留空将不发送密钥。",
                    )),
            )
            .child(
                Input::new(&b.base_url)
                    .id("model-server")
                    .aria_label(palette::tr("模型服务地址")),
            )
            .child(
                div()
                    .flex()
                    .gap_2()
                    .my_2()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(Input::new(&b.model).id("model-name")),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(Input::new(&b.key).id("model-key")),
                    ),
            )
            .child(
                div()
                    .flex()
                    .child(
                        primary("应用模型配置").on_click(cx.listener(|this, _, w, cx| {
                            let b = &mut this.browser;
                            let provider = assistant::Provider {
                                root: b.base_url.read(cx).value().trim().to_owned(),
                                model: b.model.read(cx).value().trim().to_owned(),
                                key: b.key.read(cx).value().trim().to_owned(),
                            };
                            b.status = match provider.endpoint() {
                                Err(e) => e.to_string(),
                                Ok(url) => {
                                    b.provider = provider;
                                    b.key.update(cx, |s, cx| s.set_value("", w, cx));
                                    format!("已应用模型服务 {}", url.origin().ascii_serialization())
                                }
                            };
                            cx.notify();
                        })),
                    ),
            )
            ;
        let bookmarks = settings_card("书签管理", IconName::Star)
            .when(p.bookmarks.is_empty(), |d| {
                d.child(
                    div()
                        .text_sm()
                        .text_color(palette::ink(MUTED))
                        .child(palette::tr("点击地址栏旁的星标，收藏当前网页。")),
                )
            })
            .child(setting_row("书签位置").mb_2().child(options().children(
                [("顶部书签栏", false), ("左侧书签栏", true)].map(|(label, sidebar)| {
                    choice(label, p.sidebar_bookmarks == sidebar).on_click(cx.listener(
                        move |this, _, w, cx| {
                            this.run_browser(Op::BookmarkPosition { sidebar }, w, cx)
                        },
                    ))
                }),
            )))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(Input::new(&b.folder).id("bookmark-folder").cleanable(true)),
                    )
                    .child(
                        action("创建文件夹", ACCENT).on_click(cx.listener(|this, _, w, cx| {
                            let name = this.browser.folder.read(cx).value().to_string();
                            this.run_browser(Op::CreateBookmarkFolder { name }, w, cx)
                        })),
                    ),
            )
            .when(!p.bookmarks.is_empty(), |d| {
                d.child(
                    div().mt_2().child(
                        Input::new(&b.bookmark_title)
                            .id("bookmark-title")
                            .cleanable(true),
                    ),
                )
            })
            .child(self.bookmarks(true, cx));
        frame.child(
            panel
                .child(appearance)
                .child(home)
                .child(bookmarks)
                .child(ai),
        )
    }

    fn assistant(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let b = &self.browser;
        let mut panel = div()
            .id("page-assistant")
            .bg(palette::ink(0xf6f8fc))
            .flex_shrink_0()
            .h_full()
            .w(px(300.))
            .overflow_y_scroll()
            .border_l_1()
            .border_color(palette::ink(LINE))
            .p_3()
            .text_sm()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(palette::tr("当前页面")),
                    )
                    .child(
                        action("重新读取", ACCENT).on_click(cx.listener(|this, _, _, cx| {
                            this.browser.capture();
                            cx.notify();
                        })),
                    ),
            );
        if let Some(page) = &b.snapshot {
            let origin = b
                .provider
                .endpoint()
                .map(|url| {
                    format!(
                        "点击后发送以上页面资料和问题至 {}",
                        url.origin().ascii_serialization()
                    )
                })
                .unwrap_or_else(|_| "请先点击齿轮，在「页面 AI」里配置模型。".into());
            let revision = b.epoch;
            panel = panel
                .child(
                    div()
                        .mt_2()
                        .p_2()
                        .rounded_lg()
                        .bg(palette::surface())
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(page.title.clone()),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(palette::ink(MUTED))
                        .child(format!(
                            "{} 字 · {} 个链接",
                            page.text.chars().count(),
                            page.links.len()
                        )),
                )
                .child(
                    div()
                        .flex()
                        .child(action("复制网址", ACCENT).on_click(cx.listener(
                            |this, _, _, cx| {
                                cx.write_to_clipboard(ClipboardItem::new_string(
                                    this.browser.tab().url.clone(),
                                ));
                            },
                        )))
                        .child(action("复制正文和链接", ACCENT).on_click(cx.listener(
                            |this, _, _, cx| {
                                if let Some(s) = &this.browser.snapshot {
                                    cx.write_to_clipboard(ClipboardItem::new_string(s.display()));
                                }
                            },
                        ))),
                )
                .child(
                    div()
                        .id("preview")
                        .h(px(155.))
                        .overflow_y_scroll()
                        .p_2()
                        .bg(palette::ink(0xf5f7fc))
                        .text_xs()
                        .child(page.display()),
                )
                .child(
                    div()
                        .mt_2()
                        .flex()
                        .child(action("保存摘录到笔记", ACCENT).on_click(cx.listener(
                            move |this, _, w, cx| {
                                this.run_browser(Op::ClipNote { revision }, w, cx)
                            },
                        ))),
                )
                .child(div().my_2().child(Input::new(&b.prompt).id("task")))
                .child(
                    div()
                        .text_xs()
                        .text_color(palette::ink(MUTED))
                        .child(origin),
                )
                .child(
                    div()
                        .flex()
                        .my_2()
                        .child(primary("发送给 AI").on_click(cx.listener(|this, _, _, cx| {
                            this.browser.ask(cx);
                            cx.notify();
                        }))),
                );
            if let Some(plan) = &b.plan {
                let detail = match plan {
                    Plan::Up {} => "上翻一页".into(),
                    Plan::Down {} => "下翻一页".into(),
                    Plan::Open { index } => format!("打开链接\n{}", page.links[index - 1].url),
                    _ => String::new(),
                };
                panel = panel.child(detail).child(
                    div()
                        .flex()
                        .gap_1()
                        .child(primary("确认执行").on_click(cx.listener(|this, _, w, cx| {
                            this.browser.execute(w, cx);
                            cx.notify();
                        })))
                        .child(
                            action("取消", MUTED).on_click(cx.listener(|this, _, _, cx| {
                                this.browser.plan = None;
                                cx.notify();
                            })),
                        ),
                );
            }
        }
        panel.child(b.status.clone())
    }

    fn surface(&self, menu: MenuBounds, cx: &mut Context<Self>) -> Div {
        let b = &self.browser;
        let area = div().flex_1().min_w_0().h_full();
        if let Some(view) = b.tab().view.clone() {
            let clip = b.tab().clip.clone();
            let rail = self.rail_bounds.clone();
            return area.child(
                canvas(
                    |_, _, _| (),
                    move |bounds, _, window, _| {
                        let scale = window.scale_factor();
                        let physical = |v: Pixels| (f32::from(v) * scale).round() as i32;
                        let rect = webview::Rect {
                            position: PhysicalPosition::new(
                                physical(bounds.origin.x),
                                physical(bounds.origin.y),
                            )
                            .into(),
                            size: PhysicalSize::new(
                                physical(bounds.size.width).max(1) as u32,
                                physical(bounds.size.height).max(1) as u32,
                            )
                            .into(),
                        };
                        let _ = view.set_bounds(rect);
                        clip.present(&view, bounds, rail.get().or(menu.get()), scale);
                    },
                )
                .size_full(),
            );
        }
        area.child(self.start_page(cx))
    }

    pub(super) fn search_start_page(
        &mut self,
        address: String,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.run_browser(Op::Open { address }, w, cx);
        if self.browser.tab().view.is_some() {
            self.browser
                .start_search
                .update(cx, |s, cx| s.set_value("", w, cx));
        }
    }

    fn start_page(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let b = &self.browser;
        let links = &b.prefs.bookmarks;
        let engine = ENGINES[b.prefs.engine % ENGINES.len()].0;
        let shortcuts = links.iter().enumerate().map(|(i, l)| {
            let address = l.url.clone();
            let host = Url::parse(&address)
                .ok()
                .and_then(|u| u.host_str().map(str::to_owned))
                .unwrap_or_default();
            div()
                .id(("shortcut", i))
                .role(Role::Button)
                .aria_label(l.label.clone())
                .cursor_pointer()
                .flex()
                .items_center()
                .gap_2()
                .p_2()
                .rounded_lg()
                .bg(palette::surface())
                .border_1()
                .border_color(palette::ink(LINE))
                .w(px(202.))
                .max_w_full()
                .hover(|s| {
                    s.bg(palette::ink(TINT))
                        .border_color(palette::ink(0xd5dbff))
                })
                .child(site_mark(&host))
                .child(
                    div()
                        .min_w_0()
                        .flex_1()
                        .child(div().truncate().text_sm().child(l.label.clone()))
                        .child(
                            div()
                                .truncate()
                                .text_xs()
                                .text_color(palette::ink(MUTED))
                                .child(host),
                        ),
                )
                .on_click(cx.listener(move |this, _, w, cx| {
                    this.run_browser(
                        Op::Open {
                            address: address.clone(),
                        },
                        w,
                        cx,
                    )
                }))
        });
        div()
            .id("start-page")
            .size_full()
            .overflow_y_scroll()
            .bg(palette::ink(0xf6f8fc))
            .flex()
            .flex_col()
            .items_center()
            .px_5()
            .py_6()
            .child(
                div()
                    .flex_shrink_0()
                    .w_full()
                    .max_w(px(660.))
                    .flex()
                    .flex_col()
                    .gap_3()
                    .mt_2()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .overflow_hidden()
                            .bg(palette::ink(0xeaf0fc))
                            .rounded_xl()
                            .child(
                                div()
                                    .pl_4()
                                    .flex_shrink_0()
                                    .child(
                                        div()
                                            .text_xl()
                                            .font_weight(FontWeight::BOLD)
                                            .child(palette::tr("新标签页")),
                                    )
                                    .child(
                                        div()
                                            .mt_1()
                                            .text_xs()
                                            .text_color(palette::ink(MUTED))
                                            .child(
                                                chrono::Local::now()
                                                    .format("%-m月%-d日")
                                                    .to_string(),
                                            ),
                                    ),
                            )
                            .child(
                                img(self.harbor.clone())
                                    .min_w_0()
                                    .flex_1()
                                    .h(px(104.))
                                    .rounded_r_xl()
                                    .object_fit(ObjectFit::Cover),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .bg(palette::surface())
                            .border_1()
                            .border_color(palette::ink(LINE))
                            .rounded_xl()
                            .p_2()
                            .child(
                                div().flex_1().min_w_0().child(
                                    Input::new(&b.start_search)
                                        .id("start-search")
                                        .aria_label(palette::tr("新标签页搜索"))
                                        .prefix(Icon::new(IconName::Search).size(px(16.)))
                                        .cleanable(true),
                                ),
                            )
                            .child(primary("前往").on_click(cx.listener(|this, _, w, cx| {
                                let input = this.browser.start_search.read(cx).value().to_string();
                                this.search_start_page(input, w, cx);
                            }))),
                    )
                    .child(
                        div()
                            .flex()
                            .justify_between()
                            .items_center()
                            .text_xs()
                            .text_color(palette::ink(MUTED))
                            .child(format!("搜索引擎 · {engine}"))
                            .child(action("定制主页", ACCENT).on_click(cx.listener(
                                |this, _, w, cx| this.run_browser(Op::Settings {}, w, cx),
                            ))),
                    )
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(palette::tr("我的书签")),
                    )
                    .when(links.is_empty(), |d| {
                        d.child(
                            div()
                                .text_sm()
                                .text_color(palette::ink(MUTED))
                                .child(palette::tr("点击地址栏旁的星标，在这里快速打开常用网页。")),
                        )
                    })
                    .child(div().flex().flex_wrap().gap_2().children(shortcuts))
                    .when(!b.visits.rows.is_empty(), |d| {
                        d.child(self.recent_sites(cx))
                    }),
            )
    }

    pub(in crate::workspace) fn browser_panel(&self, cx: &mut Context<Self>) -> Div {
        let menu = MenuBounds::default();
        let b = &self.browser;
        let show_bookmarks = !b.prefs.hide_bookmarks
            && (!b.prefs.bookmarks.is_empty() || !b.prefs.folders.is_empty());
        div()
            .flex()
            .flex_1()
            .min_w_0()
            .h_full()
            .text_color(palette::ink(INK))
            .when(b.prefs.vertical, |d| d.child(self.tab_bar(cx)))
            .when(
                show_bookmarks && b.prefs.sidebar_bookmarks && b.panel == Panel::None,
                |d| d.child(self.bookmarks(false, cx)),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .when(!b.prefs.vertical, |d| d.child(self.tab_bar(cx)))
                    .child(self.toolbar(menu.clone(), cx))
                    .child(
                        div()
                            .h(px(2.))
                            .flex_shrink_0()
                            .w_full()
                            .bg(palette::ink(LINE))
                            .when(b.tab().loading, |d| {
                                d.child(
                                    component::progress::Progress::new("page-loading")
                                        .loading(true)
                                        .h(px(2.))
                                        .color(palette::ink(ACCENT))
                                        .accessibility_label(palette::tr("正在加载网页…")),
                                )
                            }),
                    )
                    .when(
                        show_bookmarks && !b.prefs.sidebar_bookmarks && b.panel == Panel::None,
                        |d| d.child(self.bookmarks(false, cx)),
                    )
                    .when(b.panel != Panel::Assistant && !b.status.is_empty(), |d| {
                        d.child(
                            div()
                                .p_2()
                                .text_sm()
                                .text_color(palette::ink(MUTED))
                                .child(b.status.clone()),
                        )
                    })
                    .when(b.panel == Panel::Settings, |d| d.child(self.settings(cx)))
                    .when(b.panel == Panel::History, |d| {
                        d.child(self.history_panel(cx))
                    })
                    .when(!matches!(b.panel, Panel::Settings | Panel::History), |d| {
                        d.child(
                            div()
                                .flex()
                                .flex_1()
                                .min_h_0()
                                .child(self.surface(menu, cx))
                                .when(b.panel == Panel::Assistant, |d| d.child(self.assistant(cx))),
                        )
                    }),
            )
    }
}
