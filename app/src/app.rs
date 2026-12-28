//! What the app does: hears a question copied in the game, asks Claude, and tells the popup and the settings.
use crate::ui::host::{self, post, Task};
use crate::ui::popup::{Item, WIDTH};
use crate::ui::{theme, Do, Say, Status};
use crate::win::{Handle, Signal};
use crate::{claude, old, past, protocol, setup, store, update, win};
use serde_json::{json, Value};
use std::collections::HashSet;
use std::sync::{LazyLock, Mutex, MutexGuard};

const BESIDE: f64 = 24.0; // between the popup's usual place and the edge of the game
const UNDER: f64 = 32.0; // and the least there is below it
const HISTORY: usize = 3; // earlier exchanges sent along, so follow-ups work

#[derive(Default)]
struct Chat {
    history: Vec<(String, String)>,
    answered: HashSet<String>,
    asking: Option<String>,
    next: Option<(String, String)>, // copied while Claude was busy: answered right after
    details: String, // the character, from the last question asked in the game
    round: u64,      // goes up with every new chat, so an old answer can't land in it
    game: Handle,
    back: Handle, // the window to return to when the popup closes
    shown: bool,
    used: bool, // clicked or summoned: stays until closed, and may be moved
    spot: Option<(i32, i32)>,
    paused: bool,
    current: Option<u64>, // the past chat this one is kept as, once it has an answer
    last: Option<Asked>, // for asking again with another model
}
static CHAT: LazyLock<Mutex<Chat>> = LazyLock::new(|| Mutex::new(Chat { spot: store::load().spot, ..Default::default() }));

fn chat() -> MutexGuard<'static, Chat> {
    CHAT.lock().unwrap()
}

#[derive(Clone)]
struct Asked {
    shown: String,
    item: Option<Item>,
    body: String,
    fresh: bool, // from the game: starts its own view in the popup
}

/// What the settings window shows besides the settings themselves.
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

fn say(say: Say) {
    post(Task::Say(say));
}

/// Runs on the windows' thread, like everything that shows or hides something.
fn show(summoned: bool) {
    let mut c = chat();
    if let Some(game) = win::game_in_front() {
        c.game = game;
    }
    if !c.shown {
        c.used = false;
        let a = win::area(c.game).unwrap_or_else(win::main_screen);
        let usual = (a.x + (a.width - ((WIDTH + BESIDE) * a.scale) as i32).max(0), a.y + (a.height as f64 * 0.11 + 16.0 * a.scale) as i32);
        let (x, y) = c.spot.filter(|(x, y)| win::on_screen(*x, *y)).unwrap_or(usual);
        let room = ((a.y + a.height - y) as f64 / a.scale - UNDER).clamp(260.0, 620.0).floor();
        c.shown = true;
        drop(c); // Windows can call back while the window is shown
        host::tell(&Say::Room(room));
        host::show_popup(x, y);
        c = chat();
    }
    if summoned {
        c.used = true;
    }
    let empty = c.history.is_empty() && c.asking.is_none();
    drop(c);
    host::tell(&Say::Show { summoned, empty });
    if summoned {
        win::take_keyboard(host::popup_handle());
    }
}

fn summon() {
    let front = win::front();
    let shown = chat().shown;
    if shown && front == host::popup_handle() {
        host::tell(&Say::Hide);
        return;
    }
    chat().back = front;
    show(true);
}

/// The popup was dragged somewhere else.
pub fn moved(x: i32, y: i32) {
    let mut c = chat();
    if c.shown {
        c.spot = Some((x, y));
    }
}

/// A question copied in the game.
fn from_game(text: &str) {
    let Some((id, body)) = protocol::parse(text) else { return };
    {
        let mut c = chat();
        if c.paused || c.asking.as_ref() == Some(&id) {
            return;
        }
        c.back = win::front();
    }
    show(false);
    let mut c = chat();
    if c.answered.contains(&id) {
        return; // copied the same question again: showing the chat is enough
    }
    if c.asking.is_some() {
        c.next = Some((id, body));
        say(Say::Notice("I'll answer that one next".into()));
        return;
    }
    drop(c);
    begin(id, &body);
}

