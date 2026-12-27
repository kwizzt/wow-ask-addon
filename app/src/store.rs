//! Your settings, kept in the same file the older app used.
use crate::protocol::{EFFORTS, MODELS};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

pub const THEMES: [&str; 5] = ["midnight", "gilded", "parchment", "arcane", "forge"];

fn base() -> PathBuf {
    std::env::var_os(if cfg!(windows) { "LOCALAPPDATA" } else { "HOME" }).map(PathBuf::from).unwrap_or_default()
}

pub fn folder() -> PathBuf {
    base().join("Sagestone")
}

/// Where everything was while the app was called Ask Claude.
pub fn old_folder() -> PathBuf {
    base().join("AskClaude")
}

/// Takes over the settings from the old folder, unless there are newer ones already.
pub fn adopt(old: &Path, new: &Path) {
    for name in ["settings.json", "wow-folder.txt"] {
        let (from, to) = (old.join(name), new.join(name));
        if !from.is_file() {
            continue;
        }
        if to.exists() {
            let _ = std::fs::remove_file(from);
        } else {
            let _ = std::fs::create_dir_all(new);
            let _ = std::fs::rename(from, to);
        }
    }
    let _ = std::fs::remove_dir(old); // only works if nothing else is in it
}

#[derive(Clone, PartialEq, Debug)]
pub struct Settings {
    pub model: String,
    pub effort: String,
    pub theme: String,
    pub beta: bool, // whether new versions are offered before they are finished
    pub keys: (u32, u32), // held keys (1 Alt, 2 Ctrl, 4 Shift) and the key itself
    pub spot: Option<(i32, i32)>,
}

/// Needs Ctrl or Alt, unless it is a function key.
pub fn usable(keys: (u32, u32)) -> bool {
    keys.0 <= 7 && (8..=254).contains(&keys.1) && (keys.0 & 3 != 0 || (0x70..=0x87).contains(&keys.1))
}

fn read_file() -> Value {
    let v: Value = std::fs::read(folder().join("settings.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    if v.is_object() { v } else { json!({}) }
}

fn from(v: &Value) -> Settings {
    let pick = |key: &str, allowed: &[&str], usual: &str| {
        v[key].as_str().filter(|s| allowed.contains(s)).unwrap_or(usual).to_string()
    };
    let pair = |key: &str| Some((v[key][0].as_i64()?, v[key][1].as_i64()?));
    let keys = pair("keys").and_then(|(a, b)| Some((u32::try_from(a).ok()?, u32::try_from(b).ok()?)));
    Settings {
        model: pick("model", &MODELS, "sonnet"),
        effort: pick("effort", &EFFORTS, "medium"),
        theme: pick("theme", &THEMES, "midnight"),
        beta: v["channel"] == "beta",
        keys: keys.filter(|k| usable(*k)).unwrap_or((6, 0x20)), // Ctrl+Shift+Space
        spot: pair("spot").and_then(|(x, y)| Some((i32::try_from(x).ok()?, i32::try_from(y).ok()?))),
    }
}

pub fn load() -> Settings {
    from(&read_file())
}

/// Changes one thing and leaves the rest of the file as it was.
pub fn set(key: &str, value: Value) {
    let mut v = read_file();
    v[key] = value;
    let path = folder().join("settings.json");
    let _ = std::fs::create_dir_all(folder());
    // Write beside it first, so a crash can't leave half a file.
    let beside = path.with_extension("new");
    if std::fs::write(&beside, v.to_string()).is_ok() {
        let _ = std::fs::rename(beside, path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn takes_over_the_old_settings_once() {
        let base = std::env::temp_dir().join(format!("sagestone-adopt-{}", std::process::id()));
        let (old, new) = (base.join("AskClaude"), base.join("Sagestone"));
        std::fs::create_dir_all(&old).unwrap();
        std::fs::write(old.join("settings.json"), "mine").unwrap();
        adopt(&old, &new);
        assert!(!old.exists() && std::fs::read_to_string(new.join("settings.json")).unwrap() == "mine");
        std::fs::create_dir_all(&old).unwrap();
        std::fs::write(old.join("settings.json"), "older").unwrap();
        adopt(&old, &new);
        assert!(!old.exists() && std::fs::read_to_string(new.join("settings.json")).unwrap() == "mine");
        std::fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn ignores_what_makes_no_sense() {
        let usual = from(&json!({}));
        assert_eq!((usual.model.as_str(), usual.effort.as_str(), usual.keys, usual.spot), ("sonnet", "medium", (6, 0x20), None));
        assert_eq!(from(&json!({"model": "evil", "effort": 3, "keys": [4, 65], "spot": "x"})), usual);
        assert_eq!(from(&json!({"keys": [-1, 65], "spot": [1]})), usual);
        let mine = from(&json!({"model": "opus", "effort": "max", "keys": [0, 0x78], "spot": [-900, 40], "theme": "Dark"}));
        assert_eq!((mine.model.as_str(), mine.keys, mine.spot), ("opus", (0, 0x78), Some((-900, 40))));
        assert!(from(&json!({"channel": "beta"})).beta && !from(&json!({"channel": true})).beta && !usual.beta);
        assert_eq!((mine.theme.as_str(), from(&json!({"theme": "forge"})).theme.as_str()), ("midnight", "forge")); // "Dark" is from an older app
    }
}
