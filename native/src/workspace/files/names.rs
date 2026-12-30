use super::*;
use anyhow::{Context as _, Result, ensure};
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Favorite {
    pub path: PathBuf,
    pub name: String,
}
impl Favorite {
    fn new(path: PathBuf) -> Self {
        let name = path
            .file_name()
            .unwrap_or(path.as_os_str())
            .to_string_lossy()
            .into_owned();
        Self { path, name }
    }
}
pub(super) fn load(store: &Store) -> Vec<Favorite> {
    let Some(raw) = store.preference("favorite_folders").ok().flatten() else {
        return vec![];
    };
    serde_json::from_str(&raw).unwrap_or_else(|_| {
        serde_json::from_str::<Vec<PathBuf>>(&raw)
            .unwrap_or_default()
            .into_iter()
            .map(Favorite::new)
            .collect()
    })
}
impl Draft {
    pub(super) fn set_copy_name(&self, name: String, w: &mut Window, cx: &mut Context<Workspace>) {
        self.rows[0].1.update(cx, |s, cx| s.set_value(name, w, cx));
    }
}
pub(super) struct Draft {
    pub(super) office_copy: Option<(&'static str, String)>,
    pub(super) create: Option<bool>,
    pins: bool,
    rows: Vec<(PathBuf, Entity<InputState>)>,
}
impl Files {
    pub(super) fn pinned(&self, path: &Path) -> bool {
        self.favorites
            .iter()
            .any(|p| p.path.as_os_str().eq_ignore_ascii_case(path.as_os_str()))
    }
    pub(in crate::workspace) fn names_state(&self) -> serde_json::Value {
        serde_json::json!({"favorites":self.favorites.len(),"current":self.path.as_deref().is_some_and(|p|self.pinned(p)),
            "mode":self.draft.as_ref().map(|d|match d.create{Some(true)=>"create_folder",Some(false)=>"create_file",None if d.pins=>"favorites",None=>"rename"}),
            "rows":self.draft.as_ref().map_or(0,|d|d.rows.len()),"busy":self.busy})
    }
}
impl Workspace {
    pub(super) fn ready_for_names(&self) -> Result<()> {
        let f = &self.files;
        ensure!(
            self.page == Page::Files
                && !f.confirm_batch
                && !f.bin.open
                && !f.busy
                && !f.loading
                && f.office.is_none()
                && f.photo.is_none()
                && f.scan.is_none()
                && f.archive.is_none()
                && !f.review
                && f.draft.is_none(),
            "请先返回文件列表并等待操作完成"
        );
        Ok(())
    }
    fn save_pins(&mut self, pins: Vec<Favorite>, cx: &mut Context<Self>) -> Result<()> {
        self.store
            .set_preference("favorite_folders", &serde_json::to_string(&pins)?)?;
        self.files.favorites = pins;
        self.files.draft = None;
        self.error = None;
        cx.notify();
        Ok(())
    }
    pub(in crate::workspace) fn set_folder_favorite(
        &mut self,
        child: Option<String>,
        favorite: bool,
        cx: &mut Context<Self>,
    ) -> Result<()> {
        self.ready_for_names()?;
        let f = &self.files;
        let dir = match child {
            Some(name) => f
                .entries
                .iter()
                .find(|r| r.folder && r.name == name)
                .context("找不到该子目录")?
                .path
                .clone(),
            None => f.path.clone().context("请先打开目录")?,
        };
        let mut pins = f.favorites.clone();
        if favorite && !f.pinned(&dir) {
            pins.push(Favorite::new(dir))
        } else if !favorite {
            pins.retain(|p| !p.path.as_os_str().eq_ignore_ascii_case(dir.as_os_str()))
        }
        self.save_pins(pins, cx)
    }
    pub(in crate::workspace) fn edit_names(
        &mut self,
        names: Option<Vec<String>>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<()> {
        self.ready_for_names()?;
        let pins = names.is_none();
        let list = if let Some(names) = names {
            ensure!(
                !names.is_empty() && names.len() <= 500,
                "一次可重命名 1 至 500 项"
            );
            let requested = names.iter().collect::<std::collections::HashSet<_>>();
            let list = self
                .files
                .entries
                .iter()
                .filter(|r| requested.contains(&r.name))
                .map(|r| Favorite::new(r.path.clone()))
                .collect::<Vec<_>>();
            ensure!(list.len() == names.len(), "存在重复或未知的文件名");
            list
        } else {
            ensure!(!self.files.favorites.is_empty(), "暂无收藏的文件夹");
            self.files.favorites.clone()
        };
        let rows = list
            .into_iter()
            .map(|item| {
                let field = cx.new(|cx| {
                    let mut input = InputState::new(w, cx);
                    input.set_value(item.name, w, cx);
                    input
                });
                (item.path, field)
            })
            .collect::<Vec<_>>();
        rows[0].1.update(cx, |s, cx| s.focus(w, cx));
        self.files.draft = Some(Draft {
            office_copy: None,
            pins,
            rows,
            create: None,
        });
        self.error = None;
        self.message = None;
        cx.notify();
        Ok(())
    }
    pub(in crate::workspace) fn cancel_names(&mut self, cx: &mut Context<Self>) -> Result<()> {
        ensure!(
            self.files.draft.is_some() && !self.files.busy,
            "没有可以取消的编辑"
        );
        self.files.draft = None;
        self.error = None;
        cx.notify();
        Ok(())
    }
    fn apply_names(&mut self, w: &mut Window, cx: &mut Context<Self>) -> Result<()> {
        let draft = self.files.draft.as_ref().context("没有正在编辑的名称")?;
        ensure!(!self.files.busy && !self.files.loading, "请等待操作完成");
        let changes = draft
            .rows
            .iter()
            .map(|(path, input)| (path.clone(), input.read(cx).value().to_string()))
            .collect::<Vec<_>>();
        if draft.pins {
            let pins = changes
                .into_iter()
                .map(|(path, name)| Favorite {
                    path,
                    name: name.trim().to_owned(),
                })
                .collect::<Vec<_>>();
            ensure!(pins.iter().all(|p| !p.name.is_empty()), "请输入收藏名称");
            return self.save_pins(pins, cx);
        }
        let folder = self.files.path.clone().context("请先打开目录")?;
        transfer::rename::validate(&changes.iter().map(|(_, n)| n.clone()).collect::<Vec<_>>())?;
        ensure!(
            !self.panels.iter().any(|p| p
                .doc
                .path
                .as_ref()
                .is_some_and(|path| changes.iter().any(|(root, _)| path.starts_with(root)))),
            "请先关闭选中的编辑器文档"
        );
        let generation = self.files.generation;
        self.files.busy = true;
        self.files.cancel = Default::default();
        let cancel = self.files.cancel.clone();
        self.error = None;
        cx.notify();
        let (tx, rx) = async_channel::bounded(1);
        let root = folder.clone();
        std::thread::spawn(move || {
            let _ = tx.send_blocking(transfer::rename::run(&root, &changes, &cancel));
        });
        cx.spawn_in(w, async move |weak, cx| {
            let result = rx
                .recv()
                .await
                .context("改名中断，请检查目录")
                .and_then(|r| r);
            let _ = weak.update_in(cx, |this, w, cx| {
                this.files.busy = false;
                cx.notify();
                if this.files.generation != generation || this.page != Page::Files {
                    return;
                }
                match result {
                    Ok(count) => {
                        this.browse(folder, w, cx);
                        this.message = Some(format!("已重命名 {count} 项"));
                    }
                    Err(e) => this.error = Some(e.to_string()),
                }
            });
        })
        .detach();
        Ok(())
    }
    pub(super) fn names_panel(&self, draft: &Draft, cx: &mut Context<Self>) -> Div {
        let pins = draft.pins;
        let busy = self.files.busy;
        let count = draft.rows.len();
        div()
            .flex()
            .min_h_0()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .px_5()
                    .pt_4()
                    .text_lg()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(palette::tr(if pins {
                        "管理收藏"
                    } else if count == 1 {
                        "重命名"
                    } else {
                        "批量重命名"
                    })),
            )
            .child(
                div()
                    .px_5()
                    .text_sm()
                    .text_color(palette::ink(MUTED))
                    .child(palette::tr(if pins {
                        "修改名称或移除收藏不会更改磁盘上的文件夹。"
                    } else {
                        "左侧是原名称，请在右侧填写新名称并保留所需扩展名。"
                    })),
            )
            .when(count == 0, |d| d.child(palette::tr("暂无收藏的文件夹")))
            .child(
                div()
                    .id("names-list")
                    .mx_4()
                    .px_1()
                    .max_h(px(210.))
                    .min_h_0()
                    .overflow_y_scroll()
                    .children(draft.rows.iter().enumerate().map(|(i, (path, field))| {
                        let text = if pins {
                            path.display().to_string()
                        } else {
                            path.file_name()
                                .unwrap_or_default()
                                .to_string_lossy()
                                .into_owned()
                        };
                        div()
                            .id(("name-row", i))
                            .flex()
                            .items_center()
                            .gap_2()
                            .py_2()
                            .border_b_1()
                            .border_color(palette::ink(LINE))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_sm()
                                    .truncate()
                                    .child(text.clone())
                                    .id("source-name")
                                    .tooltip(move |w, cx| {
                                        component::tooltip::Tooltip::new(text.clone()).build(w, cx)
                                    }),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .child(Input::new(field).disabled(busy)),
                            )
                            .when(pins, |d| {
                                d.children(
                                    [("上移", -1), ("下移", 1), ("移除", 0)]
                                        .into_iter()
                                        .filter(move |(_, delta)| {
                                            i.checked_add_signed(*delta).is_some_and(|n| n < count)
                                        })
                                        .map(|(label, delta)| {
                                            action(label, if delta == 0 { RED } else { MUTED })
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    if let Some(draft) = this.files.draft.as_mut()
                                                        && draft.pins
                                                        && i < draft.rows.len()
                                                    {
                                                        if delta == 0 {
                                                            draft.rows.remove(i);
                                                        } else if let Some(n) =
                                                            i.checked_add_signed(delta)
                                                            && n < draft.rows.len()
                                                        {
                                                            draft.rows.swap(i, n)
                                                        }
                                                        cx.notify()
                                                    }
                                                }))
                                        }),
                                )
                            })
                    })),
            )
            .child(
                dialog::footer()
                    .when(busy, |d| d.child(self.batch_bar(cx)))
                    .when(!busy, |d| {
                        d.child(self.cancel_button(cx))
                            .child(primary("保存").on_click(cx.listener(|this, _, w, cx| {
                                if let Err(e) = this.apply_names(w, cx) {
                                    this.error = Some(e.to_string());
                                    cx.notify()
                                }
                            })))
                    }),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::{Store, load};
    #[test]
    fn migrate_path_list() {
        let store = Store::temporary().unwrap();
        store
            .set_preference("favorite_folders", r#"["C:/docs","D:/work"]"#)
            .unwrap();
        let mut pins = load(&store);
        assert_eq!(pins[0].name, "docs");
        pins.swap(0, 1);
        pins[0].name = "项目".into();
        store
            .set_preference("favorite_folders", &serde_json::to_string(&pins).unwrap())
            .unwrap();
        assert_eq!(load(&store)[0].name, "项目");
    }
}

impl Workspace {
    pub(in crate::workspace) fn preview_create(
        &mut self,
        directory: bool,
        name: Option<String>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<()> {
        self.ready_for_names()?;
        let folder = self.files.path.clone().context("请先打开文件夹")?;
        if let Some(name) = &name {
            transfer::rename::validate(std::slice::from_ref(name))?;
            ensure!(
                !self
                    .files
                    .entries
                    .iter()
                    .any(|e| e.key == name.to_lowercase()),
                "名称已存在，请换一个名称"
            );
        }
        let input = cx.new(|cx| {
            let mut field = InputState::new(w, cx).placeholder(if directory {
                "输入文件夹名称"
            } else {
                "输入文件名和扩展名，例如 笔记.md"
            });
            if let Some(name) = name {
                field.set_value(name, w, cx);
            }
            field
        });
        cx.subscribe_in(&input, w, |this, input, event: &InputEvent, w, cx| {
            if !this
                .files
                .draft
                .as_ref()
                .is_some_and(|d| d.create.is_some() && d.rows[0].1 == *input)
            {
                return;
            }
            match event {
                InputEvent::PressEnter { .. } => this.commit_create(w, cx),
                InputEvent::Change => {
                    this.error = None;
                    cx.notify();
                }
                _ => (),
            }
        })
        .detach();
        input.update(cx, |s, cx| s.focus(w, cx));
        self.files.draft = Some(Draft {
            office_copy: None,
            pins: false,
            create: Some(directory),
            rows: vec![(folder, input)],
        });
        self.error = None;
        self.message = None;
        cx.notify();
        Ok(())
    }
    fn commit_create(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let Some(draft) = &self.files.draft else {
            return;
        };
        let Some(directory) = draft.create else {
            return;
        };
        let (folder, input) = &draft.rows[0];
        if self.files.busy || self.files.loading || self.files.path.as_ref() != Some(folder) {
            return;
        }
        let name = input.read(cx).value().to_string();
        let copy = draft.office_copy.clone();
        let validation = transfer::rename::validate(std::slice::from_ref(&name)).and_then(|_| {
            let key = name.to_lowercase();
            if let Some((extension, _)) = &copy {
                ensure!(key.ends_with(extension), "请保留副本的 {extension} 扩展名");
            }
            ensure!(
                !self.files.entries.iter().any(|entry| entry.key == key),
                "名称已存在，请换一个名称"
            );
            Ok(())
        });
        if let Err(e) = validation {
            self.error = Some(e.to_string());
            cx.notify();
            return;
        }
        let folder = folder.clone();
        let path = folder.join(&name);
        let generation = self.files.generation;
        self.files.busy = true;
        self.error = None;
        cx.notify();
        cx.spawn_in(w, async move |weak, cx| {
            let dest = path.clone();
            let result = cx
                .background_executor()
                .spawn(async move {
                    if directory {
                        transfer::apply(Operation::NewFolder, &folder, &dest)
                    } else if let Some((_, text)) = copy {
                        crate::services::basic_office::create_with_text(&dest, &text)
                    } else {
                        crate::services::basic_office::create(&dest)
                            .context("新建失败，请检查权限和同名文件")
                    }
                })
                .await;
            let _ = weak.update_in(cx, |this, w, cx| {
                this.files.busy = false;
                cx.notify();
                if this.files.generation != generation || this.page != Page::Files {
                    return;
                }
                match result {
                    Ok(()) => {
                        let query = this.search.read(cx).value().trim().to_lowercase();
                        if !name.to_lowercase().contains(&query) {
                            this.search.update(cx, |s, cx| s.set_value("", w, cx));
                        }
                        this.load_and_reveal(
                            path.parent().unwrap().to_owned(),
                            None,
                            Some(path),
                            w,
                            cx,
                        );
                        this.message = Some(format!("已创建 {name}"));
                    }
                    Err(e) => this.error = Some(format!("{e:#}")),
                }
            });
        })
        .detach();
    }
    pub(super) fn create_panel(&self, draft: &Draft, cx: &mut Context<Self>) -> Div {
        let directory = draft.create == Some(true);
        let (path, input) = &draft.rows[0];
        let location = path.display().to_string();
        let enabled = !self.files.busy && !input.read(cx).value().is_empty();
        div()
            .flex()
            .flex_col()
            .child(
                div()
                    .p_5()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .text_lg()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(
                                Icon::default()
                                    .data(if directory { FOLDER } else { FILE })
                                    .size(px(20.))
                                    .text_color(palette::ink(ACCENT)),
                            )
                            .child(if directory {
                                "新建文件夹"
                            } else {
                                "新建文件"
                            }),
                    )
                    .child(
                        div()
                            .id("create-at")
                            .truncate()
                            .text_sm()
                            .text_color(palette::ink(MUTED))
                            .child(location.clone())
                            .tooltip(move |w, cx| {
                                component::tooltip::Tooltip::new(location.clone()).build(w, cx)
                            }),
                    )
                    .when_some(draft.office_copy.as_ref(), |d, (ext, _)| {
                        d.child(div().text_sm().child(if *ext == ".xlsx" {
                            "仅复制当前表的值为文本，不保留公式、其他工作表和样式。原件不变。"
                        } else {
                            "仅复制正文文本，不保留图片、排版和其他对象。原件不变。"
                        }))
                    })
                    .when(!directory && draft.office_copy.is_none(), |d| {
                        d.child(div().flex().gap_2().children(
                            [("Word · .docx", "docx"), ("Excel · .xlsx", "xlsx")].map(
                                |(label, ext)| {
                                    let field = input.clone();
                                    action(label, ACCENT).on_click(cx.listener(
                                        move |_, _, w, cx| {
                                            field.update(cx, |s, cx| {
                                                let name = s.value().to_string();
                                                let stem = std::path::Path::new(&name)
                                                    .file_stem()
                                                    .and_then(|v| v.to_str())
                                                    .filter(|s| !s.is_empty())
                                                    .unwrap_or("新建文档");
                                                s.set_value(format!("{stem}.{ext}"), w, cx);
                                                s.focus(w, cx);
                                            });
                                        },
                                    ))
                                },
                            ),
                        ))
                    })
                    .child(Input::new(input).cleanable(true)),
            )
            .child(
                dialog::footer().child(self.cancel_button(cx)).child(
                    div().when(!enabled, |d| d.opacity(0.5)).child(
                        primary(if self.files.busy {
                            "正在创建…"
                        } else {
                            "创建"
                        })
                        .on_click(cx.listener(move |this, _, w, cx| {
                            if enabled {
                                this.commit_create(w, cx)
                            }
                        })),
                    ),
                ),
            )
    }
}

#[cfg(all(test, windows))]
mod creation_tests {
    use super::{Command, Page, Store, Workspace};
    use gpui_kit::Focusable;
    use gpui_kit::{
        AppContext, Keystroke, TestAppContext, base::Root, px, size, test::TestWindowExt,
    };
    #[gpui_kit::test]
    fn create_and_cancel_recycle(cx: &mut TestAppContext) {
        let temp = tempfile::tempdir().unwrap();
        cx.update(gpui_kit::init);
        let mut workspace = None;
        let window = cx.open_window(size(px(1040.), px(720.)), |w, cx| {
            let view = cx.new(|cx| Workspace::new(Store::temporary().unwrap(), w, cx));
            view.update(cx, |this, cx| {
                this.navigate(Page::Files, w, cx);
                this.files.path = Some(temp.path().to_owned());
                this.file_focus.focus(w, cx);
            });
            workspace = Some(view.clone());
            Root::new(view, w, cx)
        });
        let view = workspace.unwrap();
        for (name, directory) in [("笔记.md", false), ("素材", true)] {
            cx.update_window(window.into(), |_, w, cx| {
                view.update(cx, |this, cx| {
                    this.search.update(cx, |s, cx| s.set_value("笔记", w, cx));
                    this.dispatch(
                        Command::PreviewFileCreate {
                            directory,
                            name: Some(name.into()),
                        },
                        w,
                        cx,
                    )
                    .unwrap();
                });
                w.render_frame(cx);
                assert!(w.try_find("file-modal").is_some());
                if directory {
                    w.click("创建", cx);
                } else {
                    w.dispatch_keystroke(Keystroke::parse("enter").unwrap(), cx);
                }
            })
            .unwrap();
            cx.run_until_parked();
            cx.update_window(window.into(), |_, w, cx| {
                let path = temp.path().join(name);
                assert!(path.exists(), "{:?}", view.read(cx).error);
                assert_eq!(path.is_dir(), directory);
                assert_eq!(
                    view.read(cx).search.read(cx).value().as_str(),
                    if directory { "" } else { "笔记" }
                );
                assert!(view.read(cx).files.selected.contains(&path));
                w.render_frame(cx);
                w.dispatch_keystroke(Keystroke::parse("delete").unwrap(), cx);
                w.render_frame(cx);
                assert!(view.read(cx).files.confirm_batch);
                assert!(w.try_find("确认移入").is_some());
                w.dispatch_keystroke(Keystroke::parse("escape").unwrap(), cx);
                assert!(!view.read(cx).files.confirm_batch);
                assert!(view.read(cx).files.selected.contains(&path));
                assert!(path.exists());
            })
            .unwrap();
        }
        cx.update_window(window.into(), |_, w, cx| {
            w.render_frame(cx);
            w.dispatch_keystroke(Keystroke::parse("ctrl-shift-n").unwrap(), cx);
            w.render_frame(cx);
            assert!(view.read(cx).files.draft.is_some());
            w.dispatch_keystroke(Keystroke::parse("escape").unwrap(), cx);
            assert!(view.read(cx).files.draft.is_none());
            w.render_frame(cx);
            w.dispatch_keystroke(Keystroke::parse("ctrl-f").unwrap(), cx);
            w.render_frame(cx);
            assert!(view.read(cx).search.read(cx).focus_handle(cx).is_focused(w));
            w.dispatch_keystroke(Keystroke::parse("ctrl-l").unwrap(), cx);
            w.render_frame(cx);
            assert!(view.read(cx).files.address_input.is_some());
            w.dispatch_keystroke(Keystroke::parse("escape").unwrap(), cx);
            w.render_frame(cx);
            assert!(view.read(cx).files.address_input.is_none());
            w.dispatch_keystroke(Keystroke::parse("enter").unwrap(), cx);
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(window.into(), |_, w, cx| {
            assert_eq!(
                view.read(cx).files.path.as_ref().unwrap(),
                &temp.path().join("素材")
            );
            w.render_frame(cx);
            w.dispatch_keystroke(Keystroke::parse("ctrl-l").unwrap(), cx);
            w.render_frame(cx);
            let address = view.read(cx).files.address_input.clone().unwrap();
            address.update(cx, |s, cx| {
                s.set_value(temp.path().display().to_string(), w, cx)
            });
            w.dispatch_keystroke(Keystroke::parse("enter").unwrap(), cx);
        })
        .unwrap();
        cx.run_until_parked();
        cx.update(|cx| assert_eq!(view.read(cx).files.path.as_deref(), Some(temp.path())));
    }
}
