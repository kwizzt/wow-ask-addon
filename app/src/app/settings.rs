//! What the settings window shows and changes: your choices, Claude Code, the addon, and the app's own version.
use super::{chat, say};
use crate::setup::{self, Claude, Then};
use crate::ui::host::{post, Task};
use crate::ui::{theme, Choice, ClaudeStep, Say, Status};
use crate::{claude, store, update, win};
use serde_json::{json, Value};
use std::sync::{LazyLock, Mutex, MutexGuard};

/// What the window shows besides the settings themselves.
#[derive(Default)]
struct Around {
    addon: setup::Addon,
    update: Option<update::Update>,
    versions: Vec<update::Update>, // as last listed
    shortcut_taken: bool,
    updating: bool,
}
static AROUND: LazyLock<Mutex<Around>> = LazyLock::new(Default::default);

fn around() -> MutexGuard<'static, Around> {
    AROUND.lock().unwrap()
}

pub fn status() -> Status {
    let saved = store::load();
    let stay = staying(&saved);
    let paused = chat::paused();
    let around = around();
    Status {
        version: env!("CARGO_PKG_VERSION").into(), model: saved.model, effort: saved.effort, theme: theme::named(&saved.theme).key, beta: saved.beta, stay,
        keys: saved.keys, moved: saved.spot.is_some(),
        paused, startup: win::starts_with_windows(), addon: around.addon.clone(), update: around.update.clone(),
        shortcut_taken: around.shortcut_taken, updating: around.updating,
        place: place().map(|p| p.display().to_string()).unwrap_or_default(),
    }
}

/// Whether this is an older version that was picked in the settings.
fn staying(saved: &store::Settings) -> bool {
    saved.stay == env!("CARGO_PKG_VERSION")
}

/// The folder this app is in.
pub fn place() -> Option<std::path::PathBuf> {
    std::env::current_exe().ok()?.parent().map(|p| p.to_path_buf())
}

pub fn changed() {
    say(Say::Status(Box::new(status())));
}

/// Called when the settings window was made: finds out how Claude Code is doing.
pub fn opened() {
    std::thread::spawn(|| post(Task::Claude { state: setup::claude_state(), problem: String::new() }));
}

/// The taskbar was restarted, so the tray icon has to be put back.
pub fn tray_again() {
    post(Task::Tray { paused: chat::paused() });
}

pub fn choose(choice: Choice) {
    match choice {
        Choice::Model(name) => store::set("model", name.into()),
        Choice::Effort(name) => store::set("effort", name.into()),
        Choice::Theme(name) => store::set("theme", name.into()),
        Choice::Beta(on) => {
            store::set("channel", if on { "beta" } else { "stable" }.into());
            around().update = None; // it may be one this channel doesn't get
            say(Say::Newer(None));
            check_for_update();
        }
        Choice::Paused(on) => {
            chat::pause(on);
            post(Task::Tray { paused: on });
        }
        Choice::Startup(true) => {
            if let Ok(exe) = std::env::current_exe() {
                win::start_with_windows(Some(&format!("\"{}\" --hidden", exe.display())));
            }
        }
        Choice::Startup(false) => win::start_with_windows(None),
        Choice::UsualSpot => chat::forget_spot(),
        // Off while you press new ones, so the old ones can be pressed too.
        Choice::NoKeys => return win::set_keys((0, 0)),
        Choice::Keys(keys) if store::usable(keys) => {
            store::set("keys", json!([keys.0, keys.1]));
            win::set_keys(keys);
        }
        Choice::Keys(_) => {
            win::set_keys(store::load().keys);
            post(Task::KeysProblem("Use Ctrl or Alt with another key.".into()));
        }
    }
    changed();
}

/// Whether Windows gave us the shortcut's keys.
pub fn shortcut_set(ok: bool) {
    around().shortcut_taken = !ok;
    changed();
    if !ok {
        say(Say::Notice("Another program uses the shortcut".into()));
    }
}

