use super::*;
use crate::workspace::shortcuts::*;
use assistant_core::Project;

const COLORS: [(u32, u32); 3] = [
    (0x346ccf, 0xe9f3ff),
    (0x7158d5, 0xefeaff),
    (0x09876f, 0xe0f7f2),
];

fn button(
    label: &'static str,
    data: &'static [u8],
) -> impl StatefulInteractiveElement + IntoElement {
    div()
        .id(label)
        .role(Role::Button)
        .test_support()
        .aria_label(label)
        .size(px(29.))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .rounded_md()
        .cursor_pointer()
        .text_color(palette::ink(MUTED))
        .hover(|d| d.bg(palette::ink(TINT)).text_color(palette::ink(ACCENT)))
        .tooltip(move |w, cx| component::tooltip::Tooltip::new(palette::tr(label)).build(w, cx))
        .child(Icon::default().data(data).size(px(16.)))
}

fn opened(at: Option<i64>) -> String {
    let Some(t) = at.and_then(DateTime::from_timestamp_millis) else {
        return "—".into();
    };
    let mins = (Utc::now() - t).num_minutes();
    match mins {
        ..=0 => palette::tr("刚刚").into(),
        1..60 => format!("{mins} {}", palette::tr("分钟前")),
        60..1440 => format!("{} {}", mins / 60, palette::tr("小时前")),
        _ => t.with_timezone(&Local).format("%m/%d").to_string(),
    }
}

impl Workspace {
    pub(in crate::workspace) fn refresh_project_status(
        &mut self,
        cx: &mut Context<Self>,
    ) -> Result<Value> {
        let jobs = self
            .filtered_projects(cx)
            .into_iter()
            .filter(|p| !matches!(self.branches.get(&p.id), Some(None)))
            .map(|p| (p.id, p.path.clone()))
            .collect::<Vec<_>>();
        let count = jobs.len();
        if count > 0 {
            let (tx, rx) = async_channel::bounded(8);
            let ids = jobs.iter().map(|(id, _)| *id).collect::<Vec<_>>();
            std::thread::Builder::new().spawn(move || {
                for (id, path) in jobs {
                    let head = branch::current(Path::new(&path));
                    if tx.send_blocking((id, path, head)).is_err() {
                        break;
                    }
                }
            })?;
            for id in ids {
                self.branches.insert(id, None);
            }
            cx.spawn(async move |weak, cx| {
                while let Ok((id, path, head)) = rx.recv().await {
                    if weak
                        .update(cx, |this, cx| {
                            if this.projects.iter().any(|p| p.id == id && p.path == path)
                                && matches!(this.branches.get(&id), Some(None))
                            {
                                this.branches.insert(id, Some(head));
                                cx.notify();
                            }
                        })
                        .is_err()
                    {
                        break;
                    }
                }
            })
            .detach();
            cx.notify();
        }
        Ok(json!({"queued":count}))
    }

    pub(in crate::workspace) fn frequent_projects(&self, cx: &App) -> Vec<&Project> {
        if self.page != Page::Workbench || !self.search.read(cx).value().trim().is_empty() {
            return vec![];
        }
        self.pinned_projects()
    }

    pub(super) fn pinned_projects(&self) -> Vec<&Project> {
        match &self.project_pins {
            Pins::Fixed(ids) => ids
                .iter()
                .take(3)
                .filter_map(|id| self.projects.iter().find(|p| p.id == *id))
                .collect(),
            Pins::Recent => {
                let mut rows = self.projects.iter().collect::<Vec<_>>();
                rows.sort_by_key(|p| std::cmp::Reverse((p.last_opened, p.id)));
                rows.truncate(3);
                rows
            }
            Pins::Automatic => {
                let favorites = self.projects.iter().any(|p| p.favorite);
                self.projects
                    .iter()
                    .filter(|p| !favorites || p.favorite)
                    .take(3)
                    .collect()
            }
        }
    }

    pub(in crate::workspace) fn reload_project_pins(&mut self) {
        self.project_pins = self
            .store
            .preference(&format!("project_pins:{}", self.profile))
            .ok()
            .flatten()
            .and_then(|v| serde_json::from_str(&v).ok())
            .unwrap_or_default();
    }

