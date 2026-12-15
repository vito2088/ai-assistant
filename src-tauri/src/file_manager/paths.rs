use std::io;
use std::path::{Component, Path, PathBuf};

pub(super) fn absolute(path: &str) -> Result<PathBuf, String> {
    let path = PathBuf::from(path);
    if !path.is_absolute() || path.to_string_lossy().contains('\0') {
        return Err("请输入绝对路径".into());
    }
    Ok(path)
}

pub(super) fn name(value: &str) -> Result<&str, String> {
    let mut parts = Path::new(value).components();
    let single_component = matches!(parts.next(), Some(Component::Normal(part)) if part == value)
        && parts.next().is_none()
        && !value.contains('\0');
    let valid_windows = !cfg!(windows)
        || (!value.ends_with(['.', ' '])
            && !value.contains(['<', '>', ':', '"', '/', '\\', '|', '?', '*'])
            && !value.chars().any(char::is_control)
            && !windows_device_name(value));
    if single_component && valid_windows {
        Ok(value)
    } else {
        Err("请输入有效的文件名".into())
    }
}

fn windows_device_name(value: &str) -> bool {
    let base = value
        .split('.')
        .next()
        .unwrap_or_default()
        .trim_end()
        .to_ascii_uppercase();
    matches!(
        base.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
    ) || base
        .strip_prefix("COM")
        .or_else(|| base.strip_prefix("LPT"))
        .is_some_and(|suffix| {
            matches!(
                suffix,
                "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"
            )
        })
}

pub(super) fn display(path: &Path) -> String {
    let value = path.to_string_lossy();
    #[cfg(windows)]
    {
        if let Some(name) = value.strip_prefix(r"\\?\UNC\") {
            return format!(r"\\{name}");
        }
        if let Some(name) = value.strip_prefix(r"\\?\") {
            if name.as_bytes().get(1) == Some(&b':') {
                return name.to_owned();
            }
        }
    }
    value.into_owned()
}

#[cfg(windows)]
fn wide(path: &Path) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    path.as_os_str().encode_wide().chain([0]).collect()
}

#[cfg(windows)]
pub(super) fn rename_without_replacing(old: &Path, new: &Path) -> io::Result<()> {
    use windows::{
        core::PCWSTR,
        Win32::Storage::FileSystem::{MoveFileExW, MOVE_FILE_FLAGS},
    };
    let old = wide(old);
    let new = wide(new);
    unsafe {
        MoveFileExW(
            PCWSTR(old.as_ptr()),
            PCWSTR(new.as_ptr()),
            MOVE_FILE_FLAGS(0),
        )
    }
    .map_err(|_| io::Error::last_os_error())
}

#[cfg(unix)]
pub(super) fn rename_without_replacing(old: &Path, new: &Path) -> io::Result<()> {
    use std::{ffi::CString, os::unix::ffi::OsStrExt};
    let old = CString::new(old.as_os_str().as_bytes())?;
    let new = CString::new(new.as_os_str().as_bytes())?;
    #[cfg(target_os = "linux")]
    let result = unsafe {
        libc::renameat2(
            libc::AT_FDCWD,
            old.as_ptr(),
            libc::AT_FDCWD,
            new.as_ptr(),
            libc::RENAME_NOREPLACE,
        )
    };
    #[cfg(target_os = "macos")]
    let result = unsafe { libc::renamex_np(old.as_ptr(), new.as_ptr(), libc::RENAME_EXCL) };
    if result == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

#[cfg(windows)]
pub(super) fn open(path: &Path) -> io::Result<()> {
    use windows::{
        core::{w, PCWSTR},
        Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL},
    };
    let path = wide(path);
    let status = unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            PCWSTR(path.as_ptr()),
            None,
            None,
            SW_SHOWNORMAL,
        )
    };
    if status.0 as isize > 32 {
        Ok(())
    } else {
        Err(io::Error::other(format!(
            "ShellExecuteW ({})",
            status.0 as isize
        )))
    }
}

#[cfg(unix)]
pub(super) fn open(path: &Path) -> io::Result<()> {
    #[cfg(target_os = "macos")]
    let program = "open";
    #[cfg(target_os = "linux")]
    let program = "xdg-open";
    let status = std::process::Command::new(program).arg(path).status()?;
    if status.success() {
        Ok(())
    } else {
        Err(io::Error::other(format!("{program}: {status}")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rename_preserves_existing_files() {
        let temp = tempfile::tempdir().unwrap();
        let source = temp.path().join("source");
        let destination = temp.path().join("destination");
        std::fs::write(&source, "source").unwrap();
        std::fs::write(&destination, "destination").unwrap();
        assert!(rename_without_replacing(&source, &destination).is_err());
        assert_eq!(
            std::fs::read_to_string(&destination).unwrap(),
            "destination"
        );
        let renamed = temp.path().join("renamed");
        rename_without_replacing(&source, &renamed).unwrap();
        assert_eq!(std::fs::read_to_string(renamed).unwrap(), "source");
    }

    #[test]
    fn names_cannot_escape_the_directory() {
        for invalid in [
            "",
            ".",
            "..",
            "../file",
            "folder/file",
            "name/",
            "file\0name",
        ] {
            assert!(name(invalid).is_err(), "{invalid:?}");
        }
        assert_eq!(name("文件夹").unwrap(), "文件夹");
    }
}
