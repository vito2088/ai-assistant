use super::*;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Tab {
    General,
    Sidebar,
    Models,
    Data,
    About,
}

fn card() -> Div {
    div()
        .flex()
        .flex_col()
        .flex_shrink_0()
        .gap_3()
        .px_5()
        .py_4()
        .rounded_xl()
        .border_1()
        .border_color(palette::ink(LINE))
        .bg(palette::surface())
}

pub(super) fn heading(icon: Glyph, label: &'static str) -> Div {
    div()
        .flex()
        .items_center()
        .gap_2()
        .text_base()
        .font_weight(FontWeight::SEMIBOLD)
        .child(
            div()
                .flex()
                .items_center()
                .justify_center()
                .size(px(28.))
                .rounded_lg()
                .bg(palette::ink(TINT))
                .text_color(palette::ink(ACCENT))
                .child(Icon::new(icon).size(px(17.))),
        )
        .child(palette::tr(label))
}

pub(super) fn row(label: &'static str) -> Div {
    div()
        .flex()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap_2()
        .min_h(px(38.))
        .child(palette::tr(label))
}

pub(super) fn toggle(
    label: &'static str,
    on: bool,
) -> impl StatefulInteractiveElement + IntoElement + Styled {
    div()
        .id(label)
        .role(Role::Button)
        .test_support()
        .aria_label(palette::tr(label))
        .cursor_pointer()
        .flex()
        .items_center()
        .w(px(38.))
        .h(px(22.))
        .p(px(3.))
        .rounded_full()
        .bg(palette::ink(if on { ACCENT } else { 0xdfe6f6 }))
        .when(on, |d| d.justify_end())
        .child(div().size(px(16.)).rounded_full().bg(gpui::rgb(0xffffff)))
}

// Use fixed colors here so both previews stay distinct under either theme.
fn preview(dark: bool) -> Div {
    let (base, rail, title, line) = if dark {
        (0x182338, 0x293752, 0xced8ef, 0x435472)
    } else {
        (0xffffff, 0xeaf0fc, 0x63759a, 0xdfe6f6)
    };
    div()
        .flex()
        .w(px(104.))
        .h(px(56.))
        .rounded_md()
        .overflow_hidden()
        .bg(gpui::rgb(base))
        .border_1()
        .border_color(gpui::rgb(line))
        .child(
            div()
                .w(px(28.))
                .h_full()
                .bg(gpui::rgb(rail))
                .p_1()
                .pt_2()
                .child(div().h(px(7.)).rounded_sm().bg(gpui::rgb(0x727afb))),
        )
        .child(
            div()
                .flex_1()
                .flex()
                .flex_col()
                .p_2()
                .gap_1()
                .child(
                    div()
                        .w(px(32.))
                        .h(px(5.))
                        .rounded_full()
                        .bg(gpui::rgb(title)),
                )
                .children((0..2).map(|_| div().h(px(9.)).rounded_sm().bg(gpui::rgb(line)))),
        )
}

impl Workspace {
    pub(super) fn open_model_settings(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.settings_tab = Tab::Models;
        self.invoke(Command::Navigate { page: Page::Data }, w, cx)
    }

