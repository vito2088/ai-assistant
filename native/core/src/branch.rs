use std::{path::Path, process::Command};

mod index;
pub use index::{Edit, apply_edit};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Branch {
    Named(String),
    Detached,
    NoRepository,
    Unavailable,
    MissingGit,
}

/// Inspect only the registered root. A child folder must not inherit a parent repository.
pub fn current(path: &Path) -> Branch {
    if !path.is_dir() {
        return Branch::Unavailable;
    }
    match path.join(".git").try_exists() {
        Ok(false) => return Branch::NoRepository,
        Err(_) => return Branch::Unavailable,
        Ok(true) => {}
    }
    let mut git = Command::new("git");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        git.creation_flags(0x08000000);
    }
    // An explicit git directory also handles linked worktrees and unborn branches.
    let result = git
        .env_remove("GIT_COMMON_DIR")
        .env_remove("GIT_WORK_TREE")
        .arg("-C")
        .arg(path)
        .args(["--git-dir=.git", "symbolic-ref", "--quiet", "HEAD"])
        .output();
    match result {
        Ok(out) if out.status.success() => parse_ref(&out.stdout),
        Ok(out) if out.status.code() == Some(1) => Branch::Detached,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Branch::MissingGit,
        _ => Branch::Unavailable,
    }
}

fn parse_ref(bytes: &[u8]) -> Branch {
    match std::str::from_utf8(bytes)
        .ok()
        .and_then(|s| s.trim_end_matches(['\r', '\n']).strip_prefix("refs/heads/"))
    {
        Some(name) if !name.is_empty() && !name.contains(char::is_control) => {
            Branch::Named(name.to_owned())
        }
        _ => Branch::Unavailable,
    }
}

#[test]
fn branch_names_and_invalid_refs() {
    assert_eq!(
        parse_ref("refs/heads/feature/日程\n".as_bytes()),
        Branch::Named("feature/日程".into())
    );
    for value in ["refs/tags/release", "refs/heads/", "refs/heads/main\nother"] {
        assert_eq!(parse_ref(value.as_bytes()), Branch::Unavailable);
    }
}

#[test]
fn never_searches_parent_directories() {
    assert_eq!(
        current(Path::new(env!("CARGO_MANIFEST_DIR"))),
        Branch::NoRepository
    );
    assert_eq!(current(Path::new("")), Branch::Unavailable);
}

#[derive(Debug, Clone)]
pub struct Choice {
    pub reference: String,
    pub name: String,
    pub remote: bool,
    pub blocked: Option<&'static str>,
}

fn git(path: &Path) -> anyhow::Result<Command> {
    anyhow::ensure!(
        path.is_dir() && path.join(".git").try_exists()?,
        "该目录不是 Git 仓库"
    );
    let mut cmd = Command::new("git");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    for key in [
        "GIT_COMMON_DIR",
        "GIT_WORK_TREE",
        "GIT_DIR",
        "GIT_INDEX_FILE",
        "GIT_OBJECT_DIRECTORY",
    ] {
        cmd.env_remove(key);
    }
    cmd.env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_NO_LAZY_FETCH", "1")
        .arg("-C")
        .arg(path)
        .args([
            "--git-dir=.git",
            "--work-tree=.",
            "-c",
            "core.fsmonitor=false",
        ]);
    Ok(cmd)
}

