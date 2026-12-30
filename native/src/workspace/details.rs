use super::*;
mod tags;

#[cfg(test)]
mod tests {
    use super::{Workspace, Store};
    use gpui_kit::{AppContext, px, size};
    use gpui_kit::{TestAppContext, base::Root, test::TestWindowExt};

    #[gpui_kit::test]
    fn tag_and_drag_at_minimum_size(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        let mut workspace = None;
        let handle = cx.open_window(size(px(760.), px(540.)), |w, cx| {
            let db = Store::temporary().unwrap();
            db.save_todo(None, "早班", None, None).unwrap();
            db.save_todo(None, "晚班", None, None).unwrap();
            let view = cx.new(|cx| Workspace::new(db, w, cx));
            workspace = Some(view.clone());
            Root::new(view, w, cx)
        });
        let view = workspace.unwrap();
        cx.update_window(handle.into(), |_, w, cx| {
            w.render_frame(cx);
            w.click("管理标签", cx);
            w.click("tag-name", cx);
            w.input("白班", cx);
            w.click("添加", cx);
            assert!(view.read(cx).tag_registry().contains_key("白班"));
            let a = view.read(cx).todos[0].id;
            let b = view.read(cx).todos[1].id;
            w.drag_to(("drag-entry", b as u64), ("drop-child", a as u64), cx);
            assert_eq!(view.read(cx).todos[1].parent, Some(a));
            w.click("提升一级", cx);
            assert!(view.read(cx).todos.iter().all(|row| row.parent.is_none()));
            w.click("时间轴", cx);
            assert!(view.read(cx).timeline_active());
        })
        .unwrap();
    }
}
use crate::workspace::appearance as palette;
pub(super) use tags::tag_chip;
#[derive(Clone, Copy)]
pub(super) struct Drag {
    pub agenda: bool,
    pub id: i64,
    pub kind: Kind,
}
impl Render for Drag {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .rounded_md()
            .p_2()
            .bg(palette::ink(TINT))
            .text_color(palette::ink(ACCENT))
            .child(if self.agenda {
                palette::tr("拖到日期改期，拖到事项前排序")
            } else {
                palette::tr(if self.kind == Kind::Todo {
                    "拖到子项按钮改变层级，拖到行前排序"
                } else {
                    "移动到此项之前"
                })
            })
    }
}
pub(super) struct Details {
    pub registry: [std::collections::BTreeMap<String, String>; 2],
    pub filter: Option<String>,
    pub manager: bool,
    pub timeline: assistant_protocol::TimelinePeriod,
    pub scroll: ScrollHandle,
    tag_name: Entity<InputState>,
    tag_color: Entity<InputState>,
    tag_selected: Option<String>,
    tag_confirm: bool,
    tag_focus: FocusHandle,
    pub active: Option<i64>,
    legacy_time: Option<(chrono::NaiveDate, String)>,
    group: Entity<InputState>,
    tags: Entity<InputState>,
    pub images: Vec<(i64, Arc<Image>)>,
    pub selected: std::collections::BTreeSet<i64>,
    pub batch: bool,
    scheduling: bool,
    batch_due: Entity<DatePickerState>,
    target: Entity<InputState>,
}
impl Details {
    pub(super) fn new(w: &mut Window, cx: &mut Context<Workspace>) -> Self {
        Self {
            active: None,
            legacy_time: None,
            registry: Default::default(),
            filter: None,
            manager: false,
            timeline: Default::default(),
            scroll: ScrollHandle::new(),
            tag_name: cx.new(|cx| InputState::new(w, cx).placeholder(palette::tr("标签名称"))),
            tag_color: cx.new(|cx| InputState::new(w, cx).placeholder("#7464b5")),
            tag_selected: None,
            tag_confirm: false,
            tag_focus: cx.focus_handle(),
            group: cx.new(|cx| InputState::new(w, cx).placeholder(palette::tr("分组"))),
            tags: cx.new(|cx| InputState::new(w, cx).placeholder(palette::tr("标签，空格分隔"))),
            images: vec![],
            selected: Default::default(),
            batch: false,
            scheduling: false,
            batch_due: cx.new(|cx| DatePickerState::new(w, cx).date_format("%Y-%m-%d")),
            target: cx
                .new(|cx| InputState::new(w, cx).placeholder(palette::tr("新分组，留空移出分组"))),
        }
    }
}
pub(super) fn picture(path: &std::path::Path) -> anyhow::Result<Vec<u8>> {
    let mut out = std::io::Cursor::new(vec![]);
    decode_picture(path)?
        .write_to(&mut out, ::image::ImageFormat::Png)?;
    Ok(out.into_inner())
}

