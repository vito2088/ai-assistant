use super::*;
use anyhow::{Context as _, Result, ensure};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
struct Item {
    name: String,
    target: PathBuf,
    folder: bool,
}
impl Item {
    fn resolved(path: &Path, folder: bool) -> Result<PathBuf> {
        let raw = path.to_str().context("不支持该路径编码")?;
        let raw = raw.strip_prefix(r"\\?\").unwrap_or(raw);
        let path = PathBuf::from(raw);
        ensure!(
            path.is_absolute()
                && (!cfg!(windows) || (!raw.starts_with(['\\', '/']) && !raw[2..].contains(':')))
                && !raw.chars().any(|c| c.is_control()
                    || matches!(c, '\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')),
            "请选择本机文件或目录"
        );
        let m = std::fs::symlink_metadata(&path).context("目标不存在或无法访问")?;
        crate::services::transfer::ordinary(&path)?;
        ensure!(
            !m.is_symlink() && if folder { m.is_dir() } else { m.is_file() },
            "目标类型已变化，请重新选择"
        );
        Ok(path)
    }
}
enum Mode {
    Edit(Option<usize>, Entity<InputState>, Option<(PathBuf, bool)>),
    Review(usize, bool),
}
pub(in crate::workspace) struct Shortcuts {
    profile: String,
    original: Option<String>,
    items: Vec<Item>,
    mode: Option<Mode>,
}
impl Shortcuts {
    fn key(profile: &str) -> String {
        format!("app_launchers:{profile}")
    }
    fn load(store: &Store, profile: &str) -> Result<Self> {
        let original = store.preference(&Self::key(profile))?;
        let items = original
            .as_deref()
            .map(serde_json::from_str::<Vec<Item>>)
            .transpose()?
            .unwrap_or_default();
        Ok(Self {
            profile: profile.into(),
            original,
            items,
            mode: None,
        })
    }
    fn check(&self, store: &Store) -> Result<()> {
        ensure!(
            store.preference("machine_profile")?.unwrap_or_default() == self.profile
                && store.preference(&Self::key(&self.profile))? == self.original,
            "档案或入口已变化，请返回后重新打开"
        );
        Ok(())
    }
    fn save(&mut self, store: &Store, index: Option<usize>, value: Option<Item>) -> Result<()> {
        self.check(store)?;
        let mut next = self.items.clone();
        if let Some(i) = index {
            ensure!(i < next.len(), "入口已失效");
            next.remove(i);
        }
        if let Some(mut item) = value {
            item.name = item.name.trim().to_string();
            ensure!(
                !item.name.is_empty()
                    && item.name.chars().count() <= 60
                    && !item.name.chars().any(char::is_control),
                "名称限 1 至 60 字"
            );
            item.target = Item::resolved(&item.target, item.folder)?;
            ensure!(
                next.len() < 128 && !next.iter().any(|r| r.name.eq_ignore_ascii_case(&item.name)),
                "名称重复或入口已达 128 个"
            );
            next.insert(index.unwrap_or(0), item);
        }
        let raw = serde_json::to_string(&next)?;
        store.set_preference(&Self::key(&self.profile), &raw)?;
        self.original = Some(raw);
        self.items = next;
        self.mode = None;
        Ok(())
    }
}

impl Workspace {
    pub(super) fn show_shortcuts(&mut self, cx: &mut Context<Self>) -> Result<()> {
        ensure!(
            self.page == Page::Tools && self.layout.feature("systemApps"),
            "请启用系统应用"
        );
        self.utility.shortcuts = Some(Shortcuts::load(&self.store, &self.profile)?);
        self.error = None;
        cx.notify();
        Ok(())
    }
    pub(in crate::workspace) fn shortcuts_state(&self) -> serde_json::Value {
        let Some(s) = self
            .utility
            .shortcuts
            .as_ref()
            .filter(|_| self.page == Page::Tools && self.layout.feature("systemApps"))
        else {
            return serde_json::json!({"open":false});
        };
        serde_json::json!({"open":true,"count":s.items.len(),"mode":match s.mode {None=>"list",Some(Mode::Edit(..))=>"edit",Some(Mode::Review(_,true))=>"remove",Some(Mode::Review(_,false))=>"launch"}})
    }
    fn edit_shortcut(&mut self, index: Option<usize>, w: &mut Window, cx: &mut Context<Self>) {
        let Some(s) = self.utility.shortcuts.as_mut() else {
            return;
        };
        let row = index.and_then(|i| s.items.get(i));
        let field = cx.new(|cx| InputState::new(w, cx).placeholder("入口名称"));
        if let Some(row) = row {
            field.update(cx, |s, cx| s.set_value(row.name.clone(), w, cx));
        }
        s.mode = Some(Mode::Edit(
            index,
            field,
            row.map(|r| (r.target.clone(), r.folder)),
        ));
        self.error = None;
        cx.notify();
    }
    fn pick_shortcut(&self, folder: bool, cx: &mut Context<Self>) {
        let Some(Mode::Edit(_, field, _)) = self
            .utility
            .shortcuts
            .as_ref()
            .and_then(|s| s.mode.as_ref())
        else {
            return;
        };
        let field = field.clone();
        let picker = cx.prompt_for_paths(PathPromptOptions {
            files: !folder,
            directories: folder,
            multiple: false,
            prompt: Some("选择本机启动目标".into()),
        });
        cx.spawn(async move |weak, cx| {
            let picked = picker.await;
            let _ = weak.update(cx, |this, cx| {
                let Some(Mode::Edit(_, current, target)) = this
                    .utility
                    .shortcuts
                    .as_mut()
                    .and_then(|s| s.mode.as_mut())
                else {
                    return;
                };
                if current != &field {
                    return;
                }
                this.error = match picked {
                    Ok(Ok(Some(paths))) => {
                        paths
                            .first()
                            .and_then(|path| match Item::resolved(path, folder) {
                                Ok(path) => {
                                    *target = Some((path, folder));
                                    None
                                }
                                Err(e) => Some(e.to_string()),
                            })
                    }
                    Ok(Ok(None)) => None,
                    _ => Some("无法打开系统选择器".into()),
                };
                cx.notify()
            });
        })
        .detach()
    }
    fn accept_shortcut(&mut self, cx: &mut Context<Self>) -> Result<()> {
        ensure!(
            self.page == Page::Tools && self.layout.feature("systemApps"),
            "请先启用系统应用"
        );
        let s = self.utility.shortcuts.as_mut().context("入口已关闭")?;
        match s.mode.as_ref().context("请先选择入口")? {
            Mode::Edit(index, field, target) => {
                let (target, folder) = target.clone().context("请选择文件或目录")?;
                let value = Item {
                    name: field.read(cx).value().to_string(),
                    target,
                    folder,
                };
                s.save(&self.store, *index, Some(value))?;
            }
            Mode::Review(index, true) => s.save(&self.store, Some(*index), None)?,
            Mode::Review(index, false) => {
                s.check(&self.store)?;
                let item = s.items.get(*index).context("入口已变化")?;
                let path = Item::resolved(&item.target, item.folder)?;
                s.mode = None;
                cx.open_with_system(&path);
            }
        }
        Ok(())
    }
    pub(super) fn shortcuts_panel(&self, cx: &mut Context<Self>) -> Option<Div> {
        let s = self.utility.shortcuts.as_ref()?;
        if !self.layout.feature("systemApps") {
            return None;
        }
        let profile = if s.profile.is_empty() {
            "默认档案"
        } else {
            &s.profile
        };
        let mut pane = div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .gap_3()
            .px_2()
            .text_sm()
            .child(
                crate::workspace::tools::detail_bar()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .child(format!("自定义启动 · {profile}")),
                    )
                    .when(s.mode.is_none(), |d| {
                        d.child(primary("新增入口").on_click(
                            cx.listener(|this, _, w, cx| this.edit_shortcut(None, w, cx)),
                        ))
                    })
                    .child(
                        action("返回应用", MUTED).on_click(cx.listener(|this, _, _, cx| {
                            this.utility.shortcuts = None;
                            this.error = None;
                            cx.notify()
                        })),
                    ),
            );
        let mut body = div()
            .id("local-entries")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll();
        let Some(mode) = &s.mode else {
            if s.items.is_empty() {
                body = body.child(
                    div()
                        .p_4()
                        .rounded_lg()
                        .bg(palette::ink(TINT))
                        .child("添加本机程序、文档或文件夹，按电脑档案分别保存。"),
                )
            }
            for (i, item) in s.items.iter().enumerate() {
                body = body.child(
                    div()
                        .id(("app-shortcut", i))
                        .flex()
                        .gap_1()
                        .py_2()
                        .items_center()
                        .border_b_1()
                        .border_color(palette::ink(LINE))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .child(div().truncate().child(item.name.clone()))
                                .child(
                                    div()
                                        .truncate()
                                        .text_xs()
                                        .text_color(palette::ink(MUTED))
                                        .child(item.target.display().to_string()),
                                ),
                        )
                        .children([("打开", false), ("移除", true)].map(|(label, remove)| {
                            action(label, if remove { RED } else { ACCENT }).on_click(cx.listener(
                                move |this, _, _, cx| {
                                    if let Some(s) = &mut this.utility.shortcuts {
                                        s.mode = Some(Mode::Review(i, remove));
                                        this.error = None;
                                        cx.notify();
                                    }
                                },
                            ))
                        }))
                        .child(action("编辑", MUTED).on_click(
                            cx.listener(move |this, _, w, cx| this.edit_shortcut(Some(i), w, cx)),
                        )),
                );
            }
            return Some(pane.child(body));
        };
        let (title, target, button) =
            match mode {
                Mode::Edit(_, field, target) => {
                    pane =
                        pane.child(Input::new(field).id("app-shortcut-name")).child(
                            div().flex().gap_2().children(
                                [("选择文件", false), ("选择目录", true)].map(|(label, folder)| {
                                    action(label, ACCENT).on_click(cx.listener(
                                        move |this, _, _, cx| this.pick_shortcut(folder, cx),
                                    ))
                                }),
                            ),
                        );
                    (
                        "保存只登记路径，启动前会再次确认。",
                        target.as_ref().map(|(p, _)| p.as_path()),
                        "保存入口",
                    )
                }
                Mode::Review(i, remove) => {
                    let item = s.items.get(*i)?;
                    pane = pane.child(div().truncate().child(item.name.clone()));
                    if *remove {
                        (
                            "仅移除入口，保留目标文件。",
                            Some(item.target.as_path()),
                            "确认移除",
                        )
                    } else {
                        (
                            "请核对完整路径。系统将打开此目标，可能运行程序。",
                            Some(item.target.as_path()),
                            "确认打开",
                        )
                    }
                }
            };
        Some(
            pane.child(div().child(title))
                .child(
                    body.child(
                        div()
                            .id("app-target")
                            .overflow_x_scroll()
                            .whitespace_nowrap()
                            .child(
                                target
                                    .map(|p| p.display().to_string())
                                    .unwrap_or_else(|| "尚未选择".into()),
                            ),
                    ),
                )
                .child(
                    div()
                        .flex()
                        .gap_2()
                        .justify_end()
                        .child(
                            action("取消", MUTED).on_click(cx.listener(|this, _, _, cx| {
                                if let Some(s) = &mut this.utility.shortcuts {
                                    s.mode = None
                                }
                                this.error = None;
                                cx.notify()
                            })),
                        )
                        .child(
                            action(
                                button,
                                if matches!(mode, Mode::Edit(..)) {
                                    ACCENT
                                } else {
                                    RED
                                },
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.error = this.accept_shortcut(cx).err().map(|e| e.to_string());
                                cx.notify()
                            })),
                        ),
                ),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::{Item, Page, Shortcuts, Store, Workspace};
    use gpui_kit::{AppContext, TestAppContext, base::Root, px, size, test::TestWindowExt};

    #[gpui_kit::test]
    fn shortcut_review_is_private_cancelable_and_does_not_launch(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        let root = tempfile::tempdir().unwrap();
        let mut workspace = None;
        let handle = cx.open_window(size(px(760.), px(540.)), |w, cx| {
            let store = Store::temporary().unwrap();
            let mut list = Shortcuts::load(&store, "").unwrap();
            list.save(
                &store,
                None,
                Some(Item {
                    name: "Private test".into(),
                    target: root.path().to_owned(),
                    folder: true,
                }),
            )
            .unwrap();
            let view = cx.new(|cx| Workspace::new(store, w, cx));
            view.update(cx, |this, cx| this.navigate(Page::Tools, w, cx));
            workspace = Some(view.clone());
            Root::new(view, w, cx)
        });
        let view = workspace.unwrap();
        for (label, mode) in [
            ("自定义启动", "list"),
            ("打开", "launch"),
            ("取消", "list"),
            ("移除", "remove"),
            ("确认移除", "list"),
        ] {
            cx.update_window(handle.into(), |_, w, cx| {
                w.render_frame(cx);
                w.click(label, cx);
            })
            .unwrap();
            cx.run_until_parked();
            cx.update(|cx| {
                let state = view.read(cx).shortcuts_state();
                assert_eq!(state["mode"], mode);
                assert_eq!(state["count"], if label == "确认移除" { 0 } else { 1 });
                assert!(!state.to_string().contains("Private test"));
                assert_eq!(state.as_object().unwrap().len(), 3);
            });
        }
        assert!(root.path().is_dir());
    }
    #[test]
    fn custom_entries_follow_profiles_without_executing_files() -> anyhow::Result<()> {
        let t = tempfile::tempdir()?;
        let path = t.path().join("one.txt");
        std::fs::write(&path, "sample")?;
        let store = Store::temporary()?;
        store.select_profile("A", true)?;
        let mut s = Shortcuts::load(&store, "A")?;
        let mut item = Item {
            name: "Demo".into(),
            target: path.clone(),
            folder: false,
        };
        s.save(&store, None, Some(item.clone()))?;
        assert!(s.save(&store, None, Some(item.clone())).is_err());
        item.name = "Folder".into();
        item.target = t.path().to_path_buf();
        item.folder = true;
        s.save(&store, Some(0), Some(item))?;
        store.rename_profile("A", "B")?;
        assert!(s.check(&store).is_err());
        assert!(Shortcuts::load(&store, "A")?.items.is_empty());
        let mut renamed = Shortcuts::load(&store, "B")?;
        assert_eq!(renamed.items[0].name, "Folder");
        renamed.save(&store, Some(0), None)?;
        store.select_profile("", false)?;
        store.delete_profile("B")?;
        assert_eq!(std::fs::read(path)?, b"sample");
        Ok(())
    }
}