pub fn choices(path: &Path) -> anyhow::Result<(Branch, Vec<Choice>)> {
    let head = current(path);
    match &head {
        Branch::Named(_) | Branch::Detached => {}
        Branch::MissingGit => anyhow::bail!("未找到 Git，请检查安装和 PATH"),
        Branch::NoRepository => anyhow::bail!("该目录不是 Git 仓库"),
        _ => anyhow::bail!("无法读取当前分支，请检查项目目录和访问权限"),
    }
    let out = git(path)?
        .args([
            "for-each-ref",
            "--sort=refname",
            "--format=%(refname)%00%(symref)",
            "refs/heads",
            "refs/remotes",
        ])
        .output()?;
    anyhow::ensure!(out.status.success(), "无法读取 Git 分支列表");
    let mut rows = Vec::new();
    let mut locals = std::collections::HashSet::new();
    for line in out.stdout.split(|b| *b == b'\n') {
        let Ok(line) = std::str::from_utf8(line) else {
            continue;
        };
        let Some((reference, "")) = line.trim_end_matches('\r').split_once('\0') else {
            continue;
        };
        let (name, remote, blocked) = if let Some(name) = reference.strip_prefix("refs/heads/") {
            locals.insert(name);
            (
                name,
                false,
                matches!(&head,Branch::Named(n) if n==name).then_some("当前分支"),
            )
        } else if let Some(name) = reference.strip_prefix("refs/remotes/") {
            let Some((_, local)) = name.split_once('/') else {
                continue;
            };
            (name, true, locals.contains(local).then_some("本地已存在"))
        } else {
            continue;
        };
        rows.push(Choice {
            reference: reference.into(),
            name: name.into(),
            remote,
            blocked,
        });
    }
    Ok((head, rows))
}

/// Re-check the exact ref immediately before switching. Never force, stash or reset.
pub fn switch(path: &Path, expected: &Branch, reference: &str) -> anyhow::Result<Branch> {
    let (head, rows) = choices(path)?;
    anyhow::ensure!(&head == expected, "当前分支已变化，请刷新列表");
    let choice = rows
        .iter()
        .find(|r| r.reference == reference)
        .ok_or_else(|| anyhow::anyhow!("分支已不存在，请刷新列表"))?;
    if let Some(reason) = choice.blocked {
        anyhow::bail!(reason)
    }
    let mut cmd = git(path)?;
    cmd.args(["switch", "--no-guess", "--no-overwrite-ignore"]);
    if choice.remote {
        let (_, local) = choice.name.split_once('/').unwrap();
        cmd.args(["--track", "-c", local, "--", reference]);
    } else {
        cmd.args(["--", &choice.name]);
    }
    let out = cmd.output()?;
    anyhow::ensure!(
        out.status.success(),
        "切换失败，请检查本地修改、分支占用或远程跟踪配置"
    );
    Ok(current(path))
}

#[derive(Clone, Debug, Default)]
pub struct Status {
    // Porcelain v2 includes HEAD, per-file index object IDs, modes and both names.
    snapshot: Vec<u8>,
    stamps: Vec<index::Stamp>,
    local_oid: String,
    target_oid: Option<String>,
    pub upstream: Option<String>,
    pub ahead: usize,
    pub behind: usize,
    pub staged: usize,
    pub modified: usize,
    pub untracked: usize,
    pub conflicts: usize,
    pub changes: Vec<Change>,
}

/// Local display only. A tracked file may have both index and worktree changes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Change {
    pub xy: [u8; 2],
    pub path: String,
    pub original: Option<String>,
}

impl Change {
    pub fn can_preview(&self) -> bool {
        !matches!(&self.xy, b"??" | b"AA" | b"DD" | [b'U', _] | [_, b'U']) && self.safe_path()
    }

    fn safe_path(&self) -> bool {
        std::iter::once(&self.path)
            .chain(self.original.iter())
            .all(|name| {
                !name.is_empty()
                    && !name.contains('�')
                    && Path::new(name)
                        .components()
                        .all(|part| matches!(part, std::path::Component::Normal(_)))
            })
    }
}

/// Display-only data. Never include file contents in the command response.
#[derive(Default)]
pub struct Diff {
    pub staged: Vec<String>,
    pub working: Vec<String>,
    pub truncated: bool,
}

pub fn preview(path: &Path, change: &Change) -> anyhow::Result<Diff> {
    anyhow::ensure!(change.can_preview(), "此项不支持预览");
    anyhow::ensure!(status(path)?.changes.contains(change), "变更已失效");
    let mut diff = Diff::default();
    if change.xy[0] != b'.' {
        diff.staged = read_diff(path, change, true, &mut diff.truncated)?;
    }
    if change.xy[1] != b'.' {
        diff.working = read_diff(path, change, false, &mut diff.truncated)?;
    }
    Ok(diff)
}

