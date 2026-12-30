//! An external editor works on an independent UI-only snapshot, never the database.
use super::*;
use crate::services::transfer::ordinary;
use std::{fs, path::PathBuf};

#[derive(Clone)]
pub(super) struct Copy {
    path: PathBuf,
    expected: String,
}

fn folder(temporary: bool) -> Result<PathBuf> {
    let dir = if temporary {
        std::env::temp_dir().join(format!("assistant-ui-{}", std::process::id()))
    } else {
        dirs::data_local_dir()
            .context("无法定位应用数据目录")?
            .join("com.myassistant.native")
            .join("preferences")
    };
    ensure!(dir.is_absolute(), "偏好目录不可用");
    fs::create_dir_all(&dir).context("无法创建偏好目录")?;
    ordinary(&dir)?;
    ensure!(dir.is_dir(), "偏好目录不可用");
    Ok(dir)
}

#[cfg(windows)]
fn launch(folder: bool, path: &Path) -> Result<()> {
    use std::os::windows::ffi::OsStringExt;
    use windows::Win32::System::SystemInformation::GetWindowsDirectoryW;
    let mut buffer = [0u16; 260];
    let len = unsafe { GetWindowsDirectoryW(Some(&mut buffer)) } as usize;
    ensure!(len > 0 && len < buffer.len(), "无法定位 Windows 目录");
    let windows = PathBuf::from(std::ffi::OsString::from_wide(&buffer[..len]));
    let program = if folder {
        "explorer.exe"
    } else {
        "System32\\notepad.exe"
    };
    std::process::Command::new(windows.join(program))
        .arg(path)
        .spawn()
        .context("无法打开偏好副本或目录")?;
    Ok(())
}

#[cfg(not(windows))]
fn launch(_: bool, _: &Path) -> Result<()> {
    anyhow::bail!("仅 Windows 支持外部编辑")
}

impl Copy {
    fn create(dir: &Path, current: &str) -> Result<Self> {
        let expected = validate(current)?;
        let mut file = tempfile::Builder::new()
            .prefix("assistant-ui-")
            .suffix(".json")
            .tempfile_in(dir)?;
        file.write_all(expected.as_bytes())?;
        file.as_file().sync_all()?;
        let (_, path) = file.keep().context("无法保存独立偏好副本")?;
        Ok(Self { path, expected })
    }

    pub(super) fn name(&self) -> &str {
        self.path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or_default()
    }

    // Text editors may replace a file on save. Check the new file on every open.
    fn open(&self) -> Result<fs::File> {
        ordinary(self.path.parent().context("无法定位偏好目录")?)?;
        ordinary(&self.path).context("偏好副本不存在或已被替换")?;
        let mut options = fs::OpenOptions::new();
        options.read(true);
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            use windows::Win32::Storage::FileSystem::FILE_FLAG_OPEN_REPARSE_POINT;
            options.custom_flags(FILE_FLAG_OPEN_REPARSE_POINT.0);
        }
        let file = options.open(&self.path).context("无法打开偏好副本")?;
        ensure!(file.metadata()?.is_file(), "需要普通 JSON 文件");
        #[cfg(windows)]
        {
            use std::os::windows::io::AsRawHandle;
            use windows::Win32::{
                Foundation::HANDLE,
                Storage::FileSystem::{
                    BY_HANDLE_FILE_INFORMATION, FILE_ATTRIBUTE_REPARSE_POINT,
                    GetFileInformationByHandle,
                },
            };
            let mut info = BY_HANDLE_FILE_INFORMATION::default();
            unsafe { GetFileInformationByHandle(HANDLE(file.as_raw_handle()), &mut info) }?;
            ensure!(
                info.nNumberOfLinks == 1
                    && info.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT.0 == 0,
                "请使用无链接的普通副本"
            );
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            ensure!(file.metadata()?.nlink() == 1, "请使用无链接的普通副本");
        }
        Ok(file)
    }

    fn load(&self, current: &str) -> Result<String> {
        ensure!(
            self.expected == current,
            "界面偏好已改变。请结束外部编辑后重新导入副本或创建新副本。"
        );
        read_json(self.open()?)
    }
}

enum Outcome {
    Folder,
    Opened(Copy),
    Preview(String),
    Save(String),
}

