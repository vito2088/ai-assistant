use super::paths;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::UNIX_EPOCH;
use std::{
    fs,
    io::{self, ErrorKind},
    path::Path,
};

pub(super) fn plain_metadata(path: &Path) -> io::Result<fs::Metadata> {
    let metadata = fs::symlink_metadata(path)?;
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const REPARSE_POINT: u32 = 0x400;
        if metadata.file_attributes() & REPARSE_POINT != 0 {
            return Err(io::Error::other("此操作不支持链接或特殊文件"));
        }
    }
    if metadata.is_file() || metadata.is_dir() {
        Ok(metadata)
    } else {
        Err(io::Error::other("此操作不支持链接或特殊文件"))
    }
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Version {
    directory: bool,
    size: u64,
    modified: Option<u64>,
    stamp: String,
}

impl Version {
    fn read(meta: &fs::Metadata) -> Self {
        let modified = meta.modified().ok();
        Self {
            directory: meta.is_dir(),
            size: meta.len(),
            modified: modified
                .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
                .map(|elapsed| elapsed.as_millis() as u64),
            // Milliseconds are enough for display, not for checking replacements.
            stamp: format!("{:?}/{:?}", meta.created().ok(), modified),
        }
    }
}

#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub(crate) struct Conflict {
    relative: String,
    incoming: Version,
    existing: Version,
}

