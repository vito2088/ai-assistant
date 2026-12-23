use super::*;
use anyhow::{Result, bail};
use serde_json::{Value, json};
use std::path::Path;

impl Workspace {
    pub(super) fn project_command(&mut self, op: Command, cx: &mut Context<Self>) -> Result<Value> {
        use Command::*;
        let id = match op {
            ListProjects {} => {
                return Ok(Value::Array(
                    self.projects
                        .iter()
                        .map(|p| {
                            json!({
                                "id":p.id,"path":p.path,"favorite":p.favorite
                            })
                        })
                        .collect(),
                ));
            }
            AddProject { path } => self.store.add_project(&path)?,
            FavoriteProject { id, favorite } => {
                self.store.favorite_project(id, favorite)?;
                id
            }
            UnlinkProject { id } => {
                self.store.unlink_project(id)?;
                id
            }
            _ => bail!("未知项目操作"),
        };
        self.projects = self.store.projects()?;
        self.error = None;
        cx.notify();
        Ok(json!({"id":id}))
    }

    fn select_folder(&self, cx: &mut Context<Self>) {
        let picker = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("添加项目".into()),
        });
        cx.spawn(async move |weak, cx| {
            let result = picker.await;
            let _ = weak.update(cx, |this, cx| {
                let path = match result {
                    Ok(Ok(Some(paths))) => paths.into_iter().next(),
                    Ok(Ok(None)) => return,
                    _ => {
                        this.error = Some("无法打开文件夹选择器".into());
                        cx.notify();
                        return;
                    }
                };
                let Some(path) = path.and_then(|p| p.to_str().map(str::to_owned)) else {
                    return;
                };
                if let Err(e) = this.project_command(Command::AddProject { path }, cx) {
                    this.error = Some(e.to_string());
                } else if this.page == Page::Favorites {
                    this.page = Page::Workbench;
                    this.last_project = Page::Workbench;
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn filtered_projects(&self, cx: &App) -> Vec<&assistant_core::Project> {
        let query = self.search.read(cx).value().trim().to_lowercase();
        self.projects
            .iter()
            .filter(|p| {
                (self.page != Page::Favorites || p.favorite)
                    && p.path.to_lowercase().contains(&query)
            })
            .collect()
    }

    pub(super) fn project_list(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let favorites = self.page == Page::Favorites;
        let rows = self.filtered_projects(cx);
        let filtered = !self.search.read(cx).value().trim().is_empty();
        div()
            .flex()
            .flex_col()
            .h_full()
            .gap_3()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .py_2()
                    .child(
                        div()
                            .text_sm()
                            .text_color(rgb(MUTED))
                            .child(format!("本机   ·   {} 个项目", rows.len())),
                    )
                    .child(
                        div().w(px(205.)).child(
                            Input::new(&self.search)
                                .id("project-search")
                                .aria_label("搜索名称或路径")
                                .prefix(Icon::new(IconName::Search).size(px(15.)))
                                .cleanable(true),
                        ),
                    )
                    .child(
                        primary("添加项目")
                            .on_click(cx.listener(|this, _, _, cx| this.select_folder(cx))),
                    ),
            )
            .child(
                div()
                    .id("projects")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .when(rows.is_empty(), |d| {
                        d.child(
                            div()
                                .size_full()
                                .flex()
                                .flex_col()
                                .gap_3()
                                .justify_center()
                                .items_center()
                                .child(
                                    Icon::new(Glyph::FolderCode)
                                        .size(px(44.))
                                        .text_color(rgb(ACCENT)),
                                )
                                .child(div().font_weight(FontWeight::SEMIBOLD).child(if filtered {
                                    "没有匹配的项目"
                                } else if favorites {
                                    "还没有收藏项目"
                                } else {
                                    "添加本地项目"
                                }))
                                .child(div().text_sm().text_color(rgb(MUTED)).child(if filtered {
                                    "试试其他名称或路径"
                                } else if favorites {
                                    "在全部项目中点击星标即可收藏"
                                } else {
                                    "选择一个文件夹，只保存目录位置，不复制文件"
                                })),
                        )
                    })
                    .children(rows.into_iter().map(|p| {
                        let id = p.id;
                        let on = p.favorite;
                        let path = p.path.clone();
                        let name = Path::new(&path)
                            .file_name()
                            .and_then(|s| s.to_str())
                            .unwrap_or(&path)
                            .to_owned();
                        div()
                            .id(("project", id as u64))
                            .flex()
                            .items_center()
                            .gap_2()
                            .py_3()
                            .px_2()
                            .border_b_1()
                            .border_color(rgb(LINE))
                            .child(
                                Icon::new(Glyph::FolderCode)
                                    .size(px(23.))
                                    .text_color(rgb(ACCENT)),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .child(
                                        div()
                                            .truncate()
                                            .text_sm()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child(name),
                                    )
                                    .child(
                                        div()
                                            .truncate()
                                            .text_xs()
                                            .text_color(rgb(MUTED))
                                            .child(path.clone()),
                                    ),
                            )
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
                            .child(action("打开目录", ACCENT).on_click(cx.listener(
                                move |this, _, _, cx| {
                                    if Path::new(&path).is_dir() {
                                        cx.open_with_system(Path::new(&path));
                                    } else {
                                        this.error = Some("目录不存在或不可用".into());
                                        cx.notify();
                                    }
                                },
                            )))
                            .child(action("移出列表", MUTED).on_click(cx.listener(
                                move |this, _, w, cx| {
                                    this.invoke(Command::UnlinkProject { id }, w, cx)
                                },
                            )))
                    })),
            )
    }
}
