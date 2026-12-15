use super::SystemApp;
use std::{os::windows::process::CommandExt, path::PathBuf, process::Command};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

fn windows_root() -> PathBuf {
    std::env::var_os("SystemRoot")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows"))
}

fn shell(target: &str) -> Result<(), String> {
    use windows::{
        core::{w, PCWSTR},
        Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL},
    };
    let wide: Vec<_> = target.encode_utf16().chain([0]).collect();
    let result = unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            PCWSTR(wide.as_ptr()),
            None,
            None,
            SW_SHOWNORMAL,
        )
    };
    if result.0 as isize <= 32 {
        Err(format!("ShellExecuteW ({})", result.0 as isize))
    } else {
        Ok(())
    }
}

fn query(mode: &str, id: &str) -> Result<Vec<SystemApp>, String> {
    let output =
        Command::new(windows_root().join(r"System32\WindowsPowerShell\v1.0\powershell.exe"))
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                include_str!("windows-apps.ps1"),
            ])
            .env("MY_ASSISTANT_APP_MODE", mode)
            .env("MY_ASSISTANT_APP_ID", id)
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(|error| error.to_string())?;
    if !output.status.success() {
        let message = String::from_utf8_lossy(&output.stderr);
        return Err(message.trim().to_owned());
    }
    serde_json::from_slice(&output.stdout).map_err(|error| error.to_string())
}

pub(super) fn list() -> Result<Vec<SystemApp>, String> {
    query("list", "")
}

pub(super) fn action(id: &str, action: &str) -> Result<(), String> {
    if action == "settings" {
        return shell("ms-settings:appsfeatures");
    }
    if id.trim().is_empty() || id.chars().any(char::is_control) {
        return Err("无法找到此系统应用".into());
    }
    match action {
        "open" => {
            let app = query("find", id)?
                .into_iter()
                .next()
                .ok_or("无法找到此系统应用")?;
            if !app.can_open {
                return Err("此应用没有打开入口".into());
            }
            let app_id = app.id.strip_prefix("start:").ok_or("此应用没有打开入口")?;
            shell(&format!(r"shell:AppsFolder\{app_id}"))
        }
        "uninstall" => query("uninstall", id).map(|_| ()),
        _ => Err("无法找到此系统应用".into()),
    }
}
