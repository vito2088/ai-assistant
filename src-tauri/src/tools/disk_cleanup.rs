use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashSet},
    ffi::OsString,
    fs::{self, File, OpenOptions},
    io,
    mem::size_of,
    os::windows::{
        ffi::OsStringExt,
        fs::{MetadataExt, OpenOptionsExt},
        io::AsRawHandle,
    },
    path::{Component, Path, PathBuf, Prefix},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tauri::{AppHandle, Manager};
use uuid::Uuid;
use windows::{
    core::{w, PCWSTR},
    Win32::{
        Foundation::HANDLE,
        Storage::FileSystem::{
            FileBasicInfo, FileDispositionInfo, FileIdInfo, GetDiskFreeSpaceExW, GetDriveTypeW,
            GetFileInformationByHandle, GetFileInformationByHandleEx, GetFinalPathNameByHandleW,
            GetLogicalDrives, SetFileInformationByHandle, BY_HANDLE_FILE_INFORMATION, DELETE,
            FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_REPARSE_POINT, FILE_BASIC_INFO,
            FILE_DISPOSITION_INFO, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT,
            FILE_ID_INFO, FILE_LIST_DIRECTORY, FILE_NAME_NORMALIZED, FILE_READ_ATTRIBUTES,
            FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE,
        },
        System::{
            Com::CoTaskMemFree, SystemInformation::GetWindowsDirectoryW,
            WindowsProgramming::DRIVE_FIXED,
        },
        UI::{
            Shell::{
                FOLDERID_RecycleBinFolder, SHGetKnownFolderIDList, SHOpenFolderAndSelectItems,
                SHQueryRecycleBinW, ShellExecuteW, SHQUERYRBINFO,
            },
            WindowsAndMessaging::SW_SHOWNORMAL,
        },
    },
};

#[path = "disk_cleanup_sources.rs"]
mod sources;
use sources::{Category, ProgramActivity, Scope, Source};

const MAX_FILES_PER_CATEGORY: usize = 5_000;
const FILETIME_EPOCH_MS: u64 = 11_644_473_600_000;

#[derive(Default)]
pub(crate) struct DiskCleanup(Mutex<CleanupState>);

#[derive(Default)]
struct CleanupState {
    scan: Option<Scan>,
    removing: bool,
}

struct Scan {
    request: Uuid,
    cancelled: Arc<AtomicBool>,
    plan: Option<Plan>,
}

impl CleanupState {
    fn begin(&mut self, request: Uuid) -> Result<Arc<AtomicBool>, String> {
        if self.removing {
            return Err("磁盘清理正在进行".into());
        }
        if let Some(previous) = self.scan.take() {
            previous.cancelled.store(true, Ordering::Relaxed);
        }
        let cancelled = Arc::new(AtomicBool::new(false));
        self.scan = Some(Scan {
            request,
            cancelled: cancelled.clone(),
            plan: None,
        });
        Ok(cancelled)
    }

    fn cancel(&mut self, request: Uuid) {
        if self
            .scan
            .as_ref()
            .is_some_and(|scan| scan.request == request)
        {
            if let Some(scan) = self.scan.take() {
                scan.cancelled.store(true, Ordering::Relaxed);
            }
        }
    }