fn read_diff(
    path: &Path,
    change: &Change,
    cached: bool,
    truncated: &mut bool,
) -> anyhow::Result<Vec<String>> {
    use std::{io::Read, process::Stdio};
    const MAX_BYTES: usize = 32 * 1024;
    const MAX_LINES: usize = 160;
    let mut cmd = git(path)?;
    cmd.args([
        "--literal-pathspecs",
        "--no-optional-locks",
        "diff",
        "--no-ext-diff",
        "--no-textconv",
        "--no-color",
        "--submodule=short",
        "--unified=3",
    ]);
    if cached {
        cmd.arg("--cached");
    }
    cmd.arg("--").arg(&change.path);
    if change.xy[if cached { 0 } else { 1 }] == b'R'
        && let Some(old) = &change.original
    {
        cmd.arg(old);
    }
    let mut child = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    let mut bytes = Vec::new();
    let read = child
        .stdout
        .take()
        .unwrap()
        .take(MAX_BYTES as u64 + 1)
        .read_to_end(&mut bytes);
    let overflow = bytes.len() > MAX_BYTES;
    if overflow || read.is_err() {
        let _ = child.kill();
    }
    let exit = child.wait()?;
    read?;
    anyhow::ensure!(overflow || exit.success(), "读取差异失败");
    bytes.truncate(MAX_BYTES);
    let raw = String::from_utf8_lossy(&bytes);
    *truncated |= overflow || raw.lines().nth(MAX_LINES).is_some();
    Ok(raw
        .lines()
        .take(MAX_LINES)
        .map(|line| display_path(line.replace('\t', "    ").as_bytes()))
        .collect())
}

fn display_path(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).replace(
        |c: char| c.is_control() || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}'),
        "�",
    )
}

fn parse_status(bytes: &[u8]) -> Status {
    let mut status = Status::default();
    let mut records = bytes.split(|b| *b == 0);
    while let Some(row) = records.next() {
        if let Some(oid) = row.strip_prefix(b"# branch.oid ") {
            status.local_oid = String::from_utf8_lossy(oid).into_owned();
        } else if let Some(name) = row.strip_prefix(b"# branch.upstream ") {
            status.upstream = Some(String::from_utf8_lossy(name).into_owned());
        } else if let Some(counts) = row.strip_prefix(b"# branch.ab +") {
            if let Some((ahead, behind)) = std::str::from_utf8(counts)
                .ok()
                .and_then(|s| s.split_once(" -"))
            {
                status.ahead = ahead.parse().unwrap_or_default();
                status.behind = behind.parse().unwrap_or_default();
            }
        } else if row.starts_with(b"? ") {
            status.untracked += 1;
            status.changes.push(Change {
                xy: *b"??",
                path: display_path(&row[2..]),
                original: None,
            });
        } else if row.starts_with(b"u ") {
            status.conflicts += 1;
            if let Some(path) = row.splitn(11, |b| *b == b' ').nth(10) {
                status.changes.push(Change {
                    xy: [row[2], row[3]],
                    path: display_path(path),
                    original: None,
                });
            }
        } else if (row.starts_with(b"1 ") || row.starts_with(b"2 ")) && row.len() > 3 {
            if row[2] != b'.' {
                status.staged += 1
            }
            if row[3] != b'.' {
                status.modified += 1
            }
            // Porcelain v2 -z keeps spaces in paths and emits the source as a
            // separate NUL-delimited record for renames and copies.
            let (fields, original) = if row[0] == b'2' {
                (9, records.next().map(display_path))
            } else {
                (8, None)
            };
            if let Some(path) = row.splitn(fields + 1, |b| *b == b' ').nth(fields) {
                status.changes.push(Change {
                    xy: [row[2], row[3]],
                    path: display_path(path),
                    original,
                });
            }
        }
    }
    status
}

