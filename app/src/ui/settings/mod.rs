//! The settings window. Like the popup, it knows nothing about windows.
mod input;
mod layout;
mod paint;
#[cfg(test)]
mod tests;

use super::anim::{breath, Anim, LINEAR, OUT};
use super::draw::{rect, Canvas, Color, Paint, Rect};
use super::text::{Fonts, Text};
use super::theme::{self, Face, THEMES};
use super::view::*;
use super::{Choice, ClaudeStep, Do, Feel, Status, NAME};
use crate::protocol::{EFFORTS, MODELS};
use crate::setup::{Claude, Then};
use crate::update::Update;
use std::rc::Rc;

pub const SIZE: (f64, f64) = (460.0, 820.0);
pub const LEAST: (f64, f64) = (420.0, 420.0);

/// The words for a key, by its Windows number.
fn key_word(key: u32) -> Option<String> {
    Some(match key {
        0x20 => "Space".into(), 0x09 => "Tab".into(), 0x0D => "Enter".into(), 0x2D => "Insert".into(), 0x24 => "Home".into(),
        0x23 => "End".into(), 0x21 => "Page Up".into(), 0x22 => "Page Down".into(), 0xC0 => "`".into(),
        0x41..=0x5A | 0x30..=0x39 => char::from(key as u8).to_string(),
        0x60..=0x69 => format!("Num {}", key - 0x60),
        0x70..=0x87 => format!("F{}", key - 0x6F),
        _ => return None,
    })
}

fn keys_words((held, key): (u32, u32)) -> String {
    let mut parts: Vec<String> = [(2, "Ctrl"), (1, "Alt"), (4, "Shift")].iter().filter(|(bit, _)| held & bit != 0).map(|(_, w)| w.to_string()).collect();
    parts.push(key_word(key).unwrap_or_else(|| format!("key {key}")));
    parts.join("+")
}

/// How something goes, and whether that is bad.
#[derive(Clone, Default)]
struct Told {
    words: String,
    bad: bool,
}

impl Told {
    fn good(words: impl Into<String>) -> Told {
        Told { words: words.into(), bad: false }
    }

    fn bad(words: impl Into<String>) -> Told {
        Told { words: words.into(), bad: true }
    }

    fn downloading() -> Told {
        Told::good("Downloading. Sagestone closes and opens again by itself.")
    }

    fn no_github() -> Told {
        Told::bad("Couldn't reach GitHub. Try again later.")
    }
}

/// The list of versions under "Updates".
enum Versions {
    Closed,
    Loading,
    Failed,
    Open(Vec<Update>),
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Mark {
    Busy,
    Good,
    Bad,
}

/// What is painted, besides the choices in their troughs.
enum Item {
    Card(Rect, bool), // or one with news
    Rule(Rect),
    Text(Rc<Text>, f64, f64, Color),
    Notes(Rc<Text>, Rect),
    Dot(f64, f64, Mark),
    Button(Id, Look),
    Trough(Rect),
    Switch(Id, Rect),
    Sample(usize, Rect),
}

#[derive(Clone, Copy, PartialEq)]
enum Look {
    Plain,
    Main,
    Quiet,
}

pub struct Settings {
    pub fonts: Fonts,
    pub out: Vec<Do>,
    pub nodes: Vec<Node>,
    feel: Feel,
    now: Status,
    claude: Claude,
    claude_problem: String,
    capturing: bool, // new shortcut keys are being chosen
    keys_problem: String,
    install: Option<Told>, // how installing the update goes, in place of its notes
    check: Told,
    versions: Versions,
    more: bool, // all of them, not just a few
    picked: Option<(String, Told)>, // a version, and how installing it goes
    moving: Told, // how moving to another folder goes, in place of the folder
    size: (f64, f64),
    items: Vec<Item>,
    next: Rect, // where the next line of the page goes: only its height isn't known yet
    first: bool, // whether that is the first one in its card
    tall: f64,
    scroll: Anim,
    notes_scroll: f64,
    notes_most: f64,
    glow: Glow,
    focus: Option<Id>,
    ringed: bool,
    focused: bool,
    press: Option<Id>,
    grip: Option<f64>,
    mouse: Option<(f64, f64)>,
    switches: [Anim; 2],
}

impl Settings {
    pub fn new(fonts: Fonts, feel: Feel) -> Settings {
        let mut made = Settings {
            fonts, out: Vec::new(), nodes: Vec::new(), feel, now: Status::default(), claude: Claude::Checking, claude_problem: String::new(),
            capturing: false, keys_problem: String::new(), install: None, check: Told::default(), versions: Versions::Closed, more: false, picked: None,
            moving: Told::default(), size: SIZE, items: Vec::new(), next: Rect::default(), first: false, tall: 0.0, scroll: Anim::still(0.0), notes_scroll: 0.0,
            notes_most: 0.0, glow: Glow::default(), focus: None, ringed: false, focused: false, press: None, grip: None, mouse: None, switches: [Anim::still(0.0); 2],
        };
        made.lay_out(0.0);
        made
    }

