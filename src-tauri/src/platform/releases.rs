use semver::Version;
use serde::{Deserialize, Serialize};
use std::{process::Command, time::Duration};
use tauri::AppHandle;

const PROJECT_URL: &str = "https://github.com/vito2088/ai-assistant";
const RELEASES_URL: &str = "https://github.com/vito2088/ai-assistant/releases/latest";
const RELEASE_API: &str = "https://api.github.com/repos/vito2088/ai-assistant/releases/latest";

#[derive(Deserialize)]
struct GitHubRelease {
    tag_name: String,
    draft: bool,
    prerelease: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct UpdateStatus {
    latest_version: String,
    available: bool,
}

fn compare_release(current: &Version, release: GitHubRelease) -> Result<UpdateStatus, String> {
    let tag = release.tag_name.strip_prefix('v').unwrap_or(&release.tag_name);
    let latest = Version::parse(tag).map_err(|_| "invalid_release")?;
    if release.draft || release.prerelease || !latest.pre.is_empty() {
        return Err("invalid_release".into());
    }
    Ok(UpdateStatus {
        available: latest.cmp_precedence(current).is_gt(),
        latest_version: latest.to_string(),
    })
}

#[tauri::command]
pub(crate) async fn check_for_update(app: AppHandle) -> Result<UpdateStatus, String> {
    let client = reqwest::Client::builder()
        .user_agent("my-assistant-release-check")
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(Duration::from_secs(5))
        .timeout(Duration::from_secs(12))
        .build()
        .map_err(|_| "github_unavailable")?;
    let response = client
        .get(RELEASE_API)
        .header(reqwest::header::ACCEPT, "application/vnd.github+json")
        .send()
        .await
        .map_err(|_| "github_unavailable")?;
    match response.status().as_u16() {
        200 => {}
        403 | 429 => return Err("github_rate_limited".into()),
        404 => return Err("invalid_release".into()),
        _ => return Err("github_unavailable".into()),
    }
    let release = response.json().await.map_err(|_| "invalid_release")?;
    compare_release(&app.package_info().version, release)
}

fn open_github_page(url: &str) -> Result<(), String> {
    #[cfg(windows)]
    let mut command = Command::new("explorer.exe");
    #[cfg(target_os = "macos")]
    let mut command = Command::new("open");
    #[cfg(not(any(windows, target_os = "macos")))]
    let mut command = Command::new("xdg-open");
    command.arg(url).spawn().map(|_| ()).map_err(|e| e.to_string())
}

#[tauri::command]
pub(crate) fn open_project_repository() -> Result<(), String> {
    open_github_page(PROJECT_URL)
}

#[tauri::command]
pub(crate) fn open_latest_release() -> Result<(), String> {
    open_github_page(RELEASES_URL)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn release(tag: &str) -> GitHubRelease {
        GitHubRelease { tag_name: tag.into(), draft: false, prerelease: false }
    }

    #[test]
    fn compares_semantic_versions_and_rejects_unpublished_releases() {
        let current = Version::parse("0.2.9").unwrap();
        let update = compare_release(&current, release("v0.2.10")).unwrap();
        assert!(update.available);
        assert_eq!(update.latest_version, "0.2.10");
        assert!(!compare_release(&current, release("0.2.9+build.1")).unwrap().available);
        assert!(!compare_release(&current, release("v0.2.8")).unwrap().available);
        assert!(compare_release(&current, release("v0.3.0-beta.1")).is_err());
        assert!(compare_release(&current, release("latest")).is_err());
        assert!(compare_release(&current, GitHubRelease { draft: true, ..release("v0.3.0") }).is_err());
    }
}