    fn take_plan(
        &mut self,
        request: Uuid,
        ids: Vec<usize>,
    ) -> Result<(Plan, HashSet<usize>), String> {
        let scan = self.scan.as_mut().filter(|scan| scan.request == request);
        let plan = scan
            .and_then(|scan| scan.plan.as_ref())
            .ok_or("扫描结果已失效，请重新扫描")?;
        if ids.is_empty()
            || ids.len() > plan.files.len()
            || ids.iter().any(|id| *id >= plan.files.len())
        {
            return Err("请选择本次扫描中的文件".into());
        }
        let plan = self
            .scan
            .take()
            .and_then(|scan| scan.plan)
            .ok_or("扫描结果已失效，请重新扫描")?;
        self.removing = true;
        Ok((plan, ids.into_iter().collect()))
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Drive {
    id: String,
    system: bool,
    total_bytes: u64,
    free_bytes: u64,
    recycle_bytes: Option<u64>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ScanResult {
    files: Vec<FilePreview>,
    truncated: bool,
    unreadable: usize,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct FilePreview {
    id: usize,
    category: Category,
    path: String,
    bytes: u64,
    modified_ms: u64,
}

#[derive(Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RemovalResult {
    removed: usize,
    removed_bytes: u64,
    skipped: usize,
    failed: usize,
    issues: Vec<RemovalIssue>,
    free_before: Option<u64>,
    free_after: Option<u64>,
}

#[derive(Serialize)]
struct RemovalIssue {
    path: String,
    reason: &'static str,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum SystemPage {
    RecycleBin,
    Storage,
}

#[derive(Debug, PartialEq)]
struct Identity {
    file: FILE_ID_INFO,
    changed: i64,
    created: u64,
    modified: u64,
    bytes: u64,
}

struct Candidate {
    scope: Scope,
    path: PathBuf,
    category: Category,
    identity: Identity,
}

impl Candidate {
    fn display_path(&self) -> String {
        format!("{}{}", self.scope.path_prefix(), self.path.display())
    }
}

struct Plan {
    drive: u8,
    roots: BTreeMap<Scope, (PathBuf, FILE_ID_INFO)>,
    files: Vec<Candidate>,
}

#[tauri::command]
pub(crate) async fn disk_cleanup_drives() -> Result<Vec<Drive>, String> {
    tauri::async_runtime::spawn_blocking(list_drives)
        .await
        .map_err(|err| err.to_string())?
}

#[tauri::command]
pub(crate) async fn disk_cleanup_scan(
    app: AppHandle,
    drive: String,
    request: String,
    large_files: Option<bool>,
) -> Result<ScanResult, String> {
    let drive = parse_drive(&drive)?;
    let request = parse_request(&request)?;
    // Use Windows' per-user local data folder so an inherited TEMP override cannot
    // grant the cleanup tool access to another directory.
    let local_data = app.path().local_data_dir().map_err(|err| err.to_string())?;
    let home = app.path().home_dir().ok();
    let roaming = app.path().data_dir().ok();
    let state = app.state::<DiskCleanup>();
    let cancelled = state
        .0
        .lock()
        .map_err(|err| err.to_string())?
        .begin(request)?;
    let worker_cancellation = cancelled.clone();
    let scanned = tauri::async_runtime::spawn_blocking(move || {
        if large_files == Some(true) {
            let root = PathBuf::from(format!("{}:\\", drive as char));
            return scan_disk(
                [(Scope::Drive(drive), root.as_path())],
                drive,
                &worker_cancellation,
            );
        }
        let locations = [
            (Scope::Local, Some(local_data.as_path())),
            (Scope::Roaming, roaming.as_deref()),
            (Scope::Home, home.as_deref()),
        ];
        scan_disk(
            locations
                .into_iter()
                .filter_map(|(scope, path)| path.map(|path| (scope, path))),
            drive,
            &worker_cancellation,
        )
    })
    .await
    .map_err(|err| err.to_string())
    .and_then(|result| result.map_err(|err| err.to_string()));
    let mut state = state.0.lock().map_err(|err| err.to_string())?;
    let scan = state
        .scan
        .as_mut()
        .filter(|scan| scan.request == request && Arc::ptr_eq(&scan.cancelled, &cancelled))
        .ok_or("磁盘扫描已取消")?;
    let (plan, result) = scanned?;
    scan.plan = Some(plan);
    Ok(result)
}

#[tauri::command]
pub(crate) fn disk_cleanup_cancel(app: AppHandle, request: String) -> Result<(), String> {
    let request = parse_request(&request)?;
    app.state::<DiskCleanup>()
        .0
        .lock()
        .map_err(|err| err.to_string())?
        .cancel(request);
    Ok(())
}

#[tauri::command]
pub(crate) async fn disk_cleanup_remove(
    app: AppHandle,
    request: String,
    ids: Vec<usize>,
) -> Result<RemovalResult, String> {
    let state = app.state::<DiskCleanup>();
    let (plan, selected) = state
        .0
        .lock()
        .map_err(|err| err.to_string())?
        .take_plan(parse_request(&request)?, ids)?;
    let result = tauri::async_runtime::spawn_blocking(move || {
        let mut activity = ProgramActivity::default();
        remove_selected(plan, &selected, |category| activity.block_reason(category))
    })
    .await;
    state.0.lock().map_err(|err| err.to_string())?.removing = false;
    result.map_err(|err| err.to_string())
}

#[tauri::command]
pub(crate) async fn disk_cleanup_open_system(
    app: AppHandle,
    page: SystemPage,
) -> Result<(), String> {
    let (send, receive) = tokio::sync::oneshot::channel();
    app.run_on_main_thread(move || {
        let opened = match page {
            SystemPage::RecycleBin => open_recycle_bin().is_ok(),
            SystemPage::Storage => {
                unsafe {
                    ShellExecuteW(
                        None,
                        w!("open"),
                        w!("ms-settings:storagesense"),
                        PCWSTR::null(),
                        PCWSTR::null(),
                        SW_SHOWNORMAL,
                    )
                }
                .0 as isize
                    > 32
            }
        };
        let _ = send.send(if opened {
            Ok(())
        } else {
            Err("无法打开 Windows 页面".into())
        });
    })
    .map_err(|err| err.to_string())?;
    receive.await.map_err(|err| err.to_string())?
}

fn open_recycle_bin() -> windows::core::Result<()> {
    unsafe {
        let folder = SHGetKnownFolderIDList(&FOLDERID_RecycleBinFolder, 0, None)?;
        let result = SHOpenFolderAndSelectItems(folder, None, 0);
        CoTaskMemFree(Some(folder.cast()));
        result
    }
}

fn parse_request(request: &str) -> Result<Uuid, String> {
    Uuid::parse_str(request).map_err(|_| "无效的磁盘扫描请求".into())
}

fn parse_drive(drive: &str) -> Result<u8, String> {
    match drive.as_bytes() {
        [letter @ b'A'..=b'Z', b':'] if is_fixed(*letter) => Ok(*letter),
        _ => Err("此磁盘当前不可用".into()),
    }
}

fn wide_drive(letter: u8) -> [u16; 4] {
    [letter as u16, b':' as u16, b'\\' as u16, 0]
}

fn is_fixed(letter: u8) -> bool {
    unsafe { GetDriveTypeW(PCWSTR(wide_drive(letter).as_ptr())) == DRIVE_FIXED }
}

fn drive_of(path: &Path) -> Option<u8> {
    match path.components().next() {
        Some(Component::Prefix(prefix)) => match prefix.kind() {
            Prefix::Disk(letter) | Prefix::VerbatimDisk(letter) => Some(letter),
            _ => None,
        },
        _ => None,
    }
}

fn disk_space(letter: u8) -> Option<(u64, u64)> {
    let root = wide_drive(letter);
    let (mut free, mut total) = (0, 0);
    unsafe {
        GetDiskFreeSpaceExW(
            PCWSTR(root.as_ptr()),
            Some(&mut free),
            Some(&mut total),
            None,
        )
    }
    .ok()?;
    Some((total, free))
}

fn system_drive() -> Option<u8> {
    let mut directory = [0u16; 260];
    let length = unsafe { GetWindowsDirectoryW(Some(&mut directory)) } as usize;
    (length > 0 && length < directory.len())
        .then(|| drive_of(Path::new(&OsString::from_wide(&directory[..length]))))
        .flatten()
}

pub(crate) fn system_drive_space() -> Option<(u64, u64)> {
    disk_space(system_drive()?)
}

fn list_drives() -> Result<Vec<Drive>, String> {
    let system = system_drive();
    let mask = unsafe { GetLogicalDrives() };
    if mask == 0 {
        return Err(io::Error::last_os_error().to_string());
    }
    let mut drives = Vec::new();
    for letter in b'A'..=b'Z' {
        if mask & (1 << (letter - b'A')) == 0 || !is_fixed(letter) {
            continue;
        }
        let Some((total_bytes, free_bytes)) = disk_space(letter) else {
            continue;
        };
        let root = wide_drive(letter);
        let mut recycle = SHQUERYRBINFO {
            cbSize: size_of::<SHQUERYRBINFO>() as u32,
            ..Default::default()
        };
        let recycle_bytes = unsafe { SHQueryRecycleBinW(PCWSTR(root.as_ptr()), &mut recycle) }
            .ok()
            .and_then(|_| u64::try_from(recycle.i64Size).ok());
        drives.push(Drive {
            id: format!("{}:", char::from(letter)),
            system: system == Some(letter),
            total_bytes,
            free_bytes,
            recycle_bytes,
        });
    }
    Ok(drives)
}

fn handle(file: &File) -> HANDLE {
    HANDLE(file.as_raw_handle())
}

fn open_nofollow(path: &Path, directory: bool, delete: bool) -> io::Result<File> {
    let access = FILE_READ_ATTRIBUTES.0
        | if directory { FILE_LIST_DIRECTORY.0 } else { 0 }
        | if delete { DELETE.0 } else { 0 };
    let share = if directory {
        FILE_SHARE_READ.0
    } else if delete {
        0
    } else {
        FILE_SHARE_READ.0 | FILE_SHARE_WRITE.0 | FILE_SHARE_DELETE.0
    };
    let flags = FILE_FLAG_OPEN_REPARSE_POINT.0
        | if directory {
            FILE_FLAG_BACKUP_SEMANTICS.0
        } else {
            0
        };
    OpenOptions::new()
        .access_mode(access)
        .share_mode(share)
        .custom_flags(flags)
        .open(path)
}

fn info(file: &File) -> io::Result<BY_HANDLE_FILE_INFORMATION> {
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    unsafe { GetFileInformationByHandle(handle(file), &mut info) }?;
    Ok(info)
}

fn file_id(file: &File) -> io::Result<FILE_ID_INFO> {
    let mut id = FILE_ID_INFO::default();
    unsafe {
        GetFileInformationByHandleEx(
            handle(file),
            FileIdInfo,
            (&mut id as *mut FILE_ID_INFO).cast(),
            size_of::<FILE_ID_INFO>() as u32,
        )
    }?;
    Ok(id)
}

fn handle_path(file: &File) -> io::Result<PathBuf> {
    let mut buffer = [0u16; 1024];
    let read = |buffer: &mut [u16]| unsafe {
        GetFinalPathNameByHandleW(handle(file), buffer, FILE_NAME_NORMALIZED) as usize
    };
    let length = read(&mut buffer);
    if length == 0 {
        return Err(io::Error::last_os_error());
    }
    if length < buffer.len() {
        return Ok(OsString::from_wide(&buffer[..length]).into());
    }
    let mut buffer = vec![0; length + 1];
    let length = read(&mut buffer);
    if length == 0 || length >= buffer.len() {
        return Err(io::Error::last_os_error());
    }
    Ok(OsString::from_wide(&buffer[..length]).into())
}

fn pin_directory(path: &Path) -> io::Result<File> {
    let file = open_nofollow(path, true, false)?;
    let attrs = info(&file)?.dwFileAttributes;
    if attrs & (FILE_ATTRIBUTE_REPARSE_POINT.0 | FILE_ATTRIBUTE_DIRECTORY.0)
        != FILE_ATTRIBUTE_DIRECTORY.0
        || handle_path(&file)? != path
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "目录已更改或包含联接",
        ));
    }
    Ok(file)
}

