//! Putting the addon into WoW, installing Claude Code, and tidying up after the older app.
use crate::{claude, store, win};

use std::path::{Path, PathBuf};
use std::process::Command;

const FLAVOR: &str = "_forever_";
const ADDON: [(&str, &[u8]); 4] = [
    ("Sagestone.toc", include_bytes!("../../addon/Sagestone/Sagestone.toc")),
    ("Sagestone.lua", include_bytes!("../../addon/Sagestone/Sagestone.lua")),
    ("Bindings.xml", include_bytes!("../../addon/Sagestone/Bindings.xml")),
    ("icon.tga", include_bytes!("../../addon/Sagestone/icon.tga")),
];

/// What the addon's folder held while it was called Ask Claude.
const OLD_ADDON: [&str; 4] = ["AskClaude.toc", "AskClaude.lua", "Bindings.xml", "icon.tga"];

/// Accepts the WoW folder, the _forever_ folder, or anything inside it.
pub fn forever_folder(path: &Path) -> Option<PathBuf> {
    path.ancestors().find_map(|p| {
        if p.file_name().is_some_and(|n| n.eq_ignore_ascii_case(FLAVOR)) && p.is_dir() {
            return Some(p.to_path_buf());
        }
        Some(p.join(FLAVOR)).filter(|inner| inner.is_dir())
    })
}

fn remembered() -> Option<PathBuf> {
    let text = std::fs::read_to_string(store::folder().join("wow-folder.txt")).ok()?;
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

#[derive(Clone, Default, Debug, PartialEq)]
pub struct Addon {
    pub installed: bool,
    pub folder: String,
    pub problem: String,
    /// What to do in WoW before it notices: "restart", "reload" or nothing.
    pub then: &'static str,
}

/// Takes away the addon under its old name. False if it is still there, where WoW would load both.
fn remove_old_addon(forever: &Path) -> bool {
    let folder = forever.join("Interface").join("AddOns").join("AskClaude");
    for name in OLD_ADDON {
        let _ = std::fs::remove_file(folder.join(name));
    }
    let _ = std::fs::remove_dir(&folder); // only succeeds if nothing else is in it
    !folder.join(OLD_ADDON[0]).exists()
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

/// Copies the addon in if it is missing or from another version.
fn install_into(forever: &Path) -> Addon {
    let folder = forever.join("Interface").join("AddOns").join("Sagestone");
    let new = !folder.join(ADDON[0].0).is_file();
    let mut changed = false;
    let mut write = || -> std::io::Result<()> {
        for (name, data) in ADDON {
            let path = folder.join(name);
            if std::fs::read(&path).ok().as_deref() != Some(data) {
                std::fs::create_dir_all(&folder)?;
                std::fs::write(path, data)?;
                changed = true;
            }
        }
        Ok(())
    };
    let mut problem = write().err().map(|e| format!("The addon couldn't be copied: {e}")).unwrap_or_default();
    if problem.is_empty() {
        move_saved(forever);
        if !remove_old_addon(forever) {
            problem = r"The addon's older copy couldn't be removed. Delete Interface\AddOns\AskClaude.".into();
        }
    }
    Addon {
        installed: problem.is_empty(),
        folder: folder.to_string_lossy().into_owned(),
        problem,
        then: if !changed { "" } else if new { "restart" } else { "reload" },
    }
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
        let _ = std::fs::write(store::folder().join("wow-folder.txt"), forever.to_string_lossy().as_bytes());
    }
    done
}

/// For uninstalling: takes away only what this app added.
pub fn remove() {
    win::start_with_windows(None);
    if let Some(forever) = remembered() {
        let folder = forever.join("Interface").join("AddOns").join("Sagestone");
        for (name, _) in ADDON {
            let _ = std::fs::remove_file(folder.join(name));
        }
        let _ = std::fs::remove_dir(folder); // only succeeds if nothing else is in it
        remove_old_addon(&forever);
    }
}

/// Removes what older versions left behind. Their files can be in use for a moment, so it tries for a while.
pub fn tidy(folder: PathBuf) {
    std::thread::spawn(move || {
        // What the older apps left: the Python one in our own folder, and what the web engine kept beside it.
        let mut old: Vec<PathBuf> = ["python", "lib", "setup", "__pycache__", "ask_claude.py", "icon.ico"].iter().map(|n| folder.join(n)).collect();
        if cfg!(windows) {
            old.extend(folder.parent().map(|p| p.join("io.github.kwizzt.askclaude")));
        }
        for _ in 0..30 {
            let left = old.iter().filter(|path| {
                let _ = if path.is_dir() { std::fs::remove_dir_all(path) } else { std::fs::remove_file(path) };
                path.exists()
            });
            if left.count() == 0 {
                let _ = std::fs::remove_dir(&folder); // only succeeds if nothing else is in it
                return;
            }
            std::thread::sleep(std::time::Duration::from_secs(2));
        }
    });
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

/// "missing", "signed out" or "ready"
pub fn claude_state() -> &'static str {
    let Some(exe) = claude::find() else { return "missing" };
    let Ok(out) = quiet(exe).args(["auth", "status"]).output() else { return "missing" };
    match serde_json::from_slice::<serde_json::Value>(&out.stdout) {
        Ok(v) if v["loggedIn"].as_bool() != Some(true) => "signed out",
        _ => "ready", // unclear: let the first question show any problem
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
    if claude_state() == "ready" { Ok(()) } else { Err("Not signed in yet.".into()) }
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
        assert!(first.installed && first.then == "restart", "{first:?}");
        assert_eq!(install_into(&forever).then, "");
        let lua = forever.join("Interface/AddOns/Sagestone/Sagestone.lua");
        std::fs::write(&lua, "old").unwrap();
        assert_eq!(install_into(&forever).then, "reload");
        assert!(std::fs::read_to_string(lua).unwrap().contains("WOWASK"));

        // From when it was called Ask Claude: the settings in WoW move along, and only one addon stays.
        let (was, saved) = (forever.join("Interface/AddOns/AskClaude"), forever.join("WTF/Account/ME#1/SavedVariables"));
        std::fs::create_dir_all(&was).unwrap();
        std::fs::create_dir_all(&saved).unwrap();
        std::fs::write(was.join("AskClaude.toc"), "x").unwrap();
        std::fs::write(saved.join("AskClaude.lua"), "\r\nAskClaudeDB = {\r\n[\"storage\"] = true,\r\n}\r\n").unwrap();
        assert!(install_into(&forever).installed && !was.exists() && !saved.join("AskClaude.lua").exists());
        let now = std::fs::read_to_string(saved.join("Sagestone.lua")).unwrap();
        assert_eq!(now, "\r\nSagestoneDB = {\r\n[\"storage\"] = true,\r\n}\r\n");

        let old = base.join("AskClaude");
        std::fs::create_dir_all(old.join("python").join("DLLs")).unwrap();
        std::fs::write(old.join("ask_claude.py"), "x").unwrap();
        std::fs::write(old.join("settings.json"), "{}").unwrap();
        tidy(old.clone());
        std::thread::sleep(std::time::Duration::from_millis(500));
        assert!(!old.join("python").exists() && !old.join("ask_claude.py").exists() && old.join("settings.json").exists());
        std::fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn picks_a_folder_of_its_own() {
        let base = std::env::temp_dir().join(format!("sagestone-place-{}", std::process::id()));
        let (now, games, own) = (base.join("AskClaude"), base.join("My Games"), base.join("sagestone"));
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
