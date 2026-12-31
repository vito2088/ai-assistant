use super::*;

#[derive(Clone, Copy)]
pub(super) struct OrderItem {
    pub parent: Option<&'static str>,
    pub id: &'static str,
    pub label: &'static str,
    pub index: usize,
    pub count: usize,
}

impl Render for OrderItem {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .rounded_md()
            .px_3()
            .py_1()
            .bg(palette::ink(TINT))
            .text_color(palette::ink(ACCENT))
            .child(self.label)
    }
}
impl OrderItem {
    fn place(self, target: usize, ws: &mut Workspace, w: &mut Window, cx: &mut Context<Workspace>) {
        if target == self.index || target >= self.count {
            return;
        }
        let cmd = if self.parent.is_some() {
            Command::ConfigureFeature {
                feature: self.id.into(),
                visible: None,
                position: Some(target),
            }
        } else {
            Command::ConfigureGroup {
                group: self.id.into(),
                visible: None,
                position: Some(target),
            }
        };
        ws.invoke(cmd, w, cx)
    }
    pub(super) fn grip(self, cx: &Context<Workspace>) -> impl IntoElement + use<> {
        div()
            .id("order-handle")
            .role(Role::Button)
            .aria_label(format!("调整{}顺序，Alt 加上下键", self.label))
            .focusable()
            .tab_stop(true)
            .cursor_pointer()
            .text_color(palette::ink(MUTED))
            .rounded_md()
            .w(px(22.))
            .h(px(26.))
            .flex()
            .items_center()
            .justify_center()
            .hover(|s| s.bg(palette::ink(TINT)))
            .focus(|s| s.bg(palette::ink(TINT)))
            .child("⠿")
            .on_drag(self, |v, _, _, cx| cx.new(|_| *v))
            .on_key_down(cx.listener(move |this, e: &KeyDownEvent, w, cx| {
                if !e.keystroke.modifiers.alt {
                    return;
                }
                let target = match e.keystroke.key.as_str() {
                    "up" => self.index.saturating_sub(1),
                    "down" => self.index + 1,
                    _ => return,
                };
                cx.stop_propagation();
                w.prevent_default();
                self.place(target, this, w, cx)
            }))
    }
    pub(super) fn controls(self, shown: bool, cx: &Context<Workspace>) -> Div {
        let shift = |label, icon, target: Option<usize>| {
            div().size(px(29.)).when_some(target, |d, index| {
                d.child(
                    icon_button(label, icon, MUTED)
                        .on_click(cx.listener(move |ws, _, w, cx| self.place(index, ws, w, cx))),
                )
            })
        };
        div()
            .flex()
            .items_center()
            .gap_1()
            .flex_shrink_0()
            .child(shift("上移", Glyph::ChevronUp, self.index.checked_sub(1)))
            .child(shift(
                "下移",
                Glyph::ChevronDown,
                (self.index + 1 < self.count).then_some(self.index + 1),
            ))
            .child(
                div().ml_3().child(
                    settings::toggle(if shown { "隐藏" } else { "显示" }, shown)
                        .aria_label(format!(
                            "{}{}",
                            if shown { "隐藏" } else { "显示" },
                            self.label
                        ))
                        .on_click(cx.listener(move |ws, _, w, cx| {
                            let visible = Some(!shown);
                            let cmd = if self.parent.is_some() {
                                Command::ConfigureFeature {
                                    feature: self.id.into(),
                                    visible,
                                    position: None,
                                }
                            } else {
                                Command::ConfigureGroup {
                                    group: self.id.into(),
                                    visible,
                                    position: None,
                                }
                            };
                            ws.invoke(cmd, w, cx)
                        })),
                ),
            )
    }
    pub(super) fn row(self, cx: &Context<Workspace>) -> Stateful<Div> {
        div()
            .id(self.id)
            .flex()
            .items_center()
            .drag_over::<OrderItem>(|style, _, _, _| style.bg(palette::ink(TINT)))
            .on_drop(cx.listener(move |this, source: &OrderItem, w, cx| {
                if self.parent == source.parent {
                    source.place(self.index, this, w, cx);
                }
            }))
            .child(self.grip(cx))
    }
}

const DOCUMENT: &[(&str, &str)] = &[("todo", "事项"), ("note", "笔记")];
const TOOLS: &[(&str, &str)] = &[
    ("screenshot", "截图"),
    ("recording", "录屏"),
    ("calculator", "计算器"),
    ("reminder", "提醒"),
    ("colorPicker", "取色"),
    ("screenOff", "一键灭屏"),
    ("drawing", "绘画"),
    ("diskCleanup", "磁盘管理"),
    ("systemApps", "系统应用"),
];

