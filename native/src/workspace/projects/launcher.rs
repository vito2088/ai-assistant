use super::*;
use anyhow::{Context as _, ensure};

enum Mode {
    Pins(Vec<i64>),
    Profile(String),
    Delete(String),
    Launcher {
        id: i64,
        directory: String,
        editor: Option<String>,
    },
}

pub(in crate::workspace) struct Dialog {
    mode: Mode,
    field: Entity<InputState>,
    error: Option<String>,
}

impl Workspace {
    fn open_project_dialog(&mut self, mode: Mode, w: &mut Window, cx: &mut Context<Self>) {
        let name = match &mode {
            Mode::Profile(name) => name.clone(),
            Mode::Delete(_) | Mode::Pins(_) => String::new(),
            Mode::Launcher { id, .. } => self
                .projects
                .iter()
                .find(|p| p.id == *id)
                .map(|p| p.display_name.clone())
                .unwrap_or_default(),
        };
        let field = cx.new(|cx| InputState::new(w, cx).placeholder("留空使用目录名"));
        field.update(cx, |input, cx| {
            input.set_value(name, w, cx);
            input.focus(w, cx);
        });
        self.project_dialog = Some(Dialog {
            mode,
            field,
            error: None,
        });
        self.grouping = None;
        self.error = None;
        cx.notify();
    }

    pub(super) fn manage_profiles(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let name = if self.profile.is_empty() {
            let Some(name) = self.profile_names.first() else {
                return;
            };
            name.clone()
        } else {
            self.profile.clone()
        };
        self.open_project_dialog(Mode::Profile(name), w, cx);
    }

    fn dialog_state(&self) -> Value {
        match self.project_dialog.as_ref() {
            None => json!({"open":false}),
            Some(d) => {
                let (kind, id) = match &d.mode {
                    Mode::Pins(ids) => {
                        return json!({"open":true,"kind":"pins","ids":ids,"failed":d.error.is_some()});
                    }
                    Mode::Profile(_) => ("profile", None),
                    Mode::Delete(_) => ("delete_profile", None),
                    Mode::Launcher { id, .. } => ("launcher", Some(*id)),
                };
                json!({"open":true,"kind":kind,"id":id,"failed":d.error.is_some()})
            }
        }
    }

