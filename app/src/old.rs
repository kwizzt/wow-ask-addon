//! Moves what versions before 0.17.0 kept under the app's first name. Nothing else needs this file: it can go,
//! with its two calls, "RenamedFrom" in the installer and moveKeys in the addon, once nobody updates from those.
use crate::setup::{addon_folder, WOW_FOLDER};
use crate::store;

use std::path::Path;

/// What the addon's folder held then.
const FILES: [&str; 4] = ["AskClaude.toc", "AskClaude.lua", "Bindings.xml", "icon.tga"];

/// The app's own settings.
pub fn move_settings() {
    let now = store::folder();
    take_over(&now.with_file_name("AskClaude"), &now);
}

/// Takes over the settings from the old folder, unless there are newer ones already.
fn take_over(old: &Path, new: &Path) {
    for name in [store::FILE, WOW_FOLDER] {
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

/// The addon and its settings in WoW. Says what went wrong, if anything did.
pub fn move_addon(forever: &Path) -> String {
    move_saved(forever);
    if remove_old_addon(forever) {
        return String::new();
    }
    r"The addon's older copy couldn't be removed. Delete Interface\AddOns\AskClaude.".into()
}

/// Takes away the addon under its old name. False if it is still there, where WoW would load both.
fn remove_old_addon(forever: &Path) -> bool {
    let folder = addon_folder(forever, "AskClaude");
    for name in FILES {
        let _ = std::fs::remove_file(folder.join(name));
    }
    let _ = std::fs::remove_dir(&folder); // only succeeds if nothing else is in it
    !folder.join(FILES[0]).exists()
}

/// WoW keeps an addon's settings under its name, in one file for each account. Those move to the new name.
fn move_saved(forever: &Path) {
    const OLD: &[u8] = b"AskClaudeDB = ";
    let changed = |path: &Path| std::fs::metadata(path).and_then(|m| m.modified()).ok();
    for account in std::fs::read_dir(forever.join("WTF").join("Account")).into_iter().flatten().flatten() {
        let saved = account.path().join("SavedVariables");
        let (from, to) = (saved.join("AskClaude.lua"), saved.join("Sagestone.lua"));
        // A game that was open during the update writes the old file once more when it closes.
        if from.is_file() && changed(&from) >= changed(&to) {
            let Ok(data) = std::fs::read(&from) else { continue };
            let Some(at) = data.windows(OLD.len()).position(|part| part == OLD) else { continue };
            if std::fs::write(&to, [&data[..at], b"SagestoneDB = ", &data[at + OLD.len()..]].concat()).is_err() {
                continue;
            }
        }
        let _ = std::fs::remove_file(from);
        let _ = std::fs::remove_file(saved.join("AskClaude.lua.bak"));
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
        take_over(&old, &new);
        assert!(!old.exists() && std::fs::read_to_string(new.join("settings.json")).unwrap() == "mine");
        std::fs::create_dir_all(&old).unwrap();
        std::fs::write(old.join("settings.json"), "older").unwrap();
        take_over(&old, &new);
        assert!(!old.exists() && std::fs::read_to_string(new.join("settings.json")).unwrap() == "mine");
        std::fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn moves_the_addon() {
        let forever = std::env::temp_dir().join(format!("sagestone-old-{}", std::process::id()));
        // From when it was called Ask Claude: the settings in WoW move along, and only one addon stays.
        let (was, saved) = (forever.join("Interface/AddOns/AskClaude"), forever.join("WTF/Account/ME#1/SavedVariables"));
        std::fs::create_dir_all(&was).unwrap();
        std::fs::create_dir_all(&saved).unwrap();
        std::fs::write(was.join("AskClaude.toc"), "x").unwrap();
        std::fs::write(saved.join("AskClaude.lua"), "\r\nAskClaudeDB = {\r\n[\"storage\"] = true,\r\n}\r\n").unwrap();
        assert!(move_addon(&forever).is_empty() && !was.exists() && !saved.join("AskClaude.lua").exists());
        let now = std::fs::read_to_string(saved.join("Sagestone.lua")).unwrap();
        assert_eq!(now, "\r\nSagestoneDB = {\r\n[\"storage\"] = true,\r\n}\r\n");
        std::fs::remove_dir_all(forever).unwrap();
    }
}
