use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use tauri::AppHandle;

pub(super) fn local_project(conn: &Connection, id: i64) -> Result<(String, PathBuf), String> {
    let computer_id = crate::current_computer_id(conn)?;
    let (name, directory): (String, String) = conn
        .query_row(
            "SELECT name,target FROM launchers WHERE id=?1 AND computer_id=?2 AND kind='project' AND deleted_at IS NULL",
            params![id, computer_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()
        .map_err(|error| error.to_string())?
        .ok_or("项目不存在或不属于当前电脑")?;
    let directory = PathBuf::from(directory);
    if !directory.is_dir() {
        return Err("项目文件夹不存在，请检查项目路径".into());
    }
    Ok((name, directory))
}

fn project_directory(conn: &Connection, id: i64) -> Result<PathBuf, String> {
    local_project(conn, id).map(|(_, directory)| directory)
}

#[tauri::command]
pub(crate) async fn open_workbench_project(
    app: AppHandle,
    id: i64,
) -> Result<crate::code_editor::Workspace, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let conn = crate::db(&app)?;
        let folder = project_directory(&conn, id)?;
        let folder = folder.to_str().ok_or("项目路径不是 UTF-8 文本")?;
        let workspace = crate::code_editor::read_workspace(folder)?;
        crate::mark_launcher_opened(&conn, id)?;
        Ok(workspace)
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub(crate) fn open_project_folder(app: AppHandle, id: i64) -> Result<(), String> {
    let directory = project_directory(&crate::db(&app)?, id)?;
    folder_command(&directory)
        .spawn()
        .map_err(|error| format!("打开文件夹失败：{error}"))?;
    Ok(())
}

pub(super) fn folder_command(directory: &Path) -> Command {
    #[cfg(windows)]
    let program = "explorer.exe";
    #[cfg(target_os = "macos")]
    let program = "open";
    #[cfg(all(not(windows), not(target_os = "macos")))]
    let program = "xdg-open";
    let mut command = Command::new(program);
    command.arg(directory);
    command
}

#[derive(Serialize)]
pub(crate) struct GitHead {
    name: String,
    detached: bool,
}

#[derive(Serialize)]
pub(crate) struct GitBranch {
    name: String,
    reference: String,
    remote: bool,
}

#[derive(Serialize)]
pub(crate) struct GitBranchList {
    head: GitHead,
    branches: Vec<GitBranch>,
}

fn git(directory: &Path, args: &[&str]) -> Result<Output, String> {
    let mut command = Command::new("git");
    command
        .current_dir(directory)
        .args(args)
        .stdin(Stdio::null())
        .env("GIT_TERMINAL_PROMPT", "0")
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .env_remove("GIT_COMMON_DIR");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        use windows::Win32::System::Threading::CREATE_NO_WINDOW;
        command.creation_flags(CREATE_NO_WINDOW.0);
    }
    command.output().map_err(|error| {
        if error.kind() == std::io::ErrorKind::NotFound {
            "未找到 Git，请确认 Git 已安装并添加到 PATH".into()
        } else {
            error.to_string()
        }
    })
}

fn git_output(output: Output) -> Result<String, String> {
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let message = stderr.trim();
        if message.is_empty() {
            return Err(format!("Git 执行失败（{}）", output.status));
        }
        Err(message.into())
    }
}

fn require_worktree(directory: &Path) -> Result<(), String> {
    let inside = git_output(git(directory, &["rev-parse", "--is-inside-work-tree"])?)?;
    if inside.trim() != "true" {
        return Err("项目路径不在 Git 工作区中".into());
    }
    Ok(())
}

fn git_head(directory: &Path) -> Result<GitHead, String> {
    require_worktree(directory)?;
    let symbolic = git(directory, &["symbolic-ref", "--quiet", "HEAD"])?;
    if symbolic.status.code() == Some(1) {
        let commit = git_output(git(directory, &["rev-parse", "--short", "HEAD"])?)?;
        return Ok(GitHead {
            name: commit.trim().into(),
            detached: true,
        });
    }
    let reference = git_output(symbolic)?;
    let reference = reference.trim();
    Ok(GitHead {
        name: reference
            .strip_prefix("refs/heads/")
            .unwrap_or(reference)
            .into(),
        detached: false,
    })
}