fn pinned_parents(root: &Path, relative: &Path) -> io::Result<Vec<File>> {
    let mut path = root.to_owned();
    let parent = relative
        .parent()
        .ok_or_else(|| io::Error::from(io::ErrorKind::InvalidInput))?;
    let mut pins = Vec::new();
    for component in parent.components() {
        let Component::Normal(name) = component else {
            return Err(io::ErrorKind::InvalidInput.into());
        };
        path.push(name);
        pins.push(pin_directory(&path)?);
    }
    Ok(pins)
}

fn identity(file: &File, expected_path: &Path) -> io::Result<Option<Identity>> {
    let info = info(file)?;
    if info.dwFileAttributes & (FILE_ATTRIBUTE_REPARSE_POINT.0 | FILE_ATTRIBUTE_DIRECTORY.0) != 0
        || info.nNumberOfLinks != 1
        || handle_path(file)? != expected_path
    {
        return Ok(None);
    }
    let mut basic = FILE_BASIC_INFO::default();
    unsafe {
        GetFileInformationByHandleEx(
            handle(file),
            FileBasicInfo,
            (&mut basic as *mut FILE_BASIC_INFO).cast(),
            size_of::<FILE_BASIC_INFO>() as u32,
        )
    }?;
    Ok(Some(Identity {
        file: file_id(file)?,
        changed: basic.ChangeTime,
        created: basic.CreationTime as u64,
        modified: basic.LastWriteTime as u64,
        bytes: (u64::from(info.nFileSizeHigh) << 32) | u64::from(info.nFileSizeLow),
    }))
}

