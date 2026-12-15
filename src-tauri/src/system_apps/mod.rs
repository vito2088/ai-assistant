#[cfg(windows)]
mod windows;

use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SystemApp {
    id: String,
    name: String,
    publisher: String,
    version: String,
    can_open: bool,
    uninstall: String,
}

#[tauri::command]
pub(crate) async fn system_apps_list() -> Result<Vec<SystemApp>, String> {
    #[cfg(windows)]
    return tauri::async_runtime::spawn_blocking(windows::list)
        .await
        .map_err(|error| error.to_string())?;
    #[cfg(not(windows))]
    Ok(Vec::new())
}

#[tauri::command]
pub(crate) async fn system_apps_action(id: String, action: String) -> Result<(), String> {
    #[cfg(windows)]
    return tauri::async_runtime::spawn_blocking(move || windows::action(&id, &action))
        .await
        .map_err(|error| error.to_string())?;
    #[cfg(not(windows))]
    {
        let _ = (id, action);
        Err("系统应用管理仅支持 Windows".into())
    }
}
