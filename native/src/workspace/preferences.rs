//! Portable UI-only JSON. No paths, external programs, endpoints, or credentials.
use super::*;
use anyhow::{Context as _, Result, ensure};
use assistant_protocol::TimelinePeriod;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    io::{Read, Write},
    path::Path,
};
mod external;

const LIMIT: usize = 8192;
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Snapshot {
    version: u8,
    dark: bool,
    language: String,
    sidebar_collapsed: bool,
    sidebar_metrics_visible: bool,
    compact: bool,
    terminal_sidebar: bool,
    terminal_light: bool,
    todo_timeline: TimelinePeriod,
}

impl Default for Snapshot {
    fn default() -> Self {
        Self {
            version: 1,
            dark: false,
            language: "zh-CN".into(),
            sidebar_collapsed: false,
            sidebar_metrics_visible: true,
            compact: false,
            terminal_sidebar: false,
            terminal_light: false,
            todo_timeline: TimelinePeriod::None,
        }
    }
}

impl Snapshot {
    fn parse(raw: &str) -> Result<Self> {
        ensure!(raw.len() <= LIMIT, "偏好文件不能超过 8 KiB");
        let raw = raw.trim_start_matches('\u{feff}').trim();
        ensure!(raw.starts_with('{'), "请输入完整的 JSON 对象");
        // Parse the original object directly, so duplicate fields cannot be collapsed by Value.
        let next: Self = serde_json::from_str(raw).map_err(|e| {
            anyhow::anyhow!(
                "第 {} 行第 {} 列的 JSON、字段或类型无效，请对照默认配置",
                e.line(),
                e.column()
            )
        })?;
        ensure!(next.version == 1, "不支持该偏好文件版本");
        ensure!(
            matches!(next.language.as_str(), "zh-CN" | "en" | "es"),
            "语言仅支持 zh-CN、en 或 es"
        );
        Ok(next)
    }

    fn current(ws: &Workspace, cx: &App) -> Self {
        Self {
            dark: appearance::state()["dark"] == true,
            language: appearance::language().to_owned(),
            compact: ws.compact,
            sidebar_collapsed: ws.collapsed,
            sidebar_metrics_visible: ws.metrics.read(cx).visible,
            terminal_sidebar: ws.terminals.sidebar,
            terminal_light: ws.terminals.light,
            todo_timeline: ws.details.timeline,
            version: 1,
        }
    }

    fn json(&self) -> Result<String> {
        Ok(serde_json::to_string_pretty(self)? + "\n")
    }

