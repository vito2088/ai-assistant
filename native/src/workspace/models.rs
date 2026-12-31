//! Chat and the desktop companion share a single model selection.
//! No protocol action accepts credentials or returns the provider struct.
use super::provider::Provider;
use super::*;
use anyhow::{Context as _, Result, ensure};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use serde::{Deserialize, Serialize};

mod connection;

const PREF: &str = "shared_models_v1";
const ENV: &str = "env";

#[derive(Clone, Serialize, Deserialize)]
struct Profile {
    id: String,
    label: String,
    root: String,
    model: String,
    encrypted: String,
    #[serde(skip)]
    temporary_key: String,
}

#[derive(Clone, Default, Serialize, Deserialize)]
struct Catalog {
    profiles: Vec<Profile>,
    selected: Option<String>,
    sequence: u64,
}

struct Editor {
    id: Option<String>,
    label: Entity<InputState>,
    root: Entity<InputState>,
    model: Entity<InputState>,
    key: Entity<InputState>,
    clear_key: bool,
    check: connection::Check,
    _watch: Vec<Subscription>,
}

pub(super) struct Models {
    data: Catalog,
    env: Option<Provider>,
    editor: Option<Editor>,
    deleting: Option<String>,
    load_failed: bool,
    error: Option<String>,
}