fn children(group: &str) -> &'static [(&'static str, &'static str)] {
    match group {
        "document" => DOCUMENT,
        "tools" => TOOLS,
        "terminal" => &[("terminalSessions", "本地终端与 SSH")],
        "workbench" => &[("project", "项目")],
        "files" => &[("localFiles", "本机文件")],
        "browser" => &[("webTabs", "网页标签")],
        "editor" => &[("codeWorkspace", "本地项目编辑")],
        _ => &[],
    }
}
fn owner(id: &str) -> Option<&'static str> {
    groups()
        .into_iter()
        .find(|g| children(g.id).iter().any(|v| v.0 == id))
        .map(|g| g.id)
}
fn page_feature(page: Page) -> Option<&'static str> {
    match page {
        Page::Notes => Some("note"),
        Page::Calculator => Some("calculator"),
        Page::Reminders => Some("reminder"),
        _ if page.documents() => Some("todo"),
        _ => None,
    }
}
impl Layout {
    pub(super) fn normalize_children(&mut self) {
        self.disabled.retain(|id| owner(id).is_some());
        self.children.retain(|group, _| !children(group).is_empty());
        for group in groups() {
            let ids = children(group.id);
            if ids.is_empty() {
                continue;
            }
            let order = self.children.entry(group.id.to_string()).or_default();
            let mut seen = std::collections::HashSet::new();
            order.retain(|id| ids.iter().any(|item| item.0 == id) && seen.insert(id.clone()));
            for &(id, _) in ids {
                if !seen.contains(id) {
                    order.push(id.to_string());
                }
            }
            if self.hidden.iter().any(|id| id == group.id) {
                self.disabled.extend(ids.iter().map(|v| v.0.to_string()));
            }
        }
        self.disabled.sort();
        self.disabled.dedup();
    }
    pub(super) fn set_children(&mut self, group: &str, show: bool) {
        self.disabled.retain(|id| owner(id) != Some(group));
        if !show {
            self.disabled
                .extend(children(group).iter().map(|v| v.0.to_string()));
        }
    }
    pub(in crate::workspace) fn feature(&self, id: &str) -> bool {
        !self.disabled.iter().any(|v| v == id) && owner(id).is_some_and(|g| self.visible(g))
    }
    pub(in crate::workspace) fn rank(&self, group: &str, id: &str) -> usize {
        self.children
            .get(group)
            .and_then(|v| v.iter().position(|x| x == id))
            .unwrap_or(usize::MAX)
    }
    pub(in crate::workspace) fn configure_feature(
        &mut self,
        store: &Store,
        id: String,
        visible: Option<bool>,
        position: Option<usize>,
    ) -> anyhow::Result<()> {
        let group = owner(&id).ok_or_else(|| anyhow::anyhow!("未知子功能"))?;
        let mut next = self.clone();
        if let Some(index) = position {
            let order = next
                .children
                .get_mut(group)
                .ok_or_else(|| anyhow::anyhow!("找不到所属栏目"))?;
            anyhow::ensure!(index < order.len(), "位置超出范围");
            order.retain(|v| v != &id);
            order.insert(index, id.clone());
        }
        if let Some(show) = visible {
            next.disabled.retain(|v| v != &id);
            if !show {
                next.disabled.push(id);
            }
            next.hidden.retain(|v| v != group);
            if children(group)
                .iter()
                .all(|v| next.disabled.iter().any(|id| id == v.0))
            {
                next.hidden.push(group.to_string());
            }
        }
        store.set_preference("nav_layout", &serde_json::to_string(&next)?)?;
        *self = next;
        Ok(())
    }
    pub(super) fn leaves(&self, group: &str) -> Vec<(&'static str, &'static str)> {
        let mut list = children(group).to_vec();
        list.sort_by_key(|v| self.rank(group, v.0));
        list
    }
    pub(super) fn page_enabled(&self, page: Page) -> bool {
        page_feature(page).is_none_or(|id| self.feature(id))
    }
    pub(super) fn pages(&self, g: &Group) -> Vec<Page> {
        if !self.visible(g.id) {
            return vec![];
        }
        let mut list = g
            .pages
            .iter()
            .copied()
            .filter(|p| self.page_enabled(*p))
            .collect::<Vec<_>>();
        list.sort_by_key(|p| page_feature(*p).map_or(0, |id| self.rank(g.id, id) + 1));
        list
    }
    pub(in crate::workspace) fn available(&self, page: Page) -> bool {
        groups()
            .iter()
            .any(|g| g.pages.contains(&page) && self.visible(g.id) && self.page_enabled(page))
    }
}
impl Workspace {
    pub(in crate::workspace) fn reconcile_layout(
        &mut self,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.layout.feature("todo") {
            self.compact = false;
        }
        if !self.layout.feature("systemApps") {
            self.utility.shortcuts = None;
            self.utility.apps.leave();
        }
        #[cfg(windows)]
        if match self.capture.panel {
            assistant_protocol::CapturePanel::Screenshot => !self.layout.feature("screenshot"),
            assistant_protocol::CapturePanel::Recording => !self.layout.feature("recording"),
            assistant_protocol::CapturePanel::Home => false,
        } {
            self.capture.leave();
        }
        if self.layout.available(self.page) {
            return;
        }
        let target = self
            .layout
            .pages(&self.group())
            .first()
            .copied()
            .or_else(|| {
                self.layout
                    .groups()
                    .iter()
                    .flat_map(|g| self.layout.pages(g))
                    .next()
            })
            .unwrap_or(Page::Data);
        self.navigate(target, w, cx);
    }
    pub(super) fn feature_rows(&self, group: &str, cx: &mut Context<Self>) -> Vec<Div> {
        let leaves = self.layout.leaves(group);
        let count = leaves.len();
        if count <= 1 {
            return vec![];
        }
        leaves
            .into_iter()
            .enumerate()
            .map(|(i, (id, title))| {
                let shown = self.layout.feature(id);
                let item = OrderItem {
                    parent: owner(id),
                    id,
                    label: title,
                    index: i,
                    count,
                };
                div().pl_8().pr_3().bg(palette::ink(0xf6f8fc)).child(
                    item.row(cx)
                        .test_support()
                        .h(px(42.))
                        .gap_2()
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_color(palette::ink(if shown { INK } else { MUTED }))
                                .child(palette::tr(title)),
                        )
                        .child(item.controls(shown, cx)),
                )
            })
            .collect()
    }
}
