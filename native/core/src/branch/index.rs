use super::{Branch, Change, Status, current, git, status};
use anyhow::{Result, ensure};
use std::{fs, io::Write, path::Path, process::Stdio, time::SystemTime};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Edit {
    Stage(usize),
    Unstage(usize),
    StageAll,
    Commit,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Stamp {
    File(u64, SystemTime),
    Deleted,
    Unsupported,
}

pub(super) fn stamp(path: &Path, row: &Change) -> Stamp {
    if !row.safe_path() || row.path.ends_with('/') {
        return Stamp::Unsupported;
    }
    match fs::symlink_metadata(path.join(&row.path)) {
        Ok(meta) if (meta.is_file() || meta.is_symlink()) && row.xy[1] != b'D' => {
            match meta.modified() {
                Ok(time) => Stamp::File(meta.len(), time),
                Err(_) => Stamp::Unsupported,
            }
        }
        Err(err) if err.kind() == std::io::ErrorKind::NotFound && row.xy[1] == b'D' => {
            Stamp::Deleted
        }
        _ => Stamp::Unsupported,
    }
}

impl Status {
    pub fn allows(&self, edit: Edit) -> bool {
        if self.conflicts > 0 || self.snapshot.is_empty() {
            return false;
        }
        match edit {
            Edit::Stage(i) => self.changes.get(i).is_some_and(|row| {
                row.xy[1] != b'.'
                    && self
                        .stamps
                        .get(i)
                        .is_some_and(|stamp| *stamp != Stamp::Unsupported)
            }),
            Edit::Unstage(i) => self
                .changes
                .get(i)
                .is_some_and(|row| row.safe_path() && !matches!(row.xy[0], b'.' | b'?')),
            Edit::StageAll => {
                self.modified + self.untracked > 0
                    && self
                        .changes
                        .iter()
                        .enumerate()
                        .all(|(i, row)| row.xy[1] == b'.' || self.allows(Edit::Stage(i)))
            }
            Edit::Commit => {
                self.staged > 0
                    && self
                        .changes
                        .iter()
                        .all(|row| matches!(row.xy[0], b'.' | b'?') || row.safe_path())
            }
        }
    }

    pub fn affected(&self, edit: Edit) -> impl Iterator<Item = &Change> {
        self.changes
            .iter()
            .enumerate()
            .filter_map(move |(i, row)| match edit {
                Edit::Stage(j) | Edit::Unstage(j) => (i == j).then_some(row),
                Edit::StageAll => (row.xy[1] != b'.').then_some(row),
                Edit::Commit => (!matches!(row.xy[0], b'.' | b'?')).then_some(row),
            })
    }
}

fn check_idle(path: &Path) -> Result<()> {
    let result = git(path)?
        .args(["rev-parse", "--absolute-git-dir"])
        .output()?;
    ensure!(result.status.success(), "无法定位仓库");
    let root = Path::new(std::str::from_utf8(&result.stdout)?.trim_end_matches(['\r', '\n']));
    ensure!(root.is_absolute() && root.is_dir(), "仓库目录不可用");
    for name in [
        "MERGE_HEAD",
        "CHERRY_PICK_HEAD",
        "REVERT_HEAD",
        "rebase-merge",
        "rebase-apply",
        "sequencer",
        "BISECT_START",
        "index.lock",
    ] {
        ensure!(
            !root.join(name).try_exists()?,
            "请先完成正在进行的 Git 操作"
        );
    }
    Ok(())
}

/// Called only after an explicit GUI confirmation. Do not accept caller-provided paths.
pub fn apply_edit(
    path: &Path,
    head: &Branch,
    reviewed: &Status,
    edit: Edit,
    message: &str,
) -> Result<()> {
    ensure!(
        reviewed.allows(edit) && matches!(head, Branch::Named(_)),
        "当前状态不支持此操作"
    );
    let message = message.trim();
    if edit == Edit::Commit {
        ensure!(
            (1..=4000).contains(&message.chars().count()) && !message.contains('\0'),
            "请填写 1 至 4000 个字符的提交说明"
        );
    }
    check_idle(path)?;
    let live = status(path)?;
    ensure!(
        live.snapshot == reviewed.snapshot && &current(path) == head && live.allows(edit),
        "分支或暂存区已变化，请刷新后重试"
    );
    let mut cmd = git(path)?;
    cmd.arg("--literal-pathspecs")
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let mut input = Vec::new();
    match edit {
        Edit::Stage(i) | Edit::Unstage(i) => {
            let row = &live.changes[i];
            if matches!(edit, Edit::Stage(_)) {
                ensure!(
                    live.stamps[i] == reviewed.stamps[i],
                    "文件已变化，请刷新后重试"
                );
                cmd.args(["add", "--"]).arg(&row.path);
            } else {
                // A path-limited mixed reset updates the index only, including unborn HEAD.
                cmd.args(["reset", "-q", "--"]).arg(&row.path);
                if row.xy[0] == b'R'
                    && let Some(old) = &row.original
                {
                    cmd.arg(old);
                }
            }
        }
        Edit::StageAll => {
            ensure!(live.stamps == reviewed.stamps, "工作区已变化，请刷新后重试");
            // Restrict Git to the reviewed files even if new files appear during execution.
            cmd.args(["add", "--pathspec-from-file=-", "--pathspec-file-nul"]);
            for row in live.affected(edit) {
                input.extend_from_slice(row.path.as_bytes());
                input.push(0);
            }
        }
        Edit::Commit => {
            cmd.args(["commit", "--file=-"]);
            input.extend_from_slice(message.as_bytes());
        }
    }
    let mut child = cmd.stdin(Stdio::piped()).spawn()?;
    let write = child.stdin.take().unwrap().write_all(&input);
    let exit = child.wait()?;
    ensure!(
        write.is_ok() && exit.success(),
        "Git 操作失败，请检查仓库状态、身份配置或提交钩子"
    );
    Ok(())
}

#[test]
fn stage_unstage_and_commit_recheck_the_reviewed_state() -> Result<()> {
    use std::process::Command;
    if Command::new("git").arg("--version").output().is_err() {
        return Ok(());
    }
    let temp = tempfile::tempdir()?;
    let path = temp.path();
    let init = Command::new("git")
        .arg("-C")
        .arg(path)
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_COMMON_DIR")
        .args(["init", "-q", "-b", "main"])
        .output()?;
    assert!(init.status.success());
    for (name, value) in [
        ("user.name", "Test"),
        ("user.email", "test@example.invalid"),
        ("commit.gpgsign", "false"),
        ("core.hooksPath", ".no-hooks"),
        ("core.autocrlf", "false"),
    ] {
        assert!(
            git(path)?
                .args(["config", "--local", name, value])
                .output()?
                .status
                .success()
        );
    }
    let head = current(path);
    let file = path.join("[a].txt");
    fs::write(&file, "first")?;
    fs::write(path.join("a.txt"), "other")?;
    let first = status(path)?;
    let index = first
        .changes
        .iter()
        .position(|row| row.path == "[a].txt")
        .unwrap();
    assert!(!first.allows(Edit::Commit));
    assert!(!first.allows(Edit::Unstage(index)));
    assert!(!first.allows(Edit::Stage(usize::MAX)));
    fs::write(&file, "second")?;
    assert!(apply_edit(path, &head, &first, Edit::Stage(index), "").is_err());
    apply_edit(path, &head, &status(path)?, Edit::Stage(index), "")?;
    assert_eq!(status(path)?.staged, 1);
    fs::write(&file, "third")?;
    let mixed = status(path)?;
    let index = mixed
        .changes
        .iter()
        .position(|row| row.path == "[a].txt")
        .unwrap();
    apply_edit(path, &head, &mixed, Edit::Unstage(index), "")?;
    assert_eq!(status(path)?.staged, 0);
    assert_eq!(fs::read(&file)?, b"third");
    let all = status(path)?;
    apply_edit(path, &head, &all, Edit::StageAll, "")?;
    let ready = status(path)?;
    assert_eq!(ready.staged, 2);
    assert!(apply_edit(path, &head, &ready, Edit::Commit, " ").is_err());
    assert!(apply_edit(path, &head, &ready, Edit::Commit, &"x".repeat(4001)).is_err());
    assert!(
        apply_edit(
            path,
            &Branch::Named("other".into()),
            &ready,
            Edit::Commit,
            "stale branch"
        )
        .is_err()
    );
    fs::write(&file, "replacement")?;
    apply_edit(path, &head, &status(path)?, Edit::StageAll, "")?;
    assert!(apply_edit(path, &head, &ready, Edit::Commit, "stale blob").is_err());
    fs::write(&file, "not committed")?;
    apply_edit(
        path,
        &head,
        &status(path)?,
        Edit::Commit,
        "本地提交\n\n说明",
    )?;
    let committed = git(path)?.args(["show", "HEAD:[a].txt"]).output()?;
    assert_eq!(committed.stdout, b"replacement");
    assert_eq!(status(path)?.modified, 1);
    assert_eq!(fs::read(file)?, b"not committed");
    fs::remove_file(path.join("a.txt"))?;
    let deleted = status(path)?;
    let index = deleted
        .changes
        .iter()
        .position(|row| row.path == "a.txt")
        .unwrap();
    apply_edit(path, &head, &deleted, Edit::Stage(index), "")?;
    let staged_delete = status(path)?;
    assert_eq!(staged_delete.staged, 1);
    let index = staged_delete
        .changes
        .iter()
        .position(|row| row.path == "a.txt")
        .unwrap();
    apply_edit(path, &head, &staged_delete, Edit::Unstage(index), "")?;
    assert!(!path.join("a.txt").exists());
    assert_eq!(status(path)?.staged, 0);
    Ok(())
}