    pub(super) fn project_toolbar(
        &self,
        count: usize,
        narrow: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        div()
            .flex()
            .items_center()
            .gap_2()
            .flex_shrink_0()
            .child(div().font_weight(FontWeight::SEMIBOLD).child(palette::tr(
                if self.page == Page::Favorites {
                    "收藏项目"
                } else {
                    "全部项目"
                },
            )))
            .child(
                div()
                    .bg(palette::ink(0xf1f4fa))
                    .rounded_md()
                    .px_2()
                    .text_xs()
                    .child(count.to_string()),
            )
            .child(div().flex_1())
            .child(
                div()
                    .min_w_0()
                    .w(px(if narrow { 148. } else { 214. }))
                    .child(
                        Input::new(&self.search)
                            .id("project-search")
                            .aria_label(palette::tr("搜索电脑、工作区、路径或分支"))
                            .prefix(Icon::new(IconName::Search).size(px(15.)))
                            .cleanable(true),
                    ),
            )
            .child(
                div()
                    .id("刷新状态")
                    .role(Role::Button)
                    .test_support()
                    .aria_label("刷新状态")
                    .flex()
                    .items_center()
                    .gap_1()
                    .flex_shrink_0()
                    .px_2()
                    .h(px(30.))
                    .rounded_md()
                    .bg(palette::ink(TINT))
                    .text_color(palette::ink(ACCENT))
                    .cursor_pointer()
                    .text_sm()
                    .hover(|d| d.bg(palette::ink(0xdde3ff)))
                    .child(Icon::default().data(REFRESH).size(px(15.)))
                    .child(palette::tr(if narrow { "刷新" } else { "刷新状态" }))
                    .on_click(cx.listener(|this, _, w, cx| {
                        this.invoke(Command::RefreshProjectStatus {}, w, cx)
                    })),
            )
            .child(
                button("排序与电脑档案", SLIDERS).on_click(cx.listener(|this, _, _, cx| {
                    this.project_options = !this.project_options;
                    cx.notify()
                })),
            )
            .child(
                primary("添加项目").on_click(cx.listener(|this, _, _, cx| this.select_folder(cx))),
            )
    }

    fn branch_badge(
        &self,
        id: i64,
        pinned: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let (status, label) = self.branch_info(id);
        let title = if label.is_empty() {
            palette::tr("查看分支").to_owned()
        } else {
            label.to_owned()
        };
        div()
            .id(if pinned {
                "常用项目分支"
            } else {
                "查看分支"
            })
            .role(Role::Button)
            .test_support()
            .aria_label("查看分支")
            .flex()
            .items_center()
            .min_w_0()
            .gap_1()
            .px_1()
            .py_1()
            .rounded_md()
            .text_xs()
            .cursor_pointer()
            .text_color(palette::ink(if status == "branch" {
                ACCENT
            } else {
                MUTED
            }))
            .hover(|d| d.bg(palette::ink(TINT)))
            .child(Icon::default().data(BRANCH).size(px(14.)))
            .child(div().min_w_0().truncate().child(title))
            .on_click(cx.listener(move |this, _, w, cx| {
                this.invoke(Command::OpenProjectBranches { id }, w, cx)
            }))
    }

