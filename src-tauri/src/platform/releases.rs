use semver::Version;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    path::{Path, PathBuf},
    process::Command,
    time::{Duration, Instant},
};
use tauri::{ipc::Channel, AppHandle, Manager, State, Webview};
use tokio::{fs, io::AsyncWriteExt, sync::Mutex};

const PROJECT_URL: &str = "https://github.com/vito2088/ai-assistant";
const RELEASES_URL: &str = "https://github.com/vito2088/ai-assistant/releases/latest";
const RELEASE_API: &str = "https://api.github.com/repos/vito2088/ai-assistant/releases/latest";
const PENDING: &str = "pending-version";

#[derive(Deserialize)]
struct GitHubRelease {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    #[serde(default)]
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    size: u64,
    digest: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct UpdateStatus {
    latest_version: String,
    available: bool,
    download_size: Option<u64>,
    manual_install: bool,
}

// The webview never supplies a download URL, file path, digest or installer arguments.
#[derive(Default)]
pub(crate) struct Updater(Mutex<Option<Package>>);

struct Package {
    version: String,
    url: String,
    name: String,
    size: u64,
    sha256: String,
    ready: bool,
}

fn package_suffix(_app: &AppHandle) -> Option<&'static str> {
    #[cfg(windows)]
    let msi = windows_registry::CURRENT_USER
        .open(r"Software\myassistant\桌面小助手")
        .and_then(|key| key.get_string("InstallDir"))
        .ok()
        .is_some_and(|dir| {
            std::env::current_exe()
                .ok()
                .as_deref()
                .and_then(Path::parent)
                == Some(Path::new(&dir))
        });

    match (std::env::consts::OS, std::env::consts::ARCH) {
        #[cfg(windows)]
        ("windows", "x86_64") if msi => Some("windows_x64.msi"),
        ("windows", "x86_64") => Some("windows_x64-setup.exe"),
        ("macos", "aarch64") => Some("macos_aarch64.dmg"),
        ("macos", "x86_64") => Some("macos_x64.dmg"),
        #[cfg(target_os = "linux")]
        ("linux", "x86_64") if _app.env().appimage.is_some() => Some("linux_x86_64.AppImage"),
        ("linux", "x86_64") => Some("linux_amd64.deb"),
        _ => None,
    }
}

fn select_package(release: &GitHubRelease, version: &str, suffix: &str) -> Option<Package> {
    let name = format!("my-assistant_{version}_{suffix}");
    let asset = release.assets.iter().find(|a| a.name == name)?;
    let hash = asset.digest.as_ref()?.strip_prefix("sha256:")?;
    if hash.len() != 64 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) || asset.size == 0 {
        return None;
    }
    Some(Package {
        version: version.into(),
        url: format!(
            "{PROJECT_URL}/releases/download/{}/{name}",
            release.tag_name
        ),
        name,
        size: asset.size,
        sha256: hash.to_ascii_lowercase(),
        ready: false,
    })
}

fn compare_release(current: &Version, release: &GitHubRelease) -> Result<UpdateStatus, String> {
    let tag = release
        .tag_name
        .strip_prefix('v')
        .unwrap_or(&release.tag_name);
    let latest = Version::parse(tag).map_err(|_| "invalid_release")?;
    if release.draft || release.prerelease || !latest.pre.is_empty() {
        return Err("invalid_release".into());
    }
    Ok(UpdateStatus {
        available: latest.cmp_precedence(current).is_gt(),
        latest_version: latest.to_string(),
        download_size: None,
        manual_install: false,
    })
}

async fn latest_release() -> Result<GitHubRelease, String> {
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
    response.json().await.map_err(|_| "invalid_release".into())
}

fn update_dir(app: &AppHandle) -> Result<PathBuf, String> {
    app.path()
        .app_cache_dir()
        .map(|p| p.join("updates"))
        .map_err(|_| "update_io".into())
}