    fn values(&self) -> Result<[(&'static str, String); 7]> {
        Ok([
            (
                "appearance",
                json!({"dark":self.dark,"language":self.language}).to_string(),
            ),
            ("compact", self.compact.to_string()),
            ("sidebar_collapsed", self.sidebar_collapsed.to_string()),
            (
                "sidebar_metrics_visible",
                self.sidebar_metrics_visible.to_string(),
            ),
            ("terminal_sidebar", self.terminal_sidebar.to_string()),
            ("terminal_light", self.terminal_light.to_string()),
            ("todo_timeline", serde_json::to_string(&self.todo_timeline)?),
        ])
    }

    fn persist(&self, store: &Store, expected: &Self) -> Result<()> {
        let mut changes = Vec::new();
        for ((key, value), (_, prior)) in self.values()?.into_iter().zip(expected.values()?) {
            let actual = store.preference(key)?;
            if let Some(current) = &actual {
                ensure!(
                    current == &prior,
                    "偏好已在其他窗口修改，请重新打开应用后再编辑"
                );
            }
            changes.push((key, actual, value));
        }
        store.update_ui_preferences(&changes)
    }
}

pub(super) fn validate(raw: &str) -> Result<String> {
    Snapshot::parse(raw)?.json()
}

fn path_allowed(path: &Path) -> Result<()> {
    ensure!(
        path.extension()
            .and_then(|s| s.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("json"))
            && path
                .file_name()
                .is_some_and(|name| !name.to_string_lossy().contains(':')),
        "请选择 .json 文件"
    );
    Ok(())
}

fn read_file(path: &Path) -> Result<String> {
    path_allowed(path)?;
    let meta = path
        .symlink_metadata()
        .map_err(|_| anyhow::anyhow!("无法读取偏好文件"))?;
    ensure!(
        meta.is_file() && meta.len() <= LIMIT as u64,
        "请使用不超过 8 KiB 的普通 JSON 文件"
    );
    read_json(std::fs::File::open(path)?)
}

fn read_json(file: std::fs::File) -> Result<String> {
    let mut raw = String::new();
    file.take(LIMIT as u64 + 1)
        .read_to_string(&mut raw)
        .context("请使用 UTF-8 编码的 JSON 文件")?;
    validate(&raw)
}

fn export(path: &Path, content: &str) -> Result<()> {
    path_allowed(path)?;
    let json = validate(content)?;
    let mut file = tempfile::NamedTempFile::new_in(path.parent().context("请选择导出目录")?)?;
    file.write_all(json.as_bytes())?;
    file.as_file().sync_all()?;
    file.persist_noclobber(path)
        .map_err(|_| anyhow::anyhow!("无法新建文件，请检查权限或选择其他名称"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[::core::prelude::v1::test]
    fn export_and_read_only_canonical_interface_fields() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("desktop.json");
        let content = Snapshot::default().json()?;
        export(&path, &content)?;
        assert_eq!(read_file(&path)?, content);
        assert!(export(&path, &content).is_err());
        assert!(export(&dir.path().join("desktop.cmd"), &content).is_err());
        assert!(
            validate(&content.replace("\"version\": 1", "\"version\": 1, \"version\": 1")).is_err()
        );
        assert!(validate(&content.replace("zh-CN", "account-name")).is_err());
        assert!(validate("[]").is_err());
        assert!(validate(&" ".repeat(LIMIT + 1)).is_err());
        let mut invalid: Value = serde_json::from_str(&content)?;
        invalid["external_editor"] = json!("sensitive-path");
        std::fs::write(&path, invalid.to_string())?;
        let message = read_file(&path).unwrap_err().to_string();
        assert!(!message.contains("sensitive-path"));
        Ok(())
    }

    #[::core::prelude::v1::test]
    fn preference_restore_is_atomic_and_cannot_set_secrets() -> Result<()> {
        let store = Store::temporary()?;
        let prior = Snapshot::default();
        let next = Snapshot {
            dark: true,
            language: "es".into(),
            compact: true,
            ..prior.clone()
        };
        next.persist(&store, &prior)?;
        assert_eq!(store.preference("compact")?.as_deref(), Some("true"));
        assert!(prior.persist(&store, &prior).is_err());
        let wrong = vec![
            ("compact", Some("true".into()), "false".into()),
            ("shared_models_v1", None, "{}".into()),
        ];
        assert!(store.update_ui_preferences(&wrong).is_err());
        assert_eq!(store.preference("compact")?.as_deref(), Some("true"));
        assert!(store.preference("shared_models_v1")?.is_none());
        prior.persist(&store, &next)?;
        assert_eq!(store.preference("compact")?.as_deref(), Some("false"));
        Ok(())
    }
}

pub(super) struct Preferences {
    input: Entity<TextareaState>,
    expected: Option<String>,
    external: Option<external::Copy>,
    external_preview: Option<String>,
    previous: Option<String>,
    message: Option<String>,
    issue: Option<String>,
    discard: bool,
    busy: bool,
}

impl Preferences {
    pub(super) fn new(w: &mut Window, cx: &mut Context<Workspace>) -> Self {
        let input = cx.new(|cx| TextareaState::new(w, cx).rows(11));
        cx.subscribe(&input, |this, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                this.preferences.discard = false;
                this.preferences.issue = None;
                cx.notify();
            }
        })
        .detach();
        Self {
            input,
            expected: None,
            external: None,
            external_preview: None,
            previous: None,
            message: None,
            issue: None,
            discard: false,
            busy: false,
        }
    }

    fn fill(&mut self, raw: String, w: &mut Window, cx: &mut Context<Workspace>) {
        self.input.update(cx, |s, cx| s.set_value(raw, w, cx));
        self.issue = None;
        self.discard = false;
        cx.notify();
    }
}

impl Workspace {
    pub(super) fn settings_document(&self, cx: &App) -> Result<Value> {
        Ok(json!({
            "content":Snapshot::current(self,cx).json()?,
            "defaults":Snapshot::default().json()?,
            "editing":self.preferences.expected.is_some(),
            "busy":self.preferences.busy,
            "external_copy":self.preferences.external.is_some(),
            "external_preview":self.preferences.external_preview.is_some()
        }))
    }

