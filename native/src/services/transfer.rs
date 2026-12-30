pub mod archive;
pub mod merge;
pub mod picker;
pub mod rename;
use anyhow::{Context, Result, ensure};
use std::path::Path;

#[derive(Clone, Copy, PartialEq)]
pub enum Operation {
    Copy,
    Move,
    NewFolder,
}

pub fn apply(op: Operation, source: &Path, target: &Path) -> Result<()> {
    ensure!(
        target.is_absolute() && target.file_name().is_some(),
        "目标路径无效"
    );
    ensure!(!target.try_exists()?, "目标已存在，请选择其他名称");
    if op == Operation::NewFolder {
        std::fs::create_dir(target)?;
        return Ok(());
    }
    ordinary(source)?;
    if source.is_dir() {
        ensure!(op == Operation::Move, "请从批量复制入口复制目录");
        check_parent(source, target.parent().context("缺少目标目录")?)?;
    }
    if op == Operation::Copy {
        let mut file = std::fs::File::open(source)?;
        let mut temp = tempfile::NamedTempFile::new_in(target.parent().context("没有目标目录")?)?;
        std::io::copy(&mut file, &mut temp)?;
        temp.as_file().sync_all()?;
        temp.persist_noclobber(target)?;
        return Ok(());
    }
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::Storage::FileSystem::MoveFileW;
        let wide = |p: &Path| p.as_os_str().encode_wide().chain([0]).collect::<Vec<_>>();
        let from = wide(source);
        let to = wide(target);
        // MoveFileW fails if the destination appeared after the existence check.
        if unsafe { MoveFileW(from.as_ptr(), to.as_ptr()) } == 0 {
            return Err(std::io::Error::last_os_error().into());
        }
        Ok(())
    }
    #[cfg(not(windows))]
    anyhow::bail!("本平台暂不支持移动")
}

#[test]
fn avoids_overwrite() -> Result<()> {
    let root = tempfile::tempdir()?;
    let source = root.path().join("原文.txt");
    let folder = root.path().join("测试");
    let target = folder.join("副本.txt");
    std::fs::write(&source, "original")?;
    apply(Operation::NewFolder, root.path(), &folder)?;
    apply(Operation::Copy, &source, &target)?;
    std::fs::write(&source, "new")?;
    for op in [Operation::Copy, Operation::Move, Operation::NewFolder] {
        assert!(apply(op, &source, &target).is_err());
    }
    assert_eq!(std::fs::read_to_string(&target)?, "original");
    #[cfg(windows)]
    {
        let moved = folder.join("新文件.txt");
        apply(Operation::Move, &source, &moved)?;
        assert!(!source.exists());
        assert_eq!(std::fs::read_to_string(moved)?, "new");
    }
    Ok(())
}

