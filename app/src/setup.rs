//! Putting the addon into WoW, installing Claude Code, and taking it out again.
use crate::{claude, old, store, win};

use std::path::{Path, PathBuf};
use std::process::Command;

const FLAVOR: &str = "_forever_";

/// The addon's files, which the app brings along. A test checks that none is missing.
macro_rules! files {
    ($($name:literal)*) => { &[$(($name, include_bytes!(concat!("../../addon/Sagestone/", $name)))),*] };
}
const ADDON: &[(&str, &[u8])] = files![
    "Sagestone.toc" "Bindings.xml" "icon.tga"
    "Basics.lua" "Items.lua" "Prices.lua" "Quests.lua" "Gear.lua" "Bags.lua" "QuestText.lua" "Question.lua" "Crafting.lua" "Widgets.lua" "Choices.lua"
    "Box.lua" "Typing.lua" "Copying.lua" "CraftList.lua" "Hover.lua" "CleanupRules.lua" "BagWindows.lua" "CleanupList.lua" "Sagestone.lua"
];
/// Where the app remembers the WoW folder it found, or that you picked.
pub const WOW_FOLDER: &str = "wow-folder.txt";

/// Accepts the WoW folder, the _forever_ folder, or anything inside it.
pub fn forever_folder(path: &Path) -> Option<PathBuf> {
    path.ancestors().find_map(|p| {
        if p.file_name().is_some_and(|n| n.eq_ignore_ascii_case(FLAVOR)) && p.is_dir() {
            return Some(p.to_path_buf());
        }
        Some(p.join(FLAVOR)).filter(|inner| inner.is_dir())
    })
}

/// An addon's folder in WoW.
pub fn addon_folder(forever: &Path, name: &str) -> PathBuf {
    forever.join("Interface").join("AddOns").join(name)
}

fn remembered() -> Option<PathBuf> {
    let text = std::fs::read_to_string(store::folder().join(WOW_FOLDER)).ok()?;
    Some(PathBuf::from(text.trim())).filter(|p| p.is_dir())
}

fn find_wow() -> Option<PathBuf> {
    let mut places: Vec<PathBuf> = remembered().into_iter().collect();
    for key in [r"SOFTWARE\WOW6432Node\Blizzard Entertainment\World of Warcraft", r"SOFTWARE\Blizzard Entertainment\World of Warcraft"] {
        places.extend(win::registry(true, key, "InstallPath").map(PathBuf::from));
    }
    if cfg!(windows) {
        for drive in 'C'..='H' {
            for sub in [r"Program Files (x86)\", r"Program Files\", r"Games\", ""] {
                places.push(format!(r"{drive}:\{sub}World of Warcraft").into());
            }
        }
    }
    places.iter().filter(|p| p.is_dir()).find_map(|p| forever_folder(p))
}

/// What to do in WoW before it notices a change to the addon.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub enum Then {
    #[default]
    Nothing,
    /// Restart it, and then set your key: the addon wasn't there before.
    SetUp,
    Reload,
    /// The update brought new files, and WoW only finds those when it starts.
    Restart,
}

#[derive(Clone, Default, Debug, PartialEq)]
pub struct Addon {
    pub installed: bool,
    pub problem: String,
    pub then: Then,
}

/// Copies the addon in if it is missing or from another version.
fn install_into(forever: &Path) -> Addon {
    let folder = addon_folder(forever, "Sagestone");
    let there = |name: &str| folder.join(name).is_file();
    let after = if !there(ADDON[0].0) { Then::SetUp } else if ADDON.iter().any(|(name, _)| !there(name)) { Then::Restart } else { Then::Reload };
    let mut then = Then::Nothing;
    let mut write = || -> std::io::Result<()> {
        for (name, data) in ADDON {
            let path = folder.join(name);
            if std::fs::read(&path).ok().as_deref() != Some(data) {
                std::fs::create_dir_all(&folder)?;
                std::fs::write(path, data)?;
                then = after;
            }
        }
        Ok(())
    };
    let mut problem = write().err().map(|e| format!("The addon couldn't be copied: {e}")).unwrap_or_default();
    if problem.is_empty() {
        problem = old::move_addon(forever);
    }
    Addon { installed: problem.is_empty(), problem, then }
}

pub fn addon(chosen: Option<&Path>) -> Addon {
    let forever = match chosen {
        Some(path) => forever_folder(path),
        None => find_wow(),
    };
    let Some(forever) = forever else {
        let problem = if chosen.is_some() { "That folder has no WoW Forever in it." } else { "WoW Forever wasn't found." };
        return Addon { problem: problem.into(), ..Default::default() };
    };
    let done = install_into(&forever);
    if done.installed {
        let _ = std::fs::create_dir_all(store::folder());
        let _ = std::fs::write(store::folder().join(WOW_FOLDER), forever.to_string_lossy().as_bytes());
    }
    done
}

/// For uninstalling: takes away only what this app added.
pub fn remove() {
    win::start_with_windows(None);
    if let Some(forever) = remembered() {
        let folder = addon_folder(&forever, "Sagestone");
        for (name, _) in ADDON {
            let _ = std::fs::remove_file(folder.join(name));
        }
        let _ = std::fs::remove_dir(folder); // only succeeds if nothing else is in it
        old::move_addon(&forever);
    }
}

pub fn quiet(program: impl AsRef<std::ffi::OsStr>) -> Command {
    #[allow(unused_mut)]
    let mut command = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000); // no console window
    }
    command.env_remove("ANTHROPIC_API_KEY"); // use the plan, not paid API billing
    command
}

/// How Claude Code is doing, as far as the app knows.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub enum Claude {
    #[default]
    Checking,
    Missing,
    Installing,
    SignedOut,
    SigningIn,
    Ready,
    Testing,
    Works,
}

