use super::{pin_directory, pinned_parents};
use serde::Serialize;
use std::{
    ffi::OsStr,
    fs, io,
    mem::size_of,
    os::windows::io::{FromRawHandle, OwnedHandle},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
use uuid::Uuid;
use windows::{
    core::HRESULT,
    Win32::{
        Foundation::ERROR_NO_MORE_FILES,
        System::Diagnostics::ToolHelp::{
            CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
            TH32CS_SNAPPROCESS,
        },
    },
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) enum Category {
    Temporary,
    Chrome,
    Edge,
    Graphics,
    CodexCache,
    CodexLogs,
    ClaudeCodeCache,
    ClaudeCodeLogs,
    LargeFiles,
}

impl Category {
    pub(super) fn min_age(self) -> Duration {
        match self {
            Self::Temporary | Self::Graphics | Self::CodexCache | Self::ClaudeCodeCache => {
                Duration::from_secs(24 * 60 * 60)
            }
            Self::CodexLogs | Self::ClaudeCodeLogs => Duration::from_secs(7 * 24 * 60 * 60),
            Self::Chrome | Self::Edge | Self::LargeFiles => Duration::ZERO,
        }
    }

    pub(super) fn eligible(self, path: &Path) -> bool {
        match self {
            Self::LargeFiles => path.extension().and_then(OsStr::to_str).is_some_and(|ext| {
                matches!(
                    ext.to_ascii_lowercase().as_str(),
                    "zip"
                        | "7z"
                        | "rar"
                        | "tar"
                        | "gz"
                        | "xz"
                        | "bz2"
                        | "iso"
                        | "msi"
                        | "msix"
                        | "mp4"
                        | "mkv"
                        | "mov"
                        | "avi"
                        | "wmv"
                        | "webm"
                        | "m4v"
                        | "flv"
                        | "m2ts"
                )
            }),
            Self::Temporary => path.extension().and_then(OsStr::to_str).is_some_and(|ext| {
                ext.eq_ignore_ascii_case("tmp") || ext.eq_ignore_ascii_case("temp")
            }),
            Self::CodexLogs => path.file_name() == Some(OsStr::new("codex-tui.log")),
            Self::ClaudeCodeCache => path.file_name() == Some(OsStr::new("changelog.md")),
            Self::ClaudeCodeLogs => path
                .file_name()
                .and_then(OsStr::to_str)
                .is_some_and(is_claude_log),
            _ => true,
        }
    }

    pub(super) fn recursive(self) -> bool {
        !matches!(
            self,
            Self::CodexLogs | Self::ClaudeCodeLogs | Self::ClaudeCodeCache
        )
    }

    fn program(self) -> Option<Program> {
        match self {
            Self::Chrome => Some(Program::Chrome),
            Self::Edge => Some(Program::Edge),
            Self::CodexCache | Self::CodexLogs => Some(Program::Codex),
            Self::ClaudeCodeCache | Self::ClaudeCodeLogs => Some(Program::ClaudeCode),
            _ => None,
        }
    }
}

fn is_claude_log(name: &str) -> bool {
    let Some(stem) = name.strip_suffix(".txt") else {
        return false;
    };
    let uuid = stem.strip_suffix(".1").unwrap_or(stem);
    uuid.len() == 36 && Uuid::parse_str(uuid).is_ok()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Scope {
    Local,
    Roaming,
    Home,
    Drive(u8),
}

impl Scope {
    pub(super) fn path_prefix(self) -> String {
        match self {
            Self::Drive(letter) => format!("{}:\\", letter as char),
            Self::Local => "".into(),
            Self::Roaming => "%APPDATA%\\".into(),
            Self::Home => "%USERPROFILE%\\".into(),
        }
    }
}

pub(super) struct Source {
    pub(super) relative: PathBuf,
    pub(super) category: Category,
}

pub(super) fn discover(scope: Scope, root: &Path, unreadable: &mut usize) -> Vec<Source> {
    match scope {
        Scope::Drive(_) => vec![Source {
            relative: PathBuf::new(),
            category: Category::LargeFiles,
        }],
        Scope::Local => local_sources(root, unreadable),
        Scope::Roaming => codex_caches(Path::new("Codex")),
        Scope::Home => [
            (Category::CodexLogs, r".codex\log"),
            (Category::ClaudeCodeCache, r".claude\cache"),
            (Category::ClaudeCodeLogs, r".claude\debug"),
        ]
        .into_iter()
        .map(|(category, dir)| Source {
            relative: dir.into(),
            category,
        })
        .collect(),
    }
}

fn codex_caches(root: &Path) -> Vec<Source> {
    [
        root.to_owned(),
        root.join(r"web\Codex"),
        root.join(r"web\Codex\Default"),
    ]
    .into_iter()
    .flat_map(|profile| {
        [
            "Cache",
            "Code Cache",
            "GPUCache",
            "DawnGraphiteCache",
            "DawnWebGPUCache",
        ]
        .map(|cache| Source {
            relative: profile.join(cache),
            category: Category::CodexCache,
        })
    })
    .collect()
}

fn local_sources(root: &Path, unreadable: &mut usize) -> Vec<Source> {
    let mut sources = vec![
        Source {
            relative: "Temp".into(),
            category: Category::Temporary,
        },
        Source {
            relative: "D3DSCache".into(),
            category: Category::Graphics,
        },
    ];
    sources.extend(codex_caches(Path::new(
        r"Packages\OpenAI.Codex_2p2nqsd0c76g0\LocalCache\Roaming\Codex",
    )));
    for (category, browser_directory) in [
        (Category::Chrome, r"Google\Chrome\User Data"),
        (Category::Edge, r"Microsoft\Edge\User Data"),
    ] {
        let relative = Path::new(browser_directory);
        let directory = root.join(relative);
        let paths = pinned_parents(root, relative).and_then(|parents| {
            let pin = pin_directory(&directory)?;
            Ok((parents, pin, fs::read_dir(&directory)?))
        });
        let (_parents, _pin, profiles) = match paths {
            Ok(paths) => paths,
            Err(err) if err.kind() == io::ErrorKind::NotFound => continue,
            Err(_) => {
                *unreadable += 1;
                continue;
            }
        };
        for profile in profiles {
            let Ok(profile) = profile else {
                *unreadable += 1;
                continue;
            };
            let name = profile.file_name();
            if !name.to_str().is_some_and(is_profile_name) {
                continue;
            }
            match profile.file_type() {
                Ok(kind) if !kind.is_dir() || kind.is_symlink() => continue,
                Err(_) => {
                    *unreadable += 1;
                    continue;
                }
                _ => {}
            }
            for cache in ["Cache", "Code Cache", "GPUCache"] {
                sources.push(Source {
                    relative: relative.join(&name).join(cache),
                    category,
                });
            }
        }
    }
    sources
}

fn is_profile_name(name: &str) -> bool {
    name == "Default"
        || name
            .strip_prefix("Profile ")
            .is_some_and(|id| !id.is_empty() && id.bytes().all(|byte| byte.is_ascii_digit()))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Program {
    Chrome,
    Edge,
    Codex,
    ClaudeCode,
}

impl Program {
    fn executables(self) -> &'static [&'static str] {
        match self {
            Self::Chrome => &["chrome.exe"],
            Self::Edge => &["msedge.exe"],
            Self::Codex => &[
                "codex.exe",
                "codex-x86_64-pc-windows-msvc.exe",
                "codex-aarch64-pc-windows-msvc.exe",
            ],
            Self::ClaudeCode => &["claude.exe", "claude-code.exe"],
        }
    }
}

#[derive(Default)]
pub(super) struct ProgramActivity {
    snapshot: Option<(Instant, Option<Vec<Program>>)>,
}

impl ProgramActivity {
    pub(super) fn block_reason(&mut self, category: Category) -> Option<&'static str> {
        let program = category.program()?;
        if self
            .snapshot
            .as_ref()
            .is_none_or(|(time, _)| time.elapsed() >= Duration::from_millis(500))
        {
            self.snapshot = Some((Instant::now(), running_programs().ok()));
        }
        match self
            .snapshot
            .as_ref()
            .and_then(|(_, active)| active.as_ref())
        {
            Some(active) if active.contains(&program) => match program {
                Program::Chrome | Program::Edge => Some("浏览器仍在运行，请完全退出后重试"),
                Program::Codex => Some("Codex 仍在运行，请完全退出后重试"),
                Program::ClaudeCode => Some("Claude Code 仍在运行，请完全退出后重试"),
            },
            None => Some("无法确认对应程序已退出"),
            _ => None,
        }
    }
}

fn running_programs() -> windows::core::Result<Vec<Program>> {
    let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0)? };
    let _snapshot_owner = unsafe { OwnedHandle::from_raw_handle(snapshot.0) };
    let mut running = Vec::new();
    let mut process = PROCESSENTRY32W {
        dwSize: size_of::<PROCESSENTRY32W>() as u32,
        ..Default::default()
    };
    unsafe { Process32FirstW(snapshot, &mut process)? };
    loop {
        let end = process
            .szExeFile
            .iter()
            .position(|value| *value == 0)
            .unwrap_or(process.szExeFile.len());
        let name = String::from_utf16_lossy(&process.szExeFile[..end]);
        for program in [
            Program::Chrome,
            Program::Edge,
            Program::Codex,
            Program::ClaudeCode,
        ] {
            if program
                .executables()
                .iter()
                .any(|exe| name.eq_ignore_ascii_case(exe))
                && !running.contains(&program)
            {
                running.push(program);
            }
        }
        match unsafe { Process32NextW(snapshot, &mut process) } {
            Ok(()) => {}
            Err(error) if error.code() == HRESULT::from_win32(ERROR_NO_MORE_FILES.0) => {
                return Ok(running)
            }
            Err(error) => return Err(error),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_programs_using_the_windows_process_snapshot() {
        assert!(running_programs().is_ok());
    }

    #[test]
    fn only_accepts_claude_debug_logs_with_documented_names() {
        assert!(is_claude_log("78d783c7-dde7-40f2-9917-14c2c34b9b8b.txt"));
        assert!(is_claude_log("78d783c7-dde7-40f2-9917-14c2c34b9b8b.1.txt"));
        assert!(!is_claude_log("session.txt"));
        assert!(!is_claude_log("{78d783c7-dde7-40f2-9917-14c2c34b9b8b}.txt"));
        assert!(!is_claude_log("78d783c7-dde7-40f2-9917-14c2c34b9b8b.jsonl"));
    }
}
