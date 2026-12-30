use super::*;
use assistant_protocol::TimelinePeriod;

const COLORS: [&str; 6] = [
    "#7464b5", "#326bc6", "#168560", "#c35e13", "#bf3851", "#68758c",
];

pub(in crate::workspace) fn tag_chip(name: &str, color: &str, active: bool) -> Div {
    let rgb = u32::from_str_radix(color.trim_start_matches('#'), 16).unwrap_or(0x7464b5);
    div()
        .flex()
        .items_center()
        .gap_1()
        .px_2()
        .py_1()
        .rounded_md()
        .flex_shrink_0()
        .border_1()
        .border_color(if active {
            gpui::rgb(rgb)
        } else {
            palette::ink(LINE)
        })
        .bg(if active {
            palette::ink(TINT)
        } else {
            palette::surface()
        })
        .text_xs()
        .text_color(palette::ink(INK))
        .child(div().size(px(9.)).rounded_full().bg(gpui::rgb(rgb)))
        .child(if active {
            format!("✓ {name}")
        } else {
            name.to_owned()
        })
}

impl Workspace {
    pub(in crate::workspace) fn tag_registry(&self) -> &std::collections::BTreeMap<String, String> {
        &self.details.registry[usize::from(self.page.kind() == Kind::Note)]
    }

    pub(in crate::workspace) fn tag_state(&self) -> serde_json::Value {
        serde_json::json!({"tags":self.tag_registry(),"filter":self.details.filter})
    }

    pub(in crate::workspace) fn check_tag_edit(&self, cx: &App) -> anyhow::Result<()> {
        if let Some(e) = self
            .details
            .active
            .and_then(|id| self.entries().iter().find(|e| e.id == id))
        {
            anyhow::ensure!(
                self.details.tags.read(cx).value().as_ref() == e.labels.as_str()
                    && self.details.group.read(cx).value().as_ref() == e.category.as_str(),
                "请先保存分类修改或关闭详情"
            );
        }
        Ok(())
    }

    pub(in crate::workspace) fn after_tag_edit(
        &mut self,
        old: Option<&str>,
        new: Option<&str>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if old.is_some() && self.details.filter.as_deref() == old {
            self.details.filter = new.map(str::to_owned);
        }
        self.refresh(Ok(()), cx);
        if let Some(id) = self.details.active {
            self.show_details(id, w, cx);
        }
        self.details.manager = false;
        cx.notify();
    }

    fn select_tag(&mut self, name: Option<String>, w: &mut Window, cx: &mut Context<Self>) {
        let color = name
            .as_ref()
            .and_then(|key| self.tag_registry().get(key))
            .cloned()
            .unwrap_or_else(|| COLORS[0].into());
        self.details.tag_selected = name.clone();
        self.details.tag_confirm = false;
        self.details
            .tag_color
            .update(cx, |s, cx| s.set_value(color, w, cx));
        self.details.tag_name.update(cx, |s, cx| {
            s.set_value(name.unwrap_or_default(), w, cx);
            s.focus(w, cx);
        });
        self.details.manager = true;
        self.error = None;
        cx.notify();
    }

