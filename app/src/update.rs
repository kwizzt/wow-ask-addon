//! Asks GitHub for a newer version, and installs it only when you press the button.
use crate::setup::quiet;

use serde_json::Value;
use sha2::{Digest, Sha256};
use std::ffi::OsString;
use std::path::{Path, PathBuf};

const REPO: &str = "kwizzt/wow-ask-addon";
const FILE: &str = "SagestoneSetup.exe";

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

/// "1.2.0-beta.3" comes before "1.2.0", and after "1.2.0-beta.2".
fn number(version: &str) -> Option<([u32; 3], u32)> {
    let version = version.trim_start_matches('v');
    let (main, beta) = match version.split_once("-beta.") {
        Some((main, beta)) => (main, beta.parse().ok()?),
        None => (version, u32::MAX),
    };
    let parts: Vec<u32> = main.split('.').map(|p| p.parse().ok()).collect::<Option<_>>()?;
    Some((parts.try_into().ok()?, beta))
}

fn read(release: &Value, current: &str) -> Option<Update> {
    let newer = number(release["tag_name"].as_str()?)? > number(current)?;
    details(release).filter(|_| newer)
}

fn details(release: &Value) -> Option<Update> {
    let version = release["tag_name"].as_str()?;
    let home = format!("https://github.com/{REPO}/releases/download/");
    let asset = release["assets"].as_array()?.iter().find(|a| a["name"] == FILE)?;
    Some(Update {
        version: version.trim_start_matches('v').to_string(),
        notes: release["body"].as_str().unwrap_or("").trim().chars().take(1500).collect(),
        url: asset["browser_download_url"].as_str().filter(|u| u.starts_with(&home))?.to_string(),
        digest: asset["digest"].as_str()?.strip_prefix("sha256:")?.to_string(),
    })
}

