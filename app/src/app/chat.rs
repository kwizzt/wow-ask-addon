//! The chat in the popup: a question copied in the game or typed, its answer, and what was said before.
use super::{say, settings};
use crate::protocol::Item;
use crate::ui::popup::WIDTH;
use crate::ui::{host, Say};
use crate::win::Handle;
use crate::{claude, past, protocol, store, win};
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

pub fn summon() {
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
pub fn from_game(text: &str) {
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
    start(id, Asked { shown: protocol::shown_question(body), item: protocol::linked(body), body: body.to_string(), fresh: true }, false);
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
        let saved = found.as_ref().map(|t| past::ago(t.at, past::now()));
        let (answer, at) = match found {
            Some(turn) => (Ok(turn.answer), Some(turn.at)),
            None => (claude::ask(&body, &history, &model, &effort, |progress| pass_on(progress, round)), None),
        };
        let mut c = chat();
        if c.round != round {
            return; // a new chat was started meanwhile
        }
        c.asking = None;
        if let Ok(answer) = &answer {
            let turn = past::Turn { at: at.unwrap_or_else(past::now), key, shown, item, body: body.clone(), answer: answer.clone(), model, effort };
            c.current = Some(past::add(c.current, turn, again));
            c.history.push((body, answer.clone()));
            let extra = c.history.len().saturating_sub(HISTORY);
            c.history.drain(..extra);
            c.answered.insert(id);
        }
        let next = c.next.take();
        drop(c);
        let failed = answer.is_err();
        say(Say::Answer { text: answer.unwrap_or_else(|problem| problem), failed, saved });
        if let Some((id, body)) = next {
            begin(id, &body);
        }
    });
}

/// What Claude does or has written so far, unless a new chat was started meanwhile.
fn pass_on(progress: claude::Progress, round: u64) {
    if chat().round == round {
        say(match progress {
            claude::Progress::Text(text) => Say::Partial(text),
            claude::Progress::Searching => Say::Searching,
        });
    }
}

/// A question typed in the popup.
pub fn typed(text: &str) {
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
    format!("typed{}", past::now())
}

/// Asks the last question once more, as if its first answer had never been given.
pub fn again() {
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
pub fn engage() {
    let mut c = chat();
    if c.shown {
        c.used = true;
        drop(c);
        win::take_keyboard(host::popup_handle());
    }
}

/// The popup starts to fade: give the keyboard back right away.
pub fn closing() {
    let mut c = chat();
    c.shown = false;
    let (back, spot) = (c.back, c.spot);
    drop(c);
    if let Some((x, y)) = spot.filter(|_| spot != store::load().spot) {
        store::set("spot", json!([x, y]));
        settings::changed();
    }
    if win::front() == host::popup_handle() {
        win::give_keyboard(back);
    }
}

pub fn new_chat() {
    let mut c = chat();
    c.history.clear();
    c.asking = None;
    c.next = None;
    c.last = None;
    c.current = None;
    c.round += 1;
}

/// Goes on with a past chat.
pub fn open_past(id: u64) {
    let Some(turns) = past::open(id) else { return host::tell(&Say::Past(past::list())) };
    {
        let mut c = chat();
        let Some(last) = turns.last().filter(|_| c.asking.is_none()) else { return };
        c.last = Some(Asked { shown: last.shown.clone(), item: last.item.clone(), body: last.body.clone(), fresh: false });
        c.history = turns.iter().skip(turns.len().saturating_sub(HISTORY)).map(|t| (t.body.clone(), t.answer.clone())).collect();
        c.current = Some(id);
        c.round += 1;
    }
    host::tell(&Say::Open(turns));
}

pub fn forget(id: Option<u64>) {
    past::forget(id);
    host::tell(&Say::Past(past::list()));
}

pub fn paused() -> bool {
    chat().paused
}

/// Whether copied questions are ignored for now.
pub fn pause(on: bool) {
    chat().paused = on;
}

/// The popup goes back to its usual place, from the next time it is shown.
pub fn forget_spot() {
    store::set("spot", Value::Null);
    chat().spot = None;
}

/// The popup has faded, and can go unless it was shown again.
pub fn faded() {
    if !chat().shown {
        host::hide_popup();
    }
}
