//! What the app does with what it hears from Windows, the popup and the settings.
mod chat;
mod settings;

use crate::ui::host::{self, post, Task};
use crate::ui::{Do, Say};
use crate::win::Signal;
use crate::{old, past, setup, store, update, win};
pub use chat::moved;
pub use settings::{opened as settings_opened, status, tray_again};

fn say(say: Say) {
    post(Task::Say(say));
}

/// For a folder or a page: opens it as Windows usually does.
fn explore(what: impl AsRef<std::ffi::OsStr>) {
    let _ = setup::quiet("explorer.exe").arg(what).spawn();
}

/// What the popup or the settings window asks for.
fn act(wish: Do) {
    match wish {
        Do::Engage => chat::engage(),
        Do::Closing => chat::closing(),
        Do::Faded => chat::faded(),
        Do::Typed(text) => chat::typed(&text),
        Do::Again => chat::again(),
        Do::NewChat => chat::new_chat(),
        Do::Past => host::tell(&Say::Past(past::list())),
        Do::OpenPast(id) => chat::open_past(id),
        Do::Forget(id) => chat::forget(id),
        Do::Settings => post(Task::OpenSettings),
        Do::Choose(choice) => settings::choose(choice),
        Do::Claude(step) => settings::about_claude(step),
        Do::ChooseWow => settings::choose_wow(),
        Do::OpenPlace => {
            if let Some(place) = settings::place() {
                explore(place);
            }
        }
        Do::OpenSite => explore(update::SITE), // in your usual browser
        Do::Relocate => settings::relocate(),
        Do::TryPopup => post(Task::Summon),
        Do::CheckUpdate => settings::check_for_update(),
        Do::InstallUpdate => settings::install_update(None),
        Do::Versions => settings::list_versions(),
        Do::InstallVersion(version) => settings::install_update(Some(version)),
        Do::Drag(..) | Do::Copy(_) | Do::Paste => {} // about windows only
    }
}

fn task(task: Task) {
    match task {
        Task::Summon | Task::Signal(Signal::Shortcut) => chat::summon(),
        Task::Signal(Signal::Copied(text)) => chat::from_game(&text),
        Task::Signal(Signal::ShortcutSet(ok)) => settings::shortcut_set(ok),
        Task::Signal(Signal::Open) => post(Task::OpenSettings),
        Task::Signal(Signal::Quit) => post(Task::Quit),
        _ => {}
    }
}

pub fn run() {
    let asked = |word: &str| std::env::args().any(|a| a == word);
    if asked("--remove") {
        win::tell_running(true);
        old::move_settings();
        setup::remove();
        std::thread::sleep(std::time::Duration::from_secs(2)); // for the running copy to close
        return;
    }
    if !win::only_one() {
        if !asked("--hidden") {
            win::tell_running(false);
        }
        return;
    }
    old::move_settings();
    store::fit_spot(win::popup_scale);
    let hidden = asked("--hidden");
    host::run(move || {
        settings::changed();
        std::thread::spawn(move || settings::look_after(hidden));
        win::watch(store::load().keys, |signal| post(Task::Signal(signal)));
    }, act, task);
}