fn old_enough(modified: u64, cutoff: SystemTime) -> bool {
    let millis = modified / 10_000;
    // Reject invalid timestamps rather than treating them as very old files.
    millis
        .checked_sub(FILETIME_EPOCH_MS)
        .and_then(|millis| UNIX_EPOCH.checked_add(Duration::from_millis(millis)))
        .is_some_and(|time| time <= cutoff)
}

fn scan_disk<'a>(
    locations: impl IntoIterator<Item = (Scope, &'a Path)>,
    drive: u8,
    cancelled: &AtomicBool,
) -> io::Result<(Plan, ScanResult)> {
    let mut plan = Plan {
        drive,
        roots: BTreeMap::new(),
        files: Vec::new(),
    };
    let mut result = ScanResult {
        files: Vec::new(),
        truncated: false,
        unreadable: 0,
    };
    let now = SystemTime::now();
    let mut found = BTreeMap::<Category, RankedFiles>::new();
    ensure_scanning(cancelled)?;
    for (scope, location) in locations {
        ensure_scanning(cancelled)?;
        let root = match fs::canonicalize(location) {
            Ok(root) if drive_of(&root) == Some(drive) => root,
            Ok(_) => continue,
            Err(_) => {
                result.unreadable += 1;
                continue;
            }
        };
        let (_root_pin, id) = match pin_directory(&root).and_then(|pin| {
            let id = file_id(&pin)?;
            Ok((pin, id))
        }) {
            Ok(pinned) => pinned,
            Err(_) => {
                result.unreadable += 1;
                continue;
            }
        };
        for source in sources::discover(scope, &root, &mut result.unreadable) {
            let ranked = found.entry(source.category).or_default();
            scan_source(scope, &root, &source, now, cancelled, ranked, &mut result)?;
        }
        plan.roots.insert(scope, (root, id));
    }
    plan.files = found
        .into_values()
        .flat_map(|files| files.into_values().rev())
        .collect();
    result.files = plan
        .files
        .iter()
        .enumerate()
        .map(|(id, file)| FilePreview {
            id,
            category: file.category,
            path: file.display_path(),
            bytes: file.identity.bytes,
            modified_ms: file.identity.modified / 10_000 - FILETIME_EPOCH_MS,
        })
        .collect();
    Ok((plan, result))
}

type RankedFiles = BTreeMap<(u64, u64, [u8; 16]), Candidate>;

fn ensure_scanning(cancelled: &AtomicBool) -> io::Result<()> {
    if cancelled.load(Ordering::Relaxed) {
        return Err(io::Error::new(io::ErrorKind::Interrupted, "磁盘扫描已取消"));
    }
    Ok(())
}