/// Compact prompt information, without generating index-edit stamps or fetching.
#[derive(Debug,PartialEq,Eq,Default)]
pub struct TerminalSummary {
    pub branch:String,
    pub staged:usize,
    pub modified:usize,
    pub untracked:usize,
    pub conflicts:usize,
    pub ahead:usize,
    pub behind:usize,
}
pub fn terminal_summary(path: &Path) -> Option<TerminalSummary> {
    let root = path.ancestors().find(|p| p.join(".git").exists())?;
    let out = git(root)
        .ok()?
        .args([
            "--no-optional-locks",
            "status",
            "--porcelain=v2",
            "--branch",
            "-z",
            "--untracked-files=normal",
            "--ignore-submodules=all",
        ])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let head = out
        .stdout
        .split(|&b| b == 0)
        .find_map(|row| row.strip_prefix(b"# branch.head "))?;
    let head = std::str::from_utf8(head).ok()?;
    if head.is_empty() || head.contains(char::is_control) {
        return None;
    }
    let s = parse_status(&out.stdout);
    Some(TerminalSummary {
        branch: if head=="(detached)" {format!("HEAD @ {}",s.local_oid.chars().take(8).collect::<String>())} else {head.to_owned()},
        staged:s.staged,modified:s.modified,untracked:s.untracked,conflicts:s.conflicts,ahead:s.ahead,behind:s.behind,
    })
}

pub fn status(path: &Path) -> anyhow::Result<Status> {
    let out = git(path)?
        .args([
            "--no-optional-locks",
            "status",
            "--porcelain=v2",
            "--branch",
            "-z",
            "--untracked-files=all",
        ])
        .output()?;
    anyhow::ensure!(out.status.success(), "无法读取工作区状态");
    let mut result = parse_status(&out.stdout);
    result.snapshot = out.stdout;
    result.stamps = result
        .changes
        .iter()
        .map(|row| index::stamp(path, row))
        .collect();
    if result.behind > 0 && result.ahead == 0 && result.upstream.is_some() {
        let target = git(path)?
            .args(["rev-parse", "--verify", "@{upstream}^{commit}"])
            .output()?;
        if target.status.success() {
            let oid = std::str::from_utf8(&target.stdout)?.trim();
            if matches!(oid.len(), 40 | 64) && oid.bytes().all(|c| c.is_ascii_hexdigit()) {
                result.target_oid = Some(oid.into());
            }
        }
    }
    Ok(result)
}

impl Status {
    pub fn can_advance(&self) -> bool {
        self.target_oid.is_some()
            && self.ahead == 0
            && self.behind > 0
            && self.staged == 0
            && self.modified == 0
            && self.conflicts == 0
    }
}

/// Only the exact upstream commit the user reviewed may be applied.
pub fn advance(path: &Path, head: &Branch, reviewed: &Status) -> anyhow::Result<Branch> {
    anyhow::ensure!(
        reviewed.can_advance() && matches!(head, Branch::Named(_)),
        "当前分支无法快进"
    );
    let live = status(path)?;
    anyhow::ensure!(
        live.can_advance()
            && live.local_oid == reviewed.local_oid
            && live.upstream == reviewed.upstream
            && live.target_oid == reviewed.target_oid
            && &current(path) == head,
        "分支或文件已变化，请刷新后重试"
    );
    let out = git(path)?
        .args([
            "merge",
            "--ff-only",
            "--no-overwrite-ignore",
            "--no-autostash",
            "--",
            live.target_oid.as_deref().unwrap(),
        ])
        .stdin(std::process::Stdio::null())
        .output()?;
    anyhow::ensure!(out.status.success(), "快进失败，请检查文件冲突和分支状态");
    Ok(current(path))
}

