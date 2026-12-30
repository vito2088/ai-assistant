use super::{ordinary, rename};
use anyhow::{Context, Result, ensure};
use std::{
    collections::HashSet,
    io::ErrorKind,
    path::{Path, PathBuf},
};

/// Recheck the OS picker result after it closes. Keep the original spelling
/// for tabs, but use the resolved path to detect repeated selections.
pub fn selection(paths: Vec<PathBuf>, directories: bool, limit: usize) -> Result<Vec<PathBuf>> {
    ensure!(
        !paths.is_empty() && paths.len() <= limit,
        "一次请选择 1 至 {limit} 项"
    );
    let mut seen = HashSet::new();
    for path in &paths {
        ensure!(path.is_absolute(), "请选择完整路径");
        ordinary(path).with_context(|| {
            format!(
                "无法读取所选项目，请检查是否已移动或删除 · {}",
                path.display()
            )
        })?;
        let real = path.canonicalize()?;
        let meta = real.metadata()?;
        ensure!(
            if directories {
                meta.is_dir()
            } else {
                meta.is_file()
            },
            "所选项目类型不符 · {}",
            path.display()
        );
        ensure!(seen.insert(real), "请勿重复选择同一项目");
    }
    Ok(paths)
}

/// Checking first improves feedback. All callers still create without overwriting.
pub fn new_target(path: &Path) -> Result<()> {
    ensure!(path.is_absolute(), "请选择完整的保存路径");
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .context("文件名无效")?;
    rename::validate(&[name.to_owned()])?;
    let directory = path.parent().context("保存目录无效")?;
    ensure!(
        directory
            .canonicalize()
            .context("保存目录不存在或无法访问")?
            .is_dir(),
        "保存位置必须是文件夹"
    );
    match path.symlink_metadata() {
        Ok(m) if m.is_dir() => anyhow::bail!("已有同名文件夹，请换一个名称"),
        Ok(_) => anyhow::bail!("目标已存在，请换一个名称"),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e.into()),
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn check_picker_results() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let dir = temp.path().to_path_buf();
        let file = dir.join("原件.txt");
        std::fs::write(&file, "original")?;
        assert!(selection(vec![dir.clone()], true, 1).is_ok());
        assert!(selection(vec![file.clone()], false, 1).is_ok());
        assert!(selection(vec![file.clone(), file.clone()], false, 2).is_err());
        assert!(selection(vec![file.clone()], true, 1).is_err());
        assert!(selection(vec![dir.clone()], false, 1).is_err());
        assert!(selection(vec![dir.join("missing")], false, 1).is_err());
        assert!(new_target(&dir.join("new.txt")).is_ok());
        for path in [
            &file,
            &dir,
            &dir.join("NUL.txt"),
            &dir.join("missing/new"),
            Path::new("relative"),
        ] {
            assert!(new_target(path).is_err());
        }
        assert_eq!(std::fs::read_to_string(file)?, "original");
        Ok(())
    }
}