    pub(super) fn frequent_cards(&self, narrow: bool, cx: &mut Context<Self>) -> Div {
        let items = self.frequent_projects(cx);
        if self.projects.is_empty()
            || self.page != Page::Workbench
            || !self.search.read(cx).value().trim().is_empty()
        {
            return div();
        }
        div()
            .flex()
            .flex_col()
            .gap_2()
            .py_2()
            .mb_2()
            .child(
                div()
                    .flex()
                    .gap_2()
                    .items_center()
                    .child(
                        Icon::new(Glyph::StarFill)
                            .size(px(16.))
                            .text_color(palette::ink(0xe19d22)),
                    )
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(palette::tr("常用项目")),
                    )
                    .child(div().flex_1())
                    .child(action("管理常用项目", ACCENT).on_click(cx.listener(
                        |this, _, w, cx| this.invoke(Command::ManageProjectPins {}, w, cx),
                    ))),
            )
            .child(
                div()
                    .flex()
                    .gap_2()
                    .children(items.into_iter().enumerate().map(|(i, p)| {
                        let id = p.id;
                        let (hue, bg) = COLORS[i];
                        let path = p.path.clone();
                        div()
                            .id(("pinned-project", id as u64))
                            .flex_1()
                            .min_w_0()
                            .max_w(relative(0.333))
                            .flex()
                            .flex_col()
                            .gap_2()
                            .p_3()
                            .rounded_xl()
                            .bg(palette::ink(bg))
                            .child(
                                div()
                                    .id("open-pinned")
                                    .flex()
                                    .gap_2()
                                    .items_center()
                                    .cursor_pointer()
                                    .tooltip(move |w, cx| {
                                        component::tooltip::Tooltip::new(path.clone()).build(w, cx)
                                    })
                                    .child(
                                        Icon::new(Glyph::FolderCode)
                                            .size(px(20.))
                                            .text_color(palette::ink(hue)),
                                    )
                                    .child(
                                        div()
                                            .min_w_0()
                                            .truncate()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child(project_name(p).to_owned()),
                                    )
                                    .on_click(cx.listener(move |this, _, w, cx| {
                                        this.invoke(Command::AddEditorProject { id }, w, cx)
                                    })),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(self.branch_badge(id, true, cx))
                                    .when(!narrow, |d| {
                                        d.child(
                                            div()
                                                .text_xs()
                                                .text_color(palette::ink(MUTED))
                                                .child(opened(p.last_opened)),
                                        )
                                    }),
                            )
                    })),
            )
    }

    pub(super) fn project_columns(&self, narrow: bool, cx: &mut Context<Self>) -> Div {
        div()
            .flex()
            .items_center()
            .gap_2()
            .px_3()
            .h(px(36.))
            .rounded_lg()
            .bg(palette::ink(0xf6f8fc))
            .text_color(palette::ink(MUTED))
            .text_xs()
            .child(div().flex_1().child(palette::tr("项目名称")))
            .child(
                div()
                    .w(px(if narrow { 129. } else { 171. }))
                    .child(palette::tr("当前分支")),
            )
            .when(!narrow, |d| {
                d.child(
                    div().w(px(96.)).child(
                        action(
                            match self.project_order {
                                assistant_protocol::ProjectOrder::Recent => "最近打开 ↓",
                                assistant_protocol::ProjectOrder::Oldest => "最近打开 ↑",
                                _ => "最近打开",
                            },
                            MUTED,
                        )
                        .on_click(cx.listener(|this, _, w, cx| {
                            this.invoke(
                                Command::SortProjects {
                                    order: if this.project_order
                                        == assistant_protocol::ProjectOrder::Recent
                                    {
                                        assistant_protocol::ProjectOrder::Oldest
                                    } else {
                                        assistant_protocol::ProjectOrder::Recent
                                    },
                                },
                                w,
                                cx,
                            )
                        })),
                    ),
                )
            })
            .child(div().w(px(145.)).child(palette::tr("快捷操作")))
    }

    pub(super) fn project_line(
        &self,
        p: &Project,
        i: usize,
        narrow: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let id = p.id;
        let on = p.favorite;
        let (hue, bg) = COLORS[i % 3];
        let path = p.path.clone();
        let tip = path.clone();
        let shell_dir = std::path::PathBuf::from(&path);
        let group = [p.machine.clone(), p.workspace.clone()]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(" · ");
        div()
            .id(("project", id as u64))
            .border_b_1()
            .border_color(palette::ink(LINE))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_3()
                    .py_2()
                    .min_h(px(61.))
                    .hover(|d| d.bg(palette::ink(0xf8faff)))
                    .child(
                        div()
                            .id("project-open")
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .items_center()
                            .gap_2()
                            .cursor_pointer()
                            .tooltip(move |w, cx| {
                                component::tooltip::Tooltip::new(tip.clone()).build(w, cx)
                            })
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .size(px(34.))
                                    .flex_shrink_0()
                                    .rounded_lg()
                                    .bg(palette::ink(bg))
                                    .child(
                                        Icon::new(Glyph::FolderCode)
                                            .size(px(18.))
                                            .text_color(palette::ink(hue)),
                                    ),
                            )
                            .child(
                                div()
                                    .min_w_0()
                                    .flex_1()
                                    .child(
                                        div()
                                            .truncate()
                                            .text_sm()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child(project_name(p).to_owned()),
                                    )
                                    .child(
                                        div()
                                            .truncate()
                                            .text_xs()
                                            .text_color(palette::ink(MUTED))
                                            .child(if p.mapped {
                                                format!("映射 · {path}")
                                            } else {
                                                path.clone()
                                            }),
                                    )
                                    .when(!group.is_empty(), |d| {
                                        d.child(
                                            div()
                                                .text_xs()
                                                .truncate()
                                                .text_color(palette::ink(ACCENT))
                                                .child(group),
                                        )
                                    }),
                            )
                            .on_click(cx.listener(move |this, _, w, cx| {
                                this.invoke(Command::AddEditorProject { id }, w, cx)
                            })),
                    )
                    .child(
                        div()
                            .w(px(if narrow { 129. } else { 171. }))
                            .flex()
                            .items_center()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .child(self.branch_badge(id, false, cx)),
                            )
                            .child(button("刷新分支", REFRESH).on_click(cx.listener(
                                move |this, _, w, cx| {
                                    this.invoke(Command::RefreshProjectBranch { id }, w, cx)
                                },
                            ))),
                    )
                    .when(!narrow, |d| {
                        d.child(
                            div()
                                .w(px(96.))
                                .px_2()
                                .text_xs()
                                .text_color(palette::ink(MUTED))
                                .child(opened(p.last_opened)),
                        )
                    })
                    .child(
                        div()
                            .flex()
                            .w(px(145.))
                            .items_center()
                            .child(
                                icon_button(
                                    if on { "取消收藏" } else { "收藏" },
                                    if on { Glyph::StarFill } else { Glyph::Star },
                                    if on { 0xe19d22 } else { MUTED },
                                )
                                .on_click(cx.listener(
                                    move |this, _, w, cx| {
                                        this.invoke(
                                            Command::FavoriteProject { id, favorite: !on },
                                            w,
                                            cx,
                                        )
                                    },
                                )),
                            )
                            .child(button("打开文件夹", FOLDER).on_click(cx.listener(
                                move |this, _, w, cx| {
                                    this.invoke(Command::OpenProjectTab { id }, w, cx)
                                },
                            )))
                            .child(button("在终端打开 CMD", TERM).on_click(cx.listener(
                                move |this, _, w, cx| this.project_cmd(shell_dir.clone(), w, cx),
                            )))
                            .child(button("在内置编辑器中打开", CODE).on_click(cx.listener(
                                move |this, _, w, cx| {
                                    this.invoke(Command::AddEditorProject { id }, w, cx)
                                },
                            )))
                            .child(button("更多操作", MORE).on_click(cx.listener(
                                move |this, _, _, cx| {
                                    this.project_more =
                                        (this.project_more != Some(id)).then_some(id);
                                    cx.notify();
                                },
                            ))),
                    ),
            )
            .when(self.project_more == Some(id), |d| {
                d.child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .justify_end()
                        .pb_2()
                        .gap_1()
                        .child(icon_button("分组", Glyph::FolderCode, ACCENT).on_click(
                            cx.listener(move |this, _, w, cx| {
                                if let Some(p) = this.projects.iter().find(|p| p.id == id) {
                                    this.grouping = Some(id);
                                    this.machine_field
                                        .update(cx, |s, cx| s.set_value(p.machine.clone(), w, cx));
                                    this.workspace_field.update(cx, |s, cx| {
                                        s.set_value(p.workspace.clone(), w, cx)
                                    });
                                    cx.notify()
                                }
                            }),
                        ))
                        .child(action("启动设置", ACCENT).on_click(cx.listener(
                            move |this, _, w, cx| {
                                this.invoke(Command::OpenProjectLauncher { id }, w, cx)
                            },
                        )))
                        .child(action("打开目录", ACCENT).on_click(cx.listener(
                            move |this, _, _, cx| {
                                if Path::new(&path).is_dir() {
                                    cx.open_with_system(Path::new(&path))
                                } else {
                                    this.error = Some("目录不存在或不可用".into());
                                    cx.notify()
                                }
                            },
                        )))
                        .child(action("移出列表", MUTED).on_click(cx.listener(
                            move |this, _, w, cx| this.invoke(Command::UnlinkProject { id }, w, cx),
                        ))),
                )
            })
    }
}
