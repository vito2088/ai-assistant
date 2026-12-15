use serde::Serialize;
use windows::{
    core::{s, Interface, Result as WinResult, HRESULT, PCWSTR, PWSTR},
    Win32::{
        Foundation::{ERROR_CANCELLED, E_ABORT, FILETIME, HWND, PROPERTYKEY},
        System::{
            Com::{CoInitializeEx, CoTaskMemFree, CoUninitialize, COINIT_APARTMENTTHREADED},
            SystemServices::SFGAO_FOLDER,
        },
        UI::{
            Shell::{
                BHID_EnumItems, BHID_SFUIObject, FMTID_Storage, FOLDERID_RecycleBinFolder,
                IContextMenu, IEnumShellItems, IShellItem, IShellItem2, SHEmptyRecycleBinW,
                SHGetKnownFolderItem, CMF_NORMAL, CMINVOKECOMMANDINFO, KF_FLAG_DEFAULT,
                PID_DISPLACED_DATE, PID_DISPLACED_FROM, PSGUID_DISPLACED, SEE_MASK_NOASYNC,
                SIGDN_FILESYSPATH, SIGDN_NORMALDISPLAY,
            },
            WindowsAndMessaging::{CreatePopupMenu, DestroyMenu, SW_SHOWNORMAL},
        },
    },
};

const ORIGINAL_LOCATION: PROPERTYKEY = PROPERTYKEY {
    fmtid: PSGUID_DISPLACED,
    pid: PID_DISPLACED_FROM,
};
const DELETED_AT: PROPERTYKEY = PROPERTYKEY {
    fmtid: PSGUID_DISPLACED,
    pid: PID_DISPLACED_DATE,
};
// PKEY_Size (System.Size).
const SIZE: PROPERTYKEY = PROPERTYKEY {
    fmtid: FMTID_Storage,
    pid: 12,
};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RecycledItem {
    id: Option<String>,
    name: String,
    directory: bool,
    original_location: Option<String>,
    deleted_at: Option<u64>,
    size: Option<u64>,
}

fn unix_ms(time: FILETIME) -> Option<u64> {
    let ticks = (u64::from(time.dwHighDateTime) << 32) | u64::from(time.dwLowDateTime);
    (ticks / 10_000).checked_sub(11_644_473_600_000)
}

// Both IShellItem::GetDisplayName and IShellItem2::GetString transfer ownership.
unsafe fn take_string(value: PWSTR) -> String {
    if value.is_null() {
        return String::new();
    }
    let text = String::from_utf16_lossy(value.as_wide());
    CoTaskMemFree(Some(value.0.cast()));
    text
}

fn shell_items() -> WinResult<impl Iterator<Item = WinResult<IShellItem2>>> {
    unsafe {
        let bin: IShellItem =
            SHGetKnownFolderItem(&FOLDERID_RecycleBinFolder, KF_FLAG_DEFAULT, None)?;
        let items: IEnumShellItems = bin.BindToHandler(None, &BHID_EnumItems)?;
        Ok(std::iter::from_fn(move || {
            let mut next = [None];
            if let Err(error) = items.Next(&mut next, None) {
                return Some(Err(error));
            }
            Some(next[0].take()?.cast())
        }))
    }
}

// The recycled object's physical name distinguishes multiple deletions of the same path.
// This value is only compared against live Shell items, never opened as a supplied path.
fn item_id(item: &IShellItem2) -> Option<String> {
    let path = unsafe { take_string(item.GetDisplayName(SIGDN_FILESYSPATH).ok()?) };
    (!path.is_empty()).then_some(path)
}

fn enumerate() -> WinResult<Vec<RecycledItem>> {
    unsafe {
        let mut rows = Vec::new();
        for item in shell_items()? {
            let item = item?;
            rows.push(RecycledItem {
                id: item_id(&item),
                name: take_string(item.GetDisplayName(SIGDN_NORMALDISPLAY)?),
                directory: item
                    .GetAttributes(SFGAO_FOLDER)
                    .is_ok_and(|flags| flags.contains(SFGAO_FOLDER)),
                original_location: item
                    .GetString(&ORIGINAL_LOCATION)
                    .ok()
                    .map(|s| take_string(s)),
                deleted_at: item.GetFileTime(&DELETED_AT).ok().and_then(unix_ms),
                size: item.GetUInt64(&SIZE).ok(),
            });
        }
        rows.sort_by_key(|row| std::cmp::Reverse(row.deleted_at));
        Ok(rows)
    }
}

