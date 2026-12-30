use super::*;
use std::collections::HashSet;

pub fn validate(names: &[String]) -> Result<()> {
    let mut keys = HashSet::new();
    for name in names {
        let stem = name
            .split('.')
            .next()
            .unwrap_or("")
            .trim_end()
            .to_ascii_uppercase();
        let reserved = matches!(
            stem.as_str(),
            "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
        ) || ["COM", "LPT"].iter().any(|p| {
            stem.strip_prefix(p)
                .is_some_and(|s| s.chars().count() == 1 && "123456789¹²³".contains(s))
        });
        ensure!(
            !name.is_empty()
                && !name.ends_with([' ', '.'])
                && !reserved
                && name.encode_utf16().count() <= 255
                && !name
                    .chars()
                    .any(|c| c.is_control() || r#"<>:"/\|?*"#.contains(c)),
            "名称无效，请检查保留字、特殊字符和末尾空格"
        );
        ensure!(keys.insert(name.to_lowercase()), "新名称不能重复");
    }
    Ok(())
}

// All sources are direct children of one folder. Stage on the same volume
// so swaps, cycles and case-only changes need no overwrite.
pub fn run(folder: &Path, changes: &[(PathBuf, String)], cancel: &AtomicBool) -> Result<usize> {
    validate(&changes.iter().map(|(_, n)| n.clone()).collect::<Vec<_>>())?;
    let mut sources = HashSet::new();
    for (source, _) in changes {
        ensure!(
            source.parent() == Some(folder) && sources.insert(source.clone()),
            "来源目录或选择无效"
        );
        ordinary(source)?;
    }
    let entries = std::fs::read_dir(folder)?.collect::<std::io::Result<Vec<_>>>()?;
    let taken = entries
        .iter()
        .filter(|e| !sources.contains(&e.path()))
        .map(|e| e.file_name().to_string_lossy().to_lowercase())
        .collect::<HashSet<_>>();
    let mut plan = vec![];
    for (source, name) in changes {
        ensure!(!taken.contains(&name.to_lowercase()), "目标已存在 · {name}");
        if source.file_name().and_then(|n| n.to_str()) != Some(name.as_str()) {
            plan.push((source.clone(), folder.join(name)));
        }
    }
    if plan.is_empty() {
        return Ok(0);
    }
    check_cancel(cancel)?;
    // Never recursively delete user data, even after a partial rollback.
    let staging = tempfile::Builder::new()
        .prefix(".rename-")
        .tempdir_in(folder)?
        .keep();
    let mut undo = Vec::new();
    let result = (|| -> Result<()> {
        for commit in [false, true] {
            for (i, (source, target)) in plan.iter().enumerate() {
                check_cancel(cancel)?;
                let tmp = staging.join(i.to_string());
                let (from, to) = if commit {
                    (&tmp, target)
                } else {
                    (source, &tmp)
                };
                apply(Operation::Move, from, to)?;
                undo.push((to.clone(), from.clone()));
            }
        }
        Ok(())
    })();
    if let Err(error) = result {
        let mut failures = vec![];
        for (from, to) in undo.iter().rev() {
            if let Err(e) = apply(Operation::Move, from, to) {
                failures.push(format!("{} → {} · {e}", from.display(), to.display()));
            }
        }
        ensure!(
            failures.is_empty(),
            "改名失败，部分文件未能还原，请检查 {} · {}",
            staging.display(),
            failures.join(" / ")
        );
        let _ = std::fs::remove_dir(&staging);
        return Err(error);
    }
    std::fs::remove_dir(&staging).context("改名已完成，暂存目录清理失败")?;
    Ok(plan.len())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reject_invalid_names() {
        for name in [
            "", "..", "../a", "D:\\file", "a:b", "Nul.txt", "LPT2.log", "x.", "x ", "a/b", "a?",
        ] {
            assert!(validate(&[name.into()]).is_err(), "{name}");
        }
        assert!(validate(&["A".into(), "a".into()]).is_err());
        assert!(validate(&["中文.txt".into(), ".env".into()]).is_ok());
    }
    #[cfg(windows)]
    #[test]
    fn rollback_locked_second_source() -> Result<()> {
        use std::os::windows::fs::OpenOptionsExt;
        let temp = tempfile::tempdir()?;
        let root = temp.path();
        let a = root.join("a");
        let b = root.join("b");
        std::fs::write(&a, "first")?;
        std::fs::write(&b, "second")?;
        let lock = std::fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(&b)?;
        let plan = [(a.clone(), "c".into()), (b.clone(), "d".into())];
        assert!(run(root, &plan, &AtomicBool::new(false)).is_err());
        drop(lock);
        assert_eq!(std::fs::read_to_string(a)?, "first");
        assert_eq!(std::fs::read_to_string(b)?, "second");
        assert_eq!(std::fs::read_dir(root)?.count(), 2);
        Ok(())
    }
    #[cfg(windows)]
    #[test]
    fn exchange_files_and_protect_others() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let root = temp.path();
        let a = root.join("a");
        let b = root.join("b");
        std::fs::write(&a, "A")?;
        std::fs::write(&b, "B")?;
        let cancel = AtomicBool::new(false);
        assert!(run(root, &[(a.clone(), "b".into())], &cancel).is_err());
        let plan = [(a.clone(), "b".into()), (b.clone(), "a".into())];
        assert!(run(root, &plan, &AtomicBool::new(true)).is_err());
        assert_eq!(std::fs::read_to_string(&a)?, "A");
        assert_eq!(run(root, &plan, &cancel)?, 2);
        assert_eq!(std::fs::read_to_string(&a)?, "B");
        assert_eq!(std::fs::read_to_string(&b)?, "A");
        assert_eq!(run(root, &[(a, "A".into())], &cancel)?, 1);
        assert_eq!(std::fs::read_dir(root)?.count(), 2);
        Ok(())
    }
}