#[cfg(windows)]
fn dpapi(bytes: &[u8], context: &str, protect: bool) -> Result<Vec<u8>> {
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::{
        Foundation::LocalFree,
        Security::Cryptography::{
            CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData,
        },
    };
    let input = CRYPT_INTEGER_BLOB {
        cbData: bytes.len().try_into()?,
        pbData: bytes.as_ptr().cast_mut(),
    };
    let entropy = CRYPT_INTEGER_BLOB {
        cbData: context.len().try_into()?,
        pbData: context.as_ptr().cast_mut(),
    };
    let mut output = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: null_mut(),
    };
    // DPAPI allocates the result with LocalAlloc. User scope, no machine-wide key or prompts.
    let ok = unsafe {
        if protect {
            CryptProtectData(
                &input,
                null(),
                &entropy,
                null(),
                null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        } else {
            CryptUnprotectData(
                &input,
                null_mut(),
                &entropy,
                null(),
                null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        }
    };
    ensure!(
        ok != 0 && !output.pbData.is_null(),
        "无法使用当前 Windows 用户保护或读取密钥，请重新填写"
    );
    let value = unsafe {
        let value = std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec();
        std::ptr::write_bytes(output.pbData, 0, output.cbData as usize);
        LocalFree(output.pbData.cast());
        value
    };
    Ok(value)
}

#[cfg(not(windows))]
fn dpapi(_bytes: &[u8], _context: &str, _protect: bool) -> Result<Vec<u8>> {
    anyhow::bail!("当前系统无法安全保存密钥，请使用环境变量")
}

impl Profile {
    fn context(&self) -> String {
        format!("assistant-model/v1/{}/{}", self.id, self.root)
    }
    fn has_key(&self) -> bool {
        !self.encrypted.is_empty() || !self.temporary_key.is_empty()
    }

    fn provider(&self) -> Result<Provider> {
        let mut p = Provider {
            root: self.root.clone(),
            model: self.model.clone(),
            key: String::new(),
        };
        p.endpoint()?;
        p.key = if self.encrypted.is_empty() {
            self.temporary_key.clone()
        } else {
            let bytes = STANDARD
                .decode(&self.encrypted)
                .map_err(|_| anyhow::anyhow!("保存的密钥无效，请重新填写"))?;
            String::from_utf8(dpapi(&bytes, &self.context(), false)?)
                .map_err(|_| anyhow::anyhow!("无法读取密钥，请重新填写"))?
        };
        Ok(p)
    }

    fn configure(
        &mut self,
        provider: Provider,
        label: String,
        clear: bool,
        temporary: bool,
    ) -> Result<()> {
        ensure!(
            !label.is_empty()
                && label.chars().count() <= 60
                && !label.chars().any(char::is_control),
            "配置名称应为 1 至 60 个字符"
        );
        ensure!(
            !provider.model.is_empty()
                && provider.model.len() <= 256
                && !provider.model.chars().any(char::is_control),
            "请填写有效的模型 ID"
        );
        ensure!(
            !provider.root.is_empty()
                && provider.root.len() <= 2048
                && !provider.root.chars().any(char::is_whitespace),
            "请填写有效的服务地址"
        );
        provider.endpoint().map_err(|_| {
            anyhow::anyhow!("请输入 HTTPS 或本地 HTTP 服务地址，不能包含账号、查询参数或片段")
        })?;
        ensure!(
            !provider.root.ends_with("/chat/completions"),
            "请填写基础地址，不包含 /chat/completions"
        );
        ensure!(
            provider.key.len() <= 8192 && provider.key.bytes().all(|b| b.is_ascii_graphic()),
            "密钥含无效字符或过长"
        );
        ensure!(
            provider.key.is_empty() || !clear,
            "请取消清除密钥选项，或清空密钥输入框"
        );
        ensure!(
            self.root == provider.root || !self.has_key() || !provider.key.is_empty() || clear,
            "更换服务地址后请重新填写密钥，或明确清除原密钥"
        );
        self.root = provider.root;
        self.model = provider.model;
        self.label = label;
        if clear || !provider.key.is_empty() {
            self.temporary_key.clear();
            self.encrypted.clear();
            if temporary {
                self.temporary_key = provider.key;
            } else if !provider.key.is_empty() {
                self.encrypted =
                    STANDARD.encode(dpapi(provider.key.as_bytes(), &self.context(), true)?);
            }
        }
        Ok(())
    }
}

impl Catalog {
    fn load(store: &Store) -> Result<Self> {
        let Some(raw) = store.preference(PREF)? else {
            return Ok(Self::default());
        };
        let data: Self = serde_json::from_str(&raw)?;
        let mut ids = std::collections::HashSet::new();
        ensure!(data.profiles.len() <= 100, "模型配置数量异常");
        for p in &data.profiles {
            ensure!(
                p.id.strip_prefix("model-")
                    .and_then(|s| s.parse::<u64>().ok())
                    .is_some_and(|n| n > 0 && n <= data.sequence)
                    && ids.insert(&p.id),
                "模型配置编号无效"
            );
        }
        Ok(data)
    }

    fn save(&self, store: &Store) -> Result<()> {
        if !store.is_temporary() {
            let raw = serde_json::to_string(self)?;
            store
                .set_preference(PREF, &raw)
                .map_err(|_| anyhow::anyhow!("模型配置写入失败"))?;
        }
        Ok(())
    }
}

impl Models {
    pub(super) fn new(store: &Store, _w: &mut Window, _cx: &mut Context<Workspace>) -> Self {
        let provider = Provider::from_env();
        let env = provider.endpoint().is_ok().then_some(provider);
        let saved = Catalog::load(store);
        let load_failed = saved.is_err();
        let mut data = saved.unwrap_or_default();
        if data.selected.is_none() && data.profiles.is_empty() && env.is_some() && !load_failed {
            data.selected = Some(ENV.into());
        }
        Self {
            data,
            env,
            editor: None,
            deleting: None,
            load_failed,
            error: load_failed.then(|| "读取模型配置失败，已禁止覆盖原配置".into()),
        }
    }

    pub(super) fn editing(&self) -> bool {
        self.editor.is_some()
    }

    pub(super) fn choices(&self) -> Vec<(String, String)> {
        self.env
            .iter()
            .map(|p| (ENV.to_owned(), format!("环境变量 · {}", p.model)))
            .chain(
                self.data
                    .profiles
                    .iter()
                    .map(|p| (p.id.clone(), p.label.clone())),
            )
            .collect()
    }

    pub(super) fn selected(&self) -> Option<String> {
        self.data
            .selected
            .clone()
            .filter(|id| self.choices().iter().any(|(key, _)| key == id))
    }

    pub(super) fn select(&mut self, id: &str, store: &Store) -> Result<()> {
        ensure!(!self.load_failed, "无法读取模型配置");
        ensure!(
            self.choices().iter().any(|(key, _)| key == id),
            "模型配置不存在，请重新选择"
        );
        let mut next = self.data.clone();
        next.selected = Some(id.into());
        next.save(store)?;
        self.data = next;
        self.error = None;
        Ok(())
    }

    pub(super) fn provider(&self) -> Result<Provider> {
        let id = self.selected().context("请先在设置中添加或选择模型")?;
        if id == ENV {
            return self.env.clone().context("环境变量未配置");
        }
        self.data
            .profiles
            .iter()
            .find(|p| p.id == id)
            .context("模型配置不存在")?
            .provider()
    }

    fn save(&mut self, store: &Store, cx: &App) -> Result<()> {
        ensure!(!self.load_failed, "无法读取模型配置");
        let edit = self.editor.as_ref().context("请先打开模型配置")?;
        let label = edit.label.read(cx).value().trim().to_owned();
        let p = edit.draft(cx);
        let mut next = self.data.clone();
        ensure!(
            !next
                .profiles
                .iter()
                .any(|row| Some(&row.id) != edit.id.as_ref()
                    && row.label.eq_ignore_ascii_case(&label)),
            "配置名称重复"
        );
        let current = self.selected();
        let row = if let Some(id) = &edit.id {
            next.profiles
                .iter_mut()
                .find(|r| r.id == *id)
                .context("模型配置已移除")?
        } else {
            ensure!(next.profiles.len() < 100, "最多保存 100 个模型");
            next.sequence = next.sequence.checked_add(1).context("模型编号已满")?;
            let id = format!("model-{}", next.sequence);
            next.profiles.push(Profile {
                id,
                label: String::new(),
                root: String::new(),
                model: String::new(),
                encrypted: String::new(),
                temporary_key: String::new(),
            });
            next.profiles.last_mut().unwrap()
        };
        row.configure(p, label, edit.clear_key, store.is_temporary())?;
        if current.is_none() {
            next.selected = Some(row.id.clone());
        }
        next.save(store)?;
        self.data = next;
        self.editor = None;
        Ok(())
    }

    fn delete(&mut self, id: &str, store: &Store) -> Result<()> {
        ensure!(!self.load_failed, "无法读取模型配置");
        let mut next = self.data.clone();
        let index = next
            .profiles
            .iter()
            .position(|p| p.id == id)
            .context("模型已移除")?;
        next.profiles.remove(index);
        // Never silently reroute an existing conversation to another configured service.
        if next.selected.as_deref() == Some(id) {
            next.selected = None;
        }
        next.save(store)?;
        self.data = next;
        self.deleting = None;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::{TestAppContext, base::Root};
    use std::prelude::v1::test;

    fn local(key: &str) -> Provider {
        Provider {
            root: "http://127.0.0.1:11434/v1".to_owned(),
            model: "local".to_owned(),
            key: key.to_owned(),
        }
    }

    fn profile() -> Profile {
        Profile {
            id: "model-1".into(),
            label: String::new(),
            root: String::new(),
            model: String::new(),
            encrypted: String::new(),
            temporary_key: String::new(),
        }
    }

    #[::core::prelude::v1::test]
    fn keys_are_never_serialized_in_the_clear_or_moved_to_new_urls() -> Result<()> {
        let mut item = profile();
        item.configure(local("dummy-token"), "本机".into(), false, true)?;
        assert!(!serde_json::to_string(&item)?.contains("dummy-token"));
        item.configure(local(""), "改名".into(), false, true)?;
        assert!(item.provider()?.key == "dummy-token");
        for root in [
            "https://example.invalid/v1",
            "http://example.invalid/v1",
            "https://user:pwd@example.invalid/v1",
            "https://example.invalid/?query",
        ] {
            let mut changed = local("");
            changed.root = root.to_string();
            assert!(item.configure(changed, "本机".into(), false, true).is_err());
        }
        item.configure(local(""), "本机".into(), true, true)?;
        assert!(item.provider()?.key.is_empty());
        Ok(())
    }

    #[cfg(windows)]
    #[::core::prelude::v1::test]
    fn protected_profile_round_trip_and_address_binding() -> Result<()> {
        let store = Store::temporary()?;
        let mut item = profile();
        item.configure(local("dpapi-test-only"), "本机".into(), false, false)?;
        let data = Catalog {
            profiles: vec![item],
            selected: Some("model-1".into()),
            sequence: 1,
        };
        let raw = serde_json::to_string(&data)?;
        assert!(!raw.contains("dpapi-test-only"));
        // A test fixture exercises the persistent read path without touching real preferences.
        store.set_preference(PREF, &raw)?;
        let mut loaded = Catalog::load(&store)?;
        assert_eq!(loaded.selected.as_deref(), Some("model-1"));
        assert!(loaded.profiles[0].provider()?.key == "dpapi-test-only");
        loaded.profiles[0].root = "https://example.invalid/v1".into();
        assert!(loaded.profiles[0].provider().is_err());
        Ok(())
    }

    #[gpui_kit::test]
    fn create_select_edit_and_remove_models_without_persisting_temporary_keys(
        cx: &mut TestAppContext,
    ) {
        cx.update(gpui_kit::init);
        let mut workspace = None;
        let handle = cx.open_window(size(px(760.), px(540.)), |w, cx| {
            let view = cx.new(|cx| Workspace::new(Store::temporary().unwrap(), w, cx));
            workspace = Some(view.clone());
            Root::new(view, w, cx)
        });
        let view = workspace.unwrap();
        cx.update_window(handle.into(), |_, w, cx| {
            view.update(cx, |this, cx| {
                this.models.env = None;
                this.models.data.selected = None;
                for label in ["白班", "晚班"] {
                    this.edit_shared_model(None, w, cx);
                    let form = this.models.editor.as_ref().unwrap();
                    for (field, value) in [
                        (&form.label, label),
                        (&form.root, "http://localhost:11434/v1"),
                        (&form.model, "test-local"),
                        (&form.key, "session-only-token"),
                    ] {
                        field.update(cx, |s, cx| s.set_value(value, w, cx));
                    }
                    this.models.save(&this.store, cx).unwrap();
                }
                assert_eq!(this.models.selected().as_deref(), Some("model-1"));
                this.models.select("model-2", &this.store).unwrap();
                assert!(this.models.select("missing", &this.store).is_err());
                assert_eq!(this.models.selected().as_deref(), Some("model-2"));
                this.edit_shared_model(Some("model-2"), w, cx);
                let edit = this.models.editor.as_ref().unwrap();
                assert!(edit.key.read(cx).value().is_empty());
                edit.label.update(cx, |s, cx| s.set_value("白班", w, cx));
                assert!(this.models.save(&this.store, cx).is_err());
                this.models
                    .editor
                    .as_ref()
                    .unwrap()
                    .label
                    .update(cx, |s, cx| s.set_value("夜班", w, cx));
                this.models.save(&this.store, cx).unwrap();
                assert_eq!(this.models.choices()[1].1, "夜班");
                assert!(this.models.provider().unwrap().key == "session-only-token");
                this.models.delete("model-2", &this.store).unwrap();
                assert!(this.models.delete("model-2", &this.store).is_err());
                assert!(this.models.provider().is_err());
                assert!(this.store.preference(PREF).unwrap().is_none());
            });
        })
        .unwrap();
    }
}

impl Workspace {
    fn edit_shared_model(&mut self, id: Option<&str>, w: &mut Window, cx: &mut Context<Self>) {
        let profile = self
            .models
            .data
            .profiles
            .iter()
            .find(|p| Some(p.id.as_str()) == id);
        let mut field = |label: &'static str, value: Option<&String>| {
            let input = cx.new(|cx| InputState::new(w, cx).placeholder(palette::tr(label)));
            if let Some(value) = value {
                input.update(cx, |s, cx| s.set_value(value.clone(), w, cx));
            }
            input
        };
        let label = field("例如：日常对话", profile.map(|p| &p.label));
        let root = field("https://服务地址/v1", profile.map(|p| &p.root));
        let model = field("输入 ID 或从下方获取模型列表", profile.map(|p| &p.model));
        let retained = profile.is_some_and(Profile::has_key);
        let key = cx.new(|cx| {
            InputState::new(w, cx)
                .masked(true)
                .placeholder(if retained {
                    "已保存，留空保留"
                } else {
                    "API 密钥（本机服务可留空）"
                })
        });
        let mut watch = vec![
            cx.subscribe_in(&label, w, |this, _, event: &InputEvent, _, cx| {
                if matches!(event, InputEvent::Change) && this.models.error.take().is_some() {
                    cx.notify();
                }
            }),
        ];
        for (field, clear_names, address) in [
            (&root, true, true),
            (&key, true, false),
            (&model, false, false),
        ] {
            watch.push(
                cx.subscribe_in(field, w, move |this, _, event: &InputEvent, w, cx| {
                    if !matches!(event, InputEvent::Change) {
                        return;
                    }
                    if let Some(edit) = &mut this.models.editor {
                        edit.check.invalidate(clear_names);
                        // Never silently reuse even a newly typed key after changing services.
                        if address && !edit.key.read(cx).value().is_empty() {
                            edit.key.update(cx, |s, cx| s.set_value("", w, cx));
                        }
                        this.models.error = None;
                        cx.notify();
                    }
                }),
            );
        }
        label.update(cx, |s, cx| s.focus(w, cx));
        self.models.editor = Some(Editor {
            id: id.map(str::to_owned),
            label,
            root,
            model,
            key,
            clear_key: false,
            check: Default::default(),
            _watch: watch,
        });
        self.models.deleting = None;
        self.models.error = None;
        cx.notify();
    }

    pub(super) fn model_settings(&self, cx: &mut Context<Self>) -> Div {
        let models = &self.models;
        let panel = div().flex().flex_col().gap_3().text_sm();
        let title = |text: &'static str| {
            div()
                .text_base()
                .font_weight(FontWeight::SEMIBOLD)
                .child(text)
        };
        let hint = |text: &'static str| div().text_xs().text_color(palette::ink(MUTED)).child(text);
        let error = |d: Div| {
            d.when_some(models.error.clone(), |d, e| {
                d.child(div().text_color(palette::ink(RED)).child(e))
            })
        };
        if let Some(edit) = &models.editor {
            let saved = models
                .data
                .profiles
                .iter()
                .find(|p| Some(&p.id) == edit.id.as_ref() && p.has_key());
            let changed = saved
                .is_some_and(|p| p.root != edit.root.read(cx).value().trim().trim_end_matches('/'));
            let field = |label: &'static str, input: &Entity<InputState>, id: &'static str| {
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .min_w_0()
                    .child(label)
                    .child(Input::new(input).id(id))
            };
            let address_hint = "填写兼容 Chat Completions 的基础地址，例如 http://localhost:11434/v1。远程服务须使用 HTTPS。";
            let header = div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_2()
                .child(
                    title(if edit.id.is_some() {
                        "编辑模型"
                    } else {
                        "添加模型"
                    })
                    .flex_1()
                    .min_w(px(85.)),
                )
                .child(
                    action("取消", MUTED).on_click(cx.listener(|this, _, _, cx| {
                        this.models.editor = None;
                        this.models.error = None;
                        cx.notify();
                    })),
                )
                .child(primary("保存配置").on_click(cx.listener(|this, _, _, cx| {
                    this.models.error = this
                        .models
                        .save(&this.store, cx)
                        .err()
                        .map(|e| e.to_string());
                    cx.notify();
                })));
            return error(panel.child(header))
                .child(field("配置名称", &edit.label, "model-label"))
                .child(field("服务地址", &edit.root, "model-root"))
                .child(hint(address_hint))
                .child(field("API 密钥", &edit.key, "model-key"))
                .child(hint(if self.store.is_temporary() {
                    "临时实例关闭后，配置和密钥都会清除。"
                } else {
                    "密钥由当前 Windows 账户加密保护。"
                }))
                .when(changed, |d| {
                    d.child(hint("服务地址已更改，请重新输入密钥或清除原密钥。"))
                })
                .when(saved.is_some(), |d| {
                    d.child(
                        component::checkbox::Checkbox::new("forget-model-key")
                            .checked(edit.clear_key)
                            .label("清除已保存的密钥")
                            .on_change(cx.listener(|this, clear: &bool, _, cx| {
                                if let Some(edit) = &mut this.models.editor {
                                    this.models.error = None;
                                    edit.clear_key = *clear;
                                    edit.check.invalidate(true);
                                }
                                cx.notify();
                            })),
                    )
                })
                .child(field("模型 ID", &edit.model, "model-name"))
                .child(
                    self.model_checks(edit, cx)
                        .p_2()
                        .rounded_lg()
                        .bg(palette::ink(0xf6f8fc)),
                );
        }
        let selected = models.selected();
        let choices = models.choices();
        let idle = !models.load_failed;
        let add = || {
            primary("＋ 添加模型")
                .on_click(cx.listener(|this, _, w, cx| this.edit_shared_model(None, w, cx)))
        };
        error(
            panel
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(title("模型配置"))
                        .when(idle && !choices.is_empty(), |d| d.child(add())),
                )
                .child(hint(
                    "AI 对话和桌面宠物共用当前模型。切换后，下次发送时会将会话上下文交给新服务。",
                ))
                .when(choices.is_empty() && idle, |d| {
                    d.child(
                        div()
                            .flex()
                            .flex_col()
                            .items_center()
                            .py_6()
                            .gap_3()
                            .rounded_lg()
                            .bg(palette::ink(0xf6f8fc))
                            .child(title("连接第一个模型"))
                            .child(hint("准备好服务地址和模型 ID。本机服务可留空密钥。"))
                            .child(add()),
                    )
                })
                .when(!choices.is_empty() && selected.is_none(), |d| {
                    d.child(hint("尚未选择模型，点击「使用」启用一项配置。"))
                })
                .children(choices.into_iter().enumerate().map(|(i, (id, name))| {
                    let active = selected.as_ref() == Some(&id);
                    let deleting = models.deleting.as_ref() == Some(&id);
                    let use_id = id.clone();
                    let edit_id = id.clone();
                    let delete_id = id.clone();
                    let detail = models
                        .data
                        .profiles
                        .iter()
                        .find(|p| p.id == id)
                        .map(|p| format!("{}  ·  {}", p.model, p.root));
                    div()
                        .id(("model-item", i))
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap_2()
                        .p_3()
                        .rounded_lg()
                        .border_1()
                        .border_color(palette::ink(if active { ACCENT } else { LINE }))
                        .bg(if active {
                            palette::ink(TINT)
                        } else {
                            palette::surface()
                        })
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(160.))
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child(
                                    div()
                                        .truncate()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child(name),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(palette::ink(MUTED))
                                        .truncate()
                                        .child(
                                            detail
                                                .unwrap_or_else(|| "由环境变量提供 · 只读".into()),
                                        ),
                                ),
                        )
                        .when(active, |d| {
                            d.child(
                                div()
                                    .text_xs()
                                    .px_2()
                                    .text_color(palette::ink(ACCENT))
                                    .flex()
                                    .items_center()
                                    .gap_1()
                                    .child(Icon::new(Glyph::CircleCheck).size(px(15.)))
                                    .child(palette::tr("当前")),
                            )
                        })
                        .when(!active && idle && !deleting, |d| {
                            d.child(action("使用", ACCENT).on_click(cx.listener(
                                move |this, _, _, cx| {
                                    this.models.error = this
                                        .models
                                        .select(&use_id, &this.store)
                                        .err()
                                        .map(|e| e.to_string());
                                    cx.notify();
                                },
                            )))
                        })
                        .when(id != ENV && idle && !deleting, |d| {
                            d.child(action("编辑模型", ACCENT).on_click(cx.listener(
                                move |this, _, w, cx| this.edit_shared_model(Some(&edit_id), w, cx),
                            )))
                            .child(action("删除", MUTED).on_click(cx.listener(
                                move |this, _, _, cx| {
                                    this.models.deleting = Some(delete_id.clone());
                                    cx.notify();
                                },
                            )))
                        })
                        .when(deleting, |d| {
                            d.child(action("取消", MUTED).on_click(cx.listener(
                                |this, _, _, cx| {
                                    this.models.deleting = None;
                                    cx.notify();
                                },
                            )))
                            .child(
                                action("确认删除配置和密钥", RED).on_click(cx.listener(
                                    move |this, _, _, cx| {
                                        this.models.error = this
                                            .models
                                            .delete(&id, &this.store)
                                            .err()
                                            .map(|e| e.to_string());
                                        cx.notify();
                                    },
                                )),
                            )
                        })
                })),
        )
    }
}
