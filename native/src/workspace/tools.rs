use super::*;
use crate::workspace::appearance as palette;
#[cfg(windows)]
mod cleanup;
mod launcher;
mod shortcuts;
mod system_apps;

#[derive(Default)]
pub(super) struct Utility {
    #[cfg(windows)]
    pub(super) cleanup: cleanup::Cleanup,
    pub(super) apps: system_apps::Apps,
    pub(super) shortcuts: Option<shortcuts::Shortcuts>,
    pub(super) picking: bool,
    pub(super) power: bool,
    colors: Vec<String>,
}

impl Utility {
    fn remember_color(&mut self, hex: String) {
        self.colors.retain(|previous| *previous != hex);
        self.colors.insert(0, hex);
        self.colors.truncate(8);
    }
    pub(super) fn color_state(&self) -> serde_json::Value {
        serde_json::json!({"active":self.picking,"count":self.colors.len()})
    }
}

#[cfg(test)]
mod regression_tests {
    use super::Utility;
    #[test]
    fn color_history_is_unique_and_limited() {
        let mut tools = Utility::default();
        for i in 0..10 {
            tools.remember_color(format!("#{i:06X}"));
        }
        tools.remember_color("#000005".into());
        assert_eq!(tools.colors.len(), 8);
        assert_eq!(tools.colors[0], "#000005");
        assert_eq!(tools.colors[1], "#000009");
        assert!(!tools.colors.contains(&"#000001".to_string()));
    }
}
pub(super) fn detail_bar() -> Div {
    div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap_2()
        .flex_shrink_0()
        .border_b_1()
        .border_color(palette::ink(LINE))
        .mb_2()
        .py_2()
        .text_sm()
}

