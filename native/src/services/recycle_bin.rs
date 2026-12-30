#[derive(Clone)]
pub(crate) struct RecycledItem {
    pub(crate) id: Option<String>,
    pub(crate) name: String,
    pub(crate) directory: bool,
    pub(crate) original_location: Option<String>,
    pub(crate) deleted_at: Option<u64>,
    pub(crate) size: Option<u64>,
}

#[cfg(windows)]
pub(crate) use shell::{list, modify};
#[cfg(windows)]
mod shell {
    use super::RecycledItem;
    use windows::{
        Win32::{
            Foundation::{E_ABORT, ERROR_CANCELLED, FILETIME, HWND, PROPERTYKEY},
            System::{
                Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoTaskMemFree, CoUninitialize},
                SystemServices::SFGAO_FOLDER,
            },
            UI::{
                Shell::{
                    BHID_EnumItems, BHID_SFUIObject, CMF_NORMAL, CMINVOKECOMMANDINFO,
                    FMTID_Storage, FOLDERID_RecycleBinFolder, IContextMenu, IEnumShellItems,
                    IShellItem, IShellItem2, KF_FLAG_DEFAULT, PID_DISPLACED_DATE,
                    PID_DISPLACED_FROM, PSGUID_DISPLACED, SEE_MASK_NOASYNC, SHEmptyRecycleBinW,
                    SHGetKnownFolderItem, SIGDN_FILESYSPATH, SIGDN_NORMALDISPLAY,
                },
                WindowsAndMessaging::{CreatePopupMenu, DestroyMenu, SW_SHOWNORMAL},
            },
        },
        core::{HRESULT, Interface, PCWSTR, PWSTR, Result as WinResult, s},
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

    fn unix_ms(time: FILETIME) -> Option<u64> {
        let ticks = (u64::from(time.dwHighDateTime) << 32) | u64::from(time.dwLowDateTime);
        (ticks / 10_000).checked_sub(11_644_473_600_000)
    }

    // Both IShellItem::GetDisplayName and IShellItem2::GetString transfer ownership.
    unsafe fn take_string(value: PWSTR) -> String {
        if value.is_null() {
            return String::new();
        }
        let text = String::from_utf16_lossy(unsafe { value.as_wide() });
        unsafe { CoTaskMemFree(Some(value.0.cast())) };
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

    pub(crate) fn list() -> Result<Vec<RecycledItem>, String> {
        with_shell(enumerate).map_err(|e| e.to_string())
    }
    pub(crate) fn modify(owner: isize, restore_id: Option<String>) -> Result<(), String> {
        let result = with_shell(|| {
            let hwnd = HWND(owner as _);
            if let Some(id) = restore_id {
                return restore(&id, hwnd);
            }
            // Keep Windows confirmation and progress for all drives.
            unsafe { SHEmptyRecycleBinW(Some(hwnd), PCWSTR::null(), 0) }?;
            Ok(true)
        });
        match result {
            Ok(true) => Ok(()),
            Ok(false) => Err("此项目已不在回收站中".into()),
            Err(e) if e.code() == HRESULT::from_win32(ERROR_CANCELLED.0) || e.code() == E_ABORT => {
                Ok(())
            }
            Err(e) => Err(e.to_string()),
        }
    }
}
