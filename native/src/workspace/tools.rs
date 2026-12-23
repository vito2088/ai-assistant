use super::*;

impl Workspace {
    pub(super) fn filtered_tools(&self, cx: &App) -> Vec<(&'static str, Glyph, &'static str)> {
        let query = self.search.read(cx).value().trim().to_lowercase();
        [
            ("截图", Glyph::Camera, "tools/screenshot"),
            ("录屏", Glyph::Video, "tools/recording"),
            ("计算器", Glyph::Calculator, "calculator"),
            ("提醒", Glyph::AlarmClock, "tools/reminder"),
            ("取色", Glyph::Pipette, "tools/colorPicker"),
            ("一键灭屏", Glyph::MonitorOff, "tools"),
            ("绘画", Glyph::Palette, "tools/drawing"),
            ("磁盘管理", Glyph::HardDrive, "tools/diskCleanup"),
            ("系统应用", Glyph::AppWindow, "tools/system"),
        ]
        .into_iter()
        .filter(|(name, _, route)| name.contains(&query) || route.to_lowercase().contains(&query))
        .collect()
    }

    pub(super) fn tool_home(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let tools = self.filtered_tools(cx);
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .pt_2()
                    .child(
                        div()
                            .text_color(rgb(MUTED))
                            .text_sm()
                            .child(format!("共 {} 个入口", tools.len())),
                    )
                    .child(
                        div().w(px(220.)).child(
                            Input::new(&self.search)
                                .id("tools-search")
                                .aria_label("搜索应用")
                                .cleanable(true)
                                .prefix(Icon::new(Glyph::Search).size(px(15.))),
                        ),
                    ),
            )
            .when(tools.is_empty(), |d| {
                d.child(
                    div()
                        .pt_5()
                        .text_color(rgb(MUTED))
                        .text_sm()
                        .child("没有匹配的应用"),
                )
            })
            .child(
                div()
                    .id("tools-list")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .pt_3()
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_3()
                            .children(tools.into_iter().map(|(name, glyph, route)| {
                                let local = route == "calculator";
                                div()
                                    .id(route)
                                    .role(Role::Button)
                                    .aria_label(name)
                                    .w(px(152.))
                                    .h(px(108.))
                                    .cursor_pointer()
                                    .flex()
                                    .flex_col()
                                    .gap_1()
                                    .items_center()
                                    .justify_center()
                                    .rounded_xl()
                                    .border_1()
                                    .border_color(rgb(LINE))
                                    .hover(|s| s.border_color(rgb(0xb9c3ff)).bg(rgb(0xf5f7ff)))
                                    .child(Icon::new(glyph).size(px(23.)).text_color(rgb(ACCENT)))
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child(name),
                                    )
                                    .child(div().text_xs().text_color(rgb(MUTED)).child(if local {
                                        "原生"
                                    } else if route == "tools" {
                                        "在旧版应用中选择"
                                    } else {
                                        "旧版打开 ↗"
                                    }))
                                    .on_click(cx.listener(move |this, _, w, cx| {
                                        if local {
                                            this.invoke(
                                                Command::Navigate {
                                                    page: Page::Calculator,
                                                },
                                                w,
                                                cx,
                                            );
                                        } else {
                                            this.open_classic(route, cx)
                                        }
                                    }))
                            })),
                    ),
            )
    }

    fn press_key(&mut self, key: &str, w: &mut Window, cx: &mut Context<Self>) {
        let mut expression = self.expression.read(cx).value().to_string();
        self.error = None;
        match key {
            "=" => {
                self.invoke(Command::Calculate { expression }, w, cx);
                return;
            }
            "C" => expression.clear(),
            "⌫" => {
                expression.pop();
            }
            "±" if expression.is_empty() => expression.push('-'),
            "±" => {
                expression = if let Some(inner) = expression
                    .strip_prefix("-(")
                    .and_then(|s| s.strip_suffix(')'))
                    .filter(|s| {
                        let mut level = 0;
                        s.chars().all(|c| {
                            if c == '(' {
                                level += 1;
                            } else if c == ')' {
                                level -= 1;
                            }
                            level >= 0
                        }) && level == 0
                    }) {
                    inner.into()
                } else {
                    format!("-({expression})")
                }
            }
            _ => expression.push_str(key),
        }
        if expression.chars().count() > 256 && !matches!(key, "C" | "⌫") {
            self.error = Some("算式过长".into());
        } else {
            self.expression
                .update(cx, |s, cx| s.set_value(expression, w, cx));
        }
        cx.notify();
    }

    pub(super) fn calculator(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let keys: [&[&str]; 6] = [
            &["C", "(", ")", "⌫"],
            &["7", "8", "9", "÷"],
            &["4", "5", "6", "×"],
            &["1", "2", "3", "−"],
            &["±", "0", ".", "+"],
            &["%", "="],
        ];
        div()
            .flex()
            .gap_4()
            .flex_1()
            .min_h_0()
            .pt_2()
            .child(
                div()
                    .id("calculator-keys")
                    .flex()
                    .flex_col()
                    .gap_2()
                    .flex_1()
                    .min_w_0()
                    .overflow_y_scroll()
                    .child(
                        div().flex_shrink_0().child(
                            Input::new(&self.expression)
                                .id("formula")
                                .aria_label("算式")
                                .cleanable(true),
                        ),
                    )
                    .children(keys.into_iter().map(|row| {
                        div()
                            .flex()
                            .flex_shrink_0()
                            .gap_2()
                            .children(row.iter().map(|&key| {
                                let operator = !matches!(
                                    key,
                                    "0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "."
                                );
                                div()
                                    .id(key)
                                    .role(Role::Button)
                                    .test_support()
                                    .aria_label(key)
                                    .cursor_pointer()
                                    .flex_1()
                                    .h(px(42.))
                                    .rounded_lg()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .bg(rgb(if operator { TINT } else { 0xf5f7fc }))
                                    .text_color(rgb(if operator { ACCENT } else { INK }))
                                    .hover(move |s| {
                                        s.bg(rgb(if key == "=" { 0x3746bd } else { 0xd5ddff }))
                                    })
                                    .when(key == "=", |d| {
                                        d.bg(rgb(ACCENT)).text_color(rgb(0xffffff))
                                    })
                                    .child(key)
                                    .on_click(
                                        cx.listener(move |this, _, w, cx| {
                                            this.press_key(key, w, cx)
                                        }),
                                    )
                            }))
                    })),
            )
            .child(
                div()
                    .id("history")
                    .w(px(208.))
                    .overflow_y_scroll()
                    .border_l_1()
                    .border_color(rgb(LINE))
                    .pl_4()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("最近计算"),
                    )
                    .when(self.history.is_empty(), |d| {
                        d.child(
                            div()
                                .mt_3()
                                .text_xs()
                                .text_color(rgb(MUTED))
                                .child("保留本次运行的最近 8 次结果"),
                        )
                    })
                    .children(self.history.iter().enumerate().map(|(i, (expr, result))| {
                        let value = result.clone();
                        div()
                            .id(("calculation", i))
                            .cursor_pointer()
                            .mt_2()
                            .p_2()
                            .rounded_lg()
                            .hover(|s| s.bg(rgb(TINT)))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(MUTED))
                                    .truncate()
                                    .child(expr.clone()),
                            )
                            .child(div().text_sm().truncate().child(format!("= {value}")))
                            .on_click(cx.listener(move |this, _, w, cx| {
                                this.expression
                                    .update(cx, |s, cx| s.set_value(value.clone(), w, cx));
                                this.error = None;
                                cx.notify();
                            }))
                    })),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::{Store, Workspace};
    use gpui_kit::{AppContext, TestAppContext, px, size};
    #[gpui_kit::test]
    fn keypad_and_enter(cx: &mut TestAppContext) {
        use gpui_kit::{base::Root, test::TestWindowExt};
        cx.update(gpui_kit::init);
        let handle = cx.open_window(size(px(760.), px(540.)), |w, cx| {
            let view = cx.new(|cx| Workspace::new(Store::temporary().unwrap(), w, cx));
            Root::new(view, w, cx)
        });
        cx.update_window(handle.into(), |_, w, cx| {
            w.render_frame(cx);
            w.click("应用", cx);
            w.click("计算器", cx);
            for key in ["2", "1", "⌫", "×", "(", "3", "+", "4", ")", "±", "="] {
                w.click(key, cx);
            }
            assert_eq!(w.find("formula").value(), Some("-14"));
            w.click("C", cx);
            w.click("formula", cx);
            w.input("1+2*4", cx);
            w.press("enter", cx);
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(handle.into(), |_, w, cx| {
            w.render_frame(cx);
            assert_eq!(w.find("formula").value(), Some("9"));
        })
        .unwrap();
    }
}
