use super::*;
use anyhow::{Result, ensure};

pub(super) fn selected_display(displays: &[capture::DisplayInfo], saved: usize) -> Option<usize> {
    if displays.iter().any(|d| d.id == saved) {
        Some(saved)
    } else if saved == 0 {
        displays.first().map(|d| d.id)
    } else if let [one] = displays {
        Some(one.id)
    } else {
        None
    }
}

impl Workspace {
    pub(in crate::workspace) fn set_capture_panel(
        &mut self,
        panel: CapturePanel,
        cx: &mut Context<Self>,
    ) -> Result<serde_json::Value> {
        ensure!(
            self.page == Page::Tools
                && !self.system_apps_visible()
                && !self.utility.cleanup.open
                && self.utility.shortcuts.is_none(),
            "请先返回内置应用"
        );
        ensure!(
            !self.capture.busy && self.capture.drafts.is_none() && !self.utility.picking,
            "请先退出当前工具"
        );
        let feature = match panel {
            CapturePanel::Screenshot => Some("screenshot"),
            CapturePanel::Recording => Some("recording"),
            CapturePanel::Home => None,
        };
        if let Some(feature) = feature {
            ensure!(self.layout.feature(feature), "该工具已停用");
        }
        self.capture.leave();
        self.utility.power = false;
        self.capture.panel = panel;
        if panel != CapturePanel::Home {
            self.capture.displays = capture::display_info();
            if let Some(id) = selected_display(&self.capture.displays, self.capture.prefs.display) {
                self.capture.prefs.display = id;
            }
        }
        self.error = None;
        cx.notify();
        Ok(self.capture.state(&self.browser.provider))
    }

