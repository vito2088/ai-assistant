use super::*;
use serde::Deserialize;
use serde_json::{Value, json};
use std::{io::Read, time::Duration};

const REPO: &str = "https://github.com/vito2088/ai-assistant";
const RELEASES: &str = "https://github.com/vito2088/ai-assistant/releases";
const API: &str = "https://api.github.com/repos/vito2088/ai-assistant/releases?per_page=30";
const CURRENT: &str = env!("CARGO_PKG_VERSION");
const LIMIT: u64 = 2 * 1024 * 1024;

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    prerelease: bool,
    draft: bool,
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    state: String,
    size: u64,
    #[serde(default)]
    digest: Option<String>,
}

// Only stable, three-part releases are eligible. Pre-release or arbitrary
// untrusted tag strings must never become UI text, commands or URLs.
fn stable(value: &str) -> Option<[u64; 3]> {
    let mut parts = value.split('.');
    let mut version = [0; 3];
    for item in &mut version {
        let raw = parts.next()?;
        if !raw.bytes().all(|b| b.is_ascii_digit()) || raw.len() > 1 && raw.starts_with('0') {
            return None;
        }
        *item = raw.parse().ok()?;
    }
    parts.next().is_none().then_some(version)
}

#[derive(Clone, Debug, PartialEq, Default)]
enum Status {
    #[default]
    Idle,
    Preview,
    Checking,
    Downloading,
    NoPackage,
    Current(String),
    Available(String),
    Failed(&'static str),
}

fn classify(current: &str, os: &str, arch: &str, releases: &[Release]) -> Status {
    let Some(version) = stable(current) else {
        return Status::Failed("本地版本号不属于正式版");
    };
    let platform = match (os, arch) {
        ("windows", "x86_64") => "windows_x64",
        ("windows", "aarch64") => "windows_arm64",
        _ => return Status::NoPackage,
    };
    let best = releases
        .iter()
        .filter_map(|release| {
            if release.prerelease || release.draft {
                return None;
            }
            let tag = release
                .tag_name
                .strip_prefix("native-v")
                .or_else(|| release.tag_name.strip_prefix('v'))?;
            let parsed = stable(tag)?;
            let name = format!("assistant-native_{tag}_{platform}");
            let exe = format!("{name}-setup.exe");

            release
                .assets
                .iter()
                .any(|asset| asset.state == "uploaded" && asset.size > 0 && asset.name == exe)
                .then_some((parsed, tag))
        })
        .max_by_key(|(version, _)| *version);
    match best {
        Some((latest, tag)) if latest > version => Status::Available(tag.to_owned()),
        Some((_, tag)) => Status::Current(tag.to_owned()),
        None => Status::NoPackage,
    }
}

fn fetch() -> Result<Vec<Release>, &'static str> {
    let unavailable = "无法连接 GitHub，请稍后重试。";
    let client = reqwest::blocking::Client::builder()
        .user_agent("assistant-native-release-check")
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(Duration::from_secs(5))
        .timeout(Duration::from_secs(12))
        .build()
        .map_err(|_| unavailable)?;
    let response = client
        .get(API)
        .header("Accept", "application/vnd.github+json")
        .send()
        .map_err(|_| unavailable)?;
    match response.status().as_u16() {
        200 => {}
        403 | 429 => return Err("GitHub 暂时限制了更新查询，请稍后重试。"),
        _ => return Err(unavailable),
    }
    let mut bytes = Vec::new();
    response
        .take(LIMIT + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| unavailable)?;
    if bytes.len() as u64 > LIMIT {
        return Err("发布信息过大，请手动查看发布页。");
    }
    serde_json::from_slice(&bytes).map_err(|_| "未能读取发布信息，请手动查看发布页。")
}