impl Workspace {
    pub(super) fn app_heading(
        &self,
        icon: Glyph,
        name: &'static str,
        cx: &mut Context<Self>,
    ) -> Div {
        detail_bar()
            .child(
                action("返回应用列表", MUTED).on_click(cx.listener(|this, _, w, cx| {
                    this.invoke(Command::Navigate { page: Page::Tools }, w, cx)
                })),
            )
            .child(
                Icon::new(icon)
                    .size(px(18.))
                    .text_color(palette::ink(ACCENT)),
            )
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_base()
                    .child(palette::tr(name)),
            )
    }

    fn utility_line(&self, cx: &mut Context<Self>) -> Div {
        let mut line = detail_bar().px_3().rounded_lg().bg(palette::ink(TINT));
        if self.utility.power && self.layout.feature("screenOff") {
            line = line
                .child(palette::tr("关闭显示器？移动鼠标即可唤醒。"))
                .child(
                    action("取消", MUTED).on_click(cx.listener(|this, _, _, cx| {
                        this.utility.power = false;
                        cx.notify();
                    })),
                )
                .child(
                    action("确认灭屏", RED).on_click(cx.listener(|this, _, _, cx| {
                        this.utility.power = false;
                        cx.notify();
                        #[cfg(windows)]
                        {
                            use windows_sys::Win32::UI::WindowsAndMessaging::{
                                HWND_BROADCAST, PostMessageW, SC_MONITORPOWER, WM_SYSCOMMAND,
                            };
                            if unsafe {
                                PostMessageW(
                                    HWND_BROADCAST,
                                    WM_SYSCOMMAND,
                                    SC_MONITORPOWER as usize,
                                    2,
                                )
                            } == 0
                            {
                                this.error = Some("系统未接受灭屏请求".into());
                            }
                        }
                    })),
                );
        } else if self.utility.picking {
            line = line.child("左键取色并复制 · 滚轮缩放 · Esc 或右键取消");
        } else if self.layout.feature("colorPicker")
            && let Some(color) = self.utility.colors.first()
        {
            let value = u32::from_str_radix(&color[1..], 16).unwrap_or_default();
            line = line.flex_wrap().child(format!(
                "{color}   RGB({}, {}, {})",
                value >> 16,
                (value >> 8) & 255,
                value & 255
            ));
            for (i, hex) in self.utility.colors.iter().cloned().enumerate() {
                let title = hex.clone();
                line = line.child(
                    div()
                        .id(("picked-color", i))
                        .size(px(30.))
                        .rounded_md()
                        .border_1()
                        .border_color(palette::ink(LINE))
                        .cursor_pointer()
                        .bg(gpui::rgb(
                            u32::from_str_radix(&hex[1..], 16).unwrap_or_default(),
                        ))
                        .tooltip(move |w, cx| {
                            component::tooltip::Tooltip::new(title.clone()).build(w, cx)
                        })
                        .on_click(cx.listener(move |_, _, _, cx| {
                            cx.write_to_clipboard(ClipboardItem::new_string(hex.clone()))
                        })),
                );
            }
            let hex = color.clone();
            line = line.child(action("复制色值", ACCENT).on_click(cx.listener(
                move |_, _, _, cx| cx.write_to_clipboard(ClipboardItem::new_string(hex.clone())),
            )));
        }
        line
    }

    fn system_tool(&mut self, route: &str, cx: &mut Context<Self>) {
        let target = match route {
            "tools/screenshot" => "ms-screenclip:",
            "tools/recording" => "ms-gamebar:",
            "tools/colorPicker" => {
                #[cfg(windows)]
                {
                    if self.utility.picking
                        || self.capture.active.is_some()
                        || !self.layout.feature("colorPicker")
                    {
                        return;
                    }
                    self.utility.picking = true;
                    self.utility.power = false;
                    self.error = None;
                    let language = palette::state()["language"]
                        .as_str()
                        .unwrap_or("zh-CN")
                        .to_owned();
                    let (tx, rx) = async_channel::bounded(1);
                    let result = std::thread::Builder::new()
                        .name("color-picker".into())
                        .spawn(move || {
                            let _ = tx.send_blocking(crate::capture::pick_color(&language));
                        });
                    if let Err(err) = result {
                        self.utility.picking = false;
                        self.error = Some(err.to_string());
                    } else {
                        cx.spawn(async move |weak, cx| {
                            let result = rx
                                .recv()
                                .await
                                .unwrap_or_else(|_| Err("取色窗口已关闭".into()));
                            let _ = weak.update(cx, |this, cx| {
                                this.utility.picking = false;
                                match result {
                                    Ok(Some(color)) => this.utility.remember_color(color.hex),
                                    Ok(None) => {}
                                    Err(error) => this.error = Some(error),
                                }
                                cx.notify();
                            });
                        })
                        .detach();
                    }
                }
                #[cfg(not(windows))]
                {
                    self.error = Some("原生取色仅支持 Windows".into());
                }
                cx.notify();
                return;
            }
            "tools/diskCleanup" => "ms-settings:storagesense",
            "tools" => {
                self.utility.power = true;
                cx.notify();
                return;
            }
            _ => return,
        };
        cx.open_url(target);
    }
    pub(super) fn filtered_tools(&self, cx: &App) -> Vec<(&'static str, Glyph, &'static str)> {
        let query = self.search.read(cx).value().trim().to_lowercase();
        let feature = |route: &str| match route {
            "tools/screenshot" => "screenshot",
            "tools/recording" => "recording",
            "calculator" => "calculator",
            "reminders" => "reminder",
            "tools/colorPicker" => "colorPicker",
            "tools" => "screenOff",
            "tools/drawing" => "drawing",
            "tools/system" => "systemApps",
            _ => "diskCleanup",
        };
        let mut tools = [
            ("截图", Glyph::Camera, "tools/screenshot"),
            ("录屏", Glyph::Video, "tools/recording"),
            ("计算器", Glyph::Calculator, "calculator"),
            ("提醒", Glyph::AlarmClock, "reminders"),
            ("取色", Glyph::Pipette, "tools/colorPicker"),
            ("一键灭屏", Glyph::MonitorOff, "tools"),
            ("绘画", Glyph::Palette, "tools/drawing"),
            ("大文件清理", Glyph::HardDrive, "tools/largeFiles"),
            ("磁盘管理", Glyph::HardDrive, "tools/diskCleanup"),
            ("系统应用", Glyph::AppWindow, "tools/system"),
        ]
        .into_iter()
        .filter(|(name, _, route)| {
            self.layout.feature(feature(route))
                && (name.contains(&query)
                    || palette::tr(name).to_lowercase().contains(&query)
                    || route.to_lowercase().contains(&query))
        })
        .collect::<Vec<_>>();
        tools.sort_by_key(|(_, _, route)| self.layout.rank("tools", feature(route)));
        tools
    }

    fn press_key(&mut self, key: &str, w: &mut Window, cx: &mut Context<Self>) {
        let mut expression = self.expression.read(cx).value().to_string();
        self.error = None;
        if self.showing_result && (matches!(key, "." | "(") || key.parse::<u8>().is_ok()) {
            expression.clear();
        }
        match key {
            "Ans" => {
                self.invoke(Command::InsertLastResult {}, w, cx);
                return;
            }
            "=" => {
                self.invoke(Command::Calculate { expression }, w, cx);
                return;
            }
            "x²" | "√" | "1/x" | "|x|" => {
                let name = match key {
                    "x²" => "sq",
                    "√" => "sqrt",
                    "1/x" => "inv",
                    _ => "abs",
                };
                let expression = format!("{name}({expression})");
                self.invoke(Command::Calculate { expression }, w, cx);
                return;
            }
            "C" => expression.clear(),
            "xʸ" if self.showing_result && expression.starts_with('-') => {
                expression = format!("({expression})^");
            }
            "xʸ" => expression.push('^'),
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
            self.showing_result = false;
            self.expression
                .update(cx, |s, cx| s.set_value(expression, w, cx));
        }
        cx.notify();
    }

    pub(super) fn calculator(
        &self,
        narrow: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        use assistant_protocol::MemoryAction;
        let preview = self.calculator_preview(cx);
        let hint = if self.showing_result {
            self.history.first().map(|(expr, _)| format!("{expr} ="))
        } else {
            preview.as_ref().map(|v| format!("= {v}"))
        };
        let keys: [&[&str]; 7] = [
            &["x²", "√", "1/x", "|x|"],
            &["C", "(", ")", "⌫"],
            &["7", "8", "9", "÷"],
            &["4", "5", "6", "×"],
            &["1", "2", "3", "−"],
            &["±", "0", ".", "+"],
            &["%", "xʸ", "Ans", "="],
        ];
        div()
            .flex()
            .gap_3()
            .when(narrow, |d| d.flex_col())
            .flex_1()
            .min_h_0()
            .mx_2()
            .child(
                div()
                    .id("calculator-keys")
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .gap(px(3.))
                    .flex_1()
                    .min_w_0()
                    .overflow_y_scroll()
                    .child(
                        div().flex_shrink_0().child(
                            Input::new(&self.expression)
                                .id("formula")
                                .aria_label(palette::tr("算式"))
                                .cleanable(true),
                        ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_shrink_0()
                            .h(px(36.))
                            .px_2()
                            .rounded_md()
                            .bg(palette::ink(0xf5f7fc))
                            .items_center()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_sm()
                                    .truncate()
                                    .text_color(palette::ink(MUTED))
                                    .child(hint.unwrap_or_default()),
                            )
                            .when_some(preview, |d, value| {
                                d.child(action("复制结果", ACCENT).on_click(move |_, _, cx| {
                                    cx.write_to_clipboard(ClipboardItem::new_string(value.clone()));
                                }))
                            }),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_shrink_0()
                            .flex_wrap()
                            .items_center()
                            .children(
                                [
                                    ("MC", MemoryAction::Clear),
                                    ("MR", MemoryAction::Recall),
                                    ("MS", MemoryAction::Store),
                                    ("M+", MemoryAction::Add),
                                    ("M−", MemoryAction::Subtract),
                                ]
                                .map(|(label, action_kind)| {
                                    action(label, ACCENT).on_click(cx.listener(
                                        move |this, _, w, cx| {
                                            this.invoke(
                                                Command::CalculatorMemory {
                                                    action: action_kind,
                                                },
                                                w,
                                                cx,
                                            )
                                        },
                                    ))
                                }),
                            )
                            .when_some(self.calculator_memory.clone(), |d, value| {
                                d.child(
                                    div()
                                        .text_xs()
                                        .text_color(palette::ink(MUTED))
                                        .child(format!("M = {value}")),
                                )
                            }),
                    )
                    .children(keys.into_iter().map(|row| {
                        div()
                            .flex()
                            .flex_1()
                            .min_h(px(27.))
                            .max_h(px(58.))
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
                                    .h_full()
                                    .rounded_lg()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .bg(palette::ink(if operator { TINT } else { 0xf5f7fc }))
                                    .text_color(palette::ink(if key == "C" {
                                        RED
                                    } else if operator {
                                        ACCENT
                                    } else {
                                        INK
                                    }))
                                    .hover(move |s| {
                                        s.bg(palette::ink(if key == "=" {
                                            0x3746bd
                                        } else {
                                            0xd5ddff
                                        }))
                                    })
                                    .when(key == "=", |d| {
                                        d.bg(palette::ink(ACCENT))
                                            .text_color(palette::ink(0xffffff))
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
                    .when(narrow, |d| d.max_h(px(116.)).w_full())
                    .when(!narrow, |d| d.w(relative(0.29)).min_w(px(148.)))
                    .overflow_y_scroll()
                    .p_3()
                    .rounded_xl()
                    .border_1()
                    .border_color(palette::ink(LINE))
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(palette::tr("最近计算")),
                    )
                    .when(self.history.is_empty(), |d| {
                        d.child(
                            div()
                                .mt_3()
                                .text_xs()
                                .text_color(palette::ink(MUTED))
                                .child(palette::tr("保留本次运行的最近 8 次结果")),
                        )
                    })
                    .children(self.history.iter().enumerate().map(|(i, (expr, result))| {
                        div()
                            .id(("calculation", i))
                            .mt_2()
                            .rounded_lg()
                            .bg(palette::ink(0xf5f7fc))
                            .children([(true, expr.clone()), (false, format!("= {result}"))].map(
                                |(expression, label)| {
                                    div()
                                        .id(if expression {
                                            "formula-recall"
                                        } else {
                                            "result-recall"
                                        })
                                        .cursor_pointer()
                                        .px_2()
                                        .py_1()
                                        .rounded_md()
                                        .text_sm()
                                        .when(expression, |d| {
                                            d.text_xs().text_color(palette::ink(MUTED))
                                        })
                                        .truncate()
                                        .hover(|s| s.bg(palette::ink(TINT)))
                                        .child(label)
                                        .on_click(cx.listener(move |this, _, w, cx| {
                                            this.invoke(
                                                Command::RecallCalculation {
                                                    index: i,
                                                    expression,
                                                },
                                                w,
                                                cx,
                                            );
                                        }))
                                },
                            ))
                    })),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::{Store, Workspace};
    use gpui_kit::{AppContext, TestAppContext, px, size};
    #[gpui_kit::test]
    fn title_search_opens_pages_and_filters_apps(cx: &mut TestAppContext) {
        use gpui_kit::{base::Root, test::TestWindowExt};
        cx.update(gpui_kit::init);
        let handle = cx.open_window(size(px(1080.), px(700.)), |w, cx| {
            let view = cx.new(|cx| Workspace::new(Store::temporary().unwrap(), w, cx));
            Root::new(view, w, cx)
        });
        for (query, result) in [("计算器", "formula"), ("录", "tools-search")] {
            cx.update_window(handle.into(), |_, w, cx| {
                w.render_frame(cx);
                w.click("title-search", cx);
                w.input(query, cx);
                w.press("enter", cx);
            }).unwrap();
            cx.run_until_parked();
            cx.update_window(handle.into(), |_, w, cx| {
                w.render_frame(cx);
                let field = w.find(result);
                if result == "tools-search" {
                    assert_eq!(field.value(), Some(query));
                }
            }).unwrap();
        }
    }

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
            w.click("全部应用", cx);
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
            for key in ["√", "MS", "x²", "M+", "C", "MR"] {
                w.click(key, cx);
            }
            assert_eq!(w.find("formula").value(), Some("12"));
            for key in ["M−", "MR"] {
                w.click(key, cx);
            }
            assert_eq!(w.find("formula").value(), Some("0"));
            for key in ["C", "3", "×", "3", "=", "2"] {
                w.click(key, cx);
            }
            assert_eq!(w.find("formula").value(), Some("2"));
            for key in ["+", "Ans", "=", "×", "2", "="] {
                w.click(key, cx);
            }
            assert_eq!(w.find("formula").value(), Some("22"));
        })
        .unwrap();
    }
}