const LARGE_FILE_MIN: u64 = 100 * 1024 * 1024;

fn excluded_from_large_scan(metadata: &fs::Metadata, name: &std::ffi::OsStr) -> bool {
    use windows::Win32::Storage::FileSystem::{
        FILE_ATTRIBUTE_HIDDEN, FILE_ATTRIBUTE_OFFLINE, FILE_ATTRIBUTE_SYSTEM,
    };
    if metadata.file_attributes()
        & (FILE_ATTRIBUTE_HIDDEN.0 | FILE_ATTRIBUTE_SYSTEM.0 | FILE_ATTRIBUTE_OFFLINE.0)
        != 0
    {
        return true;
    }
    if !metadata.is_dir() {
        return metadata.file_size() < LARGE_FILE_MIN;
    }
    let name = name.to_string_lossy().to_ascii_lowercase();
    name.starts_with(['.', '$'])
        || matches!(
            name.as_str(),
            "windows"
                | "windows.old"
                | "program files"
                | "program files (x86)"
                | "programdata"
                | "appdata"
                | "system volume information"
                | "recovery"
                | "windowsapps"
                | "wpsystem"
                | "node_modules"
                | "target"
                | "perflogs"
                | "boot"
                | "msocache"
                | "vendor"
        )
}

fn scan_source(
    scope: Scope,
    root: &Path,
    source: &Source,
    now: SystemTime,
    cancelled: &AtomicBool,
    ranked: &mut RankedFiles,
    result: &mut ScanResult,
) -> io::Result<()> {
    let cutoff = now - source.category.min_age();
    let mut directories = vec![source.relative.clone()];
    while let Some(relative) = directories.pop() {
        ensure_scanning(cancelled)?;
        let directory = if relative.as_os_str().is_empty() {
            root.to_owned()
        } else {
            root.join(&relative)
        };
        // The directory handle verifies the final path. Pin all parents again at deletion.
        let parents = if source.category == Category::LargeFiles {
            Ok(Vec::new())
        } else {
            pinned_parents(root, &relative)
        };
        let checked = parents.and_then(|parents| {
            let pin = pin_directory(&directory)?;
            Ok((parents, pin, fs::read_dir(&directory)?))
        });
        let (_parents, _pin, read) = match checked {
            Ok(checked) => checked,
            Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
            Err(_) => {
                result.unreadable += 1;
                continue;
            }
        };
        for item in read {
            ensure_scanning(cancelled)?;
            let Ok(item) = item else {
                result.unreadable += 1;
                continue;
            };
            let Ok(metadata) = item.metadata() else {
                result.unreadable += 1;
                continue;
            };
            if metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0 {
                continue;
            }
            if source.category == Category::LargeFiles
                && excluded_from_large_scan(&metadata, &item.file_name())
            {
                continue;
            }
            let path = item.path();
            let relative = relative.join(item.file_name());
            if metadata.is_dir() {
                if source.category.recursive() {
                    directories.push(relative);
                }
                continue;
            }
            if !metadata.is_file()
                || !source.category.eligible(&path)
                || !old_enough(metadata.last_write_time(), cutoff)
            {
                continue;
            }
            let inspected =
                open_nofollow(&path, false, false).and_then(|file| identity(&file, &path));
            let identity = match inspected {
                Ok(Some(identity))
                    if old_enough(identity.modified, cutoff)
                        && (source.category != Category::LargeFiles
                            || identity.bytes >= LARGE_FILE_MIN) =>
                {
                    identity
                }
                Ok(_) => continue,
                Err(_) => {
                    result.unreadable += 1;
                    continue;
                }
            };
            // A packaged and a Roaming path can resolve to the same underlying file.
            let key = (
                identity.bytes,
                identity.file.VolumeSerialNumber,
                identity.file.FileId.Identifier,
            );
            if ranked.contains_key(&key) {
                continue;
            }
            if ranked.len() == MAX_FILES_PER_CATEGORY {
                result.truncated = true;
                if ranked
                    .first_key_value()
                    .is_some_and(|(smallest, _)| *smallest >= key)
                {
                    continue;
                }
                ranked.pop_first();
            }
            ranked.insert(
                key,
                Candidate {
                    scope,
                    path: relative,
                    identity,
                    category: source.category,
                },
            );
        }
    }
    Ok(())
}

fn remove_file(root: &Path, candidate: &Candidate, cutoff: SystemTime) -> io::Result<bool> {
    // Keep the parent directories open without delete sharing. Validate and delete using
    // the same file handle, so replacing a pathname after the check cannot change the target.
    let _parents = pinned_parents(root, &candidate.path)?;
    let path = root.join(&candidate.path);
    let file = open_nofollow(&path, false, true)?;
    if identity(&file, &path)?.as_ref() != Some(&candidate.identity)
        || !old_enough(candidate.identity.modified, cutoff)
    {
        return Ok(false);
    }
    let disposition = FILE_DISPOSITION_INFO { DeleteFile: true };
    unsafe {
        SetFileInformationByHandle(
            handle(&file),
            FileDispositionInfo,
            (&disposition as *const FILE_DISPOSITION_INFO).cast(),
            size_of::<FILE_DISPOSITION_INFO>() as u32,
        )
    }?;
    Ok(true)
}

