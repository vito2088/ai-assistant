//! Browse local Codex metadata through App Server. Codex itself owns the interactive session.
use crate::{ai_cli, ai_workspace::truncate, terminal::main_only};
use portable_pty::CommandBuilder;
use serde::Deserialize;
use serde_json::{json, Value};
use std::{path::PathBuf, time::Duration};
use tauri::WebviewWindow;
#[path = "ai_codex_chat.rs"]
pub mod chat;

fn thread_id(id: &str) -> Result<String, String> {
    let parsed = uuid::Uuid::parse_str(id).map_err(|_| "Codex 会话编号无效")?;
    if parsed.to_string() != id {
        return Err("Codex 会话编号无效".into());
    }
    Ok(parsed.to_string())
}

// The desktop bundle can be newer than npm and understands its own config.toml.
#[cfg(windows)]
fn desktop_binary() -> Option<PathBuf> {
    use std::os::windows::process::CommandExt;
    if let Some(path) = ai_cli::candidates("codex")
        .into_iter()
        .find(|p| p.ends_with("app/resources/codex.exe") && p.is_absolute() && p.is_file())
    {
        return Some(path);
    }
    let shell = PathBuf::from(std::env::var_os("SystemRoot")?)
        .join("System32/WindowsPowerShell/v1.0/powershell.exe");
    let out = std::process::Command::new(shell).creation_flags(0x08000000)
        .args(["-NoProfile","-NonInteractive","-Command",
          "[Console]::OutputEncoding=[Text.UTF8Encoding]::new(); (Get-AppxPackage -Name OpenAI.Codex | Select-Object -First 1).InstallLocation"])
        .output().ok()?;
    let path =
        PathBuf::from(String::from_utf8(out.stdout).ok()?.trim()).join("app/resources/codex.exe");
    (path.is_absolute() && path.is_file()).then_some(path)
}