fn require_main(webview: &Webview) -> Result<(), String> {
    if webview.label() != "main" {
        return Err("update_forbidden".into());
    }
    Ok(())
}

#[tauri::command]
pub(crate) async fn check_for_update(
    app: AppHandle,
    webview: Webview,
    updater: State<'_, Updater>,
) -> Result<UpdateStatus, String> {
    require_main(&webview)?;
    let mut current = updater.0.try_lock().map_err(|_| "update_busy")?;
    *current = None;
    let release = latest_release().await?;
    let mut status = compare_release(&app.package_info().version, &release)?;
    if status.available {
        *current = package_suffix(&app)
            .and_then(|suffix| select_package(&release, &status.latest_version, suffix));
        if let Some(package) = current.as_ref() {
            status.download_size = Some(package.size);
            status.manual_install =
                package.name.ends_with(".dmg") || package.name.ends_with(".deb");
        }
    }
    Ok(status)
}

async fn download(package: &Package, dir: &Path, progress: impl Fn(u64)) -> Result<(), String> {
    let client = reqwest::Client::builder()
        .user_agent("my-assistant-release-download")
        .https_only(true)
        .connect_timeout(Duration::from_secs(15))
        .read_timeout(Duration::from_secs(45))
        .build()
        .map_err(|_| "download_failed")?;
    let mut response = client
        .get(&package.url)
        .send()
        .await
        .and_then(reqwest::Response::error_for_status)
        .map_err(|_| "download_failed")?;
    fs::create_dir_all(dir).await.map_err(|_| "update_io")?;
    let (file, temp) = tempfile::NamedTempFile::new_in(dir)
        .map_err(|_| "update_io")?
        .into_parts();
    let mut file = fs::File::from_std(file);
    let mut hash = Sha256::new();
    let mut received = 0;
    let mut last = Instant::now();
    while let Some(bytes) = response.chunk().await.map_err(|_| "download_failed")? {
        received += bytes.len() as u64;
        if received > package.size {
            return Err("invalid_package".into());
        }
        file.write_all(&bytes).await.map_err(|_| "update_io")?;
        hash.update(&bytes);
        if last.elapsed() >= Duration::from_millis(150) || received == package.size {
            progress(received);
            last = Instant::now();
        }
    }
    file.flush().await.map_err(|_| "update_io")?;
    drop(file);
    if received != package.size || format!("{:x}", hash.finalize()) != package.sha256 {
        return Err("invalid_package".into());
    }
    temp.persist(dir.join(&package.name))
        .map_err(|_| "update_io")?;
    Ok(())
}

#[tauri::command]
pub(crate) async fn download_update(
    app: AppHandle,
    webview: Webview,
    updater: State<'_, Updater>,
    on_progress: Channel<u64>,
) -> Result<(), String> {
    require_main(&webview)?;
    let mut current = updater.0.try_lock().map_err(|_| "update_busy")?;
    let package = current.as_mut().ok_or("missing_package")?;
    let dir = update_dir(&app)?;
    package.ready = false;
    download(package, &dir, |bytes| {
        let _ = on_progress.send(bytes);
    })
    .await?;
    package.ready = true;
    Ok(())
}

// Recheck the exact bytes at installation time, including after "Install later".
fn verify_file(path: &Path, package: &Package) -> Result<std::fs::File, String> {
    let mut options = std::fs::File::options();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        options.share_mode(1); // FILE_SHARE_READ only until the installer has started
    }
    let mut file = options.open(path).map_err(|_| "invalid_package")?;
    let mut hash = Sha256::new();
    let size = std::io::copy(&mut file, &mut hash).map_err(|_| "update_io")?;
    if size != package.size || format!("{:x}", hash.finalize()) != package.sha256 {
        return Err("invalid_package".into());
    }
    Ok(file)
}

