use super::{Operation, apply, check_cancel, check_parent, ordinary, stage};
use anyhow::{Context, Result, ensure};
use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
    sync::atomic::AtomicBool,
    time::SystemTime,
};

#[derive(PartialEq, Debug)]
pub struct Version {
    pub folder: bool,
    pub bytes: u64,
    pub modified: Option<SystemTime>,
    created: Option<SystemTime>,
}
impl Version {
    fn read(path: &Path) -> Result<Self> {
        ordinary(path)?;
        let meta = path.symlink_metadata()?;
        Ok(Self {
            folder: meta.is_dir(),
            bytes: meta.len(),
            modified: meta.modified().ok(),
            created: meta.created().ok(),
        })
    }
}
#[derive(PartialEq, Debug)]
pub struct Entry {
    pub from: PathBuf,
    pub to: PathBuf,
    pub incoming: Version,
    pub existing: Option<Version>,
}
impl Entry {
    pub fn replaceable(&self) -> bool {
        !self.incoming.folder && self.existing.as_ref().is_some_and(|v| !v.folder)
    }
}
#[derive(PartialEq, Debug)]
pub struct Plan {
    roots: Vec<PathBuf>,
    directory: PathBuf,
    pub merges: Vec<(PathBuf, PathBuf)>,
    pub entries: Vec<Entry>,
}
pub fn inspect(roots: Vec<PathBuf>, directory: PathBuf) -> Result<Plan> {
    ordinary(&directory)?;
    let mut stack = Vec::new();
    for root in roots.iter().rev() {
        ordinary(root)?;
        let target = directory.join(root.file_name().context("不能粘贴根目录")?);
        if root.is_dir() {
            check_parent(root, &directory)?;
            if target.is_dir() {
                check_parent(&target, root)?;
            }
        }
        stack.push((root.clone(), target));
    }
    let mut plan = Plan {
        roots,
        directory,
        merges: vec![],
        entries: vec![],
    };
    while let Some((from, to)) = stack.pop() {
        let incoming = Version::read(&from)?;
        let existing = if to.try_exists()? {
            Some(Version::read(&to)?)
        } else {
            None
        };
        if incoming.folder && existing.as_ref().is_some_and(|v| v.folder) {
            let mut children = from.read_dir()?.collect::<std::io::Result<Vec<_>>>()?;
            children.sort_by_key(|e| e.file_name());
            for child in children.into_iter().rev() {
                stack.push((child.path(), to.join(child.file_name())));
            }
            plan.merges.push((from, to));
        } else {
            ensure!(
                !to.try_exists()? || from.canonicalize()? != to.canonicalize()?,
                "不能替换来源文件本身"
            );
            plan.entries.push(Entry {
                from,
                to,
                incoming,
                existing,
            });
        }
    }
    Ok(plan)
}

fn alternate(path: &Path, folder: bool, reserved: &mut BTreeSet<String>) -> Result<PathBuf> {
    let name = path.file_name().context("无效文件名")?;
    let (base, ext) = if folder {
        (name, String::new())
    } else {
        (
            path.file_stem().unwrap_or(name),
            path.extension()
                .map(|s| format!(".{}", s.to_string_lossy()))
                .unwrap_or_default(),
        )
    };
    let base = base.to_string_lossy();
    for n in 2u64.. {
        let candidate = path.with_file_name(format!("{base} ({n}){ext}"));
        if !candidate.try_exists()? && reserved.insert(candidate.to_string_lossy().to_lowercase()) {
            return Ok(candidate);
        }
    }
    unreachable!()
}