use std::{
    io::{Read, Write},
    path::PathBuf,
    sync::atomic::{AtomicBool, Ordering},
};
pub fn ordinary(path: &Path) -> Result<()> {
    let meta = path.symlink_metadata()?;
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        ensure!(meta.file_attributes() & 0x400 == 0, "不处理重解析点");
    }
    ensure!(meta.is_file() || meta.is_dir(), "仅支持普通文件或目录");
    Ok(())
}
fn check_parent(source: &Path, dir: &Path) -> Result<()> {
    let root = source.canonicalize()?;
    for parent in dir.canonicalize()?.ancestors() {
        if parent == root
            || cfg!(windows)
                && parent.to_string_lossy().to_lowercase() == root.to_string_lossy().to_lowercase()
        {
            anyhow::bail!("不能将目录复制或移动到自身内部")
        }
    }
    Ok(())
}
#[derive(Debug)]
pub struct Cancelled;
impl std::fmt::Display for Cancelled {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("已取消批量操作")
    }
}
impl std::error::Error for Cancelled {}
fn check_cancel(cancel: &AtomicBool) -> Result<()> {
    ensure!(!cancel.load(Ordering::Relaxed), Cancelled);
    Ok(())
}
fn stage(source: &Path, dest: &Path, cancel: &AtomicBool) -> Result<()> {
    let mut stack = vec![(source.to_owned(), dest.to_owned())];
    let mut buf = vec![0u8; 256 * 1024];
    while let Some((src, to)) = stack.pop() {
        check_cancel(cancel)?;
        ordinary(&src)?;
        if src.is_dir() {
            std::fs::create_dir(&to)?;
            for child in src.read_dir()? {
                check_cancel(cancel)?;
                let child = child?;
                stack.push((child.path(), to.join(child.file_name())));
            }
        } else {
            let mut input = std::fs::File::open(&src)?;
            let mut output = std::fs::File::create_new(&to)?;
            loop {
                check_cancel(cancel)?;
                let n = input.read(&mut buf)?;
                if n == 0 {
                    break;
                }
                output.write_all(&buf[..n])?;
            }
            output.sync_all()?;
        }
    }
    Ok(())
}
pub fn batch(op: Operation, sources: &[PathBuf], dir: &Path, cancel: &AtomicBool) -> Result<()> {
    ensure!(dir.is_dir() && op != Operation::NewFolder, "无效的批量操作");
    let mut plan = vec![];
    for src in sources {
        check_cancel(cancel)?;
        ordinary(src)?;
        if src.is_dir() {
            check_parent(src, dir)?
        }
        let name = src.file_name().context("不能操作根目录")?;
        let target = dir.join(name);
        ensure!(
            !target.try_exists()?,
            "目标已存在 · {}",
            name.to_string_lossy()
        );
        plan.push((src.to_owned(), target));
    }
    execute(op, plan, dir, cancel)
}

#[derive(Clone, Copy, PartialEq)]
pub enum Conflict {
    Skip,
    KeepBoth,
}

pub fn paste(
    op: Operation,
    sources: &[PathBuf],
    dir: &Path,
    policy: Conflict,
    cancel: &AtomicBool,
) -> Result<usize> {
    use std::collections::HashSet;
    ensure!(dir.is_dir() && op != Operation::NewFolder, "粘贴目录无效");
    let mut occupied = std::fs::read_dir(dir)?
        .map(|row| row.map(|e| e.file_name().to_string_lossy().to_lowercase()))
        .collect::<std::io::Result<HashSet<_>>>()?;
    let mut plan = vec![];
    let mut reserved = HashSet::new();
    for path in sources {
        let name = path
            .file_name()
            .context("不能操作根目录")?
            .to_string_lossy()
            .to_lowercase();
        ensure!(reserved.insert(name), "来源名称重复");
    }
    for path in sources {
        check_cancel(cancel)?;
        ordinary(path)?;
        if path.is_dir() {
            check_parent(path, dir)?;
        }
        let name = path.file_name().context("无效名称")?;
        let mut target = dir.join(name);
        if op == Operation::Move
            && path
                .parent()
                .is_some_and(|p| p.as_os_str().eq_ignore_ascii_case(dir.as_os_str()))
        {
            continue;
        }
        if occupied.contains(&name.to_string_lossy().to_lowercase()) {
            if policy == Conflict::Skip {
                continue;
            }
            let (base, ext) = if path.is_dir() {
                (name.to_string_lossy(), String::new())
            } else {
                (
                    path.file_stem().unwrap_or(name).to_string_lossy(),
                    path.extension()
                        .map(|s| format!(".{}", s.to_string_lossy()))
                        .unwrap_or_default(),
                )
            };
            for i in 2u64.. {
                let candidate = format!("{base} ({i}){ext}");
                let key = candidate.to_lowercase();
                if !occupied.contains(&key) && !reserved.contains(&key) {
                    target = dir.join(candidate);
                    break;
                }
            }
        }
        occupied.insert(target.file_name().unwrap().to_string_lossy().to_lowercase());
        plan.push((path.clone(), target));
    }
    let count = plan.len();
    if count > 0 {
        execute(op, plan, dir, cancel)?;
    }
    Ok(count)
}
fn execute(
    op: Operation,
    mut plan: Vec<(PathBuf, PathBuf)>,
    dir: &Path,
    cancel: &AtomicBool,
) -> Result<()> {
    // Prepare all copies before publishing any of them. A failed copy never modifies a source.
    let staging = if op == Operation::Copy {
        Some(tempfile::tempdir_in(dir)?)
    } else {
        None
    };
    if let Some(tmp) = &staging {
        for (i, (src, _)) in plan.iter_mut().enumerate() {
            let out = tmp.path().join(i.to_string());
            stage(src, &out, cancel)?;
            *src = out;
        }
    }
    for (i, (src, target)) in plan.iter().enumerate() {
        if let Err(e) = check_cancel(cancel).and_then(|_| apply(Operation::Move, src, target)) {
            let mut errors = vec![];
            for (from, to) in plan[..i].iter().rev() {
                if apply(Operation::Move, to, from).is_err() {
                    errors.push(to.display().to_string())
                }
            }
            ensure!(
                errors.is_empty(),
                "{e} · 无法回滚，请核对 {}",
                errors.join("、")
            );
            return Err(e);
        }
    }
    Ok(())
}
#[cfg(windows)]
#[test]
fn trees_cancel_and_rollback() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let folder = temp.path().join("from");
    let file = folder.join("sub/test");
    std::fs::create_dir_all(file.parent().unwrap())?;
    std::fs::write(&file, b"sample")?;
    let dest = temp.path().join("dest");
    std::fs::create_dir(&dest)?;
    let cancel = AtomicBool::new(true);
    let selected = std::slice::from_ref(&folder);
    assert!(batch(Operation::Copy, selected, &dest, &cancel).is_err());
    cancel.store(false, Ordering::Relaxed);
    assert!(batch(Operation::Copy, selected, &folder, &cancel).is_err());
    batch(Operation::Copy, selected, &dest, &cancel)?;
    assert_eq!(std::fs::read(dest.join("from/sub/test"))?, b"sample");
    assert!(batch(Operation::Move, selected, &dest, &cancel).is_err());
    let other = temp.path().join("other");
    std::fs::create_dir(&other)?;
    assert!(
        batch(
            Operation::Move,
            &[folder.clone(), folder.clone()],
            &other,
            &cancel
        )
        .is_err()
    );
    assert!(file.is_file() && !other.join("from").exists());
    Ok(())
}