pub(super) fn decode_picture(path: &std::path::Path) -> anyhow::Result<::image::DynamicImage> {
    let input = std::io::BufReader::new(std::fs::File::open(path)?);
    let reader = ::image::ImageReader::new(input).with_guessed_format()?;
    let format = reader.format().ok_or_else(|| anyhow::anyhow!("无法识别图片格式"))?;
    anyhow::ensure!(
        matches!(
            format,
            ::image::ImageFormat::Png | ::image::ImageFormat::Jpeg | ::image::ImageFormat::WebP
        ),
        "请选择 PNG、JPEG 或 WebP"
    );
    use ::image::ImageDecoder;
    let mut decoder = reader.into_decoder()?;
    let orientation = decoder.orientation()?;
    let mut image = ::image::DynamicImage::from_decoder(decoder)?;
    image.apply_orientation(orientation);
    Ok(image)
}
impl Workspace {
    pub(super) fn show_details(&mut self, id: i64, w: &mut Window, cx: &mut Context<Self>) {
        let Some(e) = self.entries().iter().find(|v| v.id == id) else {
            return;
        };
        let (category, labels) = (e.category.clone(), e.labels.clone());
        self.details.legacy_time =
            e.due
                .filter(|_| self.page.kind() == Kind::Todo)
                .and_then(|day| {
                    let ms = self.store.legacy_schedule(id).ok()??;
                    let time = chrono::DateTime::<chrono::Utc>::from_timestamp_millis(ms)?;
                    Some((
                        day,
                        time.with_timezone(&Local)
                            .format("原计划 %Y-%m-%d %H:%M:%S")
                            .to_string(),
                    ))
                });
        self.details.active = Some(id);
        self.load_images(id);
        self.details
            .group
            .update(cx, |s, cx| s.set_value(category, w, cx));
        self.details
            .tags
            .update(cx, |s, cx| s.set_value(labels, w, cx));
        cx.notify()
    }
    fn load_images(&mut self, id: i64) {
        self.details.images.clear();
        match self.store.pictures(self.page.kind(), id) {
            Ok(rows) => {
                self.details.images = rows
                    .into_iter()
                    .map(|(k, b)| (k, Arc::new(Image::from_bytes(ImageFormat::Png, b))))
                    .collect()
            }
            Err(e) => self.error = Some(e.to_string()),
        }
    }
    fn choose_picture(&mut self, id: i64, cx: &mut Context<Self>) {
        let kind = self.page.kind();
        let picker = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: Some("添加图片，最长边保存为 1600 像素".into()),
        });
        cx.spawn(async move |weak, cx| {
            if let Ok(Ok(Some(paths))) = picker.await
                && !paths.is_empty()
            {
                let result = cx
                    .background_executor()
                    .spawn(async move {
                        anyhow::ensure!(paths.len() <= 8, "每条最多 8 张图片");
                        paths
                            .iter()
                            .map(|path| picture(path))
                            .collect::<anyhow::Result<Vec<_>>>()
                    })
                    .await;
                let _ = weak.update(cx, |this, cx| {
                    if this.details.active != Some(id) || this.page.kind() != kind {
                        return;
                    }
                    let result = result.and_then(|data| {
                        this.store.add_images(kind, id, &data)?;
                        this.load_images(id);
                        Ok(())
                    });
                    this.refresh(result, cx)
                });
            }
        })
        .detach()
    }
    pub(super) fn prepare_todo_reminder(
        &mut self,
        id: i64,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> anyhow::Result<()> {
        anyhow::ensure!(
            self.page.documents() && self.page.kind() == Kind::Todo,
            "请先打开事项列表"
        );
        anyhow::ensure!(
            self.editing.is_none() && !self.details.batch,
            "请先完成编辑或批量整理"
        );
        if let Some(active) = self
            .details
            .active
            .and_then(|id| self.todos.iter().find(|e| e.id == id))
        {
            anyhow::ensure!(
                self.details.group.read(cx).value().as_ref() == active.category.as_str()
                    && self.details.tags.read(cx).value().as_ref() == active.labels.as_str(),
                "分类有未保存的修改，请先保存分类或关闭详情"
            );
        }
        let entry = self
            .todos
            .iter()
            .find(|e| e.id == id)
            .ok_or_else(|| anyhow::anyhow!("事项已不存在"))?;
        let day = entry.due.unwrap_or_else(|| Local::now().date_naive());
        self.prepare_reminder(entry.body.clone(), day, w, cx)?;
        self.navigate(Page::Reminders, w, cx);
        Ok(())
    }

    pub(super) fn details_panel(&self, cx: &mut Context<Self>) -> Option<Div> {
        let id = self.details.active?;
        let entry = self.entries().iter().find(|e| e.id == id)?;
        let legacy_time = self
            .details
            .legacy_time
            .as_ref()
            .filter(|(day, _)| Some(*day) == entry.due && !self.details.batch);
        let mut panel = div()
            .rounded_lg()
            .bg(palette::ink(0xf6f8fc))
            .p_2()
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_sm()
                            .child(entry.body.clone()),
                    )
                    .when(self.page.kind() == Kind::Todo && !self.details.batch, |d| {
                        d.child(action("设置提醒", ACCENT).on_click(cx.listener(
                            move |this, _, w, cx| {
                                this.invoke(Command::PrepareTodoReminder { id }, w, cx)
                            },
                        )))
                    }),
            )
            .when_some(legacy_time, |d, (_, value)| {
                d.child(
                    div()
                        .text_xs()
                        .text_color(palette::ink(MUTED))
                        .child(value.clone()),
                )
            })
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(Input::new(&self.details.group).cleanable(true)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(Input::new(&self.details.tags).cleanable(true)),
                    )
                    .child(action("保存分类", ACCENT).on_click(cx.listener(
                        move |this, _, w, cx| {
                            let category = this.details.group.read(cx).value().to_string();
                            let labels = this
                                .details
                                .tags
                                .read(cx)
                                .value()
                                .split_whitespace()
                                .map(str::to_owned)
                                .collect();
                            this.invoke(
                                Command::OrganizeEntry {
                                    id,
                                    category,
                                    labels,
                                },
                                w,
                                cx,
                            )
                        },
                    )))
                    .child(
                        action("关闭", MUTED).on_click(cx.listener(|this, _, _, cx| {
                            this.details.active = None;
                            this.details.images.clear();
                            cx.notify()
                        })),
                    ),
            )
            .children(self.tag_choices(cx));
        let images = &self.details.images;
        panel =
            panel.child(
                div()
                    .id("entry-images")
                    .flex()
                    .gap_2()
                    .items_center()
                    .overflow_x_scroll()
                    .h(px(if images.is_empty() { 34. } else { 124. }))
                    .children(images.iter().map(|(key, pic)| {
                        let key = *key;
                        div()
                            .id(("entry-image", key as u64))
                            .flex_shrink_0()
                            .flex()
                            .flex_col()
                            .items_center()
                            .child(
                                img(pic.clone())
                                    .h(px(84.))
                                    .w(px(124.))
                                    .object_fit(ObjectFit::Contain),
                            )
                            .child(action("移除图片", RED).on_click(cx.listener(
                                move |this, _, _, cx| {
                                    let result = this.store.remove_image(this.page.kind(), id, key);
                                    if result.is_ok() {
                                        this.details.images.retain(|(k, _)| *k != key)
                                    }
                                    this.refresh(result, cx)
                                },
                            )))
                    }))
                    .when(images.len() < 8, |d| {
                        d.child(action("添加图片", ACCENT).on_click(
                            cx.listener(move |this, _, _, cx| this.choose_picture(id, cx)),
                        ))
                    }),
            );
        let text = entry.body.clone();
        Some(
            panel.child(
                div().flex().gap_2().children(
                    [
                        ("总结", "概括要点"),
                        ("润色", "改写得清晰自然"),
                        ("拆解", "拆解为可执行的子任务"),
                    ]
                    .map(|(label, goal)| {
                        let body = text.clone();
                        action(label, ACCENT).on_click(cx.listener(move |this, _, w, cx| {
                            let prompt = format!("请{goal}。以下是待处理的文字：\n\n{body}");
                            if prompt.chars().count() > 16000 {
                                this.error = Some("文字过长，请缩短后重试".into());
                                cx.notify();
                                return;
                            }
                            let result = this.prepare_assistant_draft(prompt, w, cx);
                            this.error = result.err().map(|e| e.to_string());
                            cx.notify()
                        }))
                    }),
                ),
            ),
        )
    }
    pub(super) fn regroup_bar(&self, cx: &mut Context<Self>) -> Div {
        let batch = self.details.batch;
        let scheduling = self.details.scheduling && self.page.kind() == Kind::Todo;
        div()
            .flex()
            .items_center()
            .gap_1()
            .text_sm()
            .when(batch, |d| d.py_1().flex_shrink_0())
            .child(
                {
                    let toggle = cx.listener(|this, _, w, cx| {
                    this.details.batch = !this.details.batch;
                    this.details.scheduling = false;
                    this.details.selected.clear();
                    this.details
                        .batch_due
                        .update(cx, |s, cx| s.set_date(Date::Single(None), w, cx));
                    cx.notify()
                });
                    if batch {
                        action("结束整理", ACCENT).on_click(toggle).into_any_element()
                    } else {
                        icon_button("批量整理", Glyph::ListChecks, MUTED).on_click(toggle).into_any_element()
                    }
                },
            )
            .when(batch, |d| {
                d.child(format!("已选 {}", self.details.selected.len()))
                    .child(
                        action(
                            if self.details.selected.is_empty() {
                                "全选"
                            } else {
                                "清空"
                            },
                            MUTED,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            if this.details.selected.is_empty() {
                                let rows = this.visible(cx);
                                if rows.len() > 500 {
                                    this.error = Some("一次最多选择 500 条，请先筛选列表".into());
                                } else {
                                    this.details.selected = rows.iter().map(|e| e.id).collect();
                                }
                            } else {
                                this.details.selected.clear();
                            }
                            cx.notify()
                        })),
                    )
                    .when(self.page.kind() == Kind::Todo, |d| {
                        d.child(
                            action(if scheduling { "分组" } else { "排期" }, ACCENT).on_click(
                                cx.listener(|this, _, _, cx| {
                                    this.details.scheduling = !this.details.scheduling;
                                    cx.notify()
                                }),
                            ),
                        )
                    })
                    .when(!scheduling, |d| {
                        d.child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .child(Input::new(&self.details.target).id("regroup")),
                        )
                        .child(action("移动分组", ACCENT).on_click(cx.listener(
                            |this, _, w, cx| {
                                let ids = this.details.selected.iter().copied().collect();
                                let category = this.details.target.read(cx).value().to_string();
                                this.invoke(Command::RegroupEntries { ids, category }, w, cx)
                            },
                        )))
                    })
                    .when(scheduling, |d| {
                        d.child(
                            div().w(px(152.)).child(
                                DatePicker::new(&self.details.batch_due)
                                    .placeholder(palette::tr("选择日期"))
                                    .accessibility_label("批量排期日期"),
                            ),
                        )
                        .child(action("确认排期", ACCENT).on_click(cx.listener(
                            |this, _, w, cx| {
                                let Some(date) = this.details.batch_due.read(cx).date().start()
                                else {
                                    this.error = Some("请先选择日期".into());
                                    cx.notify();
                                    return;
                                };
                                let ids = this.details.selected.iter().copied().collect();
                                this.invoke(
                                    Command::PlanTodos {
                                        ids,
                                        due: date.to_string(),
                                    },
                                    w,
                                    cx,
                                )
                            },
                        )))
                        .child(
                            action("清除日期", MUTED).on_click(cx.listener(|this, _, w, cx| {
                                let ids = this.details.selected.iter().copied().collect();
                                this.invoke(
                                    Command::PlanTodos {
                                        ids,
                                        due: String::new(),
                                    },
                                    w,
                                    cx,
                                )
                            })),
                        )
                    })
            })
    }
}