    pub(super) fn save_settings_document(
        &mut self,
        content: &str,
        expected: &str,
        cx: &mut Context<Self>,
    ) -> Result<()> {
        let next = Snapshot::parse(content)?;
        let prior = Snapshot::parse(expected)?;
        ensure!(
            Snapshot::current(self, cx) == prior,
            "界面偏好已改变，请重新读取后再保存"
        );
        next.persist(&self.store, &prior)?;
        self.preferences.previous = Some(prior.json()?);
        self.compact = next.compact;
        self.collapsed = next.sidebar_collapsed;
        self.terminals.sidebar = next.terminal_sidebar;
        self.terminals.light = next.terminal_light;
        self.details.timeline = next.todo_timeline;
        if self.metrics.read(cx).visible != next.sidebar_metrics_visible {
            self.metrics.update(cx, |m, cx| {
                *m = Default::default();
                m.visible = next.sidebar_metrics_visible;
                cx.notify();
            });
        }
        if next.dark != prior.dark || next.language != prior.language {
            self.apply_saved_appearance(next.dark, next.language, cx)
                .context("偏好已保存，部分内嵌页需重新打开")?;
        }
        cx.notify();
        Ok(())
    }

    fn pick_preferences(
        &mut self,
        writing: bool,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<()> {
        ensure!(!self.preferences.busy, "正在选择偏好文件");
        ensure!(self.preferences.expected.is_none(), "请先关闭偏好编辑器");
        let current = Snapshot::current(self, cx).json()?;
        self.preferences.busy = true;
        self.preferences.message = None;
        self.preferences.issue = None;
        cx.notify();
        if writing {
            let dir = dirs::document_dir().unwrap_or_else(std::env::temp_dir);
            let pick = cx.prompt_for_new_path(&dir, Some("assistant-ui.json"));
            cx.spawn(async move |weak, cx| {
                let result = match pick.await {
                    Ok(Ok(Some(path))) => cx
                        .background_executor()
                        .spawn(async move { export(&path, &current) })
                        .await
                        .map(|_| Some("已导出当前界面偏好".to_owned())),
                    Ok(Ok(None)) => Ok(None),
                    _ => Err(anyhow::anyhow!("无法打开保存对话框")),
                };
                let _ = weak.update(cx, |this, cx| {
                    this.preferences.busy = false;
                    match result {
                        Ok(message) => this.preferences.message = message,
                        Err(e) => this.preferences.issue = Some(e.to_string()),
                    }
                    cx.notify();
                });
            })
            .detach();
        } else {
            let pick = cx.prompt_for_paths(PathPromptOptions {
                files: true,
                directories: false,
                multiple: false,
                prompt: Some("选择界面偏好 JSON 文件".into()),
            });
            cx.spawn_in(w, async move |weak, cx| {
                let result = match pick.await {
                    Ok(Ok(Some(paths))) if paths.len() == 1 => cx
                        .background_executor()
                        .spawn(async move { read_file(&paths[0]) })
                        .await
                        .map(Some),
                    Ok(Ok(None)) => Ok(None),
                    _ => Err(anyhow::anyhow!("无法读取所选文件")),
                };
                let _ = weak.update_in(cx, |this, w, cx| {
                    this.preferences.busy = false;
                    match result {
                        Ok(Some(content)) => {
                            this.preferences.expected = Some(current);
                            this.preferences.fill(content, w, cx);
                            this.preferences.message =
                                Some("已载入预览。校验并保存后才会生效。".into());
                        }
                        Ok(None) => {}
                        Err(e) => this.preferences.issue = Some(e.to_string()),
                    }
                    cx.notify();
                });
            })
            .detach();
        }
        Ok(())
    }

    fn preference_action(
        &mut self,
        label: &str,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<()> {
        ensure!(!self.preferences.busy, "正在处理偏好文件");
        let current = Snapshot::current(self, cx).json()?;
        let raw = self.preferences.input.read(cx).value().to_string();
        self.preferences.message = None;
        self.preferences.issue = None;
        self.preferences.discard = false;
        match label {
            "外部编辑器打开" | "打开文件夹" | "重新加载" => {
                ensure!(self.preferences.expected.is_none(), "请先关闭偏好编辑器");
                self.external_preferences(label, current, w, cx)?;
            }
            "结束外部编辑" => {
                ensure!(self.preferences.expected.is_none(), "请先关闭偏好编辑器");
                self.preferences.external = None;
                self.preferences.message =
                    Some("已保留外部副本，可通过「导入预览」再次使用。".into());
            }
            "编辑 JSON" | "恢复默认" | "撤销上次保存" => {
                let content = match label {
                    "恢复默认" => Snapshot::default().json()?,
                    "撤销上次保存" => self
                        .preferences
                        .previous
                        .clone()
                        .context("暂无上一次偏好")?,
                    _ => current.clone(),
                };
                self.preferences.expected = Some(current);
                self.preferences.fill(content, w, cx);
                if label != "编辑 JSON" {
                    self.preferences.message = Some("请检查预览。校验并保存后才会生效。".into());
                }
            }
            "导出 JSON" | "导入预览" => self.pick_preferences(label == "导出 JSON", w, cx)?,
            "格式化" => self.preferences.fill(validate(&raw)?, w, cx),
            "校验并保存" if self.preferences.external_preview.is_some() => {
                validate(&raw)?;
                self.external_preferences(label, current, w, cx)?;
            }
            "校验并保存" => {
                let expected = self
                    .preferences
                    .expected
                    .clone()
                    .context("请先打开编辑器")?;
                self.save_settings_document(&raw, &expected, cx)?;
                self.preferences.expected = None;
                self.preferences.message = Some("JSON 设置已保存".into());
            }
            "关闭" if self.preferences.expected.as_deref() != Some(raw.as_str()) => {
                self.preferences.discard = true
            }
            "关闭" | "放弃修改" => {
                self.preferences.expected = None;
                self.preferences.external_preview = None;
            }
            _ => anyhow::bail!("不支持的偏好操作"),
        }
        Ok(())
    }

    fn preference_buttons(&self, labels: &[&'static str], cx: &mut Context<Self>) -> Div {
        div()
            .flex()
            .flex_wrap()
            .gap_1()
            .items_center()
            .children(labels.iter().copied().map(|label| {
                action(
                    label,
                    match label {
                        "放弃修改" => RED,
                        "关闭" => MUTED,
                        _ => ACCENT,
                    },
                )
                .on_click(cx.listener(move |this, _, w, cx| {
                    if let Err(e) = this.preference_action(label, w, cx) {
                        this.preferences.issue = Some(e.to_string());
                    }
                    cx.notify();
                }))
            }))
    }

    pub(super) fn preference_options(&self, cx: &mut Context<Self>) -> Div {
        let prefs = &self.preferences;
        let open = prefs.expected.is_some();
        div().flex().flex_col().gap_2()
            .child(div().font_weight(FontWeight::SEMIBOLD).text_base().child("界面偏好 JSON"))
            .child(div().text_xs().text_color(palette::ink(MUTED)).child("仅含外观、语言、侧栏、紧凑模式、系统指标、终端显示和事项时间轴。导入只预览，导出不覆盖已有文件。"))
            .when(prefs.busy,|d|d.child("正在处理偏好文件…"))
            .when(!open && !prefs.busy && prefs.external.is_none(),|d| {
                let mut choices=vec!["编辑 JSON","导出 JSON","导入预览","恢复默认"];
                if prefs.previous.is_some(){choices.push("撤销上次保存");}
                #[cfg(windows)]
                choices.extend(["外部编辑器打开", "打开文件夹"]);
                d.child(self.preference_buttons(&choices,cx))
            })
            .when_some(prefs.external.as_ref(), |d, copy| {
                d.child(div().text_xs().text_color(palette::ink(MUTED)).child(
                    format!("外部副本 {} · 在记事本保存后点「重新加载」。应用只保存预览中的偏好，副本会保留。",copy.name())))
                    .when(!open && !prefs.busy, |d| d.child(self.preference_buttons(
                        &["重新加载","外部编辑器打开","打开文件夹","结束外部编辑"],cx)))
            })
            .when(open && !prefs.busy,|d|{
                let validation=validate(prefs.input.read(cx).value().as_ref());
                d.child(Textarea::new(&prefs.input).aria_label("JSON 设置内容").h(px(234.)))
                    .child(div().text_xs().text_color(palette::ink(if validation.is_ok(){MUTED}else{RED}))
                        .child(validation.err().map(|e|e.to_string()).unwrap_or_else(||"格式正确，可以保存".into())))
                    .child(self.preference_buttons(&["格式化","校验并保存",if prefs.discard{"放弃修改"}else{"关闭"}],cx))
            })
            .when_some(prefs.message.clone(),|d,m|d.child(div().text_sm().text_color(palette::ink(ACCENT)).child(m)))
            .when_some(prefs.issue.clone(),|d,m|d.child(div().text_sm().text_color(palette::ink(RED)).child(m)))
    }
}
