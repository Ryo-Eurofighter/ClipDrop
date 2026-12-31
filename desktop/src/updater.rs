use serde::Deserialize;
use std::fs::File;
use std::io;
use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
const LATEST_RELEASE_API: &str =
    "https://api.github.com/repos/Ryo-Eurofighter/ClipDrop/releases/latest";

#[derive(Debug, Clone)]
pub struct UpdateInfo {
    pub version: String,
    pub download_url: String,
    pub page_url: String,
    pub is_installer: bool,
}

#[derive(Deserialize)]
struct GhRelease {
    tag_name: String,
    html_url: String,
    assets: Vec<GhAsset>,
}

#[derive(Deserialize)]
struct GhAsset {
    name: String,
    browser_download_url: String,
}

fn parse_semver(v: &str) -> (u32, u32, u32) {
    let clean = v.trim().trim_start_matches(['v', 'V']);
    let mut parts = clean.split('.').map(|p| p.parse::<u32>().unwrap_or(0));
    (
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
    )
}

pub fn is_newer(remote: &str, current: &str) -> bool {
    parse_semver(remote) > parse_semver(current)
}

pub fn check_for_update() -> Result<Option<UpdateInfo>, String> {
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(6))
        .timeout_read(Duration::from_secs(10))
        .build();

    let resp = agent
        .get(LATEST_RELEASE_API)
        .set("User-Agent", "ClipDrop-Desktop")
        .set("Accept", "application/vnd.github+json")
        .call()
        .map_err(|e| format!("GitHub check failed: {e}"))?;

    let rel: GhRelease = resp
        .into_json()
        .map_err(|e| format!("Invalid release JSON: {e}"))?;

    if !is_newer(&rel.tag_name, CURRENT_VERSION) {
        return Ok(None);
    }

    // Prefer Inno Setup installer, fall back to portable exe
    let installer = rel
        .assets
        .iter()
        .find(|a| a.name.eq_ignore_ascii_case("ClipDrop-Setup.exe"));
    let portable = rel
        .assets
        .iter()
        .find(|a| a.name.eq_ignore_ascii_case("clipdrop-windows.exe"));

    let chosen = installer.or(portable);
    let Some(asset) = chosen else {
        return Ok(None);
    };

    Ok(Some(UpdateInfo {
        version: rel.tag_name.trim_start_matches(['v', 'V']).to_string(),
        download_url: asset.browser_download_url.clone(),
        page_url: rel.html_url,
        is_installer: installer.is_some(),
    }))
}

pub fn download_and_launch(info: &UpdateInfo) -> Result<PathBuf, String> {
    let filename = if info.is_installer {
        "ClipDrop-Setup.exe"
    } else {
        "clipdrop-windows-update.exe"
    };
    let dest = std::env::temp_dir().join(filename);

    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(10))
        .timeout_read(Duration::from_secs(120))
        .build();

    let resp = agent
        .get(&info.download_url)
        .set("User-Agent", "ClipDrop-Desktop")
        .call()
        .map_err(|e| format!("Download failed: {e}"))?;

    let mut reader = resp.into_reader();
    let mut file = File::create(&dest).map_err(|e| format!("File create failed: {e}"))?;
    io::copy(&mut reader, &mut file).map_err(|e| format!("Write failed: {e}"))?;
    drop(file);

    let mut cmd = Command::new(&dest);
    if info.is_installer {
        // Gentle silent-progress update that closes the running app cleanly
        cmd.arg("/SILENT").arg("/CLOSEAPPLICATIONS").arg("/RESTARTAPPLICATIONS");
    }
    cmd.spawn()
        .map_err(|e| format!("Failed to launch installer: {e}"))?;

    Ok(dest)
}