pub(super) fn binary() -> Result<PathBuf, String> {
    #[cfg(windows)]
    {
        static DESKTOP: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
        if let Some(path) = DESKTOP.get().filter(|p| p.is_file()) {
            return Ok(path.clone());
        }
        if let Some(path) = desktop_binary() {
            let _ = DESKTOP.set(path.clone());
            return Ok(path);
        }
    }
    ai_cli::resolve("codex", "").map(|p| ai_cli::native_path(&p))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Launch {
    pub cwd: String,
    thread_id: Option<String>,
}
impl Launch {
    pub fn command(&self) -> Result<CommandBuilder, String> {
        if self.cwd.is_empty() || !std::path::Path::new(&self.cwd).is_absolute() {
            return Err("请选择存在的本地绝对目录".into());
        }
        let mut args = vec![];
        if let Some(id) = &self.thread_id {
            args.extend(["resume".into(), thread_id(id)?]);
        }
        args.extend(["--cd".into(), self.cwd.clone()]);
        let path = binary()?;
        #[cfg(windows)]
        if path.ends_with("app/resources/codex.exe") {
            args.insert(0, "--no-daemon".into());
        }
        let cmd = ai_cli::prepare(&path, &args)?;
        let mut pty = CommandBuilder::new(cmd.get_program());
        pty.args(cmd.get_args());
        for (key, value) in proxy_env() {
            pty.env(key, value);
        }
        pty.cwd(&self.cwd);
        Ok(pty)
    }
}

// A standalone CLI launched from a GUI may not inherit the proxy the
// desktop client uses. Only mirror an enabled local HTTP proxy into Codex.
#[cfg(any(windows, test))]
fn local_proxy(raw: &str) -> Option<String> {
    let endpoint = raw
        .split(';')
        .find_map(|pair| pair.trim().strip_prefix("https="))
        .unwrap_or(raw)
        .trim();
    let endpoint = endpoint.strip_prefix("http://").unwrap_or(endpoint);
    let (host, port) = endpoint.rsplit_once(':')?;
    if !matches!(host, "localhost" | "127.0.0.1" | "[::1]") || port.parse::<u16>().ok()? == 0 {
        return None;
    }
    Some(format!("http://{host}:{port}"))
}

#[cfg(windows)]
pub(super) fn proxy_env() -> Vec<(&'static str, String)> {
    if ["HTTPS_PROXY", "HTTP_PROXY", "ALL_PROXY"]
        .iter()
        .any(|key| std::env::var_os(key).is_some())
    {
        return vec![];
    }
    let Ok(settings) = windows_registry::CURRENT_USER
        .open(r"Software\Microsoft\Windows\CurrentVersion\Internet Settings")
    else {
        return vec![];
    };
    if settings.get_u32("ProxyEnable").ok() != Some(1) {
        return vec![];
    }
    let Ok(server) = settings.get_string("ProxyServer") else {
        return vec![];
    };
    let Some(proxy) = local_proxy(&server) else {
        return vec![];
    };
    let mut bypass = vec![
        "localhost".to_owned(),
        "127.0.0.1".to_owned(),
        "::1".to_owned(),
    ];
    if let Ok(value) = std::env::var("NO_PROXY") {
        bypass.push(value);
    }
    if let Ok(value) = settings.get_string("ProxyOverride") {
        bypass.extend(
            value
                .split(';')
                .filter(|v| !v.is_empty() && *v != "<local>")
                .map(|v| v.trim_start_matches("*.").to_owned()),
        );
    }
    let mut env = vec![
        ("HTTPS_PROXY", proxy.clone()),
        ("NO_PROXY", bypass.join(",")),
    ];
    if !server.contains('=') {
        env.push(("HTTP_PROXY", proxy));
    }
    env
}
#[cfg(not(windows))]
pub(super) fn proxy_env() -> Vec<(&'static str, String)> {
    vec![]
}

fn metadata(page: &Value) -> Result<Value, String> {
    let data = page["data"].as_array().ok_or("Codex 未返回会话列表")?;
    let threads: Vec<_> = data
        .iter()
        .filter_map(|item| {
            let id = thread_id(item["id"].as_str()?).ok()?;
            let title = item["name"]
                .as_str()
                .filter(|s| !s.trim().is_empty())
                .or(item["preview"].as_str())
                .unwrap_or("");
            Some(
                json!({"id":id,"title":truncate(title,240),"cwd":item["cwd"].as_str()?,
            "updatedAt":item["updatedAt"].as_i64().unwrap_or_default()}),
            )
        })
        .collect();
    Ok(json!({"threads":threads,"cursor":page["nextCursor"].as_str()}))
}

async fn list(path: PathBuf, cursor: Option<String>, search: String) -> Result<Value, String> {
    let mut server = chat::Server::start(path).await?;
    let mut params =
        json!({"limit":40,"sortKey":"updated_at","currentAccountOnly":true,"cursor":cursor});
    if !search.trim().is_empty() {
        params["searchTerm"] = json!(search.trim());
    }
    let page = server.call(2, "thread/list", params).await?;
    server.finish().await;
    metadata(&page)
}

#[tauri::command]
pub async fn ai_codex_threads(
    window: WebviewWindow,
    cursor: Option<String>,
    search: String,
) -> Result<Value, String> {
    main_only(&window)?;
    if search.len() > 1024 || cursor.as_ref().is_some_and(|s| s.len() > 4096) {
        return Err("搜索内容过长".into());
    }
    let path = tauri::async_runtime::spawn_blocking(binary)
        .await
        .map_err(|e| e.to_string())??;
    tokio::time::timeout(Duration::from_secs(15), list(path, cursor, search))
        .await
        .map_err(|_| "读取 Codex 会话超时")?
}

#[tauri::command]
pub fn ai_codex_desktop(window: WebviewWindow, id: String) -> Result<(), String> {
    main_only(&window)?;
    let uri = format!("codex://threads/{}", thread_id(&id)?);
    #[cfg(windows)]
    {
        use windows::{
            core::PCWSTR,
            Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL},
        };
        let file: Vec<_> = uri.encode_utf16().chain(Some(0)).collect();
        let result =
            unsafe { ShellExecuteW(None, None, PCWSTR(file.as_ptr()), None, None, SW_SHOWNORMAL) };
        if result.0 as isize <= 32 {
            return Err("无法打开 Codex 桌面端".into());
        }
    }
    #[cfg(not(windows))]
    std::process::Command::new(if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    })
    .arg(uri)
    .spawn()
    .map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn proxy_is_local_and_never_includes_credentials() {
        assert_eq!(
            local_proxy("127.0.0.1:7897").as_deref(),
            Some("http://127.0.0.1:7897")
        );
        assert_eq!(
            local_proxy("http=example.com:80;https=localhost:8080").as_deref(),
            Some("http://localhost:8080")
        );
        for raw in [
            "127.0.0.1:0",
            "localhost:99999",
            "user@localhost:80",
            "server:8080",
            "socks=localhost:80",
        ] {
            assert!(local_proxy(raw).is_none());
        }
    }
    #[test]
    fn list_exposes_only_metadata_and_rejects_malformed_ids() {
        let id = uuid::Uuid::new_v4().to_string();
        let value=metadata(&json!({"data":[{"id":id,"name":"会话","cwd":"D:/workspace","preview":"private","updatedAt":123,"turns":[{}]},
          {"id":"--last","cwd":"D:/other"}],"nextCursor":"next"})).unwrap();
        assert_eq!(
            value,
            json!({"threads":[{"id":id,"title":"会话","cwd":"D:/workspace","updatedAt":123}],"cursor":"next"})
        );
        assert!(thread_id(&format!("{id}?x")).is_err());
    }
    #[tokio::test]
    #[ignore = "uses local Codex installation and current thread metadata, no model turn"]
    async fn current_thread_is_listed() {
        let id = std::env::var("CODEX_THREAD_ID").unwrap();
        let page = tokio::time::timeout(
            Duration::from_secs(20),
            list(binary().unwrap(), None, String::new()),
        )
        .await
        .unwrap()
        .unwrap();
        let row = page["threads"]
            .as_array()
            .unwrap()
            .iter()
            .find(|t| t["id"] == id)
            .expect("current thread missing");
        let launch = Launch {
            cwd: row["cwd"].as_str().unwrap().into(),
            thread_id: Some(id.clone()),
        };
        let cmd = launch.command().unwrap();
        assert!(cmd.get_argv().iter().any(|a| a == id.as_str()));
    }
}
