use std::{io, path::Path};

#[cfg(windows)]
pub(super) fn delete(path: &Path) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows::{
        core::PCWSTR,
        Win32::{
            System::Com::{
                CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER,
                COINIT_APARTMENTTHREADED,
            },
            UI::Shell::{
                FileOperation, IFileOperation, IShellItem, SHCreateItemFromParsingName,
                FOFX_RECYCLEONDELETE, FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_SILENT,
            },
        },
    };
    if path.file_name().is_none() || path.parent().is_none() {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let wide: Vec<_> = path.as_os_str().encode_wide().chain([0]).collect();
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }
        .ok()
        .map_err(io::Error::other)?;
    let result = (|| -> windows::core::Result<bool> {
        let operation: IFileOperation =
            unsafe { CoCreateInstance(&FileOperation, None, CLSCTX_INPROC_SERVER) }?;
        let item: IShellItem = unsafe { SHCreateItemFromParsingName(PCWSTR(wide.as_ptr()), None) }?;
        unsafe {
            operation.SetOperationFlags(
                FOFX_RECYCLEONDELETE | FOF_NOCONFIRMATION | FOF_NOERRORUI | FOF_SILENT,
            )?;
            operation.DeleteItem(&item, None)?;
            operation.PerformOperations()?;
            Ok(operation.GetAnyOperationsAborted()?.as_bool())
        }
    })();
    unsafe { CoUninitialize() };
    if result.map_err(io::Error::other)? || path.symlink_metadata().is_ok() {
        return Err(io::Error::other("无法将项目移入回收站"));
    }
    Ok(())
}

#[cfg(not(windows))]
pub(super) fn delete(_path: &Path) -> io::Result<()> {
    Err(io::Error::other("无法将项目移入回收站"))
}
