use super::*;

pub(super) struct Picker {
    path: PathBuf,
    rows: Option<Result<Vec<FileRow>, String>>,
    accept: fn(&mut Workspace, PathBuf),
    _scan: gpui::Task<()>,
}

fn folders(path: &std::path::Path, language: &str) -> Result<Vec<FileRow>, String> {
    let mut rows = Vec::new();
    for entry in std::fs::read_dir(path).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        if entry
            .file_type()
            .is_ok_and(|t| t.is_dir() || t.is_symlink() && entry.path().is_dir())
        {
            let mut row = FileRow::read(entry);
            row.folder = true;
            rows.push(row);
        }
    }
    listing::order(&mut rows, FileColumn::Name, false, language);
    Ok(rows)
}

impl Workspace {
    pub(in crate::workspace) fn choose_directory(
        &mut self,
        path: PathBuf,
        accept: fn(&mut Workspace, PathBuf),
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.start_drive_scan(cx);
        self.file_dialog_focus.focus(w, cx);
        self.browse_directory(path, accept, cx);
    }

    fn browse_directory(
        &mut self,
        path: PathBuf,
        accept: fn(&mut Workspace, PathBuf),
        cx: &mut Context<Self>,
    ) {
        let root = path.clone();
        let language = palette::language().to_owned();
        let scan = cx.spawn(async move |weak, cx| {
            let rows = cx
                .background_executor()
                .spawn(async move { folders(&root, &language) })
                .await;
            let _ = weak.update(cx, |this, cx| {
                if let Some(picker) = &mut this.files.directory {
                    picker.rows = Some(rows);
                    cx.notify();
                }
            });
        });
        // Replacing the task cancels delivery of the previous directory's results.
        self.files.directory = Some(Picker {
            path,
            accept,
            rows: None,
            _scan: scan,
        });
        cx.notify();
    }

    pub(in crate::workspace) fn directory_dialog(
        &self,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let picker = self.files.directory.as_ref()?;
        let accept = picker.accept;
        let go = |path: PathBuf| {
            cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.browse_directory(path.clone(), accept, cx);
            })
        };
        let mut places = div()
            .id("directory-places")
            .w(px(112.))
            .h_full()
            .overflow_y_scroll()
            .flex_shrink_0();
        for (name, path) in [
            ("主目录", dirs::home_dir()),
            ("桌面", dirs::desktop_dir()),
            ("文档", dirs::document_dir()),
            ("下载", dirs::download_dir()),
        ] {
            if let Some(path) = path {
                places = places.child(div().child(action(name, ACCENT).on_click(go(path))));
            }
        }
        for (i, path) in self.files.drives.paths().enumerate() {
            places = places.child(
                div()
                    .id(("directory-drive", i))
                    .p_2()
                    .cursor_pointer()
                    .hover(|d| d.bg(palette::ink(TINT)))
                    .child(path.display().to_string())
                    .on_click(go(path)),
            );
        }
        let mut list = div()
            .id("directory-list")
            .flex_1()
            .min_w_0()
            .h_full()
            .overflow_y_scroll()
            .border_l_1()
            .border_color(palette::ink(LINE))
            .px_2();
        match &picker.rows {
            None => list = list.child("正在读取…"),
            Some(Err(error)) => list = list.child(format!("无法打开目录，请选择其他位置。{error}")),
            Some(Ok(rows)) if rows.is_empty() => list = list.child("没有子目录"),
            Some(Ok(rows)) => {
                for (i, row) in rows.iter().enumerate() {
                    list = list.child(
                        div()
                            .id(("directory-row", i))
                            .flex()
                            .items_center()
                            .gap_2()
                            .p_2()
                            .rounded_md()
                            .cursor_pointer()
                            .hover(|d| d.bg(palette::ink(TINT)))
                            .child(row.file_icon())
                            .child(div().truncate().child(row.name.clone()))
                            .on_click(go(row.path.clone())),
                    );
                }
            }
        }
        Some(
            div()
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .bg(gpui::rgba(0x101a3455))
                .occlude()
                .id("directory-dialog")
                .track_focus(&self.file_dialog_focus)
                .on_key_down(cx.listener(|this, e: &KeyDownEvent, w, cx| {
                    if e.keystroke.key == "escape" {
                        this.files.directory = None;
                        cx.stop_propagation();
                        w.prevent_default();
                        cx.notify();
                    }
                }))
                .child(
                    div()
                        .w(px(650.))
                        .max_w(relative(0.95))
                        .h(px(460.))
                        .max_h(relative(0.95))
                        .flex()
                        .flex_col()
                        .p_4()
                        .gap_3()
                        .bg(palette::surface())
                        .rounded_xl()
                        .shadow_lg()
                        .text_sm()
                        .child(
                            div()
                                .text_lg()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child("选择启动目录"),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .when_some(picker.path.parent(), |d, parent| {
                                    d.child(
                                        action("上一级", ACCENT)
                                            .on_click(go(parent.to_owned())),
                                    )
                                })
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .truncate()
                                        .child(picker.path.display().to_string()),
                                ),
                        )
                        .child(div().flex().flex_1().min_h_0().child(places).child(list))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_end()
                                .gap_3()
                                .child(action("取消", MUTED).on_click(cx.listener(
                                    |this, _, _, cx| {
                                        this.files.directory = None;
                                        cx.notify();
                                    },
                                )))
                                .when(matches!(picker.rows, Some(Ok(_))), |d| {
                                    d.child(primary("选择当前目录").on_click(cx.listener(
                                        |this, _, _, cx| {
                                            if let Some(picker) = this.files.directory.take() {
                                                (picker.accept)(this, picker.path);
                                                cx.notify();
                                            }
                                        },
                                    )))
                                }),
                        ),
                )
                .into_any_element(),
        )
    }
}

#[cfg(test)]
#[core::prelude::v1::test]
fn directory_picker_lists_only_folders() {
    let root = tempfile::tempdir().unwrap();
    let child = root.path().join("项目");
    std::fs::create_dir(&child).unwrap();
    let file = root.path().join("file");
    std::fs::write(&file, []).unwrap();
    let rows = folders(root.path(), "zh-CN").unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].path, child);
    assert!(folders(&child, "zh-CN").unwrap().is_empty());
    assert!(folders(&file, "zh-CN").is_err());
}
