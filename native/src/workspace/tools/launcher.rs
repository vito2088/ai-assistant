use super::*;
use assistant_protocol::SystemAppAction;

fn colors(route: &str) -> (u32, u32) {
    match route {
        "tools/screenshot" => (0xe7f1ff, 0x2864ba),
        "tools/recording" => (0xffe9ee, 0xcb3759),
        "calculator" => (0xedeeff, 0x5e56ac),
        "reminders" => (0xfff2d4, 0xa46309),
        "tools/colorPicker" => (0xf4e8ff, 0x8945b2),
        "tools/drawing" => (0xdff6f2, 0x127c72),
        "tools/diskCleanup" => (0xffece1, 0xad532a),
        "tools/largeFiles" => (0xe6f2ff, 0x306fa7),
        _ => (0xe9eef3, 0x506985),
    }
}

impl Workspace {
    pub(super) fn apps_header(&self, system: bool, cx: &mut Context<Self>) -> Div {
        let mut header = div()
            .flex()
            .items_center()
            .flex_wrap()
            .gap_2()
            .py_2()
            .border_b_1()
            .border_color(palette::ink(LINE));
        if self.layout.feature("systemApps") {
            header = header.child(
                div()
                    .flex()
                    .items_center()
                    .p_1()
                    .gap_1()
                    .rounded_lg()
                    .bg(palette::ink(0xf1f5fd))
                    .children(
                        [(false, "内置应用"), (true, "系统应用")].map(|(target, label)| {
                            let selected = target == system;
                            div()
                                .id(if target {
                                    "tools/system"
                                } else {
                                    "返回内置应用"
                                })
                                .role(Role::Button)
                                .test_support()
                                .aria_label(palette::tr(label))
                                .px_3()
                                .h(px(32.))
                                .flex()
                                .items_center()
                                .text_sm()
                                .rounded_md()
                                .text_color(palette::ink(if selected { ACCENT } else { MUTED }))
                                .when(selected, |d| {
                                    d.bg(palette::surface()).font_weight(FontWeight::SEMIBOLD)
                                })
                                .when(!selected, |d| {
                                    d.cursor_pointer()
                                        .hover(|s| s.text_color(palette::ink(ACCENT)))
                                        .on_click(cx.listener(move |this, _, w, cx| {
                                            let command = if target {
                                                Command::SystemAppsList { refresh: false }
                                            } else {
                                                Command::SystemAppsAction {
                                                    action: SystemAppAction::Back,
                                                    id: None,
                                                }
                                            };
                                            this.invoke(command, w, cx);
                                        }))
                                })
                                .child(palette::tr(label))
                        }),
                    ),
            );
            if !system {
                header = header.child(action("自定义启动", MUTED).on_click(cx.listener(
                    |this, _, _, cx| {
                        if let Err(e) = this.show_shortcuts(cx) {
                            this.error = Some(e.to_string());
                            cx.notify();
                        }
                    },
                )));
            }
        }
        header.child(div().flex_1()).child(
            div()
                .min_w(px(150.))
                .max_w(px(340.))
                .w(relative(0.37))
                .child(
                    Input::new(&self.search)
                        .id(if system {
                            "system-app-search"
                        } else {
                            "tools-search"
                        })
                        .aria_label(palette::tr("搜索应用"))
                        .cleanable(true)
                        .prefix(Icon::new(Glyph::Search).size(px(15.))),
                ),
        )
    }

    fn launch_tool(&mut self, route: &str, w: &mut Window, cx: &mut Context<Self>) {
        match route {
            "calculator" => self.invoke(
                Command::Navigate {
                    page: Page::Calculator,
                },
                w,
                cx,
            ),
            "reminders" => self.invoke(
                Command::Navigate {
                    page: Page::Reminders,
                },
                w,
                cx,
            ),
            "tools/largeFiles" => self.choose_scan(w, cx),
            "tools/diskCleanup" => self.invoke(Command::OpenDiskCleanup {}, w, cx),
            "tools/drawing" => self.drawing(w, cx),
            "tools/system" => self.invoke(Command::SystemAppsList { refresh: false }, w, cx),
            #[cfg(windows)]
            "tools/screenshot" | "tools/recording" => self.invoke(
                Command::CapturePanel {
                    panel: if route == "tools/recording" {
                        assistant_protocol::CapturePanel::Recording
                    } else {
                        assistant_protocol::CapturePanel::Screenshot
                    },
                },
                w,
                cx,
            ),
            _ => self.system_tool(route, cx),
        }
    }