/// The newest of all releases, betas included.
fn newest(releases: &Value, current: &str) -> Option<Update> {
    let found = releases.as_array()?.iter().filter(|r| r["draft"] != true).filter_map(|r| read(r, current));
    found.max_by_key(|u| number(&u.version))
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

/// GitHub's "latest" is never a beta. With `beta`, whichever version is newest counts.
pub fn find(beta: bool) -> Result<Option<Update>, String> {
    let file = folder()?.join("latest.json");
    let which = if beta { "releases?per_page=20" } else { "releases/latest" };
    fetch(&format!("https://api.github.com/repos/{REPO}/{which}"), 2_000_000, &file)?;
    let text = std::fs::read(file).map_err(|e| e.to_string())?;
    let found: Value = serde_json::from_slice(&text).map_err(|e| e.to_string())?;
    Ok(if beta { newest(&found, env!("CARGO_PKG_VERSION")) } else { read(&found, env!("CARGO_PKG_VERSION")) })
}

/// Starts the new version's installer, which replaces this app once it has closed.
pub fn install(update: &Update) -> Result<(), String> {
    start(&download(update)?, None)
}

/// Puts this same version into another folder, with its own installer. That also moves the shortcuts and
/// the entry in Windows' list of apps, and takes the program out of the old folder.
pub fn relocate(to: &Path) -> Result<(), String> {
    start(&download(&published(env!("CARGO_PKG_VERSION"))?)?, Some(to))
}

fn published(version: &str) -> Result<Update, String> {
    let file = folder()?.join("own.json");
    fetch(&format!("https://api.github.com/repos/{REPO}/releases/tags/v{version}"), 1_000_000, &file)
        .map_err(|_| "Couldn't get the installer from GitHub. Try again later.")?;
    let text = std::fs::read(file).map_err(|e| e.to_string())?;
    let release = serde_json::from_slice(&text).map_err(|e| e.to_string())?;
    details(&release).ok_or("This version's installer isn't on GitHub.".into())
}

fn start(installer: &Path, place: Option<&Path>) -> Result<(), String> {
    quiet(installer).args(options(place)).spawn().map_err(|e| e.to_string())?;
    Ok(())
}

fn options(place: Option<&Path>) -> Vec<OsString> {
    let mut all: Vec<OsString> = ["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART", "/RELAUNCH=1"].map(OsString::from).into();
    if let Some(place) = place {
        let mut option = OsString::from("/DIR=");
        option.push(place);
        all.push(option);
    }
    all
}

fn download(update: &Update) -> Result<PathBuf, String> {
    let file = folder()?.join(FILE);
    fetch(&update.url, 60_000_000, &file)?;
    let data = std::fs::read(&file).map_err(|e| e.to_string())?;
    if format!("{:x}", Sha256::digest(&data)) != update.digest {
        let _ = std::fs::remove_file(&file);
        return Err("The download was damaged. Try again.".into());
    }
    Ok(file)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_newer_and_only_ours() {
        let release = |tag: &str, url: &str, digest: Value| json!({"tag_name": tag, "body": "- New", "assets": [
            {"name": "AskClaude.zip"}, {"name": FILE, "browser_download_url": url, "digest": digest}]});
        let good = "https://github.com/kwizzt/wow-ask-addon/releases/download/v0.10.0/SagestoneSetup.exe";
        assert_eq!(read(&release("v0.10.0", good, json!("sha256:ab")), "0.9.0").unwrap().version, "0.10.0");
        assert_eq!(read(&release("v0.9.0", good, json!("sha256:ab")), "0.9.0"), None);
        assert_eq!(read(&release("nightly", good, json!("sha256:ab")), "0.9.0"), None);
        assert_eq!(read(&release("v1.0.0", "https://evil.example/x.exe", json!("sha256:ab")), "0.9.0"), None);
        assert_eq!(read(&release("v1.0.0", good, Value::Null), "0.9.0"), None);
    }

    #[test]
    fn moving_names_the_folder() {
        assert_eq!(options(None).len(), 4); // an update stays where it is
        assert_eq!(options(Some(Path::new("D:/My Games/Sagestone"))).last().unwrap(), "/DIR=D:/My Games/Sagestone");
    }

    /// Needs the internet: cargo test -- --ignored
    #[test]
    #[ignore]
    fn gets_a_published_installer() {
        let own = published("0.17.0-beta.1").unwrap();
        assert_eq!(own.version, "0.17.0-beta.1");
        assert!(std::fs::metadata(download(&own).unwrap()).unwrap().len() > 1_000_000);
        assert!(published("0.0.1").unwrap_err().contains("GitHub"));
    }

    #[test]
    fn betas_come_before_their_version() {
        let order = ["0.9.0", "0.10.0-beta.1", "0.10.0-beta.2", "0.10.0-beta.10", "0.10.0", "0.10.1-beta.1"];
        for pair in order.windows(2) {
            assert!(number(pair[0]).unwrap() < number(pair[1]).unwrap(), "{pair:?}");
        }
        assert!(["0.10.0-beta", "0.10.0-beta.x", "0.10.0-rc.1", "0.10"].iter().all(|v| number(v).is_none()));

        let release = |version: &str, draft: bool| json!({"tag_name": format!("v{version}"), "draft": draft, "assets": [{"name": FILE, "digest": "sha256:ab",
            "browser_download_url": format!("https://github.com/kwizzt/wow-ask-addon/releases/download/v{version}/{FILE}")}]});
        let find = |all: &[Value], current: &str| newest(&json!(all), current).map(|u| u.version);
        let all = [release("0.11.0", true), release("0.10.0-beta.2", false), release("0.10.0-beta.1", false), release("0.9.0", false)];
        assert_eq!(find(&all, "0.9.0").as_deref(), Some("0.10.0-beta.2"));
        assert_eq!(find(&all, "0.10.0-beta.2"), None);
        // The finished version replaces its betas, and an older fix published later doesn't.
        let all = [release("0.9.1", false), release("0.10.0", false), release("0.10.0-beta.2", false)];
        assert_eq!(find(&all, "0.10.0-beta.2").as_deref(), Some("0.10.0"));
    }
}
