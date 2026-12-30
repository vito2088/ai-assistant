use super::*;
use crate::workspace::shortcuts;

pub(super) fn tool(
    label: &'static str,
    icon: &'static [u8],
    show: bool,
    active: bool,
) -> impl StatefulInteractiveElement + IntoElement + Styled {
    div()
        .id(label)
        .test_support()
        .role(Role::Button)
        .aria_label(palette::tr(label))
        .cursor_pointer()
        .flex()
        .items_center()
        .justify_center()
        .gap_1()
        .h(px(30.))
        .px(px(7.))
        .flex_shrink_0()
        .rounded_md()
        .text_size(px(13.))
        .tooltip(move |w, cx| component::tooltip::Tooltip::new(palette::tr(label)).build(w, cx))
        .when(active, |d| {
            d.bg(palette::ink(TINT)).text_color(palette::ink(ACCENT))
        })
        .hover(|d| d.bg(palette::ink(TINT)).text_color(palette::ink(ACCENT)))
        .child(Icon::default().data(icon).size(px(16.)))
        .when(show, |d| d.child(palette::tr(label)))
}
impl Workspace {
    pub(super) fn address(&self, cx: &mut Context<Self>) -> Div {
        let path = self.files.path.clone();
        let mut crumbs = path
            .iter()
            .flat_map(|p| p.ancestors())
            .take(3)
            .map(PathBuf::from)
            .collect::<Vec<_>>();
        crumbs.reverse();
        div()
            .flex()
            .gap_2()
            .items_center()
            .flex_shrink_0()
            .child(
                div()
                    .flex()
                    .items_center()
                    .children(
                        [
                            (false, "后退", ARROW_LEFT, self.files.cursor > 0),
                            (
                                true,
                                "前进",
                                ARROW_RIGHT,
                                self.files.cursor + 1 < self.files.history.len(),
                            ),
                        ]
                        .map(|(forward, label, icon, enabled)| {
                            div().when(!enabled, |d| d.opacity(0.35)).child(
                                tool(label, icon, false, false).on_click(cx.listener(
                                    move |this, _, w, cx| {
                                        if enabled {
                                            this.invoke(Command::FileHistory { forward }, w, cx)
                                        }
                                    },
                                )),
                            )
                        }),
                    )
                    .child(
                        div().when(path.is_none(), |d| d.opacity(0.35)).child(
                            tool("上一级", ARROW_UP, false, false)
                                .on_click(cx.listener(|this, _, w, cx| this.up_directory(w, cx))),
                        ),
                    )
                    .child(tool("刷新", REFRESH, false, false).on_click(cx.listener(
                        |this, _, w, cx| {
                            if let Some(p) = this.files.path.clone() {
                                this.browse(p, w, cx);
                            } else {
                                this.invoke(Command::RefreshFileDrives {}, w, cx);
                            }
                        },
                    ))),
            )
            .when_some(self.files.address_input.as_ref(), |d, input| {
                d.child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(Input::new(input).cleanable(true)),
                )
                .child(
                    tool("前往", ARROW_RIGHT, true, false)
                        .on_click(cx.listener(|this, _, w, cx| this.go_to_address(w, cx))),
                )
            })
            .when(self.files.address_input.is_none(), |d| {
                d.child(
                    div()
                        .flex()
                        .flex_1()
                        .min_w_0()
                        .items_center()
                        .px_1()
                        .rounded_lg()
                        .h(px(36.))
                        .border_1()
                        .border_color(palette::ink(LINE))
                        .bg(palette::surface())
                        .child(tool("此电脑", COMPUTER, path.is_none(), false).on_click(
                            cx.listener(|this, _, w, cx| this.show_computer(None, w, cx)),
                        ))
                        .when(path.is_some(), |d|d.child(
                            icon_button("切换驱动器", Glyph::HardDrive, if self.files.drive_picker {ACCENT} else {MUTED})
                                .on_click(cx.listener(|this,_,w,cx|this.invoke(Command::ToggleDrivePicker{open:!this.files.drive_picker},w,cx)))
                        ))
                        .children(crumbs.into_iter().enumerate().map(|(i, p)| {
                            let label = p
                                .file_name()
                                .unwrap_or(p.as_os_str())
                                .to_string_lossy()
                                .into_owned();
                            let full = p.display().to_string();
                            div()
                                .id(("crumb", i))
                                .flex()
                                .items_center()
                                .min_w_0()
                                .rounded_md()
                                .px_1()
                                .gap_1()
                                .h(px(28.))
                                .cursor_pointer()
                                .hover(|d| d.bg(palette::ink(TINT)))
                                .tooltip(move |w, cx| {
                                    component::tooltip::Tooltip::new(full.clone()).build(w, cx)
                                })
                                .child(
                                    Icon::new(Glyph::ChevronRight)
                                        .size(px(13.))
                                        .text_color(palette::ink(MUTED)),
                                )
                                .child(div().min_w_0().truncate().text_size(px(13.)).child(label))
                                .on_click(
                                    cx.listener(move |this, _, w, cx| {
                                        this.browse(p.clone(), w, cx)
                                    }),
                                )
                        }))
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(6.))
                                .h_full()
                                .id("address-space")
                                .cursor_text()
                                .on_click(cx.listener(|this, _, w, cx| this.edit_address(w, cx))),
                        )
                        .when_some(path.clone(), |d, path| {
                            d.child(tool("复制当前路径", COPY, false, false).on_click(
                                move |_, _, cx| {
                                    cx.write_to_clipboard(ClipboardItem::new_string(
                                        path.display().to_string(),
                                    ))
                                },
                            ))
                        })
                        .child(
                            icon_button("编辑路径", Glyph::Pencil, MUTED)
                                .on_click(cx.listener(|this, _, w, cx| this.edit_address(w, cx))),
                        ),
                )
            })
            .child(
                div().w(relative(0.24)).min_w(px(116.)).child(
                    Input::new(&self.search)
                        .prefix(Icon::new(Glyph::Search).size(px(15.)))
                        .cleanable(true),
                ),
            )
    }
    pub(super) fn file_tools(&self, narrow: bool, cx: &mut Context<Self>) -> Div {
        div()
            .flex()
            .items_center()
            .flex_wrap()
            .gap_1()
            .when_some(self.files.path.clone(), |d, dir| {
                let favorite = self.files.pinned(&dir);
                let selected = !self.files.selected.is_empty() && !self.files.busy;
                let system = dir.clone();
                d.child(tool("新建文件夹", ADD, true, true).on_click(cx.listener(
                    move |this, _, w, cx| {
                        this.invoke(
                            Command::PreviewFileCreate {
                                directory: true,
                                name: None,
                            },
                            w,
                            cx,
                        )
                    },
                )))
                .child(tool("新建文件", FILE, false, false).on_click(cx.listener(
                    |this, _, w, cx| {
                        this.invoke(
                            Command::PreviewFileCreate {
                                directory: false,
                                name: None,
                            },
                            w,
                            cx,
                        )
                    },
                )))
                .child(div().w(px(1.)).h(px(16.)).bg(palette::ink(LINE)))
                .children(
                    [("剪切", CUT, true), ("复制", COPY, false)].map(|(label, icon, cut)| {
                        let enabled = !self.files.selected.is_empty() && !self.files.busy;
                        div().when(!enabled, |d| d.opacity(0.4)).child(
                            tool(label, icon, false, false).on_click(cx.listener(
                                move |this, _, w, cx| {
                                    if enabled {
                                        this.invoke(
                                            Command::StageFiles {
                                                names: this.selected_names(),
                                                cut,
                                            },
                                            w,
                                            cx,
                                        )
                                    }
                                },
                            )),
                        )
                    }),
                )
                .child(
                    div()
                        .when(self.files.clip.is_none(), |d| d.opacity(0.4))
                        .child(
                            tool("粘贴", PASTE, false, self.files.clip.is_some()).on_click(
                                cx.listener(|this, _, w, cx| {
                                    if this.files.clip.is_some() {
                                        this.invoke(Command::PreviewPaste {}, w, cx)
                                    }
                                }),
                            ),
                        ),
                )
                .child(
                    div()
                        .when(!selected, |d| d.opacity(0.4))
                        .flex()
                        .child(
                            icon_button("重命名", Glyph::Pencil, MUTED).on_click(cx.listener(
                                move |this, _, w, cx| {
                                    if selected {
                                        this.invoke(
                                            Command::PreviewFileRename {
                                                names: this.selected_names(),
                                            },
                                            w,
                                            cx,
                                        );
                                    }
                                },
                            )),
                        )
                        .child(tool("删除", TRASH, false, false).on_click(cx.listener(
                            move |this, _, w, cx| {
                                if selected {
                                    this.invoke(
                                        Command::PreviewRecycle {
                                            names: this.selected_names(),
                                        },
                                        w,
                                        cx,
                                    );
                                }
                            },
                        ))),
                )
                .child(div().w(px(1.)).h(px(16.)).bg(palette::ink(LINE)))
                .child(
                    tool("多选", CHECK, !narrow, self.files.multi).on_click(cx.listener(
                        |this, _, _, cx| {
                            this.files.multi = !this.files.multi;
                            if !this.files.multi {
                                this.files.clear_selection();
                            }
                            cx.notify();
                        },
                    )),
                )
                .child(
                    tool(
                        "筛选类型",
                        shortcuts::SLIDERS,
                        false,
                        self.files.show_filters
                            || self.files.filter != assistant_protocol::FileFilter::All,
                    )
                    .on_click(cx.listener(|this, _, w, cx| {
                        if this.files.filter != assistant_protocol::FileFilter::All {
                            this.invoke(
                                Command::FilterFiles {
                                    filter: assistant_protocol::FileFilter::All,
                                },
                                w,
                                cx,
                            );
                            this.files.show_filters = false;
                        } else {
                            this.files.show_filters = !this.files.show_filters;
                        }
                        cx.notify();
                    })),
                )
                .child(tool("CMD", shortcuts::TERM, false, false).on_click(
                    cx.listener(move |this, _, w, cx| this.project_cmd(dir.clone(), w, cx)),
                ))
                .child(div().flex_1())
                .child(
                    tool("用系统打开当前文件夹", shortcuts::EXPAND, false, false)
                        .on_click(move |_, _, cx| cx.open_with_system(&system)),
                )
                .child(
                    tool(
                        if favorite { "取消收藏" } else { "收藏" },
                        STAR,
                        false,
                        favorite,
                    )
                    .on_click(cx.listener(move |this, _, w, cx| {
                        this.invoke(
                            Command::SetFolderFavorite {
                                child: None,
                                favorite: !favorite,
                            },
                            w,
                            cx,
                        )
                    })),
                )
            })
            .child(tool("用户目录", FOLDER, false, false).on_click(cx.listener(
                |this, _, w, cx| {
                    if let Some(p) = dirs::home_dir() {
                        this.browse(p, w, cx)
                    }
                },
            )))
            .child(
                tool("浏览", PATH, !narrow, false)
                    .on_click(cx.listener(|this, _, w, cx| this.choose_path(true, w, cx))),
            )
    }
    pub(super) fn edit_address(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.ready_for_names().is_err() {
            return;
        }
        let text = self
            .files
            .path
            .as_ref()
            .map(|p| p.display().to_string())
            .unwrap_or_default();
        let input = cx.new(|cx| {
            let mut s = InputState::new(w, cx).placeholder("输入文件夹路径");
            s.set_value(text, w, cx);
            s
        });
        cx.subscribe_in(&input, w, |this, input, event: &InputEvent, w, cx| {
            if matches!(event, InputEvent::PressEnter { .. })
                && this.files.address_input.as_ref() == Some(input)
            {
                this.go_to_address(w, cx);
            }
        })
        .detach();
        input.update(cx, |s, cx| s.focus(w, cx));
        let focus = input.read(cx).focus_handle(cx);
        self.files.address_input = Some(input);
        self.error = None;
        cx.notify();
        w.on_next_frame(move |w, cx| {
            if focus.is_focused(w) {
                w.dispatch_action(Box::new(component::input::SelectAll), cx)
            }
        });
    }
    fn go_to_address(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.ready_for_names().is_err() {
            return;
        }
        let Some(input) = &self.files.address_input else {
            return;
        };
        let text = input.read(cx).value();
        let input = text.trim().trim_matches('"');
        let path = address_path(input);
        if !path.is_absolute() {
            self.error = Some("请输入完整的文件夹路径".into());
            cx.notify();
            return;
        }
        self.search.update(cx, |s, cx| s.set_value("", w, cx));
        self.error = None;
        self.browse(path, w, cx);
    }
}

fn address_path(input: &str) -> PathBuf {
    #[cfg(windows)]
    if matches!(input.as_bytes(), [letter, b':'] if letter.is_ascii_alphabetic()) {
        return PathBuf::from(format!("{input}\\"));
    }
    PathBuf::from(input)
}

#[cfg(all(test, windows))]
mod tests {
    #[test]
    fn only_bare_drive_letters_expand() {
        assert_eq!(super::address_path("d:"), std::path::Path::new("d:\\"));
        assert!(!super::address_path("d:relative").is_absolute());
        assert!(!super::address_path("7:").is_absolute());
    }
}
