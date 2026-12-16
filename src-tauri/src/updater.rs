use serde::{Deserialize, Serialize};
use tauri::AppHandle;

type CmdResult<T> = Result<T, String>;

fn to_cmd_err<E: std::fmt::Display>(e: E) -> String {
    e.to_string()
}

const RELEASES_API_URL: &str = "https://api.github.com/repos/hazarduz/ReadyUp/releases/latest";

#[derive(Debug, Serialize)]
pub struct UpdateInfo {
    pub version: String,
    pub notes: Option<String>,
    download_url: String,
}

#[derive(Debug, Deserialize)]
struct GithubRelease {
    tag_name: String,
    body: Option<String>,
    assets: Vec<GithubAsset>,
}

#[derive(Debug, Deserialize)]
struct GithubAsset {
    name: String,
    browser_download_url: String,
}

/// Parses a plain `major.minor.patch` version string (GitHub tag names are
/// `v<version>`, which this strips) into a tuple for ordering comparisons.
/// Anything that doesn't fit that shape sorts as lower than every real
/// version, so a malformed tag is simply treated as "no update".
fn parse_version(version: &str) -> (u64, u64, u64) {
    let mut parts = version.trim_start_matches('v').split('.');
    let mut next = || {
        parts
            .next()
            .and_then(|p| p.parse::<u64>().ok())
            .unwrap_or(0)
    };
    (next(), next(), next())
}

#[tauri::command]
pub async fn check_for_update(app: AppHandle) -> CmdResult<Option<UpdateInfo>> {
    let client = reqwest::Client::builder()
        .user_agent("ReadyUp-updater")
        .build()
        .map_err(to_cmd_err)?;

    let release: GithubRelease = client
        .get(RELEASES_API_URL)
        .send()
        .await
        .map_err(to_cmd_err)?
        .error_for_status()
        .map_err(to_cmd_err)?
        .json()
        .await
        .map_err(to_cmd_err)?;

    let current_version = app.package_info().version.to_string();
    if parse_version(&release.tag_name) <= parse_version(&current_version) {
        return Ok(None);
    }

    let Some(asset) = release.assets.iter().find(|a| a.name.ends_with(".msi")) else {
        return Ok(None);
    };

    Ok(Some(UpdateInfo {
        version: release.tag_name.trim_start_matches('v').to_string(),
        notes: release.body,
        download_url: asset.browser_download_url.clone(),
    }))
}

/// Downloads the installer, launches it, then quits so the installer can
/// replace the running application's files. There's no cryptographic
/// verification of the download beyond plain HTTPS to the GitHub Releases
/// CDN — this intentionally trades the extra setup of a signing keypair
/// (see `tauri-plugin-updater`) for a simpler, keyless update flow.
#[tauri::command]
pub async fn download_and_install_update(app: AppHandle, download_url: String) -> CmdResult<()> {
    let bytes = reqwest::get(&download_url)
        .await
        .map_err(to_cmd_err)?
        .error_for_status()
        .map_err(to_cmd_err)?
        .bytes()
        .await
        .map_err(to_cmd_err)?;

    let installer_path = std::env::temp_dir().join("ReadyUp-update.msi");
    tokio::fs::write(&installer_path, &bytes)
        .await
        .map_err(to_cmd_err)?;

    launch_installer(&installer_path)?;
    app.exit(0);
    Ok(())
}

#[cfg(windows)]
fn launch_installer(path: &std::path::Path) -> CmdResult<()> {
    std::process::Command::new("msiexec")
        .args(["/i", &path.to_string_lossy(), "/passive"])
        .spawn()
        .map_err(to_cmd_err)?;
    Ok(())
}

#[cfg(not(windows))]
fn launch_installer(_path: &std::path::Path) -> CmdResult<()> {
    Err("Installing updates is only supported on Windows".to_string())
}
