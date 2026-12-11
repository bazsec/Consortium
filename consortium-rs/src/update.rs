//! Self-update from the GitHub releases of bazsec/Consortium.

use serde::Deserialize;
use std::path::{Path, PathBuf};
use std::time::Duration;

const LATEST: &str = "https://api.github.com/repos/bazsec/Consortium/releases/latest";
/// Releases are numbered v001, v002, …; build N is stored as "N.0.0" in
/// Cargo.toml because Cargo requires that shape.
pub fn build() -> u32 {
    env!("CARGO_PKG_VERSION_MAJOR").parse().unwrap_or(0)
}

/// "v001"
pub fn label(build: u32) -> String {
    format!("v{build:03}")
}

pub fn current() -> String {
    label(build())
}

/// The build number in a release tag: "v001" → 1. Tags from before
/// whole-number versions ("v0.2.0") count as 0, older than v001.
pub fn tag_build(tag: &str) -> Option<u32> {
    let t = tag.trim().trim_start_matches(['v', 'V']);
    if t.contains('.') {
        return t.split('.').all(|p| p.parse::<u32>().is_ok()).then_some(0);
    }
    t.parse().ok()
}

#[derive(Debug, Clone)]
pub struct Release {
    pub version: String,
    pub zip_url: String,
}

#[derive(Deserialize)]
struct GhRelease {
    tag_name: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    assets: Vec<GhAsset>,
}

#[derive(Deserialize)]
struct GhAsset {
    name: String,
    browser_download_url: String,
}

pub fn is_newer(tag: &str, current: u32) -> bool {
    tag_build(tag).is_some_and(|b| b > current)
}

fn client() -> reqwest::Client {
    reqwest::Client::builder()
        .user_agent(concat!("Consortium/", env!("CARGO_PKG_VERSION")))
        .timeout(Duration::from_secs(300))
        .build()
        .unwrap_or_default()
}

/// The newest release if it's newer than this build and has a Mac download.
pub async fn check() -> Result<Option<Release>, String> {
    check_against(build()).await
}

async fn check_against(current: u32) -> Result<Option<Release>, String> {
    let resp = client()
        .get(LATEST)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|e| format!("Couldn't reach GitHub: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("GitHub answered {}", resp.status()));
    }
    let r: GhRelease = resp.json().await.map_err(|e| e.to_string())?;
    if r.draft || r.prerelease || !is_newer(&r.tag_name, current) {
        return Ok(None);
    }
    let Some(zip) = r.assets.iter().find(|a| a.name.ends_with("-mac.zip")) else { return Ok(None) };
    Ok(Some(Release {
        version: label(tag_build(&r.tag_name).unwrap_or(0)),
        zip_url: zip.browser_download_url.clone(),
    }))
}

/// The .app bundle this program runs from, if it runs from one.
pub fn current_bundle() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?.canonicalize().ok()?;
    exe.ancestors().find(|p| p.extension().is_some_and(|e| e == "app")).map(Path::to_path_buf)
}

async fn run(cmd: &str, args: &[&str]) -> Result<(), String> {
    let out = tokio::process::Command::new(cmd).args(args).output().await.map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(())
    } else {
        Err(format!("{cmd} failed: {}", String::from_utf8_lossy(&out.stderr).trim()))
    }
}

/// Downloads and unpacks the release, checks it, and returns the new .app.
pub async fn download(release: Release) -> Result<PathBuf, String> {
    let bytes = client()
        .get(&release.zip_url)
        .send()
        .await
        .and_then(|r| r.error_for_status())
        .map_err(|e| format!("Download failed: {e}"))?
        .bytes()
        .await
        .map_err(|e| format!("Download failed: {e}"))?;
    let dir = std::env::temp_dir().join(format!("consortium-update-{}", release.version));
    let _ = tokio::fs::remove_dir_all(&dir).await;
    tokio::fs::create_dir_all(&dir).await.map_err(|e| e.to_string())?;
    let zip = dir.join("update.zip");
    tokio::fs::write(&zip, &bytes).await.map_err(|e| e.to_string())?;
    let (zip_s, dir_s) = (zip.to_string_lossy().to_string(), dir.to_string_lossy().to_string());
    run("/usr/bin/ditto", &["-x", "-k", &zip_s, &dir_s]).await?;
    let app = dir.join("Consortium.app");
    if !app.join("Contents/MacOS/Consortium").exists() {
        return Err("The download doesn't contain Consortium.app".into());
    }
    let app_s = app.to_string_lossy().to_string();
    run("/usr/bin/codesign", &["--verify", "--deep", "--strict", &app_s]).await?;
    let _ = run("/usr/bin/xattr", &["-dr", "com.apple.quarantine", &app_s]).await;
    Ok(app)
}

/// Swaps the new app in once this process has quit, then opens it. The
/// caller quits right after.
pub fn install_and_relaunch(new_app: &Path, bundle: &Path) -> Result<(), String> {
    swap_after_exit(new_app, bundle, std::process::id(), true)
}

fn swap_after_exit(new_app: &Path, bundle: &Path, pid: u32, relaunch: bool) -> Result<(), String> {
    let q = |p: &Path| format!("'{}'", p.to_string_lossy().replace('\'', "'\\''"));
    let script = format!(
        "while kill -0 {pid} 2>/dev/null; do sleep 0.2; done\n\
         rm -rf {old}.previous\n\
         mv {old} {old}.previous && mv {new} {old} && rm -rf {old}.previous || mv {old}.previous {old}\n\
         {open}\n",
        open = if relaunch { format!("open {}", q(bundle)) } else { String::new() },
        old = q(bundle),
        new = q(new_app),
    );
    std::process::Command::new("/bin/sh")
        .arg("-c")
        .arg(script)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("Couldn't start the installer: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// cargo test live_update -- --ignored --nocapture
    #[tokio::test]
    #[ignore]
    async fn live_update() {
        // The newest release, or the pre-v001 one if none is out yet.
        let release = check_against(0).await.unwrap().unwrap_or(Release {
            version: label(0),
            zip_url: "https://github.com/bazsec/Consortium/releases/download/v0.2.0/Consortium-0.2.0-mac.zip".into(),
        });
        println!("found {} at {}", release.version, release.zip_url);
        let new_app = download(release).await.unwrap();
        println!("downloaded and verified {}", new_app.display());
        let dir = PathBuf::from(std::env::var("OUT").unwrap());
        let old = dir.join("Consortium.app");
        std::fs::create_dir_all(old.join("Contents")).unwrap();
        std::fs::write(old.join("Contents/OLD"), "old").unwrap();
        let mut waiter = std::process::Command::new("sleep").arg("2").spawn().unwrap();
        swap_after_exit(&new_app, &old, waiter.id(), false).unwrap();
        waiter.wait().unwrap();
        tokio::time::sleep(Duration::from_secs(2)).await;
        assert!(!old.join("Contents/OLD").exists(), "old app still there");
        assert!(old.join("Contents/MacOS/Consortium").exists(), "new app not in place");
        assert!(!dir.join("Consortium.app.previous").exists());
        println!("swapped in: {}", old.display());
    }

    #[test]
    fn versions() {
        assert!(is_newer("v002", 1));
        assert!(is_newer("v010", 9));
        assert!(is_newer("v1000", 999));
        assert!(!is_newer("v001", 1));
        assert!(!is_newer("v0.2.0", 1)); // the old 0.2.0 release is older than v001
        assert!(!is_newer("nightly", 1));
        assert_eq!(label(7), "v007");
        assert_eq!(tag_build("v0.2.0"), Some(0));
    }
}