#[cfg(windows)]
fn launch_installer(_app: &AppHandle, path: &Path) -> Result<(), String> {
    let mut command = if path.extension().is_some_and(|ext| ext == "msi") {
        let mut cmd = Command::new("msiexec.exe");
        cmd.arg("/i")
            .arg(path)
            .args(["/passive", "/norestart", "AUTOLAUNCHAPP=1"]);
        cmd
    } else {
        let mut cmd = Command::new(path);
        cmd.args(["/P", "/UPDATE", "/R"]);
        cmd
    };
    command
        .spawn()
        .map(|_| ())
        .map_err(|_| "install_failed".into())
}

#[cfg(not(windows))]
fn launch_installer(app: &AppHandle, path: &Path) -> Result<(), String> {
    #[cfg(target_os = "linux")]
    if let Some(image) = app.env().appimage {
        use std::os::unix::fs::PermissionsExt;
        let target = PathBuf::from(image);
        let parent = target.parent().ok_or("install_failed")?;
        // Stage on the destination filesystem so replacement is atomic.
        let temp = tempfile::NamedTempFile::new_in(parent).map_err(|_| "install_failed")?;
        std::fs::copy(path, temp.path()).map_err(|_| "install_failed")?;
        std::fs::set_permissions(temp.path(), std::fs::Permissions::from_mode(0o755))
            .map_err(|_| "install_failed")?;
        temp.persist(&target).map_err(|_| "install_failed")?;
        app.restart();
    }
    let opener = if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    let status = Command::new(opener)
        .arg(path)
        .status()
        .map_err(|_| "install_failed")?;
    if !status.success() {
        return Err("install_failed".into());
    }
    Ok(())
}

#[tauri::command]
pub(crate) async fn install_update(
    app: AppHandle,
    webview: Webview,
    updater: State<'_, Updater>,
) -> Result<(), String> {
    require_main(&webview)?;
    let mut current = updater.0.try_lock().map_err(|_| "update_busy")?;
    let package = current
        .as_ref()
        .filter(|p| p.ready)
        .ok_or("missing_package")?;
    let dir = update_dir(&app)?;
    let path = dir.join(&package.name);
    let _verified = verify_file(&path, package)?;
    let pending = dir.join(PENDING);
    fs::write(&pending, &package.version)
        .await
        .map_err(|_| "update_io")?;
    if crate::stop_for_exit(&app).await.is_err() {
        let _ = fs::remove_file(pending).await;
        return Err("exit_failed".into());
    }
    if let Err(error) = launch_installer(&app, &path) {
        let _ = fs::remove_file(pending).await;
        return Err(error);
    }
    *current = None;
    app.exit(0);
    Ok(())
}

#[tauri::command]
pub(crate) async fn take_update_result(
    app: AppHandle,
    webview: Webview,
) -> Result<Option<bool>, String> {
    require_main(&webview)?;
    let dir = update_dir(&app)?;
    consume_pending(&dir, &app.package_info().version, package_suffix(&app)).await
}