#[derive(Debug, Default, Serialize)]
pub(crate) struct Preview {
    conflicts: Vec<Conflict>,
    merges: usize,
    error: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Choice {
    Both,
    Skip,
    Replace,
}

#[derive(Deserialize)]
pub(crate) struct Decision {
    conflict: Conflict,
    choice: Choice,
}

#[derive(Default, Debug, Serialize)]
pub(crate) struct Outcome {
    name: Option<String>,
    written: usize,
    skipped: usize,
    copies: usize,
    replaced: usize,
}

struct Target {
    source: PathBuf,
    parent: PathBuf,
    directory: PathBuf,
    destination: PathBuf,
    folder: bool,
}

fn existing(path: &Path) -> io::Result<Option<fs::Metadata>> {
    match plain_metadata(path) {
        Ok(meta) => Ok(Some(meta)),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

impl Target {
    fn new(source: &Path, directory: &Path) -> io::Result<Self> {
        let name = source.file_name().ok_or(ErrorKind::InvalidInput)?;
        let parent = fs::canonicalize(source.parent().ok_or(ErrorKind::InvalidInput)?)?;
        let source = parent.join(name);
        let folder = plain_metadata(&source)?.is_dir();
        let directory = fs::canonicalize(directory)?;
        if !directory.is_dir() {
            return Err(ErrorKind::NotADirectory.into());
        }
        let destination = directory.join(name);
        if folder
            && (directory.starts_with(fs::canonicalize(&source)?)
                || (directory != parent
                    && destination.is_dir()
                    && source.starts_with(fs::canonicalize(&destination)?)))
        {
            return Err(io::Error::other("无法将文件夹粘贴到自身或其子文件夹"));
        }
        Ok(Self {
            source,
            parent,
            directory,
            destination,
            folder,
        })
    }

    fn inspect(&self, source: &Path, dest: &Path) -> io::Result<Step> {
        let incoming = plain_metadata(source)?;
        let Some(target) = existing(dest)? else {
            return Ok(Step::New);
        };
        if incoming.is_dir() && target.is_dir() {
            return Ok(Step::Merge);
        }
        let relative = dest
            .strip_prefix(&self.directory)
            .map_err(io::Error::other)?
            .to_str()
            .ok_or(ErrorKind::InvalidData)?
            .to_owned();
        Ok(Step::Conflict(Conflict {
            relative,
            incoming: Version::read(&incoming),
            existing: Version::read(&target),
        }))
    }

    fn review(&self, source: &Path, dest: &Path, preview: &mut Preview) -> io::Result<()> {
        match self.inspect(source, dest)? {
            Step::New => (),
            Step::Conflict(item) => preview.conflicts.push(item),
            Step::Merge => {
                preview.merges += 1;
                for entry in fs::read_dir(source)? {
                    let entry = entry?;
                    self.review(&entry.path(), &dest.join(entry.file_name()), preview)?;
                }
            }
        }
        Ok(())
    }
}

enum Step {
    New,
    Merge,
    Conflict(Conflict),
}

pub(super) fn preview(source: &Path, directory: &Path) -> Preview {
    let mut plan = Preview::default();
    let result = Target::new(source, directory).and_then(|target| {
        if target.directory == target.parent {
            return Ok(());
        }
        target.review(&target.source, &target.destination, &mut plan)
    });
    match result {
        Ok(()) => plan,
        Err(error) => Preview {
            error: Some(error.to_string()),
            ..Default::default()
        },
    }
}

fn duplicate_path(
    source: &Path,
    directory: &Path,
    folder: bool,
    locale: &str,
) -> io::Result<PathBuf> {
    let name = if folder {
        source.file_name()
    } else {
        source.file_stem()
    };
    let stem = name
        .and_then(|name| name.to_str())
        .ok_or(ErrorKind::InvalidData)?;
    let extension = if folder {
        None
    } else {
        source.extension().and_then(|s| s.to_str())
    };
    let ext = extension.map(|ext| format!(".{ext}")).unwrap_or_default();
    let label = match locale {
        "en" => "Copy",
        "es" => "copia",
        _ => "副本",
    };
    for n in 1..=100_000 {
        let count = if n == 1 {
            String::new()
        } else {
            format!(" ({n})")
        };
        let suffix = format!(" - {label}{count}{ext}");
        let mut base = stem;
        while !base.is_empty()
            && (if cfg!(windows) {
                base.encode_utf16().count() + suffix.encode_utf16().count()
            } else {
                base.len() + suffix.len()
            }) > 255
        {
            base = &base[..base.char_indices().next_back().unwrap().0];
        }
        if base.is_empty() {
            return Err(ErrorKind::InvalidInput.into());
        }
        let candidate = format!("{base}{suffix}");
        let dest = directory.join(&candidate);
        // Reserve incoming sibling names too, independent of directory iteration order.
        if !dest.try_exists()? && !source.with_file_name(&candidate).try_exists()? {
            return Ok(dest);
        }
    }
    Err(ErrorKind::AlreadyExists.into())
}

fn changed() -> io::Error {
    io::Error::other("粘贴期间文件发生变化，请重新粘贴")
}

pub(super) fn paste(
    source: &Path,
    directory: &Path,
    cut: bool,
    decisions: Vec<Decision>,
    locale: &str,
) -> io::Result<Outcome> {
    let target = Target::new(source, directory)?;
    let mut outcome = Outcome::default();
    let same = target.parent == target.directory;
    if same && cut {
        return Ok(outcome);
    }
    let choices = decisions
        .into_iter()
        .map(|item| (item.conflict.relative.clone(), item))
        .collect();
    let mut batch = Batch {
        target: &target,
        choices,
        cut,
        locale,
        outcome: &mut outcome,
    };
    let dest = if same {
        batch.duplicate(&target.source, &target.directory, target.folder)?
    } else {
        batch.apply(&target.source, &target.destination)?
    };
    if outcome.written > 0 {
        outcome.name = dest
            .file_name()
            .and_then(|name| name.to_str())
            .map(str::to_owned);
    }
    Ok(outcome)
}

struct Batch<'a> {
    target: &'a Target,
    choices: HashMap<String, Decision>,
    cut: bool,
    locale: &'a str,
    outcome: &'a mut Outcome,
}

impl Batch<'_> {
    fn duplicate(&mut self, source: &Path, directory: &Path, folder: bool) -> io::Result<PathBuf> {
        let dest = duplicate_path(source, directory, folder, self.locale)?;
        transfer(source, &dest, self.cut, None)?;
        self.outcome.written += 1;
        self.outcome.copies += 1;
        Ok(dest)
    }

    fn apply(&mut self, source: &Path, dest: &Path) -> io::Result<PathBuf> {
        // Derive every path from the actual directory tree, never from a decision.
        let relative = dest
            .strip_prefix(&self.target.directory)
            .map_err(io::Error::other)?
            .to_str()
            .ok_or(ErrorKind::InvalidData)?;
        let decision = self.choices.remove(relative);
        if matches!(decision.as_ref().map(|d| &d.choice), Some(Choice::Skip)) {
            self.outcome.skipped += 1;
            return Ok(dest.to_owned());
        }
        match (self.target.inspect(source, dest)?, decision) {
            (Step::New, None) => {
                transfer(source, dest, self.cut, None)?;
                self.outcome.written += 1;
            }
            (Step::Merge, None) => {
                let skipped = self.outcome.skipped;
                let entries = fs::read_dir(source)?.collect::<io::Result<Vec<_>>>()?;
                for entry in entries {
                    self.apply(&entry.path(), &dest.join(entry.file_name()))?;
                }
                if self.cut && skipped == self.outcome.skipped {
                    // Only remove an empty directory. A late arrival is never discarded.
                    fs::remove_dir(source)?;
                }
            }
            (Step::Conflict(actual), Some(item)) if actual == item.conflict => match item.choice {
                Choice::Both => {
                    return self.duplicate(
                        source,
                        dest.parent().ok_or(ErrorKind::InvalidInput)?,
                        actual.incoming.directory,
                    )
                }
                Choice::Replace if !actual.incoming.directory && !actual.existing.directory => {
                    transfer(source, dest, self.cut, Some(&actual))?;
                    self.outcome.written += 1;
                    self.outcome.replaced += 1;
                }
                _ => return Err(changed()),
            },
            _ => return Err(changed()),
        }
        Ok(dest.to_owned())
    }
}

fn transfer(
    source: &Path,
    destination: &Path,
    cut: bool,
    replace: Option<&Conflict>,
) -> io::Result<()> {
    let directory = destination.parent().ok_or(ErrorKind::InvalidInput)?;
    if cut {
        let moved = if replace.is_some() {
            fs::rename(source, destination)
        } else {
            paths::rename_without_replacing(source, destination)
        };
        match moved {
            Ok(()) => return Ok(()),
            Err(error) if error.kind() == ErrorKind::CrossesDevices => {}
            Err(error) => return Err(error),
        }
        move_across_devices(
            source,
            source.parent().ok_or(ErrorKind::InvalidInput)?,
            directory,
            destination,
            replace,
        )
    } else {
        copy_into(source, directory, destination, replace)
    }
}

fn copy_into(
    source: &Path,
    directory: &Path,
    destination: &Path,
    replace: Option<&Conflict>,
) -> io::Result<()> {
    let temp = tempfile::Builder::new()
        .prefix(".assistant-copy-")
        .tempdir_in(directory)?;
    let staged = temp.path().join("item");
    copy_tree(source, &staged)?;
    if let Some(expected) = replace {
        if Version::read(&plain_metadata(destination)?) != expected.existing
            || Version::read(&plain_metadata(source)?) != expected.incoming
        {
            return Err(changed());
        }
        fs::rename(&staged, destination)
    } else {
        paths::rename_without_replacing(&staged, destination)
    }
}

fn copy_tree(source: &Path, destination: &Path) -> io::Result<()> {
    if plain_metadata(source)?.is_dir() {
        fs::create_dir(destination)?;
        for entry in fs::read_dir(source)? {
            let entry = entry?;
            copy_tree(&entry.path(), &destination.join(entry.file_name()))?;
        }
    } else {
        fs::copy(source, destination)?;
    }
    Ok(())
}

fn move_across_devices(
    source: &Path,
    source_parent: &Path,
    directory: &Path,
    destination: &Path,
    replace: Option<&Conflict>,
) -> io::Result<()> {
    // Hold the original on its own volume until the copy is committed at the destination.
    let temp = tempfile::Builder::new()
        .prefix(".assistant-move-")
        .tempdir_in(source_parent)?;
    let held = temp
        .path()
        .join(source.file_name().ok_or(ErrorKind::InvalidInput)?);
    paths::rename_without_replacing(source, &held)?;
    if let Err(error) = copy_into(&held, directory, destination, replace) {
        if paths::rename_without_replacing(&held, source).is_err() {
            let recovery = temp
                .keep()
                .join(held.file_name().ok_or(ErrorKind::InvalidInput)?);
            return Err(io::Error::other(format!(
                "{error} ({})",
                paths::display(&recovery)
            )));
        }
        return Err(error);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_directory_duplicates_and_cut_noop() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path();
        for (name, first, second, folder) in [
            (
                "图纸.v1.pdf",
                "图纸.v1 - 副本.pdf",
                "图纸.v1 - 副本 (2).pdf",
                false,
            ),
            ("备份.1", "备份.1 - 副本", "备份.1 - 副本 (2)", true),
            (".config", ".config - 副本", ".config - 副本 (2)", false),
        ] {
            let src = path.join(name);
            if folder {
                fs::create_dir(&src).unwrap();
            } else {
                fs::write(&src, "original").unwrap();
            }
            assert!(preview(&src, path).conflicts.is_empty());
            for wanted in [first, second] {
                let copied = paste(&src, path, false, vec![], "zh-CN").unwrap();
                assert_eq!(copied.name.as_deref(), Some(wanted));
                assert!(path.join(wanted).exists());
            }
            assert_eq!(paste(&src, path, true, vec![], "zh-CN").unwrap().written, 0);
            assert!(src.exists());
        }
    }

    #[test]
    fn merged_cut_preserves_skipped_sources_and_unrelated_targets() {
        let temp = tempfile::tempdir().unwrap();
        let src = temp.path().join("source/Docs");
        let dst = temp.path().join("target/Docs");
        for dir in [&src, &dst] {
            fs::create_dir_all(dir.join("nested")).unwrap();
            for name in ["replace.txt", "nested/both.txt", "nested/skip.txt"] {
                fs::write(
                    dir.join(name),
                    if dir == &src { "incoming" } else { "previous" },
                )
                .unwrap();
            }
        }
        fs::write(src.join("new.txt"), "added").unwrap();
        fs::write(dst.join("only.txt"), "untouched").unwrap();
        let directory = dst.parent().unwrap();
        let plan = preview(&src, directory);
        assert_eq!((plan.merges, plan.conflicts.len()), (2, 3));
        assert!(!dst.join("new.txt").exists());
        let decisions = plan
            .conflicts
            .into_iter()
            .map(|conflict| {
                let choice = if conflict.relative.ends_with("skip.txt") {
                    Choice::Skip
                } else if conflict.relative.ends_with("both.txt") {
                    Choice::Both
                } else {
                    Choice::Replace
                };
                Decision { conflict, choice }
            })
            .collect();
        let done = paste(&src, directory, true, decisions, "zh-CN").unwrap();
        assert_eq!(
            (done.written, done.copies, done.skipped, done.replaced),
            (3, 1, 1, 1)
        );
        for (name, text) in [
            ("replace.txt", "incoming"),
            ("nested/both.txt", "previous"),
            ("nested/both - 副本.txt", "incoming"),
            ("nested/skip.txt", "previous"),
            ("only.txt", "untouched"),
            ("new.txt", "added"),
        ] {
            assert_eq!(fs::read_to_string(dst.join(name)).unwrap(), text);
        }
        assert!(src.join("nested/skip.txt").exists());
        assert!(!src.join("nested/both.txt").exists());
        let remaining = preview(&src, directory)
            .conflicts
            .into_iter()
            .map(|conflict| Decision {
                conflict,
                choice: Choice::Replace,
            })
            .collect();
        paste(&src, directory, true, remaining, "zh-CN").unwrap();
        assert!(!src.exists());
    }

    #[test]
    fn copy_replacement_requires_an_unchanged_pair() {
        let root = tempfile::tempdir().unwrap();
        let src = root.path().join("sample.txt");
        let directory = root.path().join("other");
        fs::create_dir(&directory).unwrap();
        let dest = directory.join("sample.txt");
        fs::write(&src, "new").unwrap();
        fs::write(&dest, "old").unwrap();
        let replace = || Decision {
            conflict: preview(&src, &directory).conflicts.pop().unwrap(),
            choice: Choice::Replace,
        };
        assert!(paste(&src, &directory, false, vec![], "en").is_err());
        let old = replace();
        fs::write(&dest, "changed elsewhere").unwrap();
        assert!(paste(&src, &directory, false, vec![old], "en").is_err());
        assert_eq!(fs::read_to_string(&dest).unwrap(), "changed elsewhere");
        paste(&src, &directory, false, vec![replace()], "en").unwrap();
        assert_eq!(fs::read_to_string(&dest).unwrap(), "new");
        assert_eq!(fs::read_to_string(&src).unwrap(), "new");
    }

    #[test]
    fn folders_never_replace_files_and_recursive_destinations_are_rejected() {
        let root = tempfile::tempdir().unwrap();
        let src = root.path().join("data");
        let directory = root.path().join("other");
        fs::create_dir(&src).unwrap();
        fs::create_dir(&directory).unwrap();
        let dest = directory.join("data");
        fs::write(&dest, "old").unwrap();
        let decide = |choice| Decision {
            conflict: preview(&src, &directory).conflicts.pop().unwrap(),
            choice,
        };
        assert!(paste(&src, &directory, true, vec![decide(Choice::Replace)], "en").is_err());
        assert!(paste(&src, &src, false, vec![], "en").is_err());
        assert!(preview(&src, &src).error.is_some());
        paste(&src, &directory, false, vec![decide(Choice::Both)], "en").unwrap();
        assert!(directory.join("data - Copy").is_dir());
        assert_eq!(fs::read_to_string(&dest).unwrap(), "old");
    }
}
