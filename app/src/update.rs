//! Asks GitHub for a newer version, and installs it only when you press the button.
use crate::setup::quiet;

use serde_json::Value;
use sha2::{Digest, Sha256};
use std::ffi::OsString;
use std::path::{Path, PathBuf};

const REPO: &str = "kwizzt/wow-ask-addon";
/// Where the code, the versions and the help are.
pub const SITE: &str = "https://github.com/kwizzt/wow-ask-addon";
const FILE: &str = "SagestoneSetup.exe";

#[derive(Clone, Debug, PartialEq)]
pub struct Update {
    pub version: String,
    pub notes: String,
    pub at: u64, // when it came out
    url: String,
    digest: String,
}

#[cfg(test)]
#[cfg_attr(not(windows), allow(dead_code))]
impl Update {
    pub fn pretend(version: &str, notes: &str) -> Update {
        Update { version: version.into(), notes: notes.into(), at: 0, url: String::new(), digest: String::new() }
    }
}

impl Update {
    pub fn finished(&self) -> bool {
        !self.version.contains('-')
    }

    /// The first thing that is new in it, in one line.
    pub fn first_note(&self) -> String {
        let line = self.notes.lines().map(|l| l.trim_start_matches(['-', ' '])).find(|l| !l.is_empty()).unwrap_or_default();
        if line.chars().count() <= 90 { line.into() } else { line.chars().take(88).collect::<String>().rsplit_once(' ').map_or("", |(whole, _)| whole).to_string() + "\u{2026}" }
    }

    /// Whether it still puts the popup's place at the corner of an empty edge around it.
    pub fn has_wide_edge(&self) -> bool {
        number(&self.version) < Some(([0, 17, 2], 0))
    }
}

/// Before this one the program had another name and kept its settings elsewhere, so going back further would leave two of it.
const OLDEST: &str = "0.17.0-beta.4";

/// "2026-12-27T22:34:25Z" in milliseconds since 1970.
fn moment(text: &str) -> Option<u64> {
    let part = |from: usize, to: usize| text.get(from..to)?.parse::<u64>().ok();
    let (year, month, day) = (part(0, 4)?, part(5, 7)?, part(8, 10)?);
    if year < 1970 || !(1..=12).contains(&month) || day == 0 {
        return None;
    }
    let (y, m) = if month > 2 { (year, month - 3) } else { (year - 1, month + 9) }; // years that start in March
    let days = y * 365 + y / 4 - y / 100 + y / 400 + (m * 153 + 2) / 5 + day - 1 - 719_468;
    Some((days * 86_400 + part(11, 13)? * 3600 + part(14, 16)? * 60 + part(17, 19)?) * 1000)
}

/// Every version you can go to, the newest first.
fn all(releases: &Value) -> Vec<Update> {
    let mut all: Vec<Update> = releases.as_array().into_iter().flatten().filter(|r| r["draft"] != true).filter_map(details)
        .filter(|u| number(&u.version).is_some() && number(&u.version) >= number(OLDEST)).collect();
    all.sort_by_key(|u| std::cmp::Reverse(number(&u.version)));
    all
}

pub fn versions() -> Result<Vec<Update>, String> {
    let file = folder()?.join("versions.json");
    fetch(&format!("https://api.github.com/repos/{REPO}/releases?per_page=100"), 5_000_000, &file)?;
    let text = std::fs::read(file).map_err(|e| e.to_string())?;
    Ok(all(&serde_json::from_slice(&text).map_err(|e| e.to_string())?))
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
        at: release["published_at"].as_str().and_then(moment).unwrap_or(0),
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
        .args(["--user-agent", concat!("sagestone/", env!("CARGO_PKG_VERSION")), "--max-filesize", &most.to_string(), "--output"])
        .arg(to).arg(url).output().map_err(|e| e.to_string())?;
    if done.status.success() { Ok(()) } else { Err(String::from_utf8_lossy(&done.stderr).trim().to_string()) }
}

fn folder() -> Result<PathBuf, String> {
    let folder = std::env::temp_dir().join("sagestone-update");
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

/// Starts that version's installer, which replaces this app once it has closed. `before` runs once it is downloaded.
pub fn install(update: &Update, before: impl FnOnce()) -> Result<(), String> {
    let installer = download(update)?;
    before();
    start(&installer, None)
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
            {"name": "Other.zip"}, {"name": FILE, "browser_download_url": url, "digest": digest}]});
        let good = "https://github.com/kwizzt/wow-ask-addon/releases/download/v0.10.0/SagestoneSetup.exe";
        assert_eq!(read(&release("v0.10.0", good, json!("sha256:ab")), "0.9.0").unwrap().version, "0.10.0");
        assert_eq!(read(&release("v0.9.0", good, json!("sha256:ab")), "0.9.0"), None);
        assert_eq!(read(&release("nightly", good, json!("sha256:ab")), "0.9.0"), None);
        assert_eq!(read(&release("v1.0.0", "https://evil.example/x.exe", json!("sha256:ab")), "0.9.0"), None);
        assert_eq!(read(&release("v1.0.0", good, Value::Null), "0.9.0"), None);
    }

    #[test]
    fn lists_the_versions_you_can_go_to() {
        let release = |version: &str, draft: bool| json!({"tag_name": format!("v{version}"), "draft": draft, "body": "\n- First.\n- Second.", "published_at": "2026-12-27T22:34:25Z",
            "assets": [{"name": FILE, "digest": "sha256:ab", "browser_download_url": format!("https://github.com/kwizzt/wow-ask-addon/releases/download/v{version}/{FILE}")}]});
        let mut broken = release("0.18.1", false);
        broken["assets"] = json!([]);
        let found = all(&json!([release("0.17.0", false), release("0.18.0-beta.2", false), release("0.18.0-beta.10", false), release("0.16.0", false),
            release("0.17.0-beta.3", false), release("0.17.0-beta.4", false), release("0.19.0", true), broken, release("nightly", false)]));
        assert_eq!(found.iter().map(|u| u.version.as_str()).collect::<Vec<_>>(), ["0.18.0-beta.10", "0.18.0-beta.2", "0.17.0", "0.17.0-beta.4"]);
        assert_eq!((found[0].finished(), found[2].finished(), found[0].has_wide_edge(), found[2].has_wide_edge()), (false, true, false, true));
        assert_eq!((found[0].first_note(), found[0].at), ("First.".into(), 1_798_410_865_000));
        assert_eq!((moment("1970-01-01T00:00:00Z"), moment("2028-02-29T00:00:01Z"), moment("soon")), (Some(0), Some(1_835_395_201_000), None));
        assert!(all(&json!({"message": "rate limit"})).is_empty());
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