async fn consume_pending(
    dir: &Path,
    current: &Version,
    suffix: Option<&str>,
) -> Result<Option<bool>, String> {
    let pending = dir.join(PENDING);
    let Ok(version) = fs::read_to_string(&pending).await else {
        return Ok(None);
    };
    fs::remove_file(pending).await.map_err(|_| "update_io")?;
    let installed = current.to_string() == version;
    if installed {
        if let Some(suffix) = suffix {
            let _ = fs::remove_file(dir.join(format!("my-assistant_{version}_{suffix}"))).await;
        }
    }
    Ok(Some(installed))
}
fn open_github_page(url: &str) -> Result<(), String> {
    #[cfg(windows)]
    let mut command = Command::new("explorer.exe");
    #[cfg(target_os = "macos")]
    let mut command = Command::new("open");
    #[cfg(not(any(windows, target_os = "macos")))]
    let mut command = Command::new("xdg-open");
    command
        .arg(url)
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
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
        GitHubRelease {
            tag_name: tag.into(),
            draft: false,
            prerelease: false,
            assets: vec![],
        }
    }

    #[test]
    fn only_exact_assets_with_valid_digests_can_be_installed() {
        let mut release = release("v1.2.3");
        let suffix = "windows_x64-setup.exe";
        release.assets.push(Asset {
            name: format!("my-assistant_1.2.3_{suffix}"),
            size: 3,
            digest: None,
        });
        assert!(select_package(&release, "1.2.3", suffix).is_none());
        release.assets[0].digest = Some("sha256:123".into());
        assert!(select_package(&release, "1.2.3", suffix).is_none());
        release.assets[0].digest = Some(format!("sha256:{:x}", Sha256::digest(b"abc")));
        assert!(select_package(&release, "1.2.4", suffix).is_none());
        assert!(select_package(&release, "1.2.3", "windows_x64.msi").is_none());
        let package = select_package(&release, "1.2.3", suffix).unwrap();
        assert_eq!(
            package.url,
            format!("{PROJECT_URL}/releases/download/v1.2.3/my-assistant_1.2.3_{suffix}")
        );
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(&package.name);
        std::fs::write(&path, b"abc").unwrap();
        assert!(verify_file(&path, &package).is_ok());
        std::fs::write(&path, b"abd").unwrap();
        assert_eq!(verify_file(&path, &package).unwrap_err(), "invalid_package");
    }

    #[tokio::test]
    async fn success_requires_the_target_version_to_start_and_is_reported_once() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path();
        let pending = path.join(PENDING);
        let suffix = Some("windows_x64-setup.exe");
        let asset = path.join("my-assistant_1.2.3_windows_x64-setup.exe");
        fs::write(&asset, b"test").await.unwrap();
        fs::write(&pending, "1.2.3").await.unwrap();
        assert_eq!(
            consume_pending(path, &Version::new(1, 2, 2), suffix)
                .await
                .unwrap(),
            Some(false)
        );
        assert!(asset.exists());
        fs::write(&pending, "1.2.3").await.unwrap();
        let target = Version::new(1, 2, 3);
        assert_eq!(
            consume_pending(path, &target, suffix).await.unwrap(),
            Some(true)
        );
        assert!(!asset.exists());
        assert_eq!(consume_pending(path, &target, suffix).await.unwrap(), None);
    }

    #[tokio::test]
    #[ignore = "downloads a real release from GitHub without executing it"]
    async fn download_published_update() {
        let release = latest_release().await.unwrap();
        let status = compare_release(&Version::new(0, 0, 0), &release).unwrap();
        let package =
            select_package(&release, &status.latest_version, "windows_x64-setup.exe").unwrap();
        let dir = tempfile::tempdir().unwrap();
        let received = std::cell::Cell::new(0);
        download(&package, dir.path(), |bytes| {
            assert!(bytes >= received.get() && bytes <= package.size);
            received.set(bytes);
        })
        .await
        .unwrap();
        assert_eq!(received.get(), package.size);
        assert!(verify_file(&dir.path().join(&package.name), &package).is_ok());
    }

    #[test]
    fn compares_semantic_versions_and_rejects_unpublished_releases() {
        let current = Version::parse("0.2.9").unwrap();
        let update = compare_release(&current, &release("v0.2.10")).unwrap();
        assert!(update.available);
        assert_eq!(update.latest_version, "0.2.10");
        assert!(
            !compare_release(&current, &release("0.2.9+build.1"))
                .unwrap()
                .available
        );
        assert!(
            !compare_release(&current, &release("v0.2.8"))
                .unwrap()
                .available
        );
        assert!(compare_release(&current, &release("v0.3.0-beta.1")).is_err());
        assert!(compare_release(&current, &release("latest")).is_err());
        assert!(compare_release(
            &current,
            &GitHubRelease {
                draft: true,
                ..release("v0.3.0")
            }
        )
        .is_err());
    }
}
