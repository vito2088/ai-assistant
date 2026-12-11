use serde::Serialize;
use std::fs;
use std::path::{Component, Path, PathBuf};

#[derive(Serialize)]
pub(crate) struct Entry {
    name: String,
    path: String,
    directory: bool,
}

#[derive(Serialize)]
pub(crate) struct Workspace {
    root: String,
    name: String,
    entries: Vec<Entry>,
}

pub(super) fn root(path: &str) -> Result<PathBuf, String> {
    let path = Path::new(path);
    if !path.is_absolute() {
        return Err("请选择项目文件夹".into());
    }
    let path = fs::canonicalize(path).map_err(|error| error.to_string())?;
    if !path.is_dir() {
        return Err("请选择项目文件夹".into());
    }
    Ok(path)
}

fn relative(path: &str) -> Result<PathBuf, String> {
    let mut relative = PathBuf::new();
    for name in path.split('/') {
        let mut components = Path::new(name).components();
        let is_name = matches!(components.next(), Some(Component::Normal(value)) if value == name)
            && components.next().is_none();
        let valid_windows = !cfg!(windows)
            || (!name.ends_with(['.', ' '])
                && !name.contains(['<', '>', ':', '"', '\\', '|', '?', '*']));
        if !is_name || !valid_windows || name.chars().any(char::is_control) {
            return Err("请输入项目内的相对路径".into());
        }
        relative.push(name);
    }
    Ok(relative)
}

fn inside(root: &Path, path: &Path) -> Result<PathBuf, String> {
    let path = fs::canonicalize(path).map_err(|error| error.to_string())?;
    if !path.starts_with(root) {
        return Err("路径超出项目文件夹".into());
    }
    Ok(path)
}

pub(super) fn existing(root: &Path, path: &str) -> Result<PathBuf, String> {
    inside(root, &root.join(relative(path)?))
}

pub(super) fn create_file(root: &Path, path: &str) -> Result<String, String> {
    let relative = relative(path)?;
    let parent = relative.parent().ok_or("请输入项目内的相对路径")?;
    let parent = inside(root, &root.join(parent))?;
    let name = relative.file_name().ok_or("请输入项目内的相对路径")?;
    let target = parent.join(name);
    fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&target)
        .map_err(|error| error.to_string())?;
    let actual = inside(root, &target)?;
    let relative = actual
        .strip_prefix(root)
        .map_err(|error| error.to_string())?;
    Ok(relative
        .iter()
        .map(|name| name.to_string_lossy())
        .collect::<Vec<_>>()
        .join("/"))
}

pub(super) fn entries(root: &Path, path: &str) -> Result<Vec<Entry>, String> {
    let directory = if path.is_empty() {
        root.to_path_buf()
    } else {
        existing(root, path)?
    };
    let listing = fs::read_dir(directory).map_err(|error| error.to_string())?;
    let mut entries = Vec::new();
    for entry in listing {
        let entry = entry.map_err(|error| error.to_string())?;
        let kind = entry.file_type().map_err(|error| error.to_string())?;
        if !kind.is_dir() && !kind.is_file() {
            continue;
        }
        let name = entry.file_name();
        let Some(name) = name
            .to_str()
            .filter(|name| !name.chars().any(char::is_control))
        else {
            continue;
        };
        let path = if path.is_empty() {
            name.to_owned()
        } else {
            format!("{path}/{name}")
        };
        entries.push(Entry {
            name: name.to_owned(),
            path,
            directory: kind.is_dir(),
        });
    }
    Ok(entries)
}

pub(crate) fn open(path: &str) -> Result<Workspace, String> {
    let root = root(path)?;
    let name = root
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or(path)
        .to_owned();
    let entries = entries(&root, "")?;
    let root = root.to_str().ok_or("项目路径不是 UTF-8 文本")?.to_owned();
    Ok(Workspace {
        root,
        name,
        entries,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creates_nested_files_without_replacing_or_escaping() {
        let project = tempfile::tempdir().unwrap();
        let root = fs::canonicalize(project.path()).unwrap();
        fs::create_dir(root.join("src")).unwrap();
        for path in [
            "",
            "../escape",
            "src/../../escape",
            "src//file",
            "/absolute",
        ] {
            assert!(create_file(&root, path).is_err(), "{path}");
        }
        create_file(&root, "src/example.ts").unwrap();
        assert!(create_file(&root, "src/example.ts").is_err());
        assert_eq!(entries(&root, "src").unwrap()[0].name, "example.ts");
    }

    #[cfg(unix)]
    #[test]
    fn rejects_symlinks_leaving_the_project() {
        let project = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        let root = fs::canonicalize(project.path()).unwrap();
        std::os::unix::fs::symlink(outside.path(), root.join("link")).unwrap();
        assert!(entries(&root, "link").is_err());
        assert!(create_file(&root, "link/example.ts").is_err());
    }
}
