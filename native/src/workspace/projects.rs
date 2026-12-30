use super::*;
use crate::workspace::appearance as palette;
use anyhow::{Result, bail};
use assistant_core::branch::{self, Branch};
use serde_json::{Value, json};
use std::path::Path;
mod launcher;
mod table;

#[derive(Default, serde::Serialize, serde::Deserialize)]
pub(super) enum Pins {
    #[default]
    Automatic,
    Recent,
    Fixed(Vec<i64>),
}
pub(super) use launcher::Dialog;

fn project_name(p: &assistant_core::Project) -> &str {
    if p.display_name.is_empty() {
        Path::new(&p.path)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or(&p.path)
    } else {
        &p.display_name
    }
}

fn validate_editor(path: &Path) -> Result<()> {
    if !path.is_absolute()
        || !path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("exe"))
        || !path.is_file()
    {
        bail!("请选择已安装编辑器的 .exe 文件")
    }
    Ok(())
}

impl Workspace {
    fn set_editor(&mut self, path: Option<&Path>) -> Result<()> {
        let name = if let Some(path) = path {
            validate_editor(path)?;
            Some(
                path.to_str()
                    .ok_or_else(|| anyhow::anyhow!("路径编码不受支持"))?
                    .to_owned(),
            )
        } else {
            None
        };
        self.store
            .set_preference("external_editor", name.as_deref().unwrap_or_default())?;
        self.external_editor = name;
        Ok(())
    }

