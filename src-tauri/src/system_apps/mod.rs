#[cfg(windows)]
mod icons;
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
    #[serde(default, skip_serializing)]
    icon_path: String,
}

#[tauri::command]
pub(crate) async fn system_apps_list(
    icons: tauri::ipc::Channel<Vec<(String, String)>>,
) -> Result<Vec<SystemApp>, String> {
    #[cfg(windows)]
    {
        let apps = tauri::async_runtime::spawn_blocking(windows::list)
            .await
            .map_err(|error| error.to_string())??;
        let sources = apps
            .iter()
            .map(|app| (app.id.clone(), app.icon_path.clone()))
            .collect();
        tauri::async_runtime::spawn_blocking(move || icons::load(sources, icons));
        Ok(apps)
    }
    #[cfg(not(windows))]
    {
        let _ = icons;
        Ok(Vec::new())
    }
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
