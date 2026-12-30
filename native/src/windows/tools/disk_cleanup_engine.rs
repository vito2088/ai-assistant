// Shared Windows scan and revalidation logic. Each host supplies its own remove_file.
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

fn open_recycle_bin() -> windows::core::Result<()> {
    unsafe {
        let folder = SHGetKnownFolderIDList(&FOLDERID_RecycleBinFolder, 0, None)?;
        let result = SHOpenFolderAndSelectItems(folder, None, 0);
        CoTaskMemFree(Some(folder.cast()));
        result
    }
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
