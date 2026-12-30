use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::sync::OnceLock;
use windows::{
    Win32::{
        Foundation::{ERROR_ALREADY_EXISTS, GetLastError, HANDLE, WAIT_OBJECT_0},
        System::Threading::{CreateEventW, INFINITE, SetEvent, WaitForSingleObject},
    },
    core::w,
};

// The event retains a launch request even while the first window is opening.
static EVENT: OnceLock<OwnedHandle> = OnceLock::new();

pub fn claim() -> anyhow::Result<bool> {
    unsafe {
        let event = CreateEventW(None, false, false, w!("Local\\MyAssistantNative.Activate"))?;
        let existing = GetLastError() == ERROR_ALREADY_EXISTS;
        let owner = OwnedHandle::from_raw_handle(event.0);
        if existing {
            SetEvent(event)?;
            return Ok(false);
        }
        EVENT.set(owner).unwrap();
    }
    Ok(true)
}

pub fn listen(tx: async_channel::Sender<usize>, show: usize) {
    let Some(event) = EVENT.get() else { return };
    std::thread::spawn(move || {
        let handle = HANDLE(event.as_raw_handle());
        while unsafe { WaitForSingleObject(handle, INFINITE) } == WAIT_OBJECT_0 {
            if tx.send_blocking(show).is_err() {
                break;
            }
        }
    });
}