impl Plan {
    pub fn commit(
        self,
        cut: bool,
        skip: &BTreeSet<PathBuf>,
        replace: &BTreeSet<PathBuf>,
        cancel: &AtomicBool,
    ) -> Result<usize> {
        check_cancel(cancel)?;
        let fresh = inspect(self.roots.clone(), self.directory.clone())?;
        ensure!(fresh == self, "来源或目标已变化，请重新预览");
        let mut reserved = self
            .entries
            .iter()
            .map(|e| e.to.to_string_lossy().to_lowercase())
            .collect();
        let mut jobs = vec![];
        let tmp = tempfile::Builder::new()
            .prefix(".assistant-paste-")
            .tempdir_in(&self.directory)?;
        for (i, e) in self.entries.iter().enumerate() {
            check_cancel(cancel)?;
            if skip.contains(&e.from) {
                continue;
            }
            let overwrite = replace.contains(&e.from);
            ensure!(!overwrite || e.replaceable(), "仅同名普通文件可以替换");
            let target = if e.existing.is_some() && !overwrite {
                alternate(&e.to, e.incoming.folder, &mut reserved)?
            } else {
                e.to.clone()
            };
            let source = if cut {
                e.from.clone()
            } else {
                let staged = tmp.path().join(format!("new-{i}"));
                stage(&e.from, &staged, cancel)?;
                staged
            };
            jobs.push((e, source, target, overwrite));
        }
        // Keep originals until the whole batch commits. Every rename refuses to overwrite.
        let mut undo: Vec<(PathBuf, PathBuf)> = vec![];
        let result = (|| -> Result<()> {
            for (i, (e, source, target, overwrite)) in jobs.iter().enumerate() {
                check_cancel(cancel)?;
                for ancestor in target.parent().context("目标目录无效")?.ancestors() {
                    ordinary(ancestor)?;
                    if ancestor == self.directory {
                        break;
                    }
                }
                ensure!(
                    Version::read(&e.from)? == e.incoming,
                    "来源已变化，请重新预览"
                );
                if *overwrite {
                    let backup = tmp.path().join(format!("old-{i}"));
                    ensure!(
                        Some(Version::read(target)?) == e.existing,
                        "目标已变化，请重新预览"
                    );
                    apply(Operation::Move, target, &backup)?;
                    undo.push((backup.clone(), target.clone()));
                    ensure!(
                        Some(Version::read(&backup)?) == e.existing,
                        "目标已变化，请重新预览"
                    );
                }
                apply(Operation::Move, source, target)?;
                undo.push((target.clone(), source.clone()));
            }
            Ok(())
        })();
        if let Err(error) = result {
            let mut failed = vec![];
            for (a, b) in undo.into_iter().rev() {
                if apply(Operation::Move, &a, &b).is_err() {
                    failed.push(a.display().to_string());
                }
            }
            if !failed.is_empty() {
                let kept = tmp.keep();
                anyhow::bail!(
                    "{error} · 部分回滚失败，请检查 {} 和 {}",
                    failed.join("、"),
                    kept.display()
                );
            }
            return Err(error);
        }
        if cut {
            for (from, _) in self.merges.iter().rev() {
                // Never remove skipped or newly arrived children.
                let _ = std::fs::remove_dir(from);
            }
        }
        Ok(jobs.len())
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use std::fs;
    #[test]
    fn rollback_when_second_destination_is_locked() -> Result<()> {
        use std::os::windows::fs::OpenOptionsExt;
        let root = tempfile::tempdir()?;
        let dest = root.path().join("destination");
        fs::create_dir(&dest)?;
        let files = vec![root.path().join("first"), root.path().join("second")];
        for path in &files {
            fs::write(path, "incoming")?;
            fs::write(dest.join(path.file_name().unwrap()), "original")?;
        }
        let plan = inspect(files.clone(), dest.clone())?;
        let _locked = fs::OpenOptions::new()
            .read(true)
            .share_mode(1)
            .open(dest.join("second"))?;
        assert!(
            plan.commit(
                true,
                &BTreeSet::new(),
                &files.iter().cloned().collect(),
                &AtomicBool::new(false)
            )
            .is_err()
        );
        for path in &files {
            assert_eq!(fs::read_to_string(path)?, "incoming");
            assert_eq!(
                fs::read_to_string(dest.join(path.file_name().unwrap()))?,
                "original"
            );
        }
        assert_eq!(dest.read_dir()?.count(), 2);
        Ok(())
    }
    #[test]
    fn nested_merge_choices_and_changed_target() -> Result<()> {
        let root = tempfile::tempdir()?;
        let src = root.path().join("src/sub");
        let dst = root.path().join("dst/sub");
        fs::create_dir_all(src.join("inner"))?;
        fs::create_dir_all(dst.join("inner"))?;
        for name in ["inner/a", "b", "c"] {
            fs::write(src.join(name), "new")?;
            fs::write(dst.join(name), "old")?;
        }
        fs::write(dst.join("unrelated"), "keep")?;
        let review = || inspect(vec![src.clone()], dst.parent().unwrap().into());
        let skip = BTreeSet::from([src.join("b")]);
        let replace = BTreeSet::from([src.join("inner/a")]);
        let plan = review()?;
        assert_eq!(plan.merges.len(), 2);
        fs::write(dst.join("inner/a"), "changed")?;
        assert!(
            plan.commit(false, &skip, &replace, &AtomicBool::new(false))
                .is_err()
        );
        assert_eq!(fs::read_to_string(dst.join("inner/a"))?, "changed");
        assert!(
            review()?
                .commit(false, &skip, &replace, &AtomicBool::new(true))
                .is_err()
        );
        assert_eq!(
            review()?.commit(false, &skip, &replace, &AtomicBool::new(false))?,
            2
        );
        for (name, text) in [
            ("inner/a", "new"),
            ("b", "old"),
            ("c", "old"),
            ("c (2)", "new"),
            ("unrelated", "keep"),
        ] {
            assert_eq!(fs::read_to_string(dst.join(name))?, text);
        }
        assert!(src.join("inner/a").exists());
        review()?.commit(true, &skip, &replace, &AtomicBool::new(false))?;
        assert!(src.join("b").exists());
        assert!(!src.join("inner").exists());
        Ok(())
    }
}
