//! File manager requests initiated by a user gesture.
use std::path::Path;
use windows::{
    Win32::{
        Foundation::ERROR_CANCELLED,
        System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize},
        UI::{
            Shell::{OAIF_EXEC, OPENASINFO, SHOpenWithDialog, ShellExecuteW},
            WindowsAndMessaging::SW_SHOWNORMAL,
        },
    },
    core::{HSTRING, PCWSTR},
};

pub(crate) fn open(path: &Path, choose: bool) -> anyhow::Result<()> {
    anyhow::ensure!(path.is_absolute(), "需要完整的文件路径");
    let meta = path.metadata()?;
    anyhow::ensure!(meta.is_file() || (!choose && meta.is_dir()), "请选择文件");
    let file = HSTRING::from(path.as_os_str());
    // Shell extensions and the application picker require an STA.
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()? };
    let result = launch(&file, choose);
    unsafe { CoUninitialize() };
    result
}

fn launch(file: &HSTRING, choose: bool) -> anyhow::Result<()> {
    if !choose {
        // Use the registered default verb, passing the path as a single argument.
        let code = unsafe { ShellExecuteW(None, None, file, None, None, SW_SHOWNORMAL) }.0 as isize;
        match code {
            33.. => return Ok(()),
            31 => {} // SE_ERR_NOASSOC
            2 | 3 => anyhow::bail!("文件或路径不存在"),
            5 => anyhow::bail!("访问被拒绝"),
            11 => anyhow::bail!("程序格式无效或与系统不兼容"),
            _ => anyhow::bail!("Windows 无法打开此文件（错误 {code}）"),
        }
    }
    let info = OPENASINFO {
        pcszFile: PCWSTR(file.as_ptr()),
        oaifInFlags: OAIF_EXEC,
        ..Default::default()
    };
    match unsafe { SHOpenWithDialog(None, &info) } {
        Err(e) if e.code() == ERROR_CANCELLED.to_hresult() => Ok(()),
        result => Ok(result?),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "Compiles and launches a temporary Windows GUI test executable"]
    fn launches_local_program_with_spaces() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("probe.rs");
        let exe = dir.path().join("文件 打开测试.exe");
        std::fs::write(
            &source,
            r#"#![windows_subsystem = "windows"]
fn main() {
    let marker = std::env::current_exe().unwrap().with_extension("ok");
    std::fs::write(marker, "opened").unwrap();
}"#,
        )
        .unwrap();
        assert!(
            std::process::Command::new("rustc")
                .arg(&source)
                .arg("-o")
                .arg(&exe)
                .status()
                .unwrap()
                .success()
        );
        open(&exe, false).unwrap();
        for _ in 0..100 {
            std::thread::sleep(std::time::Duration::from_millis(50));
            if std::fs::read(exe.with_extension("ok")).as_deref().ok() == Some(b"opened") {
                return;
            }
        }
        panic!("the test executable did not start");
    }

    #[test]
    fn rejects_invalid_targets_before_shell_dispatch() {
        let dir = tempfile::tempdir().unwrap();
        assert!(open(Path::new("relative.exe"), false).is_err());
        assert!(open(&dir.path().join("missing.exe"), false).is_err());
        assert!(open(dir.path(), true).is_err());
    }
}