fn with_shell<T>(operation: impl FnOnce() -> WinResult<T>) -> WinResult<T> {
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()? };
    let result = operation();
    unsafe { CoUninitialize() };
    result
}

#[tauri::command]
pub(crate) async fn files_recycle_bin() -> Result<Vec<RecycledItem>, String> {
    tauri::async_runtime::spawn_blocking(|| with_shell(enumerate))
        .await
        .map_err(|error| error.to_string())?
        .map_err(|error| error.to_string())
}

fn restore(id: &str, owner: HWND) -> WinResult<bool> {
    for item in shell_items()? {
        let item = item?;
        if item_id(&item).as_deref() != Some(id) {
            continue;
        }
        unsafe {
            let menu: IContextMenu = item.BindToHandler(None, &BHID_SFUIObject)?;
            let popup = CreatePopupMenu()?;
            let result = menu
                .QueryContextMenu(popup, 0, 1, 0x7fff, CMF_NORMAL)
                .ok()
                .and_then(|_| {
                    menu.InvokeCommand(&CMINVOKECOMMANDINFO {
                        cbSize: std::mem::size_of::<CMINVOKECOMMANDINFO>() as u32,
                        hwnd: owner,
                        lpVerb: s!("undelete"),
                        fMask: SEE_MASK_NOASYNC,
                        nShow: SW_SHOWNORMAL.0,
                        ..Default::default()
                    })
                });
            let _ = DestroyMenu(popup);
            result?;
        }
        return Ok(true);
    }
    Ok(false)
}

#[tauri::command]
pub(crate) async fn files_restore_recycled_item(
    window: tauri::WebviewWindow,
    id: String,
) -> Result<(), String> {
    if window.label() != "main" {
        return Err("主窗口不可用".into());
    }
    let owner = window.hwnd().map_err(|error| error.to_string())?.0 as isize;
    let result =
        tauri::async_runtime::spawn_blocking(move || with_shell(|| restore(&id, HWND(owner as _))))
            .await
            .map_err(|error| error.to_string())?;
    match result {
        Ok(true) => Ok(()),
        Ok(false) => Err("该项目已不在回收站中".into()),
        Err(error)
            if error.code() == HRESULT::from_win32(ERROR_CANCELLED.0)
                || error.code() == E_ABORT =>
        {
            Err("已取消还原".into())
        }
        Err(error) => Err(error.to_string()),
    }
}

#[tauri::command]
pub(crate) async fn files_empty_recycle_bin(window: tauri::WebviewWindow) -> Result<(), String> {
    if window.label() != "main" {
        return Err("主窗口不可用".into());
    }
    let owner = window.hwnd().map_err(|error| error.to_string())?.0 as isize;
    let (send, receive) = tokio::sync::oneshot::channel();
    window
        .run_on_main_thread(move || {
            // All drives. Keep the native permanent deletion confirmation and progress UI.
            let result = unsafe { SHEmptyRecycleBinW(Some(HWND(owner as _)), PCWSTR::null(), 0) };
            let _ = send.send(match result {
                Err(error)
                    if error.code() != HRESULT::from_win32(ERROR_CANCELLED.0)
                        && error.code() != E_ABORT =>
                {
                    Err(error.to_string())
                }
                _ => Ok(()),
            });
        })
        .map_err(|error| error.to_string())?;
    receive.await.map_err(|error| error.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_shell_recycle_bin_without_modifying_it() {
        let items = with_shell(enumerate).unwrap();
        assert!(items
            .windows(2)
            .all(|pair| pair[0].deleted_at >= pair[1].deleted_at));
    }

    #[test]
    fn stale_id_cannot_restore_a_different_item() {
        assert!(!with_shell(|| restore("", HWND::default())).unwrap());
    }
}