    pub(super) fn settings_tabs(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        div()
            .id("settings-tabs")
            .flex()
            .flex_shrink_0()
            .h(px(52.))
            .items_center()
            .px_4()
            .gap_1()
            .border_b_1()
            .border_color(palette::ink(LINE))
            .overflow_x_scroll()
            .children(
                [
                    (Tab::General, "通用"),
                    (Tab::Sidebar, "侧栏"),
                    (Tab::Models, "AI 模型"),
                    (Tab::Data, "数据管理"),
                    (Tab::About, "关于"),
                ]
                .map(|(tab, label)| {
                    let selected = self.settings_tab == tab;
                    div()
                        .id(label)
                        .role(Role::Button)
                        .test_support()
                        .aria_label(label)
                        .flex()
                        .items_center()
                        .flex_shrink_0()
                        .h(px(32.))
                        .rounded_lg()
                        .px_3()
                        .text_sm()
                        .cursor_pointer()
                        .text_color(palette::ink(MUTED))
                        .hover(|s| s.bg(palette::ink(TINT)).text_color(palette::ink(ACCENT)))
                        .when(selected, |d| {
                            d.text_color(palette::ink(ACCENT))
                                .font_weight(FontWeight::SEMIBOLD)
                                .bg(palette::ink(TINT))
                        })
                        .child(palette::tr(label))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if this.settings_tab != tab {
                                this.import_mode = None;
                                this.settings_tab = tab;
                                cx.notify();
                            }
                        }))
                }),
            )
    }

    fn appearance_options(&self, cx: &mut Context<Self>) -> Div {
        let dark = palette::dark();
        let language = palette::language();
        card()
            .child(heading(Glyph::Palette, "外观"))
            .child(div().flex().flex_wrap().gap_3().children(
                [(false, "浅色"), (true, "深色")].map(|(mode, label)| {
                    let active = mode == dark;
                    div()
                        .id(label)
                        .role(Role::Button)
                        .test_support()
                        .aria_label(label)
                        .cursor_pointer()
                        .flex()
                        .flex_1()
                        .min_w(px(210.))
                        .items_center()
                        .gap_3()
                        .p_3()
                        .rounded_lg()
                        .bg(palette::ink(if active { TINT } else { 0xf6f8fc }))
                        .border_1()
                        .border_color(palette::ink(if active { ACCENT } else { LINE }))
                        .hover(|s| s.border_color(palette::ink(ACCENT)))
                        .child(preview(mode))
                        .child(div().flex_1().child(palette::tr(label)))
                        .child(
                            Icon::new(if active {
                                Glyph::CircleCheck
                            } else {
                                Glyph::Circle
                            })
                            .size(px(17.))
                            .text_color(palette::ink(if active { ACCENT } else { MUTED })),
                        )
                        .on_click(cx.listener(move |this, _, w, cx| {
                            if !active {
                                this.invoke(
                                    Command::SetAppearance {
                                        dark: mode,
                                        language: language.into(),
                                    },
                                    w,
                                    cx,
                                )
                            }
                        }))
                }),
            ))
            .child(
                row("界面语言").child(
                    div()
                        .flex()
                        .flex_wrap()
                        .p_1()
                        .rounded_lg()
                        .bg(palette::ink(0xf3f5fa))
                        .children(
                            [("zh-CN", "简体中文"), ("en", "English"), ("es", "Español")].map(
                                |(code, label)| {
                                    let active = code == language;
                                    action(label, if active { ACCENT } else { MUTED })
                                        .when(active, |d| {
                                            d.bg(palette::surface())
                                                .font_weight(FontWeight::SEMIBOLD)
                                        })
                                        .on_click(cx.listener(move |this, _, w, cx| {
                                            if !active {
                                                this.invoke(
                                                    Command::SetAppearance {
                                                        dark,
                                                        language: code.into(),
                                                    },
                                                    w,
                                                    cx,
                                                )
                                            }
                                        }))
                                },
                            ),
                        ),
                ),
            )
    }

    pub(super) fn settings_content(&self, cx: &mut Context<Self>) -> Div {
        let body = div()
            .w_full()
            .max_w(px(880.))
            .mx_auto()
            .flex()
            .flex_col()
            .gap_4()
            .pt_3()
            .pb_6()
            .text_sm();
        match self.settings_tab {
            Tab::General => {
                let system = card().child(heading(Glyph::AppWindow, "窗口与系统")).child(
                    row("窗口置顶").child(toggle("窗口置顶", self.topmost).on_click(cx.listener(
                        |this, _, w, cx| {
                            this.invoke(
                                Command::SetTopmost {
                                    enabled: !this.topmost,
                                },
                                w,
                                cx,
                            )
                        },
                    ))),
                );
                #[cfg(windows)]
                let system = system.child(self.desktop_options(cx));
                body.child(self.appearance_options(cx)).child(system).child(
                    card()
                        .child(heading(Glyph::FolderCode, "项目"))
                        .child(self.editor_settings(cx)),
                )
            }
            Tab::Sidebar => body.child(card().child(self.layout_settings(cx))),
            Tab::Models => body.child(card().child(self.model_settings(cx))),
            // Buttons use their labels as IDs. Both import panels have “导入预览”.
            Tab::Data => body
                .child(card().id("data-backups").child(self.backup_options(cx)))
                .child(
                    card()
                        .id("data-preferences")
                        .child(self.preference_options(cx)),
                )
                .child(card().id("data-legacy").child(self.legacy_options(cx))),
            Tab::About => body.child(card().child(self.update_options(cx))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Store, Workspace, palette};
    use gpui_kit::{AppContext, TestAppContext, base::Root, px, size, test::TestWindowExt};

    #[gpui_kit::test]
    fn settings_tabs_and_theme(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        let handle = cx.open_window(size(px(820.), px(620.)), |w, cx| {
            let view = cx.new(|cx| {
                let mut workspace = Workspace::new(Store::temporary().unwrap(), w, cx);
                // Render both import buttons without accessing personal backups.
                workspace.backup.show_controls = true;
                workspace
            });
            Root::new(view, w, cx)
        });
        cx.update_window(handle.into(), |_, w, cx| {
            w.render_frame(cx);
            w.click("设置", cx);
            w.click("深色", cx);
            assert!(palette::dark());
            w.click("浅色", cx);
            assert!(!palette::dark());
            for (tab, control) in [
                ("侧栏", "隐藏系统状态"),
                ("AI 模型", "＋ 添加模型"),
                ("数据管理", "编辑 JSON"),
                ("关于", "检查更新"),
                ("通用", "窗口置顶"),
            ] {
                w.click(tab, cx);
                w.render_frame(cx);
                assert!(w.try_find(control).is_some(), "{tab}");
                if tab == "侧栏" {
                    w.click("expand-document", cx);
                    w.render_frame(cx);
                    assert!(w.try_find("todo").is_some());
                    w.click("expand-document", cx);
                    w.render_frame(cx);
                    assert!(w.try_find("todo").is_none());
                }
                if tab == "AI 模型" {
                    w.click("＋ 添加模型", cx);
                    w.render_frame(cx);
                    assert!(w.try_find("保存配置").is_some());
                    assert!(w.try_find("＋ 添加模型").is_none());
                    w.click("取消", cx);
                    w.render_frame(cx);
                    assert!(w.try_find("＋ 添加模型").is_some());
                }
                if tab == "数据管理" {
                    for panel in ["data-backups", "data-preferences"] {
                        assert_eq!(w.within(panel).find_all("导入预览").len(), 1);
                    }
                }
            }
        })
        .unwrap();
    }
}