    pub(in crate::workspace) fn project_dialog_command(
        &mut self,
        op: Command,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<Value> {
        match op {
            Command::ProjectDialogState {} => {}
            Command::SetProjectPin { id, selected } => {
                let Some(Dialog {
                    mode: Mode::Pins(ids),
                    error,
                    ..
                }) = self.project_dialog.as_mut()
                else {
                    bail!("请先打开常用项目管理");
                };
                ensure!(self.projects.iter().any(|p| p.id == id), "项目不存在");
                if selected && !ids.contains(&id) {
                    ensure!(ids.len() < 3, "最多选择 3 个项目");
                    ids.push(id);
                } else if !selected {
                    ids.retain(|old| *old != id);
                }
                *error = None;
                cx.notify();
            }
            Command::CloseProjectDialog {} => {
                if self.project_dialog.take().is_some() {
                    self.search.update(cx, |s, cx| s.focus(w, cx));
                    cx.notify();
                }
            }
            _ => {
                ensure!(
                    matches!(self.page, Page::Workbench | Page::Favorites)
                        && self.picker.is_none()
                        && self.project_dialog.is_none(),
                    "请先进入项目管理并关闭已有弹窗"
                );
                let mode = match op {
                    Command::ManageProjectPins {} => {
                        Mode::Pins(self.pinned_projects().iter().map(|p| p.id).collect())
                    }
                    Command::OpenProjectLauncher { id } => {
                        let p = self
                            .projects
                            .iter()
                            .find(|p| p.id == id)
                            .context("项目不存在")?;
                        Mode::Launcher {
                            id,
                            directory: p.path.clone(),
                            editor: p.editor.clone(),
                        }
                    }
                    Command::PromptDeleteMachine { name } => {
                        ensure!(
                            name != self.profile && self.profile_names.contains(&name),
                            "请选择非当前电脑档案"
                        );
                        Mode::Delete(name)
                    }
                    _ => bail!("不支持的操作"),
                };
                self.open_project_dialog(mode, w, cx);
            }
        }
        Ok(self.dialog_state())
    }

    fn choose_launch_path(&mut self, program: bool, cx: &mut Context<Self>) {
        let Some(d) = &self.project_dialog else {
            return;
        };
        let field = d.field.clone();
        let picker = cx.prompt_for_paths(PathPromptOptions {
            files: program,
            directories: !program,
            multiple: false,
            prompt: Some(
                if program {
                    "选择本机编辑器 .exe"
                } else {
                    "选择项目目录"
                }
                .into(),
            ),
        });
        cx.spawn(async move |weak, cx| {
            let result = picker.await;
            let _ = weak.update(cx, |this, cx| {
                let Some(d) = this.project_dialog.as_mut().filter(|d| d.field == field) else {
                    return;
                };
                let Mode::Launcher {
                    directory, editor, ..
                } = &mut d.mode
                else {
                    return;
                };
                d.error = (|| -> Result<()> {
                    let Ok(Ok(paths)) = result else {
                        bail!("无法打开系统选择器")
                    };
                    let Some(path) = paths.and_then(|v| v.into_iter().next()) else {
                        return Ok(());
                    };
                    let path = path.to_str().context("路径编码不受支持")?;
                    let path = path.strip_prefix(r"\\?\").unwrap_or(path);
                    ensure!(
                        !cfg!(windows) || !path.starts_with(['\\', '/']),
                        "请选择本机路径"
                    );
                    if program {
                        validate_editor(Path::new(path))?;
                        *editor = Some(path.to_owned());
                    } else {
                        ensure!(Path::new(path).is_dir(), "目录不可用");
                        *directory = path.to_owned();
                    }
                    Ok(())
                })()
                .err()
                .map(|e| e.to_string());
                cx.notify();
            });
        })
        .detach();
    }

    fn finish_project_dialog(
        &mut self,
        field: &Entity<InputState>,
        launch: bool,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(mut d) = self.project_dialog.take() else {
            return;
        };
        if d.field != *field {
            self.project_dialog = Some(d);
            return;
        }
        let result = (|| -> Result<()> {
            let name = d.field.read(cx).value().trim().to_owned();
            match &d.mode {
                Mode::Pins(ids) => {
                    let pins = if launch {
                        Pins::Recent
                    } else {
                        Pins::Fixed(ids.clone())
                    };
                    self.store.set_preference(
                        &format!("project_pins:{}", self.profile),
                        &serde_json::to_string(&pins)?,
                    )?;
                    self.project_pins = pins;
                }
                Mode::Profile(old) => {
                    self.project_command(
                        Command::RenameMachine {
                            name: old.clone(),
                            new_name: name,
                        },
                        cx,
                    )?;
                }
                Mode::Delete(old) => {
                    self.store.delete_profile(old)?;
                    self.profile_names = self.store.profiles()?;
                }
                Mode::Launcher {
                    id,
                    directory,
                    editor,
                } => {
                    let old = self
                        .projects
                        .iter()
                        .find(|p| p.id == *id)
                        .context("项目已移出")?;
                    let changed = old.path != *directory;
                    self.store.save_project_launcher(
                        *id,
                        &self.profile,
                        directory,
                        &name,
                        editor.as_deref(),
                    )?;
                    self.projects = self.store.projects()?;
                    if changed {
                        self.branches.remove(id);
                    }
                    if launch {
                        let p = self
                            .projects
                            .iter()
                            .find(|p| p.id == *id)
                            .context("项目已移出")?;
                        let dir = Path::new(&p.path);
                        ensure!(
                            dir.is_absolute() && dir.is_dir(),
                            "配置已保存，项目目录不可用"
                        );
                        if let Some(program) = p
                            .editor
                            .as_ref()
                            .or(self.external_editor.as_ref())
                            .filter(|s| !s.is_empty())
                        {
                            validate_editor(Path::new(program))?;
                            std::process::Command::new(program)
                                .arg(dir)
                                .spawn()
                                .context("配置已保存，编辑器启动失败")?;
                        } else {
                            cx.open_with_system(dir);
                        }
                        self.store.mark_project_opened(*id, &self.profile)?;
                        self.projects = self.store.projects()?;
                    }
                }
            }
            Ok(())
        })();
        if let Err(err) = result {
            d.error = Some(err.to_string());
            self.project_dialog = Some(d);
        } else {
            self.search.update(cx, |s, cx| s.focus(w, cx));
        }
        cx.notify();
    }

    pub(in crate::workspace) fn project_overlay(
        &self,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let d = self.project_dialog.as_ref()?;
        let mut content = div().flex().flex_col().gap_2().text_sm();
        let (title, submit) = match &d.mode {
            Mode::Pins(ids) => {
                content = content.child(
                    div()
                        .text_xs()
                        .text_color(palette::ink(MUTED))
                        .child(palette::tr("最多选择 3 个项目，按勾选顺序显示")),
                );
                for p in &self.projects {
                    let id = p.id;
                    let rank = ids.iter().position(|v| *v == id);
                    let selected = rank.is_some();
                    let enabled = selected || ids.len() < 3;
                    content = content.child(
                        div()
                            .id(("pin-project", id as u64))
                            .test_support()
                            .flex()
                            .items_center()
                            .gap_2()
                            .p_2()
                            .rounded_lg()
                            .when(selected, |d| d.bg(palette::ink(TINT)))
                            .when(!enabled, |d| d.opacity(0.5))
                            .when(enabled, |d| {
                                d.cursor_pointer().hover(|s| s.bg(palette::ink(TINT)))
                            })
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .size(px(22.))
                                    .rounded_md()
                                    .border_1()
                                    .border_color(palette::ink(if selected {
                                        ACCENT
                                    } else {
                                        LINE
                                    }))
                                    .text_color(palette::ink(ACCENT))
                                    .child(rank.map(|v| (v + 1).to_string()).unwrap_or_default()),
                            )
                            .child(
                                div()
                                    .min_w_0()
                                    .flex_1()
                                    .child(div().truncate().child(project_name(p).to_owned()))
                                    .child(
                                        div()
                                            .truncate()
                                            .text_xs()
                                            .text_color(palette::ink(MUTED))
                                            .child(p.path.clone()),
                                    ),
                            )
                            .on_click(cx.listener(move |this, _, w, cx| {
                                if enabled {
                                    this.invoke(
                                        Command::SetProjectPin {
                                            id,
                                            selected: !selected,
                                        },
                                        w,
                                        cx,
                                    )
                                }
                            })),
                    );
                }
                (palette::tr("管理常用项目"), "保存")
            }
            Mode::Profile(selected) => {
                let mut tabs = div().flex().flex_wrap().gap_1();
                for (i, name) in self.profile_names.iter().cloned().enumerate() {
                    tabs = tabs.child(
                        div()
                            .id(("manage-profile", i))
                            .px_2()
                            .py_1()
                            .rounded_md()
                            .cursor_pointer()
                            .when(name == *selected, |d| {
                                d.bg(palette::ink(TINT)).text_color(palette::ink(ACCENT))
                            })
                            .child(if name == self.profile {
                                format!("{name} · 当前")
                            } else {
                                name.clone()
                            })
                            .on_click(cx.listener(move |this, _, w, cx| {
                                this.open_project_dialog(Mode::Profile(name.clone()), w, cx)
                            })),
                    );
                }
                let name = selected.clone();
                content = content
                    .child(tabs)
                    .child("档案名称")
                    .child(Input::new(&d.field).id("rename-machine"))
                    .when(name != self.profile, |d| {
                        d.child(action("删除档案", RED).on_click(cx.listener(
                            move |this, _, w, cx| {
                                this.open_project_dialog(Mode::Delete(name.clone()), w, cx)
                            },
                        )))
                    })
                    .when(selected == &self.profile, |d| {
                        d.child(
                            div()
                                .text_xs()
                                .text_color(palette::ink(MUTED))
                                .child("删除当前档案前，请先切换到原始路径或其他档案。"),
                        )
                    });
                ("管理电脑档案", "保存名称")
            }
            Mode::Delete(name) => {
                content = content.child(format!(
                    "删除「{name}」及其目录映射和启动配置？项目列表与磁盘文件将保留。"
                ));
                ("删除电脑档案", "确认删除档案")
            }
            Mode::Launcher {
                directory, editor, ..
            } => {
                let label = match editor.as_deref() {
                    None => format!(
                        "默认 · {}",
                        self.external_editor.as_deref().unwrap_or("系统文件夹")
                    ),
                    Some("") => "系统文件夹".into(),
                    Some(exe) => exe.to_owned(),
                };
                content = content
                    .child(div().text_xs().text_color(palette::ink(MUTED)).child(
                        if self.profile.is_empty() {
                            "原始路径 · 更换目录会影响未单独映射的档案".to_owned()
                        } else {
                            format!("当前电脑档案 · {}", self.profile)
                        },
                    ))
                    .child("项目名称")
                    .child(Input::new(&d.field).id("launcher-name"))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child("项目目录")
                            .child(action("更换目录", ACCENT).on_click(
                                cx.listener(|this, _, _, cx| this.choose_launch_path(false, cx)),
                            )),
                    )
                    .child(
                        div()
                            .text_color(palette::ink(MUTED))
                            .child(directory.clone()),
                    )
                    .child("打开方式")
                    .child(div().text_color(palette::ink(MUTED)).child(label))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_1()
                            .child(action("沿用默认", ACCENT).on_click(
                                cx.listener(|this, _, _, cx| this.set_project_program(None, cx)),
                            ))
                            .child(action("系统文件夹", ACCENT).on_click(cx.listener(
                                |this, _, _, cx| this.set_project_program(Some(String::new()), cx),
                            )))
                            .child(action("选择编辑器", ACCENT).on_click(
                                cx.listener(|this, _, _, cx| this.choose_launch_path(true, cx)),
                            )),
                    );
                ("项目启动设置", "保存设置")
            }
        };
        let field = d.field.clone();
        let launch_field = field.clone();
        let recent_field = field.clone();
        let remove = matches!(d.mode, Mode::Delete(_));
        let panel = div()
            .w(px(480.))
            .max_w(relative(0.94))
            .max_h(relative(0.94))
            .p_4()
            .shadow_lg()
            .rounded_xl()
            .border_1()
            .border_color(palette::ink(LINE))
            .bg(palette::surface())
            .flex()
            .flex_col()
            .gap_3()
            .child(div().font_weight(FontWeight::SEMIBOLD).child(title))
            .child(
                div()
                    .id("project-options")
                    .min_h_0()
                    .overflow_y_scroll()
                    .child(content),
            )
            .when_some(d.error.clone(), |d, error| {
                d.child(div().text_sm().text_color(palette::ink(RED)).child(error))
            })
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .justify_end()
                    .gap_2()
                    .child(
                        action("取消", MUTED).on_click(cx.listener(|this, _, w, cx| {
                            this.invoke(Command::CloseProjectDialog {}, w, cx)
                        })),
                    )
                    .child(confirmation_button(submit, remove).on_click(cx.listener(
                        move |this, _, w, cx| this.finish_project_dialog(&field, false, w, cx),
                    )))
                    .when(matches!(d.mode, Mode::Pins(_)), |d| {
                        d.child(action("跟随最近打开", ACCENT).on_click(cx.listener(
                            move |this, _, w, cx| {
                                this.finish_project_dialog(&recent_field, true, w, cx)
                            },
                        )))
                    })
                    .when(matches!(d.mode, Mode::Launcher { .. }), |d| {
                        d.child(action("保存并启动", ACCENT).on_click(cx.listener(
                            move |this, _, w, cx| {
                                this.finish_project_dialog(&launch_field, true, w, cx)
                            },
                        )))
                    }),
            );
        Some(
            div()
                .absolute()
                .inset_0()
                .occlude()
                .bg(gpui::rgba(0x101a343f))
                .id("project-dialog")
                .test_support()
                .flex()
                .items_center()
                .justify_center()
                .when(remove || matches!(d.mode, Mode::Pins(_)), |div| {
                    div.track_focus(&d.field.read(cx).focus_handle(cx))
                })
                .capture_key_down(cx.listener(|this, e: &KeyDownEvent, w, cx| {
                    if e.keystroke.key == "escape" {
                        this.invoke(Command::CloseProjectDialog {}, w, cx);
                        w.prevent_default();
                        cx.stop_propagation();
                    }
                }))
                .child(panel)
                .into_any_element(),
        )
    }

    fn set_project_program(&mut self, program: Option<String>, cx: &mut Context<Self>) {
        if let Some(Dialog {
            mode: Mode::Launcher { editor, .. },
            ..
        }) = &mut self.project_dialog
        {
            *editor = program;
            cx.notify();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Workspace;
    use assistant_core::Store;
    use gpui_kit::{AppContext, TestAppContext, base::Root, px, size, test::TestWindowExt};

    #[gpui_kit::test]
    fn project_pin_order_save_cancel_and_recent(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        let root = tempfile::tempdir().unwrap();
        let mut workspace = None;
        let handle = cx.open_window(size(px(960.), px(680.)), |w, cx| {
            let store = Store::temporary().unwrap();
            for name in ["one", "two", "three", "four"] {
                let path = root.path().join(name);
                std::fs::create_dir(&path).unwrap();
                store.add_project(path.to_str().unwrap()).unwrap();
            }
            let view = cx.new(|cx| Workspace::new(store, w, cx));
            workspace = Some(view.clone());
            Root::new(view, w, cx)
        });
        let view = workspace.unwrap();
        cx.update_window(handle.into(), |_, w, cx| {
            w.render_frame(cx);
            w.click("项目", cx);
            w.click("管理常用项目", cx);
            w.click(("pin-project", 3u64), cx);
            w.click(("pin-project", 1u64), cx);
            w.click("保存", cx);
            view.update(cx, |this, _| this.reload_project_pins());
            let pins = |app: &Workspace| {
                app.pinned_projects()
                    .iter()
                    .map(|p| p.id)
                    .collect::<Vec<_>>()
            };
            assert_eq!(pins(view.read(cx)), [4, 2, 1]);
            w.click("管理常用项目", cx);
            w.click(("pin-project", 4u64), cx);
            w.click("取消", cx);
            assert_eq!(pins(view.read(cx)), [4, 2, 1]);
            w.click("管理常用项目", cx);
            w.click("跟随最近打开", cx);
            assert_eq!(pins(view.read(cx)), [4, 3, 2]);
        })
        .unwrap();
    }

    #[gpui_kit::test]
    fn project_launcher_save_and_profile_delete(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        let root = tempfile::tempdir().unwrap();
        let mut workspace = None;
        let handle = cx.open_window(size(px(760.), px(540.)), |w, cx| {
            let store = Store::temporary().unwrap();
            store.add_project(root.path().to_str().unwrap()).unwrap();
            store.select_profile("office", true).unwrap();
            store.select_profile("", false).unwrap();
            let view = cx.new(|cx| Workspace::new(store, w, cx));
            workspace = Some(view.clone());
            Root::new(view, w, cx)
        });
        let view = workspace.unwrap();
        for label in [
            "项目",
            "更多操作",
            "启动设置",
            "系统文件夹",
            "保存设置",
            "排序与电脑档案",
            "管理档案",
            "删除档案",
            "确认删除档案",
        ] {
            cx.update_window(handle.into(), |_, w, cx| {
                w.render_frame(cx);
                if label == "系统文件夹" {
                    w.click("launcher-name", cx);
                    w.input("demo", cx);
                    w.render_frame(cx);
                }
                w.click(label, cx);
            })
            .unwrap();
            cx.run_until_parked();
        }
        cx.update(|cx| {
            let app = view.read(cx);
            assert_eq!(app.projects[0].display_name, "demo");
            assert_eq!(app.projects[0].editor.as_deref(), Some(""));
            assert!(app.projects[0].last_opened.is_none());
            assert!(app.profile_names.is_empty() && app.project_dialog.is_none());
        });
        assert!(root.path().exists());
    }
}
