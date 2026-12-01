use tauri::AppHandle;

#[tauri::command]
pub async fn turn_off_display(app: AppHandle) -> Result<(), String> {
    #[cfg(windows)]
    {
        use tauri::Manager;
        use tokio::sync::oneshot;

        let main = app.get_webview_window("main").ok_or("主窗口不可用")?;
        let (send, receive) = oneshot::channel();
        app.run_on_main_thread(move || {
            let result = main
                .hwnd()
                .map_err(|error| error.to_string())
                .and_then(native::turn_off);
            let _ = send.send(result);
        })
        .map_err(|error| error.to_string())?;
        if let Some(confirmation) = receive.await.map_err(|error| error.to_string())?? {
            confirmation.await.map_err(|_| "Windows 未确认屏幕已关闭")?;
        }
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = app;
        Err("一键灭屏仅支持 Windows".into())
    }
}

#[cfg(windows)]
mod native {
    use std::{cell::RefCell, mem::offset_of};
    use tokio::sync::oneshot;
    use windows::{
        core::{Error, PWSTR},
        Win32::{
            Foundation::{CloseHandle, HANDLE, HWND, LPARAM, LRESULT, WPARAM},
            System::{
                Power::{
                    PowerClearRequest, PowerCreateRequest, PowerRequestSystemRequired,
                    PowerSetRequest, RegisterPowerSettingNotification,
                    UnregisterPowerSettingNotification, HPOWERNOTIFY, POWERBROADCAST_SETTING,
                },
                SystemServices::{
                    PowerMonitorOff, PowerMonitorOn, GUID_SESSION_DISPLAY_STATUS,
                    POWER_REQUEST_CONTEXT_VERSION,
                },
                Threading::{
                    POWER_REQUEST_CONTEXT_SIMPLE_STRING, REASON_CONTEXT, REASON_CONTEXT_0,
                },
            },
            UI::{
                Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
                WindowsAndMessaging::{
                    DefWindowProcW, KillTimer, SetTimer, DEVICE_NOTIFY_WINDOW_HANDLE,
                    PBT_APMSUSPEND, PBT_POWERSETTINGCHANGE, SC_MONITORPOWER, WM_NCDESTROY,
                    WM_POWERBROADCAST, WM_SYSCOMMAND, WM_TIMER,
                },
            },
        },
    };

    const CONFIRM_TIMER: usize = 0x4d41_5344;
    const CONFIRM_TIMEOUT_MS: u32 = 5_000;

    // The main window and its subclass callback both run on the UI thread.
    thread_local! {
        static SESSION: RefCell<Option<Session>> = const { RefCell::new(None) };
    }

    struct WakeRequest(HANDLE);

    impl WakeRequest {
        fn new() -> windows::core::Result<Self> {
            let mut reason: Vec<u16> = "My Assistant: Keep running while the display is off"
                .encode_utf16()
                .chain([0])
                .collect();
            let context = REASON_CONTEXT {
                Version: POWER_REQUEST_CONTEXT_VERSION,
                Flags: POWER_REQUEST_CONTEXT_SIMPLE_STRING,
                Reason: REASON_CONTEXT_0 {
                    SimpleReasonString: PWSTR(reason.as_mut_ptr()),
                },
            };
            unsafe {
                let handle = PowerCreateRequest(&context)?;
                if let Err(error) = PowerSetRequest(handle, PowerRequestSystemRequired) {
                    let _ = CloseHandle(handle);
                    return Err(error);
                }
                Ok(Self(handle))
            }
        }
    }

    impl Drop for WakeRequest {
        fn drop(&mut self) {
            unsafe {
                let _ = PowerClearRequest(self.0, PowerRequestSystemRequired);
                let _ = CloseHandle(self.0);
            }
        }
    }

    struct Session {
        _wake: WakeRequest,
        notification: HPOWERNOTIFY,
        confirmation: Option<oneshot::Sender<()>>,
    }

    impl Drop for Session {
        fn drop(&mut self) {
            let _ = unsafe { UnregisterPowerSettingNotification(self.notification) };
        }
    }