/// Starts on a question from the game.
fn begin(id: String, body: &str) {
    let body = protocol::without_options(body);
    let details = protocol::character(body);
    if !details.is_empty() {
        chat().details = details.to_string();
    }
    let item = protocol::linked_item(body).map(|(name, note)| Item { name, note, quest: false })
        .or_else(|| protocol::linked_quest(body).map(|(name, note)| Item { name, note, quest: true }));
    start(id, Asked { shown: protocol::shown_question(body), item, body: body.to_string(), fresh: true }, false);
}

fn start(id: String, asked: Asked, again: bool) {
    let store::Settings { model, effort, .. } = store::load();
    let Asked { shown, item, body, fresh } = asked.clone();
    let (history, round) = {
        let mut c = chat();
        c.asking = Some(id.clone());
        c.last = Some(asked);
        if fresh && !again {
            c.current = None; // each question from the game is a chat of its own in the list
        }
        (c.history.clone(), c.round)
    };
    say(Say::Question { text: shown.clone(), item: item.clone(), fresh, again, model: model.clone(), effort: effort.clone() });
    std::thread::spawn(move || {
        let key = past::key(&body, &history, &model, &effort, claude::SYSTEM);
        let found = if again { None } else { past::find(&key) };
        let (at, saved) = found.as_ref().map_or((0, None), |t| (t.at, Some(past::ago(t.at, past::now()))));
        let answer = if let Some(found) = found { Ok(found.answer) } else { claude::ask(&body, &history, &model, &effort, |progress| {
            if chat().round == round {
                say(match progress {
                    claude::Progress::Text(text) => Say::Partial(text),
                    claude::Progress::Searching => Say::Searching,
                });
            }
        }) };
        let mut c = chat();
        if c.round != round {
            return; // a new chat was started meanwhile
        }
        c.asking = None;
        let failed = answer.is_err();
        if let Ok(text) = &answer {
            let turn = past::Turn {
                at: if saved.is_some() { at } else { past::now() }, key, shown, item: item.map(|i| (i.name, i.note, i.quest)), body: body.clone(),
                answer: text.clone(), model, effort,
            };
            c.current = Some(past::add(c.current, turn, again));
            c.history.push((body, text.clone()));
            let extra = c.history.len().saturating_sub(HISTORY);
            c.history.drain(..extra);
            c.answered.insert(id);
        }
        let next = c.next.take();
        drop(c);
        say(Say::Answer { text: answer.unwrap_or_else(|problem| problem), failed, saved });
        if let Some((id, body)) = next {
            begin(id, &body);
        }
    });
}

/// A question typed in the popup.
fn typed(text: &str) {
    let mut body = format!("Question: {}", text.trim());
    {
        let c = chat();
        if c.asking.is_some() || text.trim().is_empty() {
            return; // it stays in the field
        }
        if !c.details.is_empty() && !c.history.iter().any(|(q, _)| q.contains(&c.details)) {
            body += &format!("\n\nMy character, as of my last question from the game:\n{}", c.details);
        }
    }
    host::tell(&Say::Sent);
    start(new_id(), Asked { shown: text.trim().to_string(), item: None, body, fresh: false }, false);
}

fn new_id() -> String {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis());
    format!("typed{now}")
}

/// Asks the last question once more, as if its first answer had never been given.
fn again() {
    let last = {
        let mut c = chat();
        if c.asking.is_some() {
            return;
        }
        let Some(last) = c.last.clone() else { return };
        if c.history.last().is_some_and(|(question, _)| *question == last.body) {
            c.history.pop();
        }
        last
    };
    start(new_id(), last, true);
}

/// The popup was clicked: it stays open now, and you can type.
fn engage() {
    let mut c = chat();
    if c.shown {
        c.used = true;
        drop(c);
        win::take_keyboard(host::popup_handle());
    }
}

/// The popup starts to fade: give the keyboard back right away.
fn closing() {
    let mut c = chat();
    c.shown = false;
    let (back, spot) = (c.back, c.spot);
    drop(c);
    if let Some((x, y)) = spot.filter(|_| spot != store::load().spot) {
        store::set("spot", json!([x, y]));
        status_changed();
    }
    if win::front() == host::popup_handle() {
        win::give_keyboard(back);
    }
}

fn new_chat() {
    let mut c = chat();
    c.history.clear();
    c.asking = None;
    c.next = None;
    c.last = None;
    c.current = None;
    c.round += 1;
}