pub(super) fn git_branches(directory: &Path) -> Result<Vec<GitBranch>, String> {
    let refs = git_output(git(
        directory,
        &[
            "for-each-ref",
            "--sort=refname",
            "--format=%(refname)%00%(symref)",
            "refs/heads",
            "refs/remotes",
        ],
    )?)?;
    Ok(refs
        .lines()
        .filter_map(|line| {
            let (reference, symbolic) = line.split_once('\0')?;
            if !symbolic.is_empty() {
                return None;
            }
            let (name, remote) = if let Some(name) = reference.strip_prefix("refs/heads/") {
                (name, false)
            } else {
                let name = reference.strip_prefix("refs/remotes/")?;
                // A local branch and its tracking ref are separate entries.
                name.split_once('/')?;
                (name, true)
            };
            Some(GitBranch {
                name: name.into(),
                reference: reference.into(),
                remote,
            })
        })
        .collect())
}

fn switch_branch(directory: &Path, reference: &str) -> Result<(), String> {
    require_worktree(directory)?;
    let branch = git_branches(directory)?
        .into_iter()
        .find(|branch| branch.reference == reference)
        .ok_or("分支已不可用，请重新打开分支列表")?;
    let mut args = vec!["switch", "--no-guess", "--no-overwrite-ignore"];
    if branch.remote {
        args.extend(["--track", "--", &branch.reference]);
    } else {
        args.extend(["--", &branch.name]);
    }
    git_output(git(directory, &args)?)?;
    Ok(())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct GitStatus {
    head: GitHead,
    upstream: Option<String>,
    ahead: u64,
    behind: u64,
    changes: Vec<GitChange>,
    index_token: Option<String>,
}

#[derive(Serialize)]
struct GitChange {
    index: char,
    worktree: char,
    path: String,
}

fn git_changes(directory: &Path) -> Result<Vec<GitChange>, String> {
    let status = git_output(git(
        directory,
        &[
            "--no-optional-locks",
            "-c",
            "core.fsmonitor=false",
            "status",
            "--porcelain=v1",
            "-z",
            "--untracked-files=all",
        ],
    )?)?;
    let mut entries = status.split_terminator('\0');
    let mut changes = Vec::new();
    while let Some(entry) = entries.next() {
        let Some(path) = entry.get(3..) else { continue };
        let index = entry.as_bytes()[0] as char;
        let worktree = entry.as_bytes()[1] as char;
        let path = if matches!(index, 'R' | 'C') || matches!(worktree, 'R' | 'C') {
            format!("{} → {path}", entries.next().unwrap_or(""))
        } else {
            path.into()
        };
        changes.push(GitChange {
            index,
            worktree,
            path,
        });
    }
    Ok(changes)
}

#[derive(Serialize)]
pub(crate) struct TerminalGitStatus {
    head: GitHead,
    staged: usize,
    unstaged: usize,
    untracked: usize,
    conflicts: usize,
}

pub(super) fn terminal_git_summary(directory: &Path) -> Result<Option<TerminalGitStatus>, String> {
    // Read HEAD and changes in one process and avoid taking the index lock while a command runs.
    let status = git(
        directory,
        &[
            "--no-optional-locks",
            "-c",
            "core.fsmonitor=false",
            "status",
            "--porcelain=v2",
            "-z",
            "--branch",
            "--no-ahead-behind",
            "--untracked-files=all",
        ],
    )?;
    if !status.status.success() {
        return Ok(None);
    }
    let output = String::from_utf8_lossy(&status.stdout);
    Ok(parse_terminal_status(&output))
}

fn parse_terminal_status(output: &str) -> Option<TerminalGitStatus> {
    let mut entries = output.split_terminator('\0');
    let oid = entries.next()?.strip_prefix("# branch.oid ")?;
    let branch = entries.next()?.strip_prefix("# branch.head ")?;
    let detached = branch == "(detached)";
    let mut summary = TerminalGitStatus {
        head: GitHead {
            name: if detached { oid.get(..8)? } else { branch }.into(),
            detached,
        },
        staged: 0,
        unstaged: 0,
        untracked: 0,
        conflicts: 0,
    };
    while let Some(entry) = entries.next() {
        match entry.as_bytes() {
            [b'?', ..] => summary.untracked += 1,
            [b'u', ..] => summary.conflicts += 1,
            [kind @ (b'1' | b'2'), b' ', index, worktree, ..] => {
                summary.staged += usize::from(*index != b'.');
                summary.unstaged += usize::from(*worktree != b'.');
                if *kind == b'2' {
                    entries.next(); // Original filename in a rename/copy record.
                }
            }
            _ => {}
        }
    }
    Some(summary)
}

fn project_status(directory: &Path) -> Result<GitStatus, String> {
    let head = git_head(directory)?;
    let changes = git_changes(directory)?;
    let (upstream, ahead, behind) = if head.detached {
        (None, 0, 0)
    } else {
        let upstream = git_output(git(
            directory,
            &[
                "rev-parse",
                "--abbrev-ref",
                "--symbolic-full-name",
                "@{upstream}",
            ],
        )?)
        .ok();
        if let Some(upstream) = upstream {
            let counts = git_output(git(
                directory,
                &["rev-list", "--left-right", "--count", "HEAD...@{upstream}"],
            )?)?;
            let mut counts = counts.split_whitespace();
            let ahead = counts
                .next()
                .and_then(|count| count.parse().ok())
                .ok_or("无法读取 Git 分支比较结果")?;
            let behind = counts
                .next()
                .and_then(|count| count.parse().ok())
                .ok_or("无法读取 Git 分支比较结果")?;
            (Some(upstream.trim().into()), ahead, behind)
        } else {
            (None, 0, 0)
        }
    };
    let index_token = if changes
        .iter()
        .any(|change| !matches!(change.index, ' ' | '?'))
    {
        git_index_token(directory, &head).ok()
    } else {
        None
    };
    Ok(GitStatus {
        head,
        upstream,
        ahead,
        behind,
        changes,
        index_token,
    })
}

fn git_index_token(directory: &Path, head: &GitHead) -> Result<String, String> {
    let tree = git_output(git(directory, &["write-tree"])?)?;
    let commit =
        git_output(git(directory, &["rev-parse", "--verify", "HEAD"])?).unwrap_or_default();
    Ok(format!(
        "{}:{}:{}:{}",
        head.detached,
        head.name,
        commit.trim(),
        tree.trim()
    ))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum GitUpdate {
    Fetch,
    Pull,
    Stage,
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub(crate) struct FetchResult {
    added: usize,
    updated: usize,
    failed: Vec<(String, String)>,
    succeeded: bool,
}

fn tracking_refs(directory: &Path) -> Result<std::collections::BTreeMap<String, String>, String> {
    let refs = git_output(git(
        directory,
        &[
            "for-each-ref",
            "--format=%(refname)%00%(objectname)%00%(symref)",
            "refs/remotes",
            "refs/tags",
        ],
    )?)?;
    Ok(refs
        .lines()
        .filter_map(|line| {
            let (name, rest) = line.split_once('\0')?;
            let (oid, symbolic) = rest.split_once('\0')?;
            symbolic
                .is_empty()
                .then(|| (name.to_owned(), oid.to_owned()))
        })
        .collect())
}

fn fetch_remotes(directory: &Path) -> Result<FetchResult, String> {
    let remotes = git_output(git(directory, &["remote"])?)?;
    let before = tracking_refs(directory)?;
    let mut failed = Vec::new();
    let mut succeeded = false;
    for remote in remotes.lines().filter(|name| !name.is_empty()) {
        let skip = git(
            directory,
            &[
                "config",
                "--bool",
                "--get",
                &format!("remote.{remote}.skipDefaultUpdate"),
            ],
        )?;
        if skip.stdout.starts_with(b"true") {
            continue;
        }
        // Fetch separately so an unavailable mirror doesn't hide successful updates.
        let output = git(directory, &["fetch", "--no-write-fetch-head", "--", remote])?;
        if output.status.success() {
            succeeded = true;
            continue;
        }
        let detail = String::from_utf8_lossy(&output.stderr).to_ascii_lowercase();
        let reason = if [
            "authentication",
            "permission denied",
            "could not read username",
            "terminal prompts disabled",
            "403",
            "401",
        ]
        .iter()
        .any(|part| detail.contains(part))
        {
            "请检查 Git 凭据和仓库访问权限"
        } else if [
            "could not resolve",
            "timed out",
            "failed to connect",
            "connection reset",
            "unable to access",
        ]
        .iter()
        .any(|part| detail.contains(part))
        {
            "请检查网络、代理和远程地址"
        } else if detail.contains("cannot lock ref") || detail.contains("another git process") {
            "远程引用被占用或冲突，请检查后重试"
        } else {
            "获取失败，请检查远程配置和仓库权限"
        };
        failed.push((remote.into(), reason.into()));
    }
    if !succeeded && failed.is_empty() {
        return Err("项目没有可获取的远程仓库".into());
    }
    let after = tracking_refs(directory)?;
    let mut result = FetchResult {
        added: 0,
        updated: 0,
        failed,
        succeeded,
    };
    for (name, oid) in after {
        match before.get(&name) {
            None => result.added += 1,
            Some(old) if *old != oid => result.updated += 1,
            _ => {}
        }
    }
    Ok(result)
}

fn update_project_git(directory: &Path, action: GitUpdate) -> Result<Option<FetchResult>, String> {
    require_worktree(directory)?;
    match action {
        GitUpdate::Fetch => return fetch_remotes(directory).map(Some),
        GitUpdate::Pull => {
            let head = git_head(directory)?;
            if head.detached {
                return Err("请先切换到要拉取的本地分支".into());
            }
            let remote_key = format!("branch.{}.remote", head.name);
            let remote = git_output(git(directory, &["config", "--get", &remote_key])?)
                .map_err(|_| "当前分支没有配置上游分支")?;
            let remote = remote.trim();
            if remote != "." {
                git_output(git(directory, &["fetch", "--", remote])?)?;
            }
            let current = git_head(directory)?;
            if current.detached || current.name != head.name {
                return Err("当前分支已变更，请刷新后重试".into());
            }
            git_output(git(
                directory,
                &[
                    "merge",
                    "--ff-only",
                    "--no-overwrite-ignore",
                    "--",
                    "@{upstream}",
                ],
            )?)?;
        }
        GitUpdate::Stage => {
            git_output(git(directory, &["add", "--all"])?)?;
        }
    }
    Ok(None)
}

#[derive(Serialize)]
pub(crate) struct GitSummaryInput {
    diff: String,
    truncated: bool,
}

fn check_git_index(directory: &Path, expected: &str) -> Result<(), String> {
    let head = git_head(directory)?;
    if git_index_token(directory, &head)? != expected {
        return Err("暂存区或当前分支已变更，请刷新后重试".into());
    }
    Ok(())
}

fn commit_staged(directory: &Path, message: &str, expected: &str) -> Result<(), String> {
    let message = message.trim();
    if message.is_empty() || message.chars().count() > 4000 {
        return Err("提交说明需要在 1～4000 个字符之间".into());
    }
    check_git_index(directory, expected)?;
    git_output(git(directory, &["commit", "-m", message])?)?;
    Ok(())
}

#[tauri::command]
pub(crate) async fn project_git_status(app: AppHandle, id: i64) -> Result<GitStatus, String> {
    tauri::async_runtime::spawn_blocking(move || {
        project_status(&project_directory(&crate::db(&app)?, id)?)
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub(crate) async fn project_git_update(
    app: AppHandle,
    id: i64,
    action: GitUpdate,
) -> Result<Option<FetchResult>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        update_project_git(&project_directory(&crate::db(&app)?, id)?, action)
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub(crate) async fn project_git_summary_input(
    app: AppHandle,
    id: i64,
    expected: String,
) -> Result<GitSummaryInput, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let directory = project_directory(&crate::db(&app)?, id)?;
        check_git_index(&directory, &expected)?;
        let diff = git_output(git(
            &directory,
            &[
                "diff",
                "--cached",
                "--no-ext-diff",
                "--no-textconv",
                "--stat",
                "--patch",
                "--",
            ],
        )?)?;
        check_git_index(&directory, &expected)?;
        if diff.trim().is_empty() {
            return Err("请先暂存要提交的改动".into());
        }
        let limit = diff.char_indices().nth(28_000).map(|(offset, _)| offset);
        Ok(GitSummaryInput {
            diff: diff[..limit.unwrap_or(diff.len())].into(),
            truncated: limit.is_some(),
        })
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub(crate) async fn project_git_commit(
    app: AppHandle,
    id: i64,
    message: String,
    expected: String,
) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let directory = project_directory(&crate::db(&app)?, id)?;
        commit_staged(&directory, &message, &expected)
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub(crate) async fn project_git_heads(
    app: AppHandle,
    ids: Vec<i64>,
) -> Result<HashMap<i64, GitHead>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let conn = crate::db(&app)?;
        Ok(ids
            .into_iter()
            .filter_map(|id| {
                let directory = project_directory(&conn, id).ok()?;
                git_head(&directory).ok().map(|head| (id, head))
            })
            .collect())
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub(crate) async fn project_git_branches(app: AppHandle, id: i64) -> Result<GitBranchList, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let directory = project_directory(&crate::db(&app)?, id)?;
        Ok(GitBranchList {
            head: git_head(&directory)?,
            branches: git_branches(&directory)?,
        })
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub(crate) async fn switch_project_branch(
    app: AppHandle,
    id: i64,
    reference: String,
) -> Result<Option<GitHead>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let directory = project_directory(&crate::db(&app)?, id)?;
        switch_branch(&directory, &reference)?;
        Ok(git_head(&directory).ok())
    })
    .await
    .map_err(|error| error.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn run(directory: &Path, args: &[&str]) {
        git_output(git(directory, args).unwrap()).unwrap();
    }

    fn configure_author(directory: &Path) {
        run(directory, &["config", "user.name", "Workbench Test"]);
        run(
            directory,
            &["config", "user.email", "workbench@example.invalid"],
        );
        run(directory, &["config", "commit.gpgsign", "false"]);
    }

    #[test]
    fn terminal_status_handles_detached_head_conflicts_and_rename_paths() {
        let summary = parse_terminal_status(concat!(
            "# branch.oid abcdef0123456789\0# branch.head (detached)\0",
            "2 R. ... new\0? old\0u UU ... conflict\0? new file\0"
        ))
        .unwrap();
        assert!(summary.head.detached);
        assert_eq!(summary.head.name, "abcdef01");
        assert_eq!(
            (
                summary.staged,
                summary.unstaged,
                summary.untracked,
                summary.conflicts
            ),
            (1, 0, 1, 1)
        );
    }

    #[test]
    fn terminal_counts_staged_unstaged_and_untracked_files_but_excludes_ignores() {
        let repo = tempfile::tempdir().unwrap();
        let directory = repo.path();
        assert!(terminal_git_summary(directory).unwrap().is_none());
        run(directory, &["init", "-b", "main"]);
        configure_author(directory);
        fs::write(directory.join(".gitignore"), "*.cache\n").unwrap();
        run(directory, &["add", ".gitignore"]);
        run(directory, &["commit", "-m", "ignore cache"]);
        fs::write(directory.join("mixed"), "staged\n").unwrap();
        run(directory, &["add", "mixed"]);
        fs::write(directory.join("mixed"), "also modified\n").unwrap();
        fs::write(directory.join("untracked"), "\n").unwrap();
        fs::write(directory.join("ignored.cache"), "\n").unwrap();
        let summary = terminal_git_summary(directory).unwrap().unwrap();
        assert_eq!(summary.head.name, "main");
        assert_eq!(
            (
                summary.staged,
                summary.unstaged,
                summary.untracked,
                summary.conflicts
            ),
            (1, 1, 1, 0)
        );
    }

    #[test]
    fn switches_local_and_tracking_branches_without_overwriting_project_files() {
        let repo = tempfile::tempdir().unwrap();
        let directory = repo.path();
        run(directory, &["init", "-b", "main"]);
        assert_eq!(git_head(directory).unwrap().name, "main");
        configure_author(directory);
        fs::write(directory.join("tracked.txt"), "main\n").unwrap();
        fs::write(directory.join(".gitignore"), "/cache.txt\n").unwrap();
        run(directory, &["add", "."]);
        run(directory, &["commit", "-m", "main"]);
        run(directory, &["tag", "main"]);
        assert_eq!(git_head(directory).unwrap().name, "main");

        run(directory, &["switch", "-c", "feature"]);
        fs::write(directory.join("tracked.txt"), "feature\n").unwrap();
        fs::write(directory.join("cache.txt"), "feature cache\n").unwrap();
        run(directory, &["add", "tracked.txt"]);
        run(directory, &["add", "-f", "cache.txt"]);
        run(directory, &["commit", "-m", "feature"]);
        switch_branch(directory, "refs/heads/main").unwrap();
        assert_eq!(git_head(directory).unwrap().name, "main");

        fs::write(directory.join("tracked.txt"), "my edit\n").unwrap();
        assert!(!switch_branch(directory, "refs/heads/feature")
            .unwrap_err()
            .is_empty());
        assert_eq!(git_head(directory).unwrap().name, "main");
        assert_eq!(
            fs::read_to_string(directory.join("tracked.txt")).unwrap(),
            "my edit\n"
        );
        run(directory, &["restore", "tracked.txt"]);

        fs::write(directory.join("cache.txt"), "my cache\n").unwrap();
        assert!(!switch_branch(directory, "refs/heads/feature")
            .unwrap_err()
            .is_empty());
        assert_eq!(
            fs::read_to_string(directory.join("cache.txt")).unwrap(),
            "my cache\n"
        );
        fs::remove_file(directory.join("cache.txt")).unwrap();

        run(directory, &["remote", "add", "origin", "."]);
        run(
            directory,
            &[
                "update-ref",
                "refs/remotes/origin/feature",
                "refs/heads/feature",
            ],
        );
        run(
            directory,
            &[
                "update-ref",
                "refs/remotes/origin/release",
                "refs/heads/feature",
            ],
        );
        run(
            directory,
            &[
                "symbolic-ref",
                "refs/remotes/origin/HEAD",
                "refs/remotes/origin/feature",
            ],
        );
        let branches = git_branches(directory).unwrap();
        assert!(branches
            .iter()
            .any(|branch| branch.name == "origin/release" && branch.remote));
        assert!(branches
            .iter()
            .any(|branch| branch.name == "feature" && !branch.remote));
        assert!(branches
            .iter()
            .any(|branch| branch.name == "origin/feature" && branch.remote));
        assert!(!branches.iter().any(|branch| branch.name == "origin/HEAD"));
        assert!(switch_branch(directory, "refs/remotes/origin/feature").is_err());
        assert_eq!(git_head(directory).unwrap().name, "main");
        switch_branch(directory, "refs/remotes/origin/release").unwrap();
        assert_eq!(git_head(directory).unwrap().name, "release");
        let upstream =
            git_output(git(directory, &["config", "--get", "branch.release.merge"]).unwrap())
                .unwrap();
        assert_eq!(upstream.trim(), "refs/heads/release");

        run(directory, &["switch", "--detach", "HEAD"]);
        assert!(git_head(directory).unwrap().detached);
        assert!(git_head(directory.parent().unwrap()).is_err());
    }

    #[test]
    fn fetch_compares_upstream_pull_fast_forwards_and_commit_uses_the_reviewed_index() {
        let sandbox = tempfile::tempdir().unwrap();
        let root = sandbox.path();
        run(root, &["init", "--bare", "-b", "main", "remote"]);
        run(root, &["clone", "remote", "author"]);
        let author = root.join("author");
        configure_author(&author);
        run(&author, &["commit", "--allow-empty", "-m", "initial"]);
        run(&author, &["push", "-u", "origin", "main"]);
        run(root, &["clone", "remote", "local"]);
        let local = root.join("local");
        configure_author(&local);
        run(&author, &["commit", "--allow-empty", "-m", "remote update"]);
        run(&author, &["push"]);
        let result = fetch_remotes(&local).unwrap();
        assert_eq!((result.added, result.updated), (0, 1));
        assert!(result.failed.is_empty());
        run(&local, &["remote", "add", "broken", "../missing"]);
        let retry = fetch_remotes(&local).unwrap();
        assert_eq!((retry.added, retry.updated, retry.failed.len()), (0, 0, 1));
        let status = project_status(&local).unwrap();
        assert_eq!(status.upstream.as_deref(), Some("origin/main"));
        assert_eq!((status.ahead, status.behind), (0, 1));
        update_project_git(&local, GitUpdate::Pull).unwrap();
        assert_eq!(project_status(&local).unwrap().behind, 0);

        fs::write(local.join("task.txt"), "first").unwrap();
        update_project_git(&local, GitUpdate::Stage).unwrap();
        let outdated = project_status(&local).unwrap().index_token.unwrap();
        fs::write(local.join("task.txt"), "reviewed").unwrap();
        update_project_git(&local, GitUpdate::Stage).unwrap();
        assert!(commit_staged(&local, "stale preview", &outdated).is_err());
        let reviewed = project_status(&local).unwrap().index_token.unwrap();
        fs::write(local.join("task.txt"), "unstaged").unwrap();
        commit_staged(&local, "Reviewed content", &reviewed).unwrap();
        assert_eq!(
            git_output(git(&local, &["show", "HEAD:task.txt"]).unwrap()).unwrap(),
            "reviewed"
        );
        assert_eq!(
            fs::read_to_string(local.join("task.txt")).unwrap(),
            "unstaged"
        );

        run(
            &author,
            &["commit", "--allow-empty", "-m", "another remote update"],
        );
        run(&author, &["push"]);
        assert!(update_project_git(&local, GitUpdate::Pull).is_err());
        let status = project_status(&local).unwrap();
        assert_eq!((status.ahead, status.behind), (1, 1));
    }
}