    pub(super) fn turn_off(hwnd: HWND) -> Result<Option<oneshot::Receiver<()>>, String> {
        if SESSION.with(|session| session.borrow().is_some()) {
            return Ok(None);
        }
        let wake = WakeRequest::new().map_err(|error| error.to_string())?;
        let notification = unsafe {
            RegisterPowerSettingNotification(
                HANDLE(hwnd.0),
                &GUID_SESSION_DISPLAY_STATUS,
                DEVICE_NOTIFY_WINDOW_HANDLE,
            )
        }
        .map_err(|error| error.to_string())?;
        let (send, receive) = oneshot::channel();
        let session = Session {
            _wake: wake,
            notification,
            confirmation: Some(send),
        };

        unsafe {
            if !SetWindowSubclass(hwnd, Some(window_proc), 0, 0).as_bool() {
                return Err(Error::from_thread().to_string());
            }
            if SetTimer(Some(hwnd), CONFIRM_TIMER, CONFIRM_TIMEOUT_MS, None) == 0 {
                let error = Error::from_thread();
                let _ = RemoveWindowSubclass(hwnd, Some(window_proc), 0);
                return Err(error.to_string());
            }

            SESSION.with(|active| active.replace(Some(session)));
            DefWindowProcW(
                hwnd,
                WM_SYSCOMMAND,
                WPARAM(SC_MONITORPOWER as usize),
                LPARAM(2),
            );
        }
        Ok(Some(receive))
    }

    fn end_session(hwnd: HWND) {
        let session = SESSION.with(|active| active.take());
        unsafe {
            let _ = KillTimer(Some(hwnd), CONFIRM_TIMER);
            let _ = RemoveWindowSubclass(hwnd, Some(window_proc), 0);
        }
        drop(session);
    }

    // lParam is a Windows-owned POWERBROADCAST_SETTING valid during this message.
    unsafe fn display_status(lparam: LPARAM) -> Option<u32> {
        let packet = lparam.0 as *const POWERBROADCAST_SETTING;
        let header = packet.as_ref()?;
        if header.PowerSetting != GUID_SESSION_DISPLAY_STATUS || header.DataLength != 4 {
            return None;
        }
        let data = packet
            .cast::<u8>()
            .add(offset_of!(POWERBROADCAST_SETTING, Data));
        Some(data.cast::<u32>().read_unaligned())
    }

    unsafe extern "system" fn window_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
        _: usize,
        _: usize,
    ) -> LRESULT {
        if msg == WM_POWERBROADCAST && wparam.0 == PBT_POWERSETTINGCHANGE as usize {
            let status = display_status(lparam);
            if status == Some(PowerMonitorOff.0 as u32) {
                let confirmation = SESSION.with(|active| {
                    active
                        .borrow_mut()
                        .as_mut()
                        .and_then(|session| session.confirmation.take())
                });
                if let Some(send) = confirmation {
                    let _ = KillTimer(Some(hwnd), CONFIRM_TIMER);
                    let _ = send.send(());
                }
            } else if status == Some(PowerMonitorOn.0 as u32) {
                // Registration also reports the initial state. Release only after an off/on cycle.
                let was_off = SESSION.with(|active| {
                    active
                        .borrow()
                        .as_ref()
                        .is_some_and(|session| session.confirmation.is_none())
                });
                if was_off {
                    end_session(hwnd);
                }
            }
        } else if msg == WM_TIMER && wparam.0 == CONFIRM_TIMER {
            let awaiting_confirmation = SESSION.with(|active| {
                active
                    .borrow()
                    .as_ref()
                    .is_some_and(|session| session.confirmation.is_some())
            });
            if awaiting_confirmation {
                end_session(hwnd);
            }
            return LRESULT(0);
        } else if msg == WM_NCDESTROY
            || (msg == WM_POWERBROADCAST && wparam.0 == PBT_APMSUSPEND as usize)
        {
            end_session(hwnd);
        }
        DefSubclassProc(hwnd, msg, wparam, lparam)
    }
}
