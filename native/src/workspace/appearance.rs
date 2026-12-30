use super::*;
use gpui_kit::component::{Theme, ThemeMode};
use std::cell::Cell;
thread_local! {
    static DARK:Cell<bool>=const{Cell::new(false)};
    static LANG:Cell<&'static str>=const{Cell::new("zh-CN")};
}
pub(super) fn language() -> &'static str {
    LANG.get()
}
pub(crate) fn state() -> serde_json::Value {
    serde_json::json!({"dark":DARK.get(),"language":LANG.get()})
}
pub(crate) fn tr(key: &'static str) -> &'static str {
    let index = match LANG.get() {
        "en" => 0,
        "es" => 1,
        _ => return key,
    };
    static WORDS: std::sync::LazyLock<std::collections::HashMap<String, [String; 2]>> =
        std::sync::LazyLock::new(|| {
            serde_json::from_str(include_str!(concat!(env!("OUT_DIR"), "/locale.json"))).unwrap()
        });
    WORDS.get(key).map_or(key, |pair| pair[index].as_str())
}
pub(crate) fn ink(value: u32) -> gpui::Rgba {
    gpui::rgb(if !DARK.get() {
        value
    } else {
        match value {
            0xe9f3ff => 0x203655,
            0xefeaff => 0x332b53,
            0xe0f7f2 => 0x163e3a,
            0x346ccf => 0x93bcff,
            0x7158d5 => 0xc3adff,
            0x09876f => 0x75d9bf,
            INK | 0x152033 | 0x172139 => 0xe6edf7,
            MUTED | 0x394362 | 0x485772 | 0x4c5d7a => 0xb5c2d7,
            LINE | 0xdfe6f6 | 0xe8edf5 | 0xe9edf6 => 0x344258,
            ACCENT | 0x414bdb => 0xaab5ff,
            RED => 0xff939d,
            TINT | 0xd5dbff | 0xdce3ff | 0xdde4ff | 0xe7edfc | 0xd5ddff => 0x333f69,
            0xffeeee => 0x492c39,
            0xfff4de | 0xfff4df => 0x503c24,
            0xfafaff | 0xf1f5ff | 0xf1f5fd => 0x151f30,
            0xeef1f8 | 0xf1f4fa | 0xf1f5fc | 0xf3f5fa | 0xf3f6fb | 0xf4f6fd | 0xf5f7fc
            | 0xf5f7ff | 0xf6f8fc | 0xf8faff => 0x243147,
            _ => value,
        }
    })
}
pub(crate) fn surface() -> gpui::Rgba {
    gpui::rgb(if DARK.get() { 0x101928 } else { 0xffffff })
}
fn apply(dark: bool, lang: &str, cx: &mut App) {
    let lang = match lang {
        "en" => "en",
        "es" => "es",
        _ => "zh-CN",
    };
    DARK.set(dark);
    LANG.set(lang);
    component::set_locale(lang);
    Theme::change(
        if dark {
            ThemeMode::Dark
        } else {
            ThemeMode::Light
        },
        None,
        cx,
    );
}
pub(crate) fn init(db: &Store, cx: &mut App) {
    let v = db
        .preference("appearance")
        .ok()
        .flatten()
        .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
        .unwrap_or_default();
    apply(
        v["dark"] == true,
        v["language"].as_str().unwrap_or("zh-CN"),
        cx,
    );
}
impl Workspace {
    pub(super) fn appearance(
        &mut self,
        dark: bool,
        language: String,
        cx: &mut Context<Self>,
    ) -> anyhow::Result<serde_json::Value> {
        anyhow::ensure!(
            matches!(language.as_str(), "zh-CN" | "en" | "es"),
            "不支持的界面语言"
        );
        self.store.set_preference(
            "appearance",
            &serde_json::json!({"dark":dark,"language":language}).to_string(),
        )?;
        self.apply_saved_appearance(dark, language, cx)
    }

    pub(super) fn apply_saved_appearance(
        &mut self,
        dark: bool,
        language: String,
        cx: &mut Context<Self>,
    ) -> anyhow::Result<serde_json::Value> {
        let changed = LANG.get() != language;
        apply(dark, &language, cx);
        if changed {
            self.files.resort();
            self.reconcile_selection(cx);
        }
        for p in &mut self.panels {
            if p.mounted {
                p.appearance()?
            }
        }
        cx.notify();
        Ok(state())
    }
}

pub(super) fn dark() -> bool {
    DARK.get()
}