    pub(in crate::workspace) fn capture_setup(&self, cx: &mut Context<Self>) -> Option<Div> {
        let record = match self.capture.panel {
            CapturePanel::Recording if self.layout.feature("recording") => true,
            CapturePanel::Screenshot if self.layout.feature("screenshot") => false,
            _ => return None,
        };
        let prefs = &self.capture.prefs;
        let idle = self.capture.active.is_none() && !self.utility.picking;
        let ready = self.capture.displays.iter().any(|d| d.id == prefs.display);
        let title = if record { "录屏" } else { "截图" };
        let start = if record {
            "选择录制区域"
        } else {
            "开始截图"
        };
        let panel = self.capture.panel;
        let hidden = if record {
            prefs.hide_recording
        } else {
            prefs.hide_screenshot
        };
        let mut body = div()
            .flex()
            .flex_col()
            .gap_3()
            .p_3()
            .rounded_xl()
            .border_1()
            .border_color(palette::ink(LINE))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(
                        Icon::new(if record { Glyph::Video } else { Glyph::Camera })
                            .size(px(24.))
                            .text_color(palette::ink(ACCENT)),
                    )
                    .child(
                        div()
                            .text_lg()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(palette::tr(title)),
                    )
                    .when(record, |d| {
                        d.child(
                            div()
                                .text_xs()
                                .rounded_md()
                                .px_2()
                                .py_1()
                                .bg(palette::ink(TINT))
                                .text_color(palette::ink(ACCENT))
                                .child(palette::tr("无声录制")),
                        )
                    }),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(palette::ink(MUTED))
                    .child(palette::tr(if record {
                        "选择区域 → 倒计时 → 录制 → 完成后保存"
                    } else {
                        "桌面框选 → 标注 → 完成后保存"
                    })),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(palette::tr("显示器")),
                    )
                    .child(
                        action("刷新", MUTED).on_click(cx.listener(move |this, _, w, cx| {
                            this.invoke(Command::CapturePanel { panel }, w, cx)
                        })),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .children(self.capture.displays.iter().map(|display| {
                        let id = display.id;
                        let label =
                            format!("{} · {} × {}", display.name, display.width, display.height);
                        option(
                            ("display", id),
                            label,
                            id == prefs.display,
                            Setting::Display(id),
                            idle,
                            cx,
                        )
                    })),
            )
            .when(!ready, |d| {
                d.child(
                    div()
                        .text_sm()
                        .text_color(palette::ink(RED))
                        .child("请连接显示器后刷新，或重新选择显示器"),
                )
            });
        if record {
            for (label, values, selected, delay) in [
                ("录屏倒计时", &[0, 3, 5, 10][..], prefs.delay, true),
                ("录屏帧率", &[15, 30, 60][..], prefs.fps, false),
            ] {
                body = body.child(
                    div()
                        .flex()
                        .items_center()
                        .flex_wrap()
                        .gap_2()
                        .child(
                            div()
                                .w(px(124.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_sm()
                                .child(palette::tr(label)),
                        )
                        .children(values.iter().map(|&v| {
                            let text = if delay {
                                if v == 0 {
                                    palette::tr("关闭").into()
                                } else {
                                    format!("{v} s")
                                }
                            } else {
                                format!("{v} FPS")
                            };
                            option(
                                (label, v as usize),
                                text,
                                v == selected,
                                if delay {
                                    Setting::Delay(v)
                                } else {
                                    Setting::Fps(v)
                                },
                                idle,
                                cx,
                            )
                        })),
                );
            }
            body = body.child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .flex_wrap()
                    .child(
                        div()
                            .w(px(124.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_sm()
                            .child(palette::tr("鼠标指针")),
                    )
                    .children([(true, "显示"), (false, "隐藏")].map(|(cursor, label)| {
                        option(
                            ("cursor", cursor as usize),
                            palette::tr(label).into(),
                            prefs.cursor == cursor,
                            Setting::Cursor(cursor),
                            idle,
                            cx,
                        )
                    })),
            );
        }
        body = body.child(
            div()
                .flex()
                .gap_2()
                .items_center()
                .flex_wrap()
                .child(
                    div()
                        .w(px(124.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_sm()
                        .child(palette::tr("小助手窗口")),
                )
                .children(
                    [(false, "保持显示"), (true, "捕获时隐藏")].map(|(hide, label)| {
                        option(
                            ("hide-helper", hide as usize),
                            palette::tr(label).into(),
                            hide == hidden,
                            Setting::Hide(hide),
                            idle,
                            cx,
                        )
                    }),
                ),
        );
        body = body.child(
            div()
                .flex()
                .gap_3()
                .p_3()
                .rounded_lg()
                .bg(palette::ink(0xf5f7fc))
                .border_1()
                .border_color(palette::ink(LINE))
                .flex_col()
                .child(self.capture_keys(record, cx))
                .child(self.capture_options(record, cx)),
        );
        Some(
            div()
                .flex_1()
                .min_h_0()
                .flex()
                .flex_col()
                .gap_1()
                .px_2()
                .child(
                    crate::workspace::tools::detail_bar()
                        .child(
                            Icon::new(Glyph::ChevronLeft)
                                .size(px(16.))
                                .text_color(palette::ink(ACCENT)),
                        )
                        .child(action("返回应用列表", ACCENT).on_click(cx.listener(
                            |this, _, w, cx| {
                                this.invoke(
                                    Command::CapturePanel {
                                        panel: CapturePanel::Home,
                                    },
                                    w,
                                    cx,
                                )
                            },
                        )))
                        .child(div().flex_1())
                        .when(idle && ready, |d| {
                            d.child(primary(start).on_click(cx.listener(move |this, _, _, cx| {
                                if this.capture.active.is_none() && this.capture.panel == panel {
                                    this.start_capture(record, cx);
                                }
                            })))
                        })
                        .when(!idle, |d| {
                            d.child(div().text_sm().child(palette::tr("正在捕获…")))
                        }),
                )
                .child(
                    div()
                        .id("capture-setup")
                        .flex_1()
                        .min_h_0()
                        .overflow_y_scroll()
                        .child(body),
                ),
        )
    }
}

#[derive(Clone, Copy)]
enum Setting {
    Display(usize),
    Delay(u32),
    Fps(u32),
    Cursor(bool),
    Hide(bool),
}
impl Setting {
    fn command(self) -> Command {
        let (display, delay, fps, cursor, hide_helper) = match self {
            Self::Display(v) => (Some(v), None, None, None, None),
            Self::Delay(v) => (None, Some(v), None, None, None),
            Self::Fps(v) => (None, None, Some(v), None, None),
            Self::Cursor(v) => (None, None, None, Some(v), None),
            Self::Hide(v) => (None, None, None, None, Some(v)),
        };
        Command::ConfigureCapture {
            display,
            delay,
            fps,
            cursor,
            hide_helper,
        }
    }
}
fn option(
    id: (&'static str, usize),
    label: String,
    selected: bool,
    setting: Setting,
    idle: bool,
    cx: &mut Context<Workspace>,
) -> impl IntoElement + use<> {
    div()
        .id(id)
        .role(Role::Button)
        .test_support()
        .aria_label(label.clone())
        .rounded_lg()
        .px_3()
        .py_2()
        .text_sm()
        .border_1()
        .border_color(palette::ink(if selected { ACCENT } else { LINE }))
        .text_color(palette::ink(if selected { ACCENT } else { INK }))
        .when(selected, |d| {
            d.bg(palette::ink(TINT)).font_weight(FontWeight::SEMIBOLD)
        })
        .when(idle && !selected, |d| {
            d.cursor_pointer()
                .hover(|s| s.bg(palette::ink(TINT)))
                .on_click(cx.listener(move |this, _, w, cx| {
                    this.invoke(setting.command(), w, cx);
                }))
        })
        .child(label)
}
#[cfg(test)]
mod tests {
    use super::{CapturePanel, Store, Workspace, capture, selected_display};
    use gpui_kit::{AppContext, px, size};
    use gpui_kit::{TestAppContext, base::Root, test::TestWindowExt};

    #[test]
    fn display_selection_handles_disconnected_screens() {
        let monitor = |id| capture::DisplayInfo {
            id,
            name: String::new(),
            width: 800,
            height: 600,
        };
        assert_eq!(selected_display(&[], 1), None);
        assert_eq!(selected_display(&[monitor(3), monitor(7)], 0), Some(3));
        assert_eq!(selected_display(&[monitor(0)], 1), Some(0));
        assert_eq!(selected_display(&[monitor(2), monitor(3)], 1), None);
        assert_eq!(selected_display(&[monitor(2), monitor(3)], 3), Some(3));
    }

    #[gpui_kit::test]
    fn launchers_configure_without_capturing(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        let mut workspace = None;
        let handle = cx.open_window(size(px(760.), px(540.)), |w, cx| {
            let view = cx.new(|cx| Workspace::new(Store::temporary().unwrap(), w, cx));
            workspace = Some(view.clone());
            Root::new(view, w, cx)
        });
        let view = workspace.unwrap();
        cx.update_window(handle.into(), |_, w, cx| {
            w.render_frame(cx);
            w.click("全部应用", cx);
            w.render_frame(cx);
            assert!(w.try_find("录屏设置").is_none());
            w.click("tools/recording", cx);
            w.render_frame(cx);
            assert_eq!(view.read(cx).capture.panel, CapturePanel::Recording);
            w.click(("录屏倒计时", 10usize), cx);
            assert_eq!(view.read(cx).capture.prefs.delay, 10);
            w.click(("录屏帧率", 60usize), cx);
            assert_eq!(view.read(cx).capture.prefs.fps, 60);
            w.click("返回应用列表", cx);
            w.render_frame(cx);
            w.click("tools/screenshot", cx);
            w.render_frame(cx);
            assert_eq!(view.read(cx).capture.panel, CapturePanel::Screenshot);
            assert!(w.try_find(("录屏帧率", 60usize)).is_none());
            w.click(("hide-helper", 1usize), cx);
            assert!(view.read(cx).capture.prefs.hide_screenshot);
            assert!(view.read(cx).capture.active.is_none());
            w.click("返回应用列表", cx);
            assert_eq!(view.read(cx).capture.panel, CapturePanel::Home);
        })
        .unwrap();
    }
}