fn download(version: &str) -> anyhow::Result<()> {
    use sha2::{Digest, Sha256};
    use std::io::Write;
    anyhow::ensure!(
        stable(version).is_some() && stable(version) > stable(CURRENT),
        "版本无效"
    );
    let platform = match std::env::consts::ARCH {
        "x86_64" => "x64",
        "aarch64" => "arm64",
        _ => anyhow::bail!("平台不支持"),
    };
    let name = format!("assistant-native_{version}_windows_{platform}-setup.exe");
    let releases = fetch().map_err(anyhow::Error::msg)?;
    let (tag, asset) = releases
        .iter()
        .filter(|r| {
            !r.draft
                && !r.prerelease
                && (r.tag_name == format!("native-v{version}")
                    || r.tag_name == format!("v{version}"))
        })
        .find_map(|r| {
            r.assets
                .iter()
                .find(|a| a.name == name && a.state == "uploaded")
                .map(|a| (&r.tag_name, a))
        })
        .ok_or_else(|| anyhow::anyhow!("没有适用的安装程序"))?;
    let hash = asset
        .digest
        .as_deref()
        .and_then(|d| d.strip_prefix("sha256:"))
        .ok_or_else(|| anyhow::anyhow!("缺少校验值"))?;
    anyhow::ensure!(
        (1..=512 * 1024 * 1024).contains(&asset.size),
        "安装包大小异常"
    );
    let client = reqwest::blocking::Client::builder()
        .https_only(true)
        .timeout(Duration::from_secs(300))
        .user_agent("assistant-native-updater")
        .build()?;
    let mut response = client
        .get(format!("{REPO}/releases/download/{tag}/{name}"))
        .send()?
        .error_for_status()?
        .take(asset.size + 1);
    let mut file = tempfile::Builder::new().suffix(".exe").tempfile()?;
    let mut hasher = Sha256::new();
    let mut buf = [0; 65536];
    loop {
        let n = response.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
        file.write_all(&buf[..n])?;
    }
    file.as_file().sync_all()?;
    anyhow::ensure!(
        file.as_file().metadata()?.len() == asset.size
            && hasher
                .finalize()
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect::<String>()
                == hash,
        "校验失败"
    );
    let path = file.into_temp_path();
    std::process::Command::new(&path).spawn()?;
    path.keep()?;
    Ok(())
}

#[derive(Default)]
pub(super) struct Updates {
    status: Status,
}

impl Workspace {
    pub(super) fn native_update_state(&self) -> Value {
        let (status, version) = match &self.updates.status {
            Status::Idle => ("idle", None),
            Status::Preview => ("preview", None),
            Status::Checking => ("checking", None),
            Status::Downloading => ("downloading", None),
            Status::NoPackage => ("no_package", None),
            Status::Current(v) => ("current", Some(v)),
            Status::Available(v) => ("available", Some(v)),
            Status::Failed(_) => ("failed", None),
        };
        json!({"product":"assistant-native","version":CURRENT,"license":"AGPL-3.0",
            "status":status,"latest":version,"can_install":status=="available" && !self.store.is_temporary()})
    }
    pub(super) fn preview_native_update(
        &mut self,
        cancel: bool,
        cx: &mut Context<Self>,
    ) -> anyhow::Result<Value> {
        anyhow::ensure!(self.page == Page::Data, "请先打开设置");
        if cancel {
            anyhow::ensure!(
                self.updates.status == Status::Preview,
                "当前没有待确认的更新查询"
            );
            self.updates.status = Status::Idle;
        } else {
            anyhow::ensure!(
                !matches!(
                    self.updates.status,
                    Status::Preview | Status::Checking | Status::Downloading
                ),
                "已经发起更新查询"
            );
            self.settings_tab = settings::Tab::About;
            self.updates.status = Status::Preview;
        }
        cx.notify();
        Ok(self.native_update_state())
    }
    fn check_native_update(&mut self, cx: &mut Context<Self>) {
        if self.page != Page::Data || self.updates.status == Status::Checking {
            return;
        }
        self.updates.status = Status::Checking;
        cx.notify();
        cx.spawn(async move |weak, cx| {
            let status = cx
                .background_executor()
                .spawn(async move {
                    match fetch() {
                        Ok(releases) => classify(
                            CURRENT,
                            std::env::consts::OS,
                            std::env::consts::ARCH,
                            &releases,
                        ),
                        Err(message) => Status::Failed(message),
                    }
                })
                .await;
            let _ = weak.update(cx, |this, cx| {
                this.updates.status = status;
                cx.notify()
            });
        })
        .detach();
    }