    pub fn feel(&mut self, feel: Feel) {
        self.feel = feel;
    }

    pub fn resize(&mut self, now: f64, size: (f64, f64)) {
        self.size = size;
        self.lay_out(now);
    }

    pub fn capturing(&self) -> bool {
        self.capturing
    }

    pub fn focus(&self) -> Option<Id> {
        self.focus.filter(|_| self.focused)
    }

    fn node(&self, id: Id) -> Option<&Node> {
        self.nodes.iter().find(|n| n.id == id)
    }

    fn time(&self, time: f64) -> f64 {
        if self.feel.still { 0.0 } else { time }
    }

    pub fn tick(&mut self, now: f64) -> Next {
        let busy = self.items.iter().any(|i| matches!(i, Item::Dot(_, _, Mark::Busy)));
        let moving = self.scroll.moving(now) || self.glow.moving(now) || self.switches.iter().any(|s| s.moving(now));
        self.lay_out(now);
        self.fonts.sweep();
        if moving { Next::Frame } else if busy && !self.feel.still { Next::At(now + 33.0) } else { Next::Never }
    }

    // ---- what the app says ----

    pub fn status(&mut self, now: f64, status: &Status) {
        let first = self.now.version.is_empty();
        self.now = status.clone();
        let theme = theme::named(status.theme);
        if theme != self.fonts.theme {
            self.fonts.dress(theme);
        }
        let time = if first { 0.0 } else { self.time(150.0) };
        for (anim, on) in self.switches.iter_mut().zip([status.paused, status.startup]) {
            anim.go(if on { 1.0 } else { 0.0 }, now, time, LINEAR);
        }
        self.lay_out(now);
    }

    pub fn claude(&mut self, now: f64, state: Claude, problem: &str) {
        (self.claude, self.claude_problem) = (state, problem.into());
        self.lay_out(now);
    }

    pub fn keys_problem(&mut self, now: f64, problem: &str) {
        self.keys_problem = problem.into();
        self.lay_out(now);
    }

    pub fn install_failed(&mut self, now: f64, problem: &str) {
        if let Some((_, told)) = self.picked.as_mut().filter(|(_, told)| !told.bad) {
            *told = Told::bad(problem);
        } else {
            self.install = Some(Told::bad(problem));
        }
        self.lay_out(now);
    }

    pub fn versions(&mut self, now: f64, all: Option<Vec<Update>>) {
        if !matches!(self.versions, Versions::Closed) {
            self.versions = all.map_or(Versions::Failed, Versions::Open);
        }
        self.lay_out(now);
    }

    pub fn moving(&mut self, now: f64, words: &str, bad: bool) {
        self.moving = Told { words: words.into(), bad };
        self.lay_out(now);
    }

    pub fn checked(&mut self, now: f64, reached: bool) {
        self.check = if !reached {
            Told::no_github()
        } else if self.now.update.is_some() {
            Told::default()
        } else {
            Told::good("You have the newest version.")
        };
        self.lay_out(now);
    }
}