/// Keeps the addon in WoW at this app's version, and shows the settings when something is missing or was updated.
/// Then looks for updates from time to time.
pub fn look_after(hidden: bool) {
    let addon = setup::addon(None);
    let ready = addon.installed && setup::claude_state() == Claude::Ready;
    let updated = matches!(addon.then, Then::Reload | Then::Restart);
    around().addon = addon;
    changed();
    if !hidden || !ready || updated {
        post(Task::OpenSettings);
    }
    loop {
        let _ = look_for_update();
        std::thread::sleep(std::time::Duration::from_secs(6 * 3600));
    }
}

/// Installs Claude Code, signs in, or tries it out.
pub fn about_claude(step: ClaudeStep) {
    std::thread::spawn(move || {
        let done = match step {
            ClaudeStep::Install => setup::install_claude(),
            ClaudeStep::SignIn => setup::sign_in(),
            ClaudeStep::Test => {
                let saved = store::load();
                claude::ask("Question: Reply with just the word: Ready", &[], &saved.model, &saved.effort, |_| {}).map(|_| ())
            }
        };
        let state = if step == ClaudeStep::Test && done.is_ok() { Claude::Works } else { setup::claude_state() };
        post(Task::Claude { state, problem: done.err().unwrap_or_default() });
    });
}

pub fn choose_wow() {
    std::thread::spawn(|| {
        if let Some(folder) = win::pick_folder("Pick your World of Warcraft folder") {
            let addon = setup::addon(Some(&folder));
            around().addon = addon;
            changed();
        }
    });
}

pub fn check_for_update() {
    std::thread::spawn(|| post(Task::Checked(look_for_update().is_ok())));
}

fn look_for_update() -> Result<(), String> {
    let beta = store::load().beta;
    let found = update::find(beta)?;
    if store::load().beta != beta {
        return Ok(()); // the channel was changed meanwhile, and is looked at on its own
    }
    around().update = found.clone();
    changed();
    say(Say::Newer(found.filter(|_| !staying(&store::load())).map(|u| u.version)));
    Ok(())
}

pub fn list_versions() {
    std::thread::spawn(|| {
        let found = update::versions().ok().filter(|all| !all.is_empty());
        around().versions = found.clone().unwrap_or_default();
        post(Task::Versions(found));
    });
}

/// Installs the update, or the version that was picked.
pub fn install_update(picked: Option<String>) {
    let (found, stay) = {
        let mut around = around();
        if around.updating {
            return;
        }
        around.updating = true;
        let beta = store::load().beta;
        match &picked {
            None => (around.update.clone(), Value::Null),
            Some(version) => {
                let newest = around.versions.iter().find(|u| beta || u.finished()).is_some_and(|u| u.version == *version);
                (around.versions.iter().find(|u| u.version == *version).cloned(), if newest { Value::Null } else { json!(version) })
            }
        }
    };
    changed();
    std::thread::spawn(move || {
        let done = found.ok_or("There is no update.".to_string()).and_then(|u| {
            update::install(&u, || {
                store::set("stay", stay);
                if u.has_wide_edge() {
                    store::unfit_spot(win::popup_scale);
                }
            })
        });
        around().updating = false;
        match done {
            Ok(()) => post(Task::Quit), // the installer opens the new version
            Err(problem) => {
                store::fit_spot(win::popup_scale);
                post(Task::InstallFailed(problem));
                changed();
            }
        }
    });
}

pub fn relocate() {
    std::thread::spawn(|| {
        let Some(picked) = win::pick_folder("Pick where to move Sagestone") else { return };
        let to = match setup::new_place(&picked, &place().unwrap_or_default()) {
            Ok(to) => to,
            Err(problem) => return post(Task::Moving(problem, true)),
        };
        if std::mem::replace(&mut around().updating, true) {
            return;
        }
        post(Task::Moving(format!("Moving to {}. Sagestone closes and opens again by itself.", to.display()), false));
        changed();
        let done = update::relocate(&to);
        around().updating = false;
        match done {
            Ok(()) => post(Task::Quit), // the installer opens it in the new folder
            Err(problem) => {
                post(Task::Moving(problem, true));
                changed();
            }
        }
    });
}