/// Finds out whether Claude Code is missing, signed out or ready.
pub fn claude_state() -> Claude {
    let Some(exe) = claude::find() else { return Claude::Missing };
    let Ok(out) = quiet(exe).args(["auth", "status"]).output() else { return Claude::Missing };
    match serde_json::from_slice::<serde_json::Value>(&out.stdout) {
        Ok(v) if v["loggedIn"].as_bool() != Some(true) => Claude::SignedOut,
        _ => Claude::Ready, // unclear: let the first question show any problem
    }
}

/// Where the app goes when you pick this folder: into one of its own there. Or why it can't.
pub fn new_place(picked: &Path, now: &Path) -> Result<PathBuf, String> {
    const NAME: &str = "Sagestone";
    let own = picked.file_name().is_some_and(|n| n.eq_ignore_ascii_case(NAME));
    let to = if own { picked.to_path_buf() } else { picked.join(NAME) };
    let real = |p: &Path| p.canonicalize().ok();
    if real(now).is_some_and(|now| Some(&now) == real(&to).as_ref() || Some(&now) == real(picked).as_ref()) {
        return Err("Sagestone is already in that folder.".into());
    }
    // Later updates have no administrator rights either.
    let test = if to.is_dir() { &to } else { picked }.join("sagestone-test.tmp");
    std::fs::create_dir(&test).map_err(|_| "Sagestone can't write to that folder without administrator rights. Pick another one.")?;
    let _ = std::fs::remove_dir(test);
    Ok(to)
}

/// Runs Anthropic's own installer.
pub fn install_claude() -> Result<(), String> {
    let out = quiet("powershell")
        .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", "irm https://claude.ai/install.ps1 | iex"])
        .env_remove("PSModulePath") // inherited from PowerShell 7, it breaks this one
        .output().map_err(|e| e.to_string())?;
    if claude::find().is_some() {
        return Ok(());
    }
    let words = String::from_utf8_lossy(&out.stdout).into_owned() + &String::from_utf8_lossy(&out.stderr);
    let words: Vec<char> = words.trim().chars().collect();
    Err(format!("Claude Code didn't install. {}", words[words.len().saturating_sub(300)..].iter().collect::<String>()))
}

/// Opens the browser. The small console stays visible in case it needs a code.
pub fn sign_in() -> Result<(), String> {
    let mut command = Command::new(claude::find().ok_or("Claude Code isn't installed yet.")?);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0000_0010); // its own console
    }
    command.args(["auth", "login", "--claudeai"]).env_remove("ANTHROPIC_API_KEY").status().map_err(|e| e.to_string())?;
    if claude_state() == Claude::Ready { Ok(()) } else { Err("Not signed in yet.".into()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn puts_the_addon_in_and_keeps_it_current() {
        let base = std::env::temp_dir().join(format!("sagestone-test-{}", std::process::id()));
        let forever = base.join("World of Warcraft").join("_forever_");
        std::fs::create_dir_all(forever.join("Interface")).unwrap();
        assert_eq!(forever_folder(&base.join("World of Warcraft")), Some(forever.clone()));
        assert_eq!(forever_folder(&forever.join("Interface")), Some(forever.clone()));
        assert_eq!(forever_folder(&base), None);
        let first = install_into(&forever);
        assert!(first.installed && first.then == Then::SetUp, "{first:?}");
        assert_eq!(install_into(&forever).then, Then::Nothing);
        let lua = addon_folder(&forever, "Sagestone").join("Question.lua");
        std::fs::write(&lua, "old").unwrap();
        assert_eq!(install_into(&forever).then, Then::Reload);
        assert!(std::fs::read_to_string(&lua).unwrap().contains("WOWASK"));
        // An update that adds a file.
        std::fs::remove_file(lua).unwrap();
        std::fs::write(addon_folder(&forever, "Sagestone").join("Sagestone.toc"), "old").unwrap();
        assert_eq!(install_into(&forever).then, Then::Restart);
        std::fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn brings_every_file_of_the_addon() {
        let toc = String::from_utf8_lossy(ADDON[0].1);
        let listed: Vec<_> = toc.lines().filter(|l| l.ends_with(".lua")).collect();
        let brought: Vec<_> = ADDON.iter().map(|(name, _)| *name).filter(|name| name.ends_with(".lua")).collect();
        assert_eq!(listed, brought);
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../addon/Sagestone");
        assert_eq!(std::fs::read_dir(folder).unwrap().count(), ADDON.len());
    }

    #[test]
    fn picks_a_folder_of_its_own() {
        let base = std::env::temp_dir().join(format!("sagestone-place-{}", std::process::id()));
        let (now, games, own) = (base.join("Here"), base.join("My Games"), base.join("sagestone"));
        for folder in [&now, &games, &own] {
            std::fs::create_dir_all(folder).unwrap();
        }
        assert_eq!(new_place(&games, &now), Ok(games.join("Sagestone")));
        assert_eq!(new_place(&own, &now), Ok(own.clone())); // no second folder inside
        assert!(new_place(&now, &now).unwrap_err().contains("already"));
        assert!(new_place(&own, &own).unwrap_err().contains("already"));
        assert!(new_place(&base.join("missing"), &now).unwrap_err().contains("can't write"));
        assert_eq!(std::fs::read_dir(&games).unwrap().count(), 0); // nothing is left behind
        std::fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn same_version_everywhere() {
        let version = env!("CARGO_PKG_VERSION");
        assert!(String::from_utf8_lossy(ADDON[0].1).lines().any(|l| l == format!("## Version: {version}")));
        // A beta has the notes of the version it leads up to.
        assert!(include_str!("../../CHANGELOG.md").lines().any(|l| l == format!("## {}", version.split('-').next().unwrap())));
    }
}