/// Goes on with a past chat.
fn open_past(id: u64) {
    let Some(turns) = past::open(id) else { return host::tell(&Say::Past(past::list())) };
    {
        let mut c = chat();
        let Some(last) = turns.last().filter(|_| c.asking.is_none()) else { return };
        c.last = Some(Asked {
            shown: last.shown.clone(), item: last.item.clone().map(|(name, note, quest)| Item { name, note, quest }), body: last.body.clone(), fresh: false,
        });
        c.history = turns.iter().skip(turns.len().saturating_sub(HISTORY)).map(|t| (t.body.clone(), t.answer.clone())).collect();
        c.current = Some(id);
        c.round += 1;
    }
    host::tell(&Say::Open(turns));
}

fn forget(id: Option<u64>) {
    past::forget(id);
    host::tell(&Say::Past(past::list()));
}

// ---- the settings window ----

pub fn status() -> Status {
    let saved = store::load();
    let stay = staying(&saved);
    let paused = chat().paused;
    let around = around();
    Status {
        version: env!("CARGO_PKG_VERSION").into(), model: saved.model, effort: saved.effort, theme: theme::named(&saved.theme).key, beta: saved.beta, stay, keys: saved.keys, moved: saved.spot.is_some(),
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
fn place() -> Option<std::path::PathBuf> {
    std::env::current_exe().ok()?.parent().map(|p| p.to_path_buf())
}

fn status_changed() {
    say(Say::Status(Box::new(status())));
}

/// Called when the settings window was made: finds out how Claude Code is doing.
pub fn settings_opened() {
    std::thread::spawn(|| post(Task::Claude { state: setup::claude_state().into(), problem: String::new() }));
}

/// The taskbar was restarted, so the tray icon has to be put back.
pub fn tray_again() {
    post(Task::Tray { paused: chat().paused });
}

fn choose(what: &str, value: Value) {
    match (what, &value) {
        ("model" | "effort" | "theme", Value::String(_)) => store::set(what, value),
        ("channel", Value::String(_)) => {
            store::set("channel", value);
            around().update = None; // it may be one this channel doesn't get
            say(Say::Newer(None));
            std::thread::spawn(|| post(Task::Checked(look_for_update().is_ok())));
        }
        ("paused", Value::Bool(on)) => {
            chat().paused = *on;
            post(Task::Tray { paused: *on });
        }
        ("startup", Value::Bool(true)) => {
            if let Ok(exe) = std::env::current_exe() {
                win::start_with_windows(Some(&format!("\"{}\" --hidden", exe.display())));
            }
        }
        ("startup", _) => win::start_with_windows(None),
        ("spot", _) => {
            store::set("spot", Value::Null);
            chat().spot = None;
        }
        // Off while you press new ones, so the old ones can be pressed too.
        ("keys", Value::Null) => return win::set_keys((0, 0)),
        ("keys", v) => {
            let number = |i: usize| v[i].as_u64().and_then(|n| u32::try_from(n).ok()).unwrap_or(0);
            let keys = (number(0), number(1));
            if store::usable(keys) {
                store::set("keys", value);
                win::set_keys(keys);
            } else {
                win::set_keys(store::load().keys);
                post(Task::KeysProblem("Use Ctrl or Alt with another key.".into()));
            }
        }
        _ => {}
    }
    status_changed();
}

/// Installs Claude Code, signs in, or tries it out.
fn about_claude(what: &'static str) {
    std::thread::spawn(move || {
        let done = match what {
            "install" => setup::install_claude(),
            "sign in" => setup::sign_in(),
            _ => {
                let saved = store::load();
                claude::ask("Question: Reply with just the word: Ready", &[], &saved.model, &saved.effort, |_| {}).map(|_| ())
            }
        };
        let state = if what == "test" && done.is_ok() { "works" } else { setup::claude_state() };
        post(Task::Claude { state: state.into(), problem: done.err().unwrap_or_default() });
    });
}

fn choose_wow() {
    std::thread::spawn(|| {
        if let Some(folder) = win::pick_folder("Pick your World of Warcraft folder") {
            let addon = setup::addon(Some(&folder));
            around().addon = addon;
            status_changed();
        }
    });
}

fn look_for_update() -> Result<(), String> {
    let beta = store::load().beta;
    let found = update::find(beta)?;
    if store::load().beta != beta {
        return Ok(()); // the channel was changed meanwhile, and is looked at on its own
    }
    around().update = found.clone();
    status_changed();
    say(Say::Newer(found.filter(|_| !staying(&store::load())).map(|u| u.version)));
    Ok(())
}

fn list_versions() {
    std::thread::spawn(|| {
        let found = update::versions().ok().filter(|all| !all.is_empty());
        around().versions = found.clone().unwrap_or_default();
        post(Task::Versions(found));
    });
}

/// Installs the update, or the version that was picked.
fn install_update(picked: Option<String>) {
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
    status_changed();
    std::thread::spawn(move || {
        let done = found.ok_or("There is no update.".to_string()).and_then(|u| {
            update::install(&u, || {
                store::set("stay", stay);
                if u.has_wide_edge() {
                    store::unfit_spot(win::scale_at);
                }
            })
        });
        around().updating = false;
        match done {
            Ok(()) => post(Task::Quit), // the installer opens the new version
            Err(problem) => {
                store::fit_spot(win::scale_at);
                post(Task::InstallFailed(problem));
                status_changed();
            }
        }
    });
}

fn relocate() {
    std::thread::spawn(|| {
        let Some(picked) = win::pick_folder("Pick where to move Sagestone") else { return };
        let to = match setup::new_place(&picked, &place().unwrap_or_default()) {
            Ok(to) => to,
            Err(problem) => return post(Task::Moving(problem, true)),
        };
        {
            let mut around = around();
            if around.updating {
                return;
            }
            around.updating = true;
        }
        post(Task::Moving(format!("Moving to {}. Sagestone closes and opens again by itself.", to.display()), false));
        status_changed();
        let done = update::relocate(&to);
        around().updating = false;
        match done {
            Ok(()) => post(Task::Quit), // the installer opens it in the new folder
            Err(problem) => {
                post(Task::Moving(problem, true));
                status_changed();
            }
        }
    });
}

/// What the popup or the settings window asks for.
fn act(wish: Do) {
    match wish {
        Do::Engage => engage(),
        Do::Closing => closing(),
        Do::Faded => {
            if !chat().shown {
                host::hide_popup();
            }
        }
        Do::Typed(text) => typed(&text),
        Do::Again => again(),
        Do::NewChat => new_chat(),
        Do::Past => host::tell(&Say::Past(past::list())),
        Do::OpenPast(id) => open_past(id),
        Do::Forget(id) => forget(id),
        Do::Settings => post(Task::OpenSettings),
        Do::Choose(what, value) => choose(what, value),
        Do::Claude(what) => about_claude(what),
        Do::ChooseWow => choose_wow(),
        Do::OpenPlace => {
            if let Some(place) = place() {
                let _ = setup::quiet("explorer.exe").arg(place).spawn();
            }
        }
        Do::OpenSite => {
            let _ = setup::quiet("explorer.exe").arg(update::SITE).spawn(); // in your usual browser
        }
        Do::Relocate => relocate(),
        Do::TryPopup => post(Task::Summon),
        Do::CheckUpdate => { std::thread::spawn(|| post(Task::Checked(look_for_update().is_ok()))); }
        Do::InstallUpdate => install_update(None),
        Do::Versions => list_versions(),
        Do::InstallVersion(version) => install_update(Some(version)),
        Do::Drag(..) | Do::Copy(_) | Do::Paste => {} // about windows only
    }
}

fn task(task: Task) {
    match task {
        Task::Summon | Task::Signal(Signal::Shortcut) => summon(),
        Task::Signal(Signal::Copied(text)) => from_game(&text),
        Task::Signal(Signal::ShortcutSet(ok)) => {
            around().shortcut_taken = !ok;
            status_changed();
            if !ok {
                say(Say::Notice("Another program uses the shortcut".into()));
            }
        }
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
    store::fit_spot(win::scale_at);
    let hidden = asked("--hidden");
    host::run(move || {
        status_changed();
        // Keeps the addon in WoW at this app's version, and shows the settings when something is missing.
        std::thread::spawn(move || {
            let addon = setup::addon(None);
            let ready = addon.installed && setup::claude_state() == "ready";
            let tell = addon.then == "reload";
            around().addon = addon;
            status_changed();
            if !hidden || !ready || tell {
                post(Task::OpenSettings);
            }
            loop {
                let _ = look_for_update();
                std::thread::sleep(std::time::Duration::from_secs(6 * 3600));
            }
        });
        win::watch(store::load().keys, |signal| post(Task::Signal(signal)));
    }, act, task);
}