impl Workspace {
    pub(super) fn external_preferences(
        &mut self,
        label: &str,
        current: String,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<()> {
        let temporary = self.store.is_temporary();
        let copy = self.preferences.external.clone();
        let save = label == "校验并保存";
        let reload = label == "重新加载";
        let reveal = label == "打开文件夹";
        ensure!(!save && !reload || copy.is_some(), "请先打开外部副本");
        self.preferences.busy = true;
        cx.spawn_in(w, async move |weak, cx| {
            let outcome: Result<Outcome> = cx
                .background_executor()
                .spawn(async move {
                    if reveal {
                        launch(true, &folder(temporary)?)?;
                        return Ok(Outcome::Folder);
                    }
                    if save || reload {
                        let content = copy.context("请先打开外部副本")?.load(&current)?;
                        return Ok(if save {
                            Outcome::Save(content)
                        } else {
                            Outcome::Preview(content)
                        });
                    }
                    let copy = match copy {
                        Some(copy) => copy,
                        None => Copy::create(&folder(temporary)?, &current)?,
                    };
                    copy.open()?;
                    launch(false, &copy.path)?;
                    Ok(Outcome::Opened(copy))
                })
                .await;
            let _ = weak.update_in(cx, |this, w, cx| {
                this.preferences.busy = false;
                if let Err(err) = outcome.and_then(|outcome| this.finish_external(outcome, w, cx)) {
                    this.preferences.issue = Some(err.to_string());
                }
                cx.notify();
            });
        })
        .detach();
        Ok(())
    }

    fn finish_external(
        &mut self,
        outcome: Outcome,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<()> {
        match outcome {
            Outcome::Folder => {}
            Outcome::Opened(copy) => self.preferences.external = Some(copy),
            Outcome::Preview(content) => {
                let copy = self
                    .preferences
                    .external
                    .as_ref()
                    .context("请重新打开外部副本")?;
                ensure!(
                    copy.expected == Snapshot::current(self, cx).json()?,
                    "当前偏好已改变，请重新检查副本"
                );
                self.preferences.expected = Some(copy.expected.clone());
                self.preferences.external_preview = Some(content.clone());
                self.preferences.fill(content, w, cx);
                self.preferences.message =
                    Some("已载入外部副本。请核对预览，校验并保存后生效。".into());
            }
            Outcome::Save(content) => {
                ensure!(
                    self.preferences.external_preview.as_ref() == Some(&content),
                    "预览后外部副本已变更，请关闭预览并重新加载"
                );
                let expected = self.preferences.expected.clone().context("请先重新加载")?;
                let raw = self.preferences.input.read(cx).value().to_string();
                self.save_settings_document(&raw, &expected, cx)?;
                self.preferences.expected = None;
                self.preferences.external = None;
                self.preferences.external_preview = None;
                self.preferences.message = Some("已保存预览中的界面偏好，外部副本已保留。".into());
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{Copy, Snapshot, Store, Workspace, fs};
    use anyhow::Result;
    use gpui_kit::{AppContext, TestAppContext, base::Root, px, size};

    #[test]
    fn copies_are_independent_and_refuse_invalid_or_stale_content() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let current = Snapshot::default().json()?;
        let copy = Copy::create(dir.path(), &current)?;
        let next = current.replace("zh-CN", "es");
        fs::write(&copy.path, &next)?;
        let other = Copy::create(dir.path(), &current)?;
        assert_ne!(copy.path, other.path);
        assert_eq!(copy.load(&current)?, next);
        assert_eq!(other.load(&current)?, current);
        assert!(copy.load(&next).is_err());
        assert!(Copy::create(dir.path(), "{}").is_err());
        for bad in [b"{}".to_vec(), vec![0xff], vec![b' '; super::LIMIT + 1]] {
            fs::write(&copy.path, &bad)?;
            assert!(copy.load(&current).is_err());
            assert_eq!(fs::read(&copy.path)?, bad);
        }
        fs::remove_file(&copy.path)?;
        assert!(copy.load(&current).is_err());
        fs::hard_link(&other.path, &copy.path)?;
        assert!(copy.load(&current).is_err());
        Ok(())
    }

    #[gpui_kit::test]
    fn external_preview_requires_explicit_save_and_checks_for_changes(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        let dir = tempfile::tempdir().unwrap();
        let mut workspace = None;
        let handle = cx.open_window(size(px(820.), px(640.)), |w, cx| {
            let view = cx.new(|cx| Workspace::new(Store::temporary().unwrap(), w, cx));
            workspace = Some(view.clone());
            Root::new(view, w, cx)
        });
        let view = workspace.unwrap();
        let (current, path) = cx.update(|cx| {
            view.update(cx, |this, cx| {
                let current = Snapshot::current(this, cx).json().unwrap();
                let copy = Copy::create(dir.path(), &current).unwrap();
                let path = copy.path.clone();
                this.preferences.external = Some(copy);
                (current, path)
            })
        });
        let mut next = Snapshot::parse(&current).unwrap();
        next.terminal_light = !next.terminal_light;
        let changed = next.json().unwrap();
        let act = |cx: &mut TestAppContext, label: &str| {
            cx.update_window(handle.into(), |_, w, cx| {
                view.update(cx, |this, cx| this.preference_action(label, w, cx).unwrap());
            })
            .unwrap();
            cx.run_until_parked();
            cx.update(|cx| view.read(cx).settings_document(cx).unwrap())
        };
        fs::write(&path, &changed).unwrap();
        let preview = act(cx, "重新加载");
        assert_eq!(preview["content"], current);
        assert_eq!(preview["external_preview"], true);
        assert!(!preview.to_string().contains("assistant-ui-"));
        fs::write(&path, &current).unwrap();
        assert_eq!(act(cx, "校验并保存")["content"], current);
        cx.update(|cx| assert!(view.read(cx).preferences.issue.is_some()));
        act(cx, "关闭");
        assert_eq!(act(cx, "放弃修改")["external_preview"], false);
        fs::write(&path, &changed).unwrap();
        act(cx, "重新加载");
        let saved = act(cx, "校验并保存");
        assert_eq!(saved["content"], changed);
        assert_eq!(saved["external_copy"], false);
        assert_eq!(fs::read_to_string(&path).unwrap(), changed);
    }
}