#[cfg(windows)]
#[test]
fn paste_conflicts_and_cancel() -> Result<()> {
    let root = tempfile::tempdir()?;
    let dest = root.path().join("out");
    std::fs::create_dir(&dest)?;
    let a = root.path().join("材料.txt");
    let b = root.path().join("材料 (2).txt");
    let existing = dest.join("材料.txt");
    for (p, t) in [(&a, "one"), (&b, "two"), (&existing, "old")] {
        std::fs::write(p, t)?;
    }
    let sources = [a.clone(), b.clone()];
    let cancel = AtomicBool::new(false);
    assert!(
        paste(
            Operation::Move,
            &sources,
            &dest,
            Conflict::KeepBoth,
            &AtomicBool::new(true)
        )
        .is_err()
    );
    assert_eq!(
        paste(
            Operation::Copy,
            &sources,
            &dest,
            Conflict::KeepBoth,
            &cancel
        )?,
        2
    );
    assert_eq!(std::fs::read_to_string(dest.join("材料 (3).txt"))?, "one");
    assert_eq!(std::fs::read_to_string(dest.join("材料 (2).txt"))?, "two");
    assert_eq!(
        paste(Operation::Move, &sources, &dest, Conflict::Skip, &cancel)?,
        0
    );
    assert!(a.exists() && b.exists());
    assert_eq!(
        paste(
            Operation::Move,
            &sources,
            &dest,
            Conflict::KeepBoth,
            &cancel
        )?,
        2
    );
    assert!(!a.exists() && !b.exists());
    assert_eq!(std::fs::read_to_string(existing)?, "old");
    assert!(
        paste(
            Operation::Copy,
            std::slice::from_ref(&dest),
            &dest,
            Conflict::KeepBoth,
            &cancel
        )
        .is_err()
    );
    Ok(())
}