    pub(super) fn tag_choices(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if self.tag_registry().is_empty() {
            return None;
        }
        let values = self.details.tags.read(cx).value();
        Some(
            div()
                .id("tag-choices")
                .flex()
                .items_center()
                .gap_1()
                .h(px(34.))
                .overflow_x_scroll()
                .children(
                    self.tag_registry()
                        .iter()
                        .enumerate()
                        .map(|(i, (name, color))| {
                            let tag = name.clone();
                            let selected = values
                                .split_whitespace()
                                .any(|s| s.trim_start_matches('#') == tag);
                            tag_chip(&tag, color, selected)
                                .id(("choice", i))
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _, w, cx| {
                                    let mut list = this
                                        .details
                                        .tags
                                        .read(cx)
                                        .value()
                                        .split_whitespace()
                                        .map(str::to_owned)
                                        .collect::<Vec<_>>();
                                    if selected {
                                        list.retain(|s| s.trim_start_matches('#') != tag);
                                    } else if list.len() < 12 {
                                        list.push(format!("#{tag}"));
                                    } else {
                                        this.error = Some("最多 12 个标签".into());
                                        cx.notify();
                                        return;
                                    }
                                    this.details
                                        .tags
                                        .update(cx, |s, cx| s.set_value(list.join(" "), w, cx));
                                    cx.notify();
                                }))
                        }),
                )
                .into_any_element(),
        )
    }

    pub(in crate::workspace) fn document_tools(&self, cx: &mut Context<Self>) -> Div {
        let period = self.details.timeline;
        let todo = self.page.kind() == Kind::Todo;
        div().flex().items_center().flex_shrink_0()
                .child(
                    icon_button("管理标签", Glyph::Tags, MUTED).on_click(cx.listener(|this, _, w, cx| {
                        let selected = this.tag_registry().keys().next().cloned();
                        this.select_tag(selected, w, cx);
                    })),
                )
                .when(todo, |d| {
                    let (title, next) = match period {
                        TimelinePeriod::None => ("时间轴", TimelinePeriod::Day),
                        TimelinePeriod::Day => ("按日", TimelinePeriod::Week),
                        TimelinePeriod::Week => ("按周", TimelinePeriod::Month),
                        TimelinePeriod::Month => ("按月", TimelinePeriod::None),
                    };
                    d.child(
                        action(
                            title,
                            if period == TimelinePeriod::None {
                                MUTED
                            } else {
                                ACCENT
                            },
                        )
                        .tooltip(|w, cx| {
                            component::tooltip::Tooltip::new("时间轴 · 按日 / 按周 / 按月 / 关闭")
                                .build(w, cx)
                        })
                        .on_click(cx.listener(move |this, _, w, cx| {
                            this.invoke(Command::SetTodoTimeline { period: next }, w, cx)
                        })),
                    )
                })
    }

    pub(in crate::workspace) fn groups_bar(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let mut groups = std::collections::BTreeSet::new();
        for e in self.entries() {
            if !e.category.is_empty() {
                groups.insert(format!("@{}", e.category));
            }
        }
        let todo = self.page.kind() == Kind::Todo;
        let selected = self.details.filter.as_deref();
        if groups.is_empty() && self.tag_registry().is_empty() && selected.is_none()
            && !(todo && self.todos.iter().any(|e| e.parent.is_some())) {
            return None;
        }
        Some(
            div()
                .id("group-bar")
                .flex()
                .items_center()
                .gap_1()
                .h(px(36.))
                .flex_shrink_0()
                .overflow_x_scroll()
                .when(todo && self.todos.iter().any(|e| e.parent.is_some()), |d| {
                    d.child(
                        div()
                            .id("drop-root")
                            .test_support()
                            .flex_shrink_0()
                            .px_2()
                            .py_1()
                            .rounded_md()
                            .text_xs()
                            .text_color(palette::ink(MUTED))
                            .drag_over::<Drag>(|s, _, _, _| s.bg(palette::ink(TINT)))
                            .child(palette::tr("拖到这里移至顶层"))
                            .on_drop(cx.listener(|this, drag: &Drag, w, cx| {
                                if drag.kind == Kind::Todo {
                                    this.invoke(
                                        Command::ReparentTodo {
                                            id: drag.id,
                                            parent: None,
                                            before: None,
                                        },
                                        w,
                                        cx,
                                    )
                                }
                            })),
                    )
                })
                .when(!self.tag_registry().is_empty() || selected.is_some(), |d| {
                    d.child(
                        action("全部", if selected.is_none() { ACCENT } else { MUTED }).on_click(
                            cx.listener(|this, _, w, cx| {
                                this.invoke(Command::FilterTag { name: None }, w, cx)
                            }),
                        ),
                    )
                    .child(
                        action("无标签", if selected == Some("") { ACCENT } else { MUTED })
                            .on_click(cx.listener(|this, _, w, cx| {
                                this.invoke(
                                    Command::FilterTag {
                                        name: Some(String::new()),
                                    },
                                    w,
                                    cx,
                                )
                            })),
                    )
                })
                .children(
                    self.tag_registry()
                        .iter()
                        .enumerate()
                        .map(|(i, (name, color))| {
                            let active = selected == Some(name.as_str());
                            let name = name.clone();
                            tag_chip(&name, color, active)
                                .id(("filter-tag", i))
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _, w, cx| {
                                    this.invoke(
                                        Command::FilterTag {
                                            name: (!active).then(|| name.clone()),
                                        },
                                        w,
                                        cx,
                                    );
                                }))
                        }),
                )
                .children(groups.into_iter().enumerate().map(|(i, tag)| {
                    let active = self.search.read(cx).value().as_ref() == tag.as_str();
                    div()
                        .id(("group", i))
                        .rounded_md()
                        .cursor_pointer()
                        .flex_shrink_0()
                        .px_2()
                        .py_1()
                        .text_sm()
                        .bg(palette::ink(if active { ACCENT } else { TINT }))
                        .text_color(palette::ink(if active { 0xffffff } else { ACCENT }))
                        .child(tag.clone())
                        .on_click(cx.listener(move |this, _, w, cx| {
                            this.invoke(
                                Command::Search {
                                    text: if active { String::new() } else { tag.clone() },
                                },
                                w,
                                cx,
                            );
                        }))
                }))
                .into_any_element(),
        )
    }

    pub(in crate::workspace) fn tag_dialog(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.details.manager || !self.page.documents() {
            return None;
        }
        let selected = self.details.tag_selected.clone();
        let confirming = self.details.tag_confirm;
        let color = self.details.tag_color.read(cx).value();
        Some(
            div()
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .bg(gpui::rgba(0x101a343f))
                .occlude()
                .id("manage-tags")
                .track_focus(&self.details.tag_focus)
                .on_key_down(cx.listener(|this, e: &KeyDownEvent, _, cx| {
                    if e.keystroke.key == "escape" {
                        this.details.manager = false;
                        this.error = None;
                        cx.stop_propagation();
                        cx.notify();
                    }
                }))
                .child(
                    div()
                        .w(px(442.))
                        .max_w(relative(0.94))
                        .max_h(relative(0.95))
                        .flex()
                        .flex_col()
                        .gap_3()
                        .rounded_xl()
                        .shadow_lg()
                        .bg(palette::surface())
                        .border_1()
                        .border_color(palette::ink(LINE))
                        .p_4()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(palette::tr("管理标签"))
                                .child(action("新增标签", ACCENT).on_click(
                                    cx.listener(|this, _, w, cx| this.select_tag(None, w, cx)),
                                )),
                        )
                        .when(!self.tag_registry().is_empty(), |d| {
                            d.child(
                                div()
                                    .id("tag-list")
                                    .max_h(px(94.))
                                    .overflow_y_scroll()
                                    .flex()
                                    .flex_wrap()
                                    .gap_1()
                                    .children(self.tag_registry().iter().enumerate().map(
                                        |(i, (name, color))| {
                                            let name = name.clone();
                                            tag_chip(&name, color, selected.as_ref() == Some(&name))
                                                .id(("edit-tag", i))
                                                .cursor_pointer()
                                                .on_click(cx.listener(move |this, _, w, cx| {
                                                    this.select_tag(Some(name.clone()), w, cx)
                                                }))
                                        },
                                    )),
                            )
                        })
                        .child(Input::new(&self.details.tag_name).id("tag-name"))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .children(COLORS.into_iter().enumerate().map(|(i, hex)| {
                                    let rgb = u32::from_str_radix(&hex[1..], 16).unwrap();
                                    div()
                                        .id(("swatch", i))
                                        .cursor_pointer()
                                        .size(px(28.))
                                        .rounded_full()
                                        .border_2()
                                        .border_color(if color.eq_ignore_ascii_case(hex) {
                                            palette::ink(INK)
                                        } else {
                                            palette::surface()
                                        })
                                        .bg(gpui::rgb(rgb))
                                        .on_click(cx.listener(move |this, _, w, cx| {
                                            this.details
                                                .tag_color
                                                .update(cx, |s, cx| s.set_value(hex, w, cx));
                                            cx.notify();
                                        }))
                                }))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .child(Input::new(&self.details.tag_color).id("tag-color")),
                                ),
                        )
                        .when_some(self.error.clone(), |d, e| {
                            d.child(div().text_sm().text_color(palette::ink(RED)).child(e))
                        })
                        .when(confirming, |d| {
                            d.child(
                                div()
                                    .text_sm()
                                    .text_color(palette::ink(RED))
                                    .child("将移除所有记录中的此标签，保留正文。"),
                            )
                        })
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .when_some(selected.clone(), |d, name| {
                                    d.child(
                                        action(
                                            if confirming {
                                                "确认删除标签"
                                            } else {
                                                "删除标签"
                                            },
                                            RED,
                                        )
                                        .on_click(
                                            cx.listener(move |this, _, w, cx| {
                                                if confirming {
                                                    this.invoke(
                                                        Command::DeleteTag { name: name.clone() },
                                                        w,
                                                        cx,
                                                    );
                                                } else {
                                                    this.details.tag_confirm = true;
                                                    cx.notify();
                                                }
                                            }),
                                        ),
                                    )
                                })
                                .child(div().flex_1())
                                .child(action("取消", MUTED).on_click(cx.listener(
                                    |this, _, _, cx| {
                                        this.details.manager = false;
                                        this.error = None;
                                        cx.notify();
                                    },
                                )))
                                .child(
                                    primary(if selected.is_some() {
                                        "保存"
                                    } else {
                                        "添加"
                                    })
                                    .on_click(cx.listener(
                                        move |this, _, w, cx| {
                                            let name = this
                                                .details
                                                .tag_name
                                                .read(cx)
                                                .value()
                                                .trim()
                                                .trim_start_matches('#')
                                                .to_owned();
                                            let color = this
                                                .details
                                                .tag_color
                                                .read(cx)
                                                .value()
                                                .trim()
                                                .to_owned();
                                            this.invoke(
                                                Command::SaveTag {
                                                    previous: selected.clone(),
                                                    name,
                                                    color,
                                                },
                                                w,
                                                cx,
                                            );
                                        },
                                    )),
                                ),
                        ),
                )
                .into_any_element(),
        )
    }
}