/// Explicit user action only. Fetch remote refs without merging or touching FETCH_HEAD.
pub fn fetch(path: &Path) -> anyhow::Result<()> {
    let remotes = git(path)?.arg("remote").output()?;
    anyhow::ensure!(
        remotes.status.success() && !remotes.stdout.is_empty(),
        "此项目没有可用的远程仓库"
    );
    let out = git(path)?
        .env("GCM_INTERACTIVE", "never")
        .args([
            "-c",
            "http.lowSpeedLimit=1",
            "-c",
            "http.lowSpeedTime=30",
            "fetch",
            "--all",
            "--no-write-fetch-head",
            "--no-recurse-submodules",
            "--quiet",
        ])
        .stdin(std::process::Stdio::null())
        .output()?;
    anyhow::ensure!(
        out.status.success(),
        "部分或全部远程更新失败，请检查网络、权限和 Git 凭据"
    );
    Ok(())
}
#[test]
fn terminal_summary_in_subdirectory() -> anyhow::Result<()> {
    if Command::new("git").arg("--version").output().is_err() {
        return Ok(());
    }
    let dir = tempfile::tempdir()?;
    let path = dir.path();
    assert!(Command::new("git")
        .arg("-C")
        .arg(path)
        .args(["init", "-q", "-b", "main"])
        .status()?
        .success());
    let sub = path.join("nested");
    std::fs::create_dir(&sub)?;
    std::fs::write(sub.join("test.txt"), "test")?;
    assert_eq!(terminal_summary(&sub), Some(TerminalSummary {branch:"main".into(),untracked:1,..Default::default()}));
    Ok(())
}

#[test]
fn previews_are_literal_bounded_and_read_only() -> anyhow::Result<()> {
    if Command::new("git").arg("--version").output().is_err() {
        return Ok(());
    }
    let dir = tempfile::tempdir()?;
    let path = dir.path();
    assert!(
        Command::new("git")
            .arg("-C")
            .arg(path)
            .args(["init", "-q"])
            .status()?
            .success()
    );
    let name = "[a].txt";
    let file = path.join(name);
    std::fs::write(&file, "staged\n")?;
    std::fs::write(path.join("a.txt"), "unrelated\n")?;
    std::fs::write(path.join("other.txt"), "untracked\n")?;
    assert!(
        git(path)?
            .args(["--literal-pathspecs", "add", "--", name, "a.txt"])
            .status()?
            .success()
    );
    std::fs::write(&file, "working\n")?;
    let state = status(path)?;
    let selected = state.changes.iter().find(|row| row.path == name).unwrap();
    let unknown = state
        .changes
        .iter()
        .find(|row| row.path == "other.txt")
        .unwrap();
    assert!(preview(path, unknown).is_err());
    let before = std::fs::read(path.join(".git/index"))?;
    let diff = preview(path, selected)?;
    assert!(diff.staged.iter().any(|line| line == "+staged"));
    assert!(!diff.staged.iter().any(|line| line.contains("unrelated")));
    assert!(diff.working.iter().any(|line| line == "+working"));
    assert!(!diff.truncated);
    std::fs::write(&file, "long\n".repeat(500))?;
    let lines = preview(path, selected)?;
    assert!(lines.truncated && lines.working.len() == 160);
    std::fs::write(&file, "x".repeat(100_000))?;
    let bytes = preview(path, selected)?;
    assert!(bytes.truncated && bytes.working.join("\n").len() <= 32 * 1024);
    assert_eq!(before, std::fs::read(path.join(".git/index"))?);
    std::fs::write(&file, "staged\n")?;
    assert!(preview(path, selected).is_err());
    Ok(())
}

#[test]
fn status_paths_preserve_spaces_and_modes() {
    let s = parse_status(
        concat!(
            "1 MM N... 100644 100644 100644 abc def src/a b.rs\0",
            "2 R. N... 100644 100644 100644 abc def R100 新 文件\0? old\0",
            "u UU N... 100644 100644 100644 100644 aaa bbb ccc conflict.txt\0",
            "? folder/\0? multi\nline\0",
        )
        .as_bytes(),
    );
    assert_eq!(s.changes.len(), 5);
    assert_eq!(s.changes[0].xy, *b"MM");
    assert_eq!(s.changes[0].path, "src/a b.rs");
    assert_eq!(s.changes[1].path, "新 文件");
    assert_eq!(s.changes[1].original.as_deref(), Some("? old"));
    assert_eq!(s.changes[2].path, "conflict.txt");
    assert_eq!(s.changes[3].path, "folder/");
    assert_eq!(s.changes[4].path, "multi�line");
    assert_eq!(s.untracked, 2);
}