    pub(super) fn editor_settings(&self, cx: &mut Context<Self>) -> Div {
        div()
            .flex()
            .items_center()
            .gap_3()
            .child(palette::tr("项目编辑器"))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_color(palette::ink(MUTED))
                    .child(
                        self.external_editor
                            .clone()
                            .unwrap_or_else(|| palette::tr("可选择 VS Code 等本机程序").into()),
                    ),
            )
            .child(
                action("选择程序", ACCENT).on_click(cx.listener(|_, _, _, cx| {
                    let picker = cx.prompt_for_paths(PathPromptOptions {
                        files: true,
                        directories: false,
                        multiple: false,
                        prompt: Some("选择编辑器 .exe".into()),
                    });
                    cx.spawn(async move |weak, cx| {
                        if let Ok(Ok(Some(paths))) = picker.await
                            && let Some(path) = paths.first()
                        {
                            let _ = weak.update(cx, |this, cx| {
                                this.error =
                                    this.set_editor(Some(path)).err().map(|e| e.to_string());
                                cx.notify()
                            });
                        }
                    })
                    .detach()
                })),
            )
            .when(self.external_editor.is_some(), |d| {
                d.child(
                    action("清除", MUTED).on_click(cx.listener(|this, _, _, cx| {
                        this.error = this.set_editor(None).err().map(|e| e.to_string());
                        cx.notify()
                    })),
                )
            })
    }

    fn branch_info(&self, id: i64) -> (&'static str, &str) {
        match self.branches.get(&id) {
            None => ("unknown", ""),
            Some(None) => ("loading", "正在读取…"),
            Some(Some(Branch::Named(name))) => ("branch", name),
            Some(Some(Branch::Detached)) => ("detached", "分离 HEAD"),
            Some(Some(Branch::NoRepository)) => ("no_repository", "非 Git 根目录"),
            Some(Some(Branch::MissingGit)) => ("missing_git", "未找到 Git"),
            Some(Some(Branch::Unavailable)) => ("unavailable", "无法读取分支"),
        }
    }

    pub(super) fn project_json(&self, p: &assistant_core::Project) -> Value {
        let (status, label) = self.branch_info(p.id);
        json!({"id":p.id, "path":p.path, "display_name": p.display_name, "last_opened": p.last_opened,
            "launcher":match p.editor.as_deref() {None=>"default",Some("")=>"folder",Some(_)=>"editor"}, "favorite":p.favorite,"mapped":p.mapped,"machine":p.machine,"workspace":p.workspace,
               "git":{"status":status, "branch":(status=="branch").then_some(label)}})
    }

    pub(super) fn refresh_branch(&mut self, id: i64, cx: &mut Context<Self>) -> Result<Value> {
        let Some(project) = self.projects.iter().find(|p| p.id == id) else {
            bail!("项目不存在");
        };
        if !matches!(self.branches.get(&id), Some(None)) {
            let requested = project.path.clone();
            let path = project.path.clone();
            let (tx, rx) = async_channel::bounded(1);
            std::thread::Builder::new().spawn(move || {
                let _ = tx.send_blocking(branch::current(Path::new(&path)));
            })?;
            self.branches.insert(id, None);
            cx.spawn(async move |weak, cx| {
                let result = rx.recv().await.unwrap_or(Branch::Unavailable);
                let _ = weak.update(cx, |this, cx| {
                    // Project IDs never repeat. Unlink drops the pending slot.
                    if this
                        .projects
                        .iter()
                        .any(|p| p.id == id && p.path == requested)
                        && let Some(slot @ None) = this.branches.get_mut(&id)
                    {
                        *slot = Some(result);
                        cx.notify();
                    }
                });
            })
            .detach();
            self.error = None;
            cx.notify();
        }
        Ok(json!({"id":id, "status":"loading"}))
    }

    pub(super) fn project_command(&mut self, op: Command, cx: &mut Context<Self>) -> Result<Value> {
        use Command::*;
        anyhow::ensure!(
            self.project_dialog.is_none()
                || matches!(
                    op,
                    MachineProfiles {} | ListProjects {} | RefreshProjectBranch { .. }
                ),
            "请先关闭项目弹窗"
        );
        if matches!(
            op,
            SelectMachine { .. } | RenameMachine { .. } | MapProject { .. } | UnlinkProject { .. }
        ) {
            anyhow::ensure!(
                !self.picker.as_ref().is_some_and(|p| p.switching),
                "正在切换分支"
            );
            self.picker = None;
        }
        let id = match op {
            MachineProfiles {} => {
                return Ok(json!({"active":self.profile,"profiles":self.profile_names}));
            }
            RenameMachine { name, new_name } => {
                self.store.rename_profile(&name, &new_name)?;
                self.profile_names = self.store.profiles()?;
                if self.profile == name {
                    self.profile = new_name;
                }
                self.error = None;
                cx.notify();
                return Ok(json!({"active":self.profile,"profiles":self.profile_names}));
            }
            SelectMachine { name, create } => {
                self.store.select_profile(&name, create)?;
                self.profile_names = self.store.profiles()?;
                self.profile = name;
                self.reload_project_pins();
                self.projects = self.store.projects()?;
                self.branches.clear();
                self.grouping = None;
                self.error = None;
                cx.notify();
                return Ok(json!({"active":self.profile,"profiles":self.profile_names}));
            }
            MapProject { id, path } => {
                self.store.map_path(id, path.as_deref())?;
                self.branches.remove(&id);
                self.grouping = None;
                id
            }
            ListProjects {} => {
                return Ok(Value::Array(
                    self.projects.iter().map(|p| self.project_json(p)).collect(),
                ));
            }
            RefreshProjectBranch { id } => return self.refresh_branch(id, cx),
            GroupProject {
                id,
                machine,
                workspace,
            } => {
                self.store.group_project(id, &machine, &workspace)?;
                self.grouping = None;
                id
            }
            AddProject { path } => self.store.add_project(&path)?,
            FavoriteProject { id, favorite } => {
                self.store.favorite_project(id, favorite)?;
                id
            }
            UnlinkProject { id } => {
                self.store.unlink_project(id)?;
                self.project_more = None;
                if self.grouping == Some(id) {
                    self.grouping = None
                }
                self.branches.remove(&id);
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
        let mut rows: Vec<_> = self
            .projects
            .iter()
            .filter(|p| {
                (self.page != Page::Favorites || p.favorite)
                    && (p.display_name.to_lowercase().contains(&query)
                        || p.path.to_lowercase().contains(&query)
                        || p.machine.to_lowercase().contains(&query)
                        || p.workspace.to_lowercase().contains(&query)
                        || matches!(self.branches.get(&p.id), Some(Some(Branch::Named(name)))
                            if name.to_lowercase().contains(&query)))
            })
            .collect();
        use assistant_protocol::ProjectOrder;
        match self.project_order {
            ProjectOrder::Default => {}
            ProjectOrder::Oldest => rows.sort_by_key(|p| (p.last_opened.is_none(), p.last_opened)),
            ProjectOrder::Recent => rows.sort_by_key(|p| std::cmp::Reverse(p.last_opened)),
            ProjectOrder::Name => rows.sort_by_cached_key(|p| project_name(p).to_lowercase()),
            ProjectOrder::Path => rows.sort_by_cached_key(|p| p.path.to_lowercase()),
        }
        rows
    }

    pub(super) fn project_list(
        &self,
        narrow: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        use assistant_protocol::ProjectOrder;
        let favorites = self.page == Page::Favorites;
        let rows = self.filtered_projects(cx);
        let filtered = !self.search.read(cx).value().trim().is_empty();
        div()
            .flex()
            .flex_col()
            .h_full()
            .gap_2()
            .child(self.project_toolbar(rows.len(), narrow, cx))
            .when(self.project_options, |d| {
                d.child(
                    div().flex().flex_wrap().items_center().gap_1().children(
                        [
                            (ProjectOrder::Default, "收藏优先"),
                            (ProjectOrder::Recent, "最近启动"),
                            (ProjectOrder::Name, "项目名称"),
                            (ProjectOrder::Path, "项目路径"),
                        ]
                        .map(|(order, label)| {
                            let selected = self.project_order == order;
                            div()
                                .rounded_lg()
                                .when(selected, |d| d.bg(palette::ink(TINT)))
                                .child(
                                    action(label, if selected { ACCENT } else { MUTED }).on_click(
                                        cx.listener(move |this, _, w, cx| {
                                            this.invoke(Command::SortProjects { order }, w, cx)
                                        }),
                                    ),
                                )
                        }),
                    ),
                )
                .child(
                    div()
                        .id("profiles")
                        .flex()
                        .h(px(38.))
                        .items_center()
                        .gap_2()
                        .overflow_x_scroll()
                        .child(
                            div()
                                .w(px(138.))
                                .flex_shrink_0()
                                .child(Input::new(&self.profile_input).id("new-machine")),
                        )
                        .child(action("新建档案", ACCENT).on_click(cx.listener(
                            |this, _, w, cx| {
                                let name = this.profile_input.read(cx).value().trim().to_string();
                                this.invoke(Command::SelectMachine { name, create: true }, w, cx);
                                if this.error.is_none() {
                                    this.profile_input
                                        .update(cx, |s, cx| s.set_value("", w, cx))
                                }
                            },
                        )))
                        .when(!self.profile_names.is_empty(), |d| {
                            d.child(action("管理档案", ACCENT).on_click(
                                cx.listener(|this, _, w, cx| this.manage_profiles(w, cx)),
                            ))
                        })
                        .children(
                            std::iter::once(String::new())
                                .chain(self.profile_names.iter().cloned())
                                .enumerate()
                                .map(|(i, name)| {
                                    div()
                                        .id(("profile", i))
                                        .flex_shrink_0()
                                        .rounded_lg()
                                        .px_2()
                                        .py_1()
                                        .text_sm()
                                        .cursor_pointer()
                                        .when(name == self.profile, |d| {
                                            d.bg(palette::ink(TINT))
                                                .text_color(palette::ink(ACCENT))
                                        })
                                        .child(if name.is_empty() {
                                            "原始路径".to_owned()
                                        } else {
                                            name.clone()
                                        })
                                        .on_click(cx.listener(move |this, _, w, cx| {
                                            this.invoke(
                                                Command::SelectMachine {
                                                    name: name.clone(),
                                                    create: false,
                                                },
                                                w,
                                                cx,
                                            )
                                        }))
                                }),
                        ),
                )
            })
            .when(self.projects.iter().any(|p| !p.workspace.is_empty()), |d| {
                d.child(
                    div()
                        .id("workspace-shortcuts")
                        .flex()
                        .gap_2()
                        .items_center()
                        .h(px(36.))
                        .overflow_x_scroll()
                        .child(
                            div()
                                .text_sm()
                                .text_color(palette::ink(MUTED))
                                .child(palette::tr("打开工作区")),
                        )
                        .children(
                            self.projects
                                .iter()
                                .map(|p| p.workspace.clone())
                                .filter(|v| !v.is_empty())
                                .collect::<std::collections::BTreeSet<_>>()
                                .into_iter()
                                .enumerate()
                                .map(|(i, name)| {
                                    div()
                                        .id(("workspace-open", i))
                                        .flex_shrink_0()
                                        .rounded_lg()
                                        .px_2()
                                        .py_1()
                                        .text_sm()
                                        .bg(palette::ink(TINT))
                                        .text_color(palette::ink(ACCENT))
                                        .cursor_pointer()
                                        .child(name.clone())
                                        .on_click(cx.listener(move |this, _, w, cx| {
                                            this.invoke(
                                                Command::OpenWorkspace { name: name.clone() },
                                                w,
                                                cx,
                                            )
                                        }))
                                }),
                        ),
                )
            })
            .when_some(self.grouping, |d, id| {
                let path = self
                    .projects
                    .iter()
                    .find(|p| p.id == id)
                    .map(|p| p.path.clone())
                    .unwrap_or_default();
                d.child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(div().flex_1().min_w_0().truncate().text_sm().child(path))
                        .child(
                            div()
                                .w(px(136.))
                                .child(Input::new(&self.machine_field).id("machine")),
                        )
                        .child(
                            div()
                                .w(px(136.))
                                .child(Input::new(&self.workspace_field).id("workspace")),
                        )
                        .when(!self.profile.is_empty(), |d| {
                            d.child(action("映射目录", ACCENT).on_click(cx.listener(
                                move |this, _, w, cx| {
                                    let profile = this.profile.clone();
                                    let picker = cx.prompt_for_paths(PathPromptOptions {
                                        files: false,
                                        directories: true,
                                        multiple: false,
                                        prompt: Some("选择当前电脑的项目路径".into()),
                                    });
                                    cx.spawn_in(w, async move |weak, cx| {
                                        if let Ok(Ok(Some(paths))) = picker.await
                                            && let Some(path) =
                                                paths.first().and_then(|p| p.to_str())
                                        {
                                            let _ = weak.update_in(cx, |this, w, cx| {
                                                if this.profile == profile
                                                    && this.grouping == Some(id)
                                                {
                                                    this.invoke(
                                                        Command::MapProject {
                                                            id,
                                                            path: Some(path.to_owned()),
                                                        },
                                                        w,
                                                        cx,
                                                    )
                                                }
                                            });
                                        }
                                    })
                                    .detach()
                                },
                            )))
                        })
                        .when(self.projects.iter().any(|p| p.id == id && p.mapped), |d| {
                            d.child(action("取消映射", MUTED).on_click(cx.listener(
                                move |this, _, w, cx| {
                                    this.invoke(Command::MapProject { id, path: None }, w, cx)
                                },
                            )))
                        })
                        .child(action("保存分组", ACCENT).on_click(cx.listener(
                            move |this, _, w, cx| {
                                let machine = this.machine_field.read(cx).value().to_string();
                                let workspace = this.workspace_field.read(cx).value().to_string();
                                this.invoke(
                                    Command::GroupProject {
                                        id,
                                        machine,
                                        workspace,
                                    },
                                    w,
                                    cx,
                                )
                            },
                        )))
                        .child(
                            action("取消", MUTED).on_click(cx.listener(|this, _, _, cx| {
                                this.grouping = None;
                                cx.notify()
                            })),
                        ),
                )
            })
            .child(
                div()
                    .id("projects")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .child(self.frequent_cards(narrow, cx))
                    .when(!rows.is_empty(), |d| {
                        d.child(self.project_columns(narrow, cx))
                    })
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
                                        .text_color(palette::ink(ACCENT)),
                                )
                                .child(div().font_weight(FontWeight::SEMIBOLD).child(if filtered {
                                    "没有匹配的项目"
                                } else if favorites {
                                    "还没有收藏项目"
                                } else {
                                    "添加本地项目"
                                }))
                                .child(div().text_sm().text_color(palette::ink(MUTED)).child(
                                    if filtered {
                                        "试试其他名称、路径或已读取的分支"
                                    } else if favorites {
                                        "在全部项目中点击星标即可收藏"
                                    } else {
                                        "选择一个文件夹，只保存目录位置，不复制文件"
                                    },
                                )),
                        )
                    })
                    .children(
                        rows.into_iter()
                            .enumerate()
                            .map(|(i, p)| self.project_line(p, i, narrow, cx)),
                    ),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::validate_editor;
    #[test]
    fn only_absolute_executables() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("editor.exe");
        assert!(validate_editor(&file).is_err());
        std::fs::write(&file, []).unwrap();
        assert!(validate_editor(&file).is_ok());
        assert!(validate_editor(std::path::Path::new("editor.exe")).is_err());
        assert!(validate_editor(&std::env::current_dir().unwrap().join("Cargo.toml")).is_err());
    }
}
