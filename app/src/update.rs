//! Asks GitHub for a newer version, and installs it only when you press the button.
use crate::setup::quiet;

use serde_json::Value;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

const REPO: &str = "kwizzt/wow-ask-addon";
const FILE: &str = "AskClaudeSetup.exe";

#[derive(Clone, Debug, PartialEq)]
pub struct Update {
    pub version: String,
    pub notes: String,
    url: String,
    digest: String,
}

#[cfg(test)]
#[cfg_attr(not(windows), allow(dead_code))]
impl Update {
    pub fn pretend(version: &str, notes: &str) -> Update {
        Update { version: version.into(), notes: notes.into(), url: String::new(), digest: String::new() }
    }
}

fn number(version: &str) -> Option<[u32; 3]> {
    let parts: Vec<u32> = version.trim_start_matches('v').split('.').map(|p| p.parse().ok()).collect::<Option<_>>()?;
    parts.try_into().ok()
}

fn read(release: &Value, current: &str) -> Option<Update> {
    let version = release["tag_name"].as_str()?;
    if number(version)? <= number(current)? {
        return None;
    }
    let home = format!("https://github.com/{REPO}/releases/download/");
    let asset = release["assets"].as_array()?.iter().find(|a| a["name"] == FILE)?;
    Some(Update {
        version: version.trim_start_matches('v').to_string(),
        notes: release["body"].as_str().unwrap_or("").trim().chars().take(1500).collect(),
        url: asset["browser_download_url"].as_str().filter(|u| u.starts_with(&home))?.to_string(),
        digest: asset["digest"].as_str()?.strip_prefix("sha256:")?.to_string(),
    })
}

/// Downloads with the curl that comes with Windows.
fn fetch(url: &str, most: u32, to: &Path) -> Result<(), String> {
    let curl = std::env::var_os("SystemRoot").map(|r| PathBuf::from(r).join("System32").join("curl.exe")).filter(|p| p.is_file());
    let done = quiet(curl.unwrap_or("curl".into()))
        .args(["--fail", "--silent", "--show-error", "--location", "--proto", "=https", "--max-time", "300"])
        .args(["--user-agent", concat!("ask-claude/", env!("CARGO_PKG_VERSION")), "--max-filesize", &most.to_string(), "--output"])
        .arg(to).arg(url).output().map_err(|e| e.to_string())?;
    if done.status.success() { Ok(()) } else { Err(String::from_utf8_lossy(&done.stderr).trim().to_string()) }
}

fn folder() -> Result<PathBuf, String> {
    let folder = std::env::temp_dir().join("ask-claude-update");
    std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    Ok(folder)
}

pub fn find() -> Result<Option<Update>, String> {
    let file = folder()?.join("latest.json");
    fetch(&format!("https://api.github.com/repos/{REPO}/releases/latest"), 1_000_000, &file)?;
    let text = std::fs::read(file).map_err(|e| e.to_string())?;
    Ok(read(&serde_json::from_slice(&text).map_err(|e| e.to_string())?, env!("CARGO_PKG_VERSION")))
}

/// Starts the new version's installer, which replaces this app once it has closed.
pub fn install(update: &Update) -> Result<(), String> {
    let file = folder()?.join(FILE);
    fetch(&update.url, 60_000_000, &file)?;
    let data = std::fs::read(&file).map_err(|e| e.to_string())?;
    if format!("{:x}", Sha256::digest(&data)) != update.digest {
        let _ = std::fs::remove_file(&file);
        return Err("The download was damaged. Try again.".into());
    }
    quiet(&file).args(["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART", "/RELAUNCH=1"]).spawn().map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_newer_and_only_ours() {
        let release = |tag: &str, url: &str, digest: Value| json!({"tag_name": tag, "body": "- New", "assets": [
            {"name": "AskClaude.zip"}, {"name": FILE, "browser_download_url": url, "digest": digest}]});
        let good = "https://github.com/kwizzt/wow-ask-addon/releases/download/v0.10.0/AskClaudeSetup.exe";
        assert_eq!(read(&release("v0.10.0", good, json!("sha256:ab")), "0.9.0").unwrap().version, "0.10.0");
        assert_eq!(read(&release("v0.9.0", good, json!("sha256:ab")), "0.9.0"), None);
        assert_eq!(read(&release("nightly", good, json!("sha256:ab")), "0.9.0"), None);
        assert_eq!(read(&release("v1.0.0", "https://evil.example/x.exe", json!("sha256:ab")), "0.9.0"), None);
        assert_eq!(read(&release("v1.0.0", good, Value::Null), "0.9.0"), None);
    }
}
