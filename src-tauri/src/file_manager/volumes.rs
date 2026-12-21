use serde::Serialize;
use std::io;

#[derive(Serialize)]
pub(crate) struct Volume {
    path: String,
    label: Option<String>,
    kind: &'static str,
    space: Option<Space>,
}

#[derive(Serialize)]
struct Space {
    available: u64,
    total: u64,
}

#[cfg(windows)]
pub(super) fn list() -> io::Result<Vec<Volume>> {
    use windows::{
        core::PCWSTR,
        Win32::{
            Storage::FileSystem::{GetDriveTypeW, GetLogicalDrives},
            System::WindowsProgramming::{
                DRIVE_CDROM, DRIVE_FIXED, DRIVE_RAMDISK, DRIVE_REMOTE, DRIVE_REMOVABLE,
            },
        },
    };

    let mask = unsafe { GetLogicalDrives() };
    if mask == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok((b'A'..=b'Z')
        .filter(|letter| mask & (1 << (letter - b'A')) != 0)
        .map(|letter| {
            let root = [u16::from(letter), u16::from(b':'), u16::from(b'\\'), 0];
            let root = PCWSTR(root.as_ptr());
            let kind = match unsafe { GetDriveTypeW(root) } {
                DRIVE_FIXED | DRIVE_RAMDISK => "local",
                DRIVE_REMOVABLE => "removable",
                DRIVE_REMOTE => "network",
                DRIVE_CDROM => "optical",
                _ => "other",
            };
            // Disconnected network shares still have a drive letter and may time out on a label query.
            let label = match kind {
                "local" | "removable" | "optical" => label(root),
                _ => None,
            };
            Volume {
                path: format!("{}:\\", char::from(letter)),
                label,
                kind,
                space: if kind == "local" { space(root) } else { None },
            }
        })
        .collect())
}

#[cfg(windows)]
fn space(root: windows::core::PCWSTR) -> Option<Space> {
    use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;

    let (mut available, mut total) = (0, 0);
    unsafe { GetDiskFreeSpaceExW(root, Some(&mut available), Some(&mut total), None) }.ok()?;
    (total > 0 && available <= total).then_some(Space { available, total })
}

#[cfg(windows)]
fn label(root: windows::core::PCWSTR) -> Option<String> {
    use windows::Win32::{
        Storage::FileSystem::GetVolumeInformationW,
        System::Diagnostics::Debug::{
            GetThreadErrorMode, SetThreadErrorMode, SEM_FAILCRITICALERRORS, THREAD_ERROR_MODE,
        },
    };

    let mut buffer = [0; 261];
    // Suppress the system's insert-media dialog when examining an empty removable drive.
    let mode = unsafe { GetThreadErrorMode() };
    unsafe { SetThreadErrorMode(THREAD_ERROR_MODE(mode | SEM_FAILCRITICALERRORS.0), None) }.ok()?;
    let result = unsafe { GetVolumeInformationW(root, Some(&mut buffer), None, None, None, None) };
    let _ = unsafe { SetThreadErrorMode(THREAD_ERROR_MODE(mode), None) };
    result.ok()?;
    let end = buffer
        .iter()
        .position(|unit| *unit == 0)
        .unwrap_or(buffer.len());
    (end > 0).then(|| String::from_utf16_lossy(&buffer[..end]))
}

#[cfg(not(windows))]
pub(super) fn list() -> io::Result<Vec<Volume>> {
    Ok(vec![Volume {
        path: "/".into(),
        label: None,
        kind: "filesystem",
        space: None,
    }])
}