    pub(in crate::workspace) fn tool_home(&self, width: Pixels, cx: &mut Context<Self>) -> Div {
        #[cfg(windows)]
        if self.utility.cleanup.open && self.layout.feature("diskCleanup") {
            return self.cleanup_panel(cx);
        }
        if self.system_apps_visible() {
            return self.system_apps_panel(cx);
        }
        if let Some(panel) = self.shortcuts_panel(cx) {
            return panel;
        }
        #[cfg(windows)]
        if let Some(panel) = self
            .capture_drafts_panel(cx)
            .or_else(|| self.capture_setup(cx))
        {
            return panel;
        }
        let mut tools = self.filtered_tools(cx);
        // The system section already has a dedicated switch. Keep it as a search result.
        if self.search.read(cx).value().trim().is_empty() {
            tools.retain(|t| t.2 != "tools/system");
        }
        let available = f32::from(width) - if self.collapsed { 56. } else { self.rail } - 40.;
        let compact = available < 670.;
        let cols = if available < 390. {
            1
        } else if compact {
            2
        } else {
            ((available + 15.) / 237.).floor().max(3.) as usize
        };
        let mut list = div()
            .id("tools-list")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll();
        if self.search.read(cx).value().trim().is_empty() {
            let mut links = div().flex().gap_2().flex_wrap().pb_4();
            for (page, label, group) in [
                (Page::Terminal, "终端", "terminal"),
                (Page::Editor, "代码编辑器", "editor"),
                (Page::Ai, "AI 协作", "ai"),
                (Page::Browser, "浏览器", "browser"),
            ] {
                if self.layout.available(page) {
                    let pinned = self.layout.pinned(group);
                    links = links.child(
                        div()
                            .flex()
                            .items_center()
                            .rounded_lg()
                            .border_1()
                            .border_color(palette::ink(LINE))
                            .child(action(label, ACCENT).on_click(cx.listener(
                                move |this, _, w, cx| {
                                    this.invoke(Command::Navigate { page }, w, cx)
                                },
                            )))
                            .child(
                                div()
                                    .id(("pin-app", page as usize))
                                    .border_l_1()
                                    .border_color(palette::ink(LINE))
                                    .hover(|s| s.bg(palette::ink(TINT)))
                                    .px_2()
                                    .py_1()
                                    .text_xs()
                                    .text_color(palette::ink(MUTED))
                                    .cursor_pointer()
                                    .child(if pinned { "取消固定" } else { "固定" })
                                    .on_click(cx.listener(move |this, _, w, cx| {
                                        this.invoke(
                                            Command::PinApplication {
                                                group: group.into(),
                                                pinned: !pinned,
                                            },
                                            w,
                                            cx,
                                        )
                                    })),
                            ),
                    );
                }
            }
            list = list.child(links);
        }
        for row in tools.chunks(cols) {
            let mut line = div()
                .flex()
                .gap(px(if compact { 10. } else { 15. }))
                .pb(px(if compact { 10. } else { 15. }));
            for &(name, glyph, route) in row {
                let (tint, accent) = colors(route);
                let icon = if compact { 34. } else { 42. };
                let badge = div()
                    .flex_shrink_0()
                    .size(px(icon))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(11.))
                    .bg(gpui::rgb(tint))
                    .child(
                        Icon::new(glyph)
                            .size(px(icon * 0.55))
                            .text_color(gpui::rgb(accent)),
                    );
                line = line.child(
                    div()
                        .id(if route == "tools/system" {
                            "system-search-result"
                        } else {
                            route
                        })
                        .role(Role::Button)
                        .test_support()
                        .aria_label(palette::tr(name))
                        .flex_1()
                        .min_w_0()
                        .h(px(if compact { 68. } else { 88. }))
                        .flex()
                        .items_center()
                        .gap(px(if compact { 9. } else { 14. }))
                        .px(px(if compact { 10. } else { 16. }))
                        .rounded(px(14.))
                        .border_1()
                        .border_color(palette::ink(LINE))
                        .bg(palette::surface())
                        .cursor_pointer()
                        .hover(|s| {
                            s.bg(palette::ink(0xf5f7ff))
                                .border_color(palette::ink(ACCENT))
                        })
                        .child(badge)
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_size(px(if compact { 14. } else { 15. }))
                                .font_weight(FontWeight::SEMIBOLD)
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child(palette::tr(name))
                                .when(!compact, |d| {
                                    d.child(
                                        div()
                                            .text_xs()
                                            .font_weight(FontWeight::NORMAL)
                                            .text_color(palette::ink(MUTED))
                                            .truncate()
                                            .child(palette::tr(match route {
                                                "tools/screenshot" => "区域截图与标注",
                                                "tools/recording" => "录制屏幕区域",
                                                "calculator" => "算式计算与历史记录",
                                                "reminders" => "倒计时与定时提醒",
                                                "tools/colorPicker" => "拾取屏幕颜色",
                                                "tools/drawing" => "自由绘制与导出",
                                                "tools/largeFiles" => "查找占用空间的文件",
                                                "tools/diskCleanup" => "查看容量与清理磁盘",
                                                "tools/system" => "Windows 应用设置",
                                                _ => "移动鼠标即可唤醒",
                                            })),
                                    )
                                }),
                        )
                        .child(
                            Icon::new(Glyph::ChevronRight)
                                .size(px(15.))
                                .text_color(palette::ink(MUTED)),
                        )
                        .on_click(
                            cx.listener(move |this, _, w, cx| this.launch_tool(route, w, cx)),
                        ),
                );
            }
            for _ in row.len()..cols {
                line = line.child(div().flex_1().min_w_0());
            }
            list = list.child(line);
        }
        let mut home = div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .gap_4()
            .child(self.apps_header(false, cx));
        if self.utility.power
            || self.utility.picking
            || (!self.utility.colors.is_empty() && self.layout.feature("colorPicker"))
        {
            home = home.child(self.utility_line(cx));
        }
        if tools.is_empty() {
            list = list.child(
                div()
                    .py_5()
                    .text_sm()
                    .text_color(palette::ink(MUTED))
                    .child(palette::tr("没有匹配的应用")),
            );
        }
        home.child(list)
    }
}