#[test]
fn status_counts_renames_and_conflicts() {
    let s=parse_status(b"# branch.upstream origin/main\0# branch.ab +5 -2\02 RM new\0? old\0u UU file\0? x\01 .M another\0");
    assert_eq!(s.upstream.as_deref(), Some("origin/main"));
    assert_eq!(
        (
            s.ahead,
            s.behind,
            s.staged,
            s.modified,
            s.conflicts,
            s.untracked
        ),
        (5, 2, 1, 2, 1, 1)
    );
}

#[test]
fn switch_validates_refs_and_preserves_changes() -> anyhow::Result<()> {
    if Command::new("git").arg("--version").output().is_err() {
        return Ok(());
    }
    let dir = tempfile::tempdir()?;
    let path = dir.path();
    let run = |args: &[&str]| {
        let mut cmd = Command::new("git");
        cmd.arg("-C")
            .arg(path)
            .args([
                "-c",
                "user.name=Test",
                "-c",
                "user.email=test@example.invalid",
                "-c",
                "commit.gpgsign=false",
                "-c",
                "core.hooksPath=.no-hooks",
            ])
            .args(args);
        let out = cmd.output().unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
    };
    run(&["init", "-q", "-b", "main"]);
    let file = path.join("note.txt");
    std::fs::write(&file, "base")?;
    run(&["add", "note.txt"]);
    run(&["commit", "-qm", "base"]);
    run(&["branch", "feature/demo"]);
    assert!(fetch(path).is_err());
    run(&["remote", "add", "origin", "."]);
    run(&["update-ref", "refs/remotes/origin/release", "HEAD"]);
    run(&["update-ref", "refs/remotes/origin/main", "HEAD"]);
    run(&[
        "symbolic-ref",
        "refs/remotes/origin/HEAD",
        "refs/remotes/origin/main",
    ]);
    std::fs::write(&file, "updated")?;
    run(&["commit", "-qam", "updated"]);
    let (head, rows) = choices(path)?;
    assert_eq!(rows.len(), 4);
    for name in [
        "refs/heads/main",
        "refs/remotes/origin/main",
        "refs/heads/unknown",
        "--force",
    ] {
        assert!(switch(path, &head, name).is_err());
    }
    std::fs::write(&file, "unsaved")?;
    assert!(switch(path, &head, "refs/heads/feature/demo").is_err());
    assert_eq!(std::fs::read_to_string(&file)?, "unsaved");
    assert_eq!(status(path)?.modified, 1);
    std::fs::write(&file, "updated")?;
    let next = switch(path, &head, "refs/heads/feature/demo")?;
    assert_eq!(next, Branch::Named("feature/demo".into()));
    assert!(switch(path, &head, "refs/remotes/origin/release").is_err());
    assert_eq!(
        switch(path, &next, "refs/remotes/origin/release")?,
        Branch::Named("release".into())
    );
    run(&["branch", "remote-test"]);
    let before = std::fs::read(&file)?;
    fetch(path)?;
    assert!(
        choices(path)?
            .1
            .iter()
            .any(|r| r.name == "origin/remote-test")
    );
    assert_eq!(current(path), Branch::Named("release".into()));
    assert_eq!(std::fs::read(&file)?, before);
    assert_eq!(status(path)?.upstream.as_deref(), Some("origin/release"));
    run(&["branch", "--set-upstream-to=origin/main", "release"]);
    let expected = Branch::Named("release".into());
    let plan = status(path)?;
    assert!(plan.can_advance());
    std::fs::write(&file, "local edit")?;
    assert!(advance(path, &expected, &plan).is_err());
    assert_eq!(std::fs::read_to_string(&file)?, "local edit");
    std::fs::write(&file, &before)?;
    assert_eq!(advance(path, &expected, &plan)?, expected);
    assert_eq!(std::fs::read_to_string(&file)?, "updated");
    assert!(!status(path)?.can_advance());
    assert!(advance(path, &expected, &plan).is_err());
    Ok(())
}