fn remove_selected(
    plan: Plan,
    selected: &HashSet<usize>,
    mut blocked_reason: impl FnMut(Category) -> Option<&'static str>,
) -> RemovalResult {
    let mut result = RemovalResult {
        free_before: disk_space(plan.drive).map(|(_, free)| free),
        ..Default::default()
    };
    let pinned_roots: BTreeMap<_, _> = plan
        .roots
        .iter()
        .filter_map(|(scope, (path, expected))| {
            if !selected
                .iter()
                .any(|index| plan.files[*index].scope == *scope)
            {
                return None;
            }
            let pin = pin_directory(path).ok()?;
            (file_id(&pin).ok().as_ref() == Some(expected)).then_some((*scope, (path, pin)))
        })
        .collect();
    let now = SystemTime::now();
    for (index, file) in plan.files.into_iter().enumerate() {
        if !selected.contains(&index) {
            continue;
        }
        if let Some(reason) = blocked_reason(file.category) {
            result.skipped += 1;
            result.issues.push(RemovalIssue {
                path: file.display_path(),
                reason,
            });
            continue;
        }
        let outcome = pinned_roots
            .get(&file.scope)
            .map_or(Ok(false), |(path, _pin)| {
                remove_file(path, &file, now - file.category.min_age())
            });
        let reason = match outcome {
            Ok(true) => {
                result.removed += 1;
                result.removed_bytes += file.identity.bytes;
                continue;
            }
            Ok(false) => {
                result.skipped += 1;
                "文件或目录已变化"
            }
            Err(error)
                if matches!(
                    error.kind(),
                    io::ErrorKind::NotFound | io::ErrorKind::InvalidData
                ) =>
            {
                result.skipped += 1;
                "文件或目录已变化"
            }
            Err(error) if matches!(error.raw_os_error(), Some(32 | 33)) => {
                result.skipped += 1;
                "文件正在使用"
            }
            Err(error) if error.kind() == io::ErrorKind::PermissionDenied => {
                result.failed += 1;
                "权限不足"
            }
            Err(_) => {
                result.failed += 1;
                "Windows 无法删除此文件"
            }
        };
        result.issues.push(RemovalIssue {
            path: file.display_path(),
            reason,
        });
    }
    result.free_after = disk_space(plan.drive).map(|(_, free)| free);
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::FileTimes;

    fn scan_local(
        root: &Path,
        drive: u8,
        cancelled: &AtomicBool,
    ) -> io::Result<(Plan, ScanResult)> {
        scan_disk([(Scope::Local, root)], drive, cancelled)
    }

    fn temp_folder() -> (tempfile::TempDir, PathBuf, u8) {
        let fixture = tempfile::tempdir().unwrap();
        let root = fixture.path().join("Temp");
        fs::create_dir(&root).unwrap();
        let drive = drive_of(&fs::canonicalize(&root).unwrap()).unwrap();
        (fixture, root, drive)
    }

    fn old_file(path: &Path) {
        fs::write(path, b"temporary").unwrap();
        OpenOptions::new()
            .write(true)
            .open(path)
            .unwrap()
            .set_times(FileTimes::new().set_modified(
                SystemTime::now() - Category::Temporary.min_age() - Duration::from_secs(60),
            ))
            .unwrap();
    }

    #[test]
    fn large_scan_only_lists_large_archives_and_media_outside_protected_dirs() {
        let (fixture, root, drive) = temp_folder();
        let candidate = root.join("movie.MKV");
        let protected = fixture.path().join("Windows");
        fs::create_dir(&protected).unwrap();
        for path in [
            &candidate,
            &protected.join("hidden.zip"),
            &root.join("app.db"),
        ] {
            File::create(path).unwrap().set_len(LARGE_FILE_MIN).unwrap();
        }
        fs::write(root.join("small.zip"), b"tiny").unwrap();
        let (plan, scan) = scan_disk(
            [(Scope::Drive(drive), fixture.path())],
            drive,
            &AtomicBool::new(false),
        )
        .unwrap();
        assert_eq!(scan.files.len(), 1);
        assert!(scan.files[0].path.ends_with(r"Temp\movie.MKV"));
        assert!(candidate.exists());
        fs::write(&candidate, b"changed").unwrap();
        assert_eq!(
            remove_selected(plan, &HashSet::from([0]), |_| None).skipped,
            1
        );
        assert!(candidate.exists());
    }

    #[test]
    fn scan_filters_by_drive_age_extension_and_file_type() {
        let (fixture, root, drive) = temp_folder();
        let subdirectory = root.join("nested");
        fs::create_dir(&subdirectory).unwrap();
        old_file(&subdirectory.join("old.TMP"));
        old_file(&root.join("assistant.db"));
        old_file(&root.join("unfinished.png"));
        old_file(&fixture.path().join("outside.temp"));
        fs::write(root.join("recent.tmp"), b"new").unwrap();
        old_file(&root.join("linked.tmp"));
        fs::hard_link(root.join("linked.tmp"), fixture.path().join("other-name")).unwrap();
        let inactive = AtomicBool::new(false);
        let (_, empty) = scan_local(
            fixture.path(),
            if drive == b'C' { b'D' } else { b'C' },
            &inactive,
        )
        .unwrap();
        assert!(empty.files.is_empty());
        let (_, scan) = scan_local(fixture.path(), drive, &inactive).unwrap();
        assert_eq!(scan.files.len(), 1);
        assert_eq!(
            Path::new(&scan.files[0].path),
            Path::new("Temp").join("nested").join("old.TMP")
        );
        assert_eq!(
            fs::read(subdirectory.join("old.TMP")).unwrap(),
            b"temporary"
        );
    }

    #[test]
    fn removal_preserves_unselected_changed_replaced_and_open_files() {
        let (fixture, root, drive) = temp_folder();
        for name in [
            "remove.tmp",
            "unselected.tmp",
            "updated.tmp",
            "replaced.tmp",
            "open.tmp",
            "readonly.tmp",
        ] {
            old_file(&root.join(name));
        }
        let readonly_path = root.join("readonly.tmp");
        let mut permissions = fs::metadata(&readonly_path).unwrap().permissions();
        permissions.set_readonly(true);
        fs::set_permissions(&readonly_path, permissions.clone()).unwrap();
        let (plan, scan) = scan_local(fixture.path(), drive, &AtomicBool::new(false)).unwrap();
        assert_eq!(scan.files.len(), 6);
        let selected = scan
            .files
            .iter()
            .filter(|item| !Path::new(&item.path).ends_with("unselected.tmp"))
            .map(|item| item.id)
            .collect();
        fs::write(root.join("updated.tmp"), b"updated").unwrap();
        fs::rename(root.join("replaced.tmp"), root.join("old-replaced.tmp")).unwrap();
        old_file(&root.join("replaced.tmp"));
        let lock = OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(root.join("open.tmp"))
            .unwrap();
        let result = remove_selected(plan, &selected, |_| None);
        drop(lock);
        permissions.set_readonly(false);
        fs::set_permissions(&readonly_path, permissions).unwrap();
        assert_eq!((result.removed, result.skipped, result.failed), (1, 3, 1));
        assert!(!root.join("remove.tmp").exists());
        for name in [
            "unselected.tmp",
            "updated.tmp",
            "replaced.tmp",
            "open.tmp",
            "readonly.tmp",
            "old-replaced.tmp",
        ] {
            assert!(root.join(name).exists(), "{name}");
        }
    }

    #[test]
    fn replacing_a_parent_or_the_source_preserves_its_replacement() {
        for replace_root in [false, true] {
            let (fixture, root, drive) = temp_folder();
            let folder = root.join("nested");
            fs::create_dir(&folder).unwrap();
            old_file(&folder.join("file.tmp"));
            let (plan, _) = scan_local(fixture.path(), drive, &AtomicBool::new(false)).unwrap();
            fs::rename(
                if replace_root { &root } else { &folder },
                fixture.path().join("previous"),
            )
            .unwrap();
            fs::create_dir_all(&folder).unwrap();
            old_file(&folder.join("file.tmp"));
            let result = remove_selected(plan, &HashSet::from([0]), |_| None);
            assert_eq!(result.skipped, 1);
            assert!(folder.join("file.tmp").is_file());
        }
    }

    #[test]
    fn new_or_cancelled_requests_invalidate_old_plans_and_removal_is_single_use() {
        let (fixture, root, drive) = temp_folder();
        old_file(&root.join("file.tmp"));
        let mut state = CleanupState::default();
        let first = Uuid::new_v4();
        let second = Uuid::new_v4();
        let third = Uuid::new_v4();
        let first_token = state.begin(first).unwrap();
        let second_token = state.begin(second).unwrap();
        assert!(first_token.load(Ordering::Relaxed));
        assert!(scan_local(fixture.path(), drive, &first_token).is_err());
        state.cancel(second);
        assert!(second_token.load(Ordering::Relaxed));
        let token = state.begin(third).unwrap();
        state.scan.as_mut().unwrap().plan =
            Some(scan_local(fixture.path(), drive, &token).unwrap().0);
        assert!(state.take_plan(first, vec![0]).is_err());
        assert!(state.take_plan(third, vec![1]).is_err());
        assert!(state.take_plan(third, vec![0]).is_ok());
        assert!(state.take_plan(third, vec![0]).is_err());
        assert!(state.begin(first).is_err());
        assert!(root.join("file.tmp").is_file());
    }

    #[test]
    fn expanded_sources_keep_browser_data_out_and_respect_browser_activity() {
        let (fixture, _, drive) = temp_folder();
        let create = |relative: &str| {
            let file = fixture.path().join(relative);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(&file, b"cache fixture").unwrap();
            file
        };
        let chrome = create(r"Google\Chrome\User Data\Default\Cache\Cache_Data\data_0");
        let edge = create(r"Microsoft\Edge\User Data\Profile 2\Code Cache\js\entry");
        let shader = create(r"D3DSCache\folder\old.bin");
        old_file(&shader);
        let app_data = [
            create(r"Google\Chrome\User Data\Default\Network\Cookies"),
            create(r"Google\Chrome\User Data\Default\Service Worker\CacheStorage\offline"),
            create(r"Microsoft\Edge\User Data\Profile 2\Local Storage\state"),
            create(r"Microsoft\Edge\User Data\Not a profile\Cache\cached"),
            create(r"com.myassistant.desktop\assistant.db"),
        ];

        let (plan, scan) = scan_local(fixture.path(), drive, &AtomicBool::new(false)).unwrap();
        let categories: Vec<_> = scan.files.iter().map(|file| file.category).collect();
        assert_eq!(
            categories,
            [Category::Chrome, Category::Edge, Category::Graphics]
        );
        let selected = scan.files.iter().map(|file| file.id).collect();
        let result = remove_selected(plan, &selected, |category| {
            (category == Category::Chrome).then_some("browser running")
        });
        assert_eq!((result.removed, result.skipped, result.failed), (2, 1, 0));
        assert!(chrome.is_file());
        assert!(!edge.exists() && !shader.exists());
        assert!(app_data.iter().all(|file| file.is_file()));
    }

    #[test]
    fn ai_cache_and_old_logs_use_their_own_roots_and_preserve_session_data() {
        let (fixture, _, drive) = temp_folder();
        let local = fixture.path().join("Local");
        let roaming = fixture.path().join("Roaming");
        let home = fixture.path().join("Home");
        let create = |root: &Path, relative: &str, days: u64| {
            let file = root.join(relative);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(&file, b"fixture").unwrap();
            OpenOptions::new()
                .write(true)
                .open(&file)
                .unwrap()
                .set_times(
                    FileTimes::new()
                        .set_modified(SystemTime::now() - Duration::from_secs(days * 86_400)),
                )
                .unwrap();
            file
        };
        let store_cache = create(
            &local,
            r"Packages\OpenAI.Codex_2p2nqsd0c76g0\LocalCache\Roaming\Codex\Code Cache\js\entry",
            2,
        );
        let desktop_cache = create(&roaming, r"Codex\web\Codex\Default\GPUCache\data", 2);
        let codex_log = create(&home, r".codex\log\codex-tui.log", 8);
        let claude_cache = create(&home, r".claude\cache\changelog.md", 2);
        let claude_log = create(
            &home,
            r".claude\debug\78d783c7-dde7-40f2-9917-14c2c34b9b8b.1.txt",
            8,
        );
        let protected = [
            create(&home, r".codex\sessions\history.jsonl", 30),
            create(&home, r".codex\auth.json", 30),
            create(&home, r".codex\log\logs_2.sqlite", 30),
            create(&home, r".codex\log\nested\codex-tui.log", 30),
            create(&home, r".claude\projects\workspace\history.jsonl", 30),
            create(&home, r".claude\paste-cache\pasted.txt", 30),
            create(
                &home,
                r".claude\debug\78d783c7-dde7-40f2-9917-14c2c34b9b8b.txt",
                2,
            ),
            create(&home, r".claude\debug\unknown.txt", 30),
            create(&home, r".claude\cache\local-state.json", 30),
            create(&roaming, r"Codex\Local Storage\settings", 30),
        ];
        let locations = [
            (Scope::Local, local.as_path()),
            (Scope::Roaming, roaming.as_path()),
            (Scope::Home, home.as_path()),
            (Scope::Roaming, roaming.as_path()),
        ];
        let (plan, scan) = scan_disk(locations, drive, &AtomicBool::new(false)).unwrap();
        let categories: Vec<_> = scan.files.iter().map(|file| file.category).collect();
        assert_eq!(
            categories,
            [
                Category::CodexCache,
                Category::CodexCache,
                Category::CodexLogs,
                Category::ClaudeCodeCache,
                Category::ClaudeCodeLogs,
            ]
        );
        let selected = scan.files.iter().map(|file| file.id).collect();
        let result = remove_selected(plan, &selected, |category| {
            matches!(category, Category::CodexCache | Category::CodexLogs).then_some("Codex active")
        });
        assert_eq!((result.removed, result.skipped, result.failed), (2, 3, 0));
        assert!(store_cache.is_file() && desktop_cache.is_file() && codex_log.is_file());
        assert!(!claude_cache.exists() && !claude_log.exists());
        assert!(protected.iter().all(|file| file.is_file()));
    }
}