    fn download_update(&mut self, cx: &mut Context<Self>) {
        let Status::Available(version) = self.updates.status.clone() else {
            return;
        };
        if self.store.is_temporary() {
            return;
        }
        self.updates.status = Status::Downloading;
        cx.notify();
        cx.spawn(async move |weak, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { download(&version) })
                .await;
            let _ = weak.update(cx, |this, cx| {
                this.updates.status = match result {
                    Ok(()) => Status::Idle,
                    Err(_) => Status::Failed("无法下载或验证安装包，请查看发布页。"),
                };
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn update_options(&self, cx: &mut Context<Self>) -> Div {
        let status = &self.updates.status;
        let message = match status {
            Status::Idle => "只查询 GitHub 发布信息。旧版安装包不适用于原生版。".to_owned(),
            Status::Preview => {
                "是否连接 GitHub 检查原生版？仅查询发布信息，不下载或安装。".to_owned()
            }
            Status::Checking => "正在检查更新…".to_owned(),
            Status::Downloading => "正在下载并核对安装包…".to_owned(),
            Status::NoPackage => {
                "最近 30 条发布记录未发现适用的原生版安装包。旧版安装包不适用。".to_owned()
            }
            Status::Current(v) => format!("最近发布的原生版为 v{v}，无需更新。"),
            Status::Available(v) => {
                format!("发现原生版 v{v}。请先保存工作，安装向导打开后退出小助手。")
            }
            Status::Failed(reason) => (*reason).to_owned(),
        };
        div()
            .flex()
            .flex_col()
            .gap_2()
            .text_sm()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .flex_wrap()
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(palette::tr("关于")),
                    )
                    .child(div().text_sm().child(format!("小助手 · 原生版 v{CURRENT}")))
                    .child(
                        div()
                            .text_xs()
                            .text_color(palette::ink(MUTED))
                            .child("AGPL-3.0"),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .flex_wrap()
                    .when(
                        matches!(status, Status::Available(_)) && !self.store.is_temporary(),
                        |d| {
                            d.child(
                                action("下载并打开安装向导", ACCENT).on_click(
                                    cx.listener(|this, _, _, cx| this.download_update(cx)),
                                ),
                            )
                        },
                    )
                    .when(
                        !matches!(status, Status::Checking | Status::Downloading),
                        |d| {
                            d.child(
                                action(
                                    if *status == Status::Preview {
                                        "确认检查"
                                    } else {
                                        "检查更新"
                                    },
                                    ACCENT,
                                )
                                .on_click(
                                    cx.listener(|this, _, _, cx| this.check_native_update(cx)),
                                ),
                            )
                        },
                    )
                    .when(*status == Status::Preview, |d| {
                        d.child(
                            action("取消", MUTED).on_click(cx.listener(|this, _, w, cx| {
                                this.invoke(Command::CancelNativeUpdatePreview {}, w, cx)
                            })),
                        )
                    })
                    .child(
                        action("项目仓库", ACCENT)
                            .on_click(cx.listener(|_, _, _, cx| cx.open_url(REPO))),
                    )
                    .child(
                        action("打开发布页", ACCENT)
                            .on_click(cx.listener(|_, _, _, cx| cx.open_url(RELEASES))),
                    ),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(palette::ink(match status {
                        Status::Failed(_) => RED,
                        Status::Available(_) => ACCENT,
                        _ => MUTED,
                    }))
                    .child(message),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::{Asset, Release, Status, classify, stable};
    fn release(tag: &str, asset: &str) -> Release {
        Release {
            tag_name: tag.into(),
            draft: false,
            prerelease: false,
            assets: vec![Asset {
                name: asset.into(),
                size: 10,
                digest: None,
                state: "uploaded".into(),
            }],
        }
    }
    #[test]
    fn legacy_packages_and_wrong_architectures_never_count_as_native_updates() {
        let mut rows = vec![
            release("v9.0.0", "my-assistant_9.0.0_windows_x64-setup.exe"),
            release("native-v2.0.0", "assistant-native_2.0.0_windows_arm64.msi"),
            release("native-v3.0.0", "assistant-native_2.0.0_windows_x64.msi"),
            release("native-v4.0.0", "assistant-native_4.0.0_windows_x64.msi"),
            release("native-v5.0.0", "assistant-native_5.0.0_windows_x64.msi"),
            release("native-v6.0.0", "assistant-native_6.0.0_windows_x64.msi"),
        ];
        rows[3].draft = true;
        rows[4].prerelease = true;
        rows[5].assets[0].size = 0;
        assert_eq!(
            classify("0.1.0", "windows", "x86_64", &rows),
            Status::NoPackage
        );
        rows.push(release(
            "native-v0.10.0",
            "assistant-native_0.10.0_windows_x64-setup.exe",
        ));
        rows.push(release(
            "v0.2.0",
            "assistant-native_0.2.0_windows_x64-setup.exe",
        ));
        assert_eq!(
            classify("0.9.0", "windows", "x86_64", &rows),
            Status::Available("0.10.0".into())
        );
        assert_eq!(
            classify("0.10.0", "windows", "x86_64", &rows),
            Status::Current("0.10.0".into())
        );
        for value in ["1.0", "1.2.3-beta", "1.2.3.4", "01.2.3", "2.0.0/../../"] {
            assert!(stable(value).is_none());
        }
    }
}
