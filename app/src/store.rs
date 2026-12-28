//! Your settings.
use crate::protocol::{EFFORTS, MODELS};
use serde_json::{json, Value};
use std::path::PathBuf;

pub const FILE: &str = "settings.json";
pub const THEMES: [&str; 5] = ["midnight", "gilded", "parchment", "arcane", "forge"];

pub fn folder() -> PathBuf {
    let base = std::env::var_os(if cfg!(windows) { "LOCALAPPDATA" } else { "HOME" });
    base.map(PathBuf::from).unwrap_or_default().join("Sagestone")
}

#[derive(Clone, PartialEq, Debug)]
pub struct Settings {
    pub model: String,
    pub effort: String,
    pub theme: String,
    pub stay: String, // an older version that was picked, so newer ones aren't announced
    pub beta: bool, // whether new versions are offered before they are finished
    pub keys: (u32, u32), // held keys (1 Alt, 2 Ctrl, 4 Shift) and the key itself
    pub spot: Option<(i32, i32)>,
}

/// Needs Ctrl or Alt, unless it is a function key.
pub fn usable(keys: (u32, u32)) -> bool {
    keys.0 <= 7 && (8..=254).contains(&keys.1) && (keys.0 & 3 != 0 || (0x70..=0x87).contains(&keys.1))
}

fn read_file() -> Value {
    let v: Value = std::fs::read(folder().join(FILE)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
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
        stay: v["stay"].as_str().unwrap_or_default().into(),
        beta: v["channel"] == "beta",
        keys: keys.filter(|k| usable(*k)).unwrap_or((6, 0x20)), // Ctrl+Shift+Space
        spot: pair("spot").and_then(|(x, y)| Some((i32::try_from(x).ok()?, i32::try_from(y).ok()?))),
    }
}

pub fn load() -> Settings {
    from(&read_file())
}

/// Until 0.17.1 the remembered place was that of a window with an empty edge around the popup. That edge is gone, so the
/// place moves in by as much, once, and the popup stays where it was.
pub fn fit_spot(scale_at: impl Fn(i32, i32) -> f64) {
    move_spot(true, scale_at);
}

/// The other way around, before going back to a version from then.
pub fn unfit_spot(scale_at: impl Fn(i32, i32) -> f64) {
    move_spot(false, scale_at);
}

fn move_spot(fitted: bool, scale_at: impl Fn(i32, i32) -> f64) {
    let mut v = read_file();
    if (v["fitted"] == true) != fitted {
        fit(&mut v, fitted, scale_at);
        write(FILE, &v);
    }
}

fn fit(v: &mut Value, fitted: bool, scale_at: impl Fn(i32, i32) -> f64) {
    const EDGE: (f64, f64) = (24.0, 16.0); // it was this wide at the left and at the top
    if let Some((x, y)) = from(v).spot {
        let by = scale_at(x, y) * if fitted { 1.0 } else { -1.0 };
        v["spot"] = json!([x.saturating_add((EDGE.0 * by).round() as i32), y.saturating_add((EDGE.1 * by).round() as i32)]);
    }
    v["fitted"] = json!(fitted);
}

/// Changes one thing and leaves the rest of the file as it was.
pub fn set(key: &str, value: Value) {
    let mut v = read_file();
    v[key] = value;
    write(FILE, &v);
}

pub fn write(name: &str, v: &Value) {
    let path = folder().join(name);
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
    fn an_older_place_moves_in_by_the_edge_that_is_gone() {
        let mut v = json!({"spot": [-24, -16], "model": "opus"});
        fit(&mut v, true, |_, _| 1.0);
        assert_eq!(v, json!({"spot": [0, 0], "model": "opus", "fitted": true}));
        let mut v = json!({"spot": [100, 50]});
        fit(&mut v, true, |_, _| 1.5);
        assert_eq!(from(&v).spot, Some((136, 74)));
        fit(&mut v, false, |_, _| 1.5);
        assert_eq!(v, json!({"spot": [100, 50], "fitted": false}));
        let mut v = json!({"spot": null});
        fit(&mut v, true, |_, _| 1.0);
        assert_eq!((from(&v).spot, &v["fitted"]), (None, &json!(true)));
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
