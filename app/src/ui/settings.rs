//! The settings window. Like the popup, it knows nothing about windows.
use super::anim::{Anim, IN_OUT, LINEAR, OUT};
use super::draw::{rect, Canvas, Color, Paint, Rect};
use super::text::{Fonts, Text};
use super::theme::{self, Face, THEMES};
use super::view::*;
use super::{Do, Feel, Status};
use crate::{past, update::Update};
use serde_json::{json, Value};
use std::rc::Rc;

pub const SIZE: (f64, f64) = (460.0, 820.0);
pub const LEAST: (f64, f64) = (420.0, 420.0);
const CHANNELS: [&str; 2] = ["stable", "beta"];
const FEW: usize = 5; // versions listed before you ask for more
const NOTES: f64 = 130.0; // the most room for an update's notes, which scroll beyond that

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

pub fn keys_words((held, key): (u32, u32)) -> String {
    let mut parts: Vec<String> = [(2, "Ctrl"), (1, "Alt"), (4, "Shift")].iter().filter(|(bit, _)| held & bit != 0).map(|(_, w)| w.to_string()).collect();
    parts.push(key_word(key).unwrap_or_else(|| format!("key {key}")));
    parts.join("+")
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mark {
    Busy,
    Good,
    Bad,
}

/// How the line about Claude Code looks: its mark, its words, and its button.
fn claude_looks(state: &str) -> (Mark, &'static str, Option<(&'static str, bool)>) {
    match state {
        "missing" => (Mark::Bad, "Claude Code isn't installed. It's made by Anthropic and takes a few minutes.", Some(("Install", true))),
        "signed out" => (Mark::Bad, "Sign in with the account that has your Claude plan.", Some(("Sign in", true))),
        "ready" => (Mark::Good, "Signed in, using your plan", Some(("Test", false))),
        "installing" => (Mark::Busy, "Installing Claude Code. This can take a few minutes.", None),
        "signing" => (Mark::Busy, "Finish signing in with your browser.", None),
        "testing" => (Mark::Busy, "Asking Claude...", None),
        "works" => (Mark::Good, "Works. Claude answered.", Some(("Test", false))),
        _ => (Mark::Busy, "Checking...", None),
    }
}

/// The list of versions under "Updates".
enum Versions {
    Closed,
    Loading,
    Failed,
    Open(Vec<Update>),
}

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

/// What stands at the right of a line.
struct Action {
    id: Id,
    words: String,
    look: Look,
    off: bool,
}

pub struct Settings {
    pub fonts: Fonts,
    pub out: Vec<Do>,
    pub nodes: Vec<Node>,
    feel: Feel,
    now: Status,
    claude: String,
    claude_problem: String,
    capturing: bool,
    keys_problem: String,
    update_words: Option<String>, // in place of the notes: how installing goes
    update_failed: bool,
    check_words: (String, bool),
    versions: Versions,
    more: bool, // all of them, not just a few
    picked: Option<(String, String, bool)>, // a version, how installing it goes, and whether that is bad
    place_words: (String, bool), // in place of the folder: how moving goes
    size: (f64, f64),
    items: Vec<Item>,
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
            fonts, out: Vec::new(), nodes: Vec::new(), feel, now: Status::default(), claude: "checking".into(), claude_problem: String::new(),
            capturing: false, keys_problem: String::new(), update_words: None, update_failed: false, check_words: Default::default(), versions: Versions::Closed, more: false, picked: None, place_words: Default::default(),
            size: SIZE, items: Vec::new(), tall: 0.0, scroll: Anim::still(0.0), notes_scroll: 0.0, notes_most: 0.0, glow: Glow::default(),
            focus: None, ringed: false, focused: false, press: None, grip: None, mouse: None, switches: [Anim::still(0.0); 2],
        };
        made.lay_out(0.0);
        made
    }

    pub fn feel(&mut self, feel: Feel) {
        self.feel = feel;
    }

    // ---- what the app says ----

    pub fn status(&mut self, now: f64, status: &Status) {
        let first = self.now.version.is_empty();
        self.now = status.clone();
        let theme = theme::named(status.theme);
        if theme != self.fonts.theme {
            self.fonts.dress(theme);
        }
        let time = if first || self.feel.still { 0.0 } else { 150.0 };
        for (anim, on) in self.switches.iter_mut().zip([status.paused, status.startup]) {
            anim.go(if on { 1.0 } else { 0.0 }, now, time, LINEAR);
        }
        self.lay_out(now);
    }

    pub fn claude(&mut self, now: f64, state: &str, problem: &str) {
        (self.claude, self.claude_problem) = (state.into(), problem.into());
        self.lay_out(now);
    }

    pub fn keys_problem(&mut self, now: f64, problem: &str) {
        self.keys_problem = problem.into();
        self.lay_out(now);
    }

    pub fn install_failed(&mut self, now: f64, problem: &str) {
        if let Some((_, words, bad)) = self.picked.as_mut().filter(|p| !p.2) {
            (*words, *bad) = (problem.into(), true);
        } else {
            self.update_words = Some(problem.into());
            self.update_failed = true;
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
        self.place_words = (words.into(), bad);
        self.lay_out(now);
    }

    pub fn checked(&mut self, now: f64, reached: bool) {
        self.check_words = if !reached {
            ("Couldn't reach GitHub. Try again later.".into(), true)
        } else if self.now.update.is_some() {
            Default::default()
        } else {
            ("You have the newest version.".into(), false)
        };
        self.lay_out(now);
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

    // ---- sizes and places ----

    /// A line with a heading and words, and maybe a mark before it and buttons after it. Gives back its height.
    #[allow(clippy::too_many_arguments)]
    fn line(&mut self, b: Rect, first: bool, mark: Option<Mark>, name: &str, words: Vec<Item>, words_tall: f64, actions: &[Action], wide: f64) -> f64 {
        let t = self.fonts.theme;
        let edge = if first { 0.0 } else { t.rule.0 };
        let head = t.strong.line;
        let tall = (head + words_tall + 20.0 + edge).max(60.0);
        if !first {
            self.items.push(Item::Rule(rect(b.x, b.y, b.w, 1.0)));
        }
        let middle = b.y + edge + (tall - edge) / 2.0;
        let mut x = b.x + 16.0;
        if let Some(mark) = mark {
            self.items.push(Item::Dot(x + 5.0, middle, mark));
            x += 22.0;
        }
        let top = middle - (head + words_tall) / 2.0;
        let heading = self.fonts.text(name, t.strong, Some(wide.max(1.0)));
        self.items.push(Item::Text(heading, x, top, t.name_ink));
        for item in words {
            self.items.push(match item {
                Item::Text(text, dx, dy, color) => Item::Text(text, x + dx, top + head + dy, color),
                Item::Notes(text, area) => Item::Notes(text, rect(x, top + head, area.w, area.h)),
                other => other,
            });
        }
        let mut right = b.right() - 14.0;
        for action in actions.iter().rev() {
            let wide = self.button_width(action);
            let area = rect(right - wide, middle - 17.0, wide, 34.0);
            self.items.push(Item::Button(action.id, action.look));
            self.nodes.push(Node::new(action.id, Role::Button, area, action.words.clone()).off(action.off));
            right -= wide + 12.0;
        }
        tall
    }

    fn button_width(&mut self, action: &Action) -> f64 {
        self.fonts.text(&action.words, if action.look == Look::Main { self.fonts.theme.strong } else { self.fonts.theme.button() }, None).width + 28.0
    }

    /// The same, with plain words under the heading.
    #[allow(clippy::too_many_arguments)]
    fn worded(&mut self, b: Rect, first: bool, mark: Option<Mark>, name: &str, id: Id, words: &str, bad: bool, actions: &[Action]) -> f64 {
        let t = self.fonts.theme;
        let taken: f64 = actions.iter().map(|a| self.button_width(a) + 12.0).sum();
        let wide = b.w - 30.0 - taken - if mark.is_some() { 22.0 } else { 0.0 };
        let text = self.fonts.text(words, t.small, Some(wide.max(1.0)));
        let tall = text.height;
        let before = self.items.len();
        let done = self.line(b, first, mark, name, vec![Item::Text(text, 0.0, 0.0, if bad { t.bad } else { t.soft })], tall, actions, wide);
        // The words come right after the heading.
        if let Some(Item::Text(text, x, y, _)) = self.items[before..].iter().filter(|i| matches!(i, Item::Text(..))).nth(1) {
            self.nodes.push(Node::new(id, Role::Told, rect(*x, *y, text.width, text.height), format!("{name}: {words}")));
        }
        done
    }

    fn choice(&mut self, b: Rect, first: bool, name: &str, id: fn(usize) -> Id, values: &[&str], chosen: &str, help: Option<&str>) -> f64 {
        let (t, mut y) = (self.fonts.theme, b.y);
        if !first {
            self.items.push(Item::Rule(rect(b.x, y, b.w, 1.0)));
            y += t.rule.0;
        }
        y += 12.0;
        let heading = self.fonts.text(name, t.strong, None);
        self.items.push(Item::Text(heading, b.x + 16.0, y, t.name_ink));
        y += t.strong.line + 8.0;
        let trough = rect(b.x + 16.0, y, b.w - 32.0, 40.0);
        self.items.push(Item::Trough(trough));
        for (i, area) in share(trough.grow(-3.0), values.len(), 3.0).enumerate() {
            self.nodes.push(Node::new(id(i), Role::Choice, area, nice(values[i])).on(values[i] == chosen));
        }
        y += 40.0;
        if let Some(help) = help {
            let text = self.fonts.text(help, t.small, Some(b.w - 32.0));
            y += 8.0;
            let tall = text.height;
            self.items.push(Item::Text(text, b.x + 16.0, y, t.soft));
            y += tall;
        }
        y + 14.0 - b.y
    }

    /// The versions the channel has, for the list. Stable has the finished ones, Beta has them all.
    fn listed(&self) -> Vec<Update> {
        let Versions::Open(all) = &self.versions else { return Vec::new() };
        all.iter().filter(|u| self.now.beta || u.finished()).cloned().collect()
    }

    /// The version in use, and under it the others when they are asked for.
    fn version_rows(&mut self, x: f64, from: f64, wide: f64) -> f64 {
        let (s, mut y) = (self.now.clone(), from);
        let action = |id, words: &str, off| Action { id, words: words.into(), look: Look::Plain, off };
        let (words, bad) = match self.versions {
            Versions::Loading => ("Getting the list...".into(), false),
            Versions::Failed => ("Couldn't reach GitHub. Try again later.".into(), true),
            Versions::Closed if self.picked.is_some() => self.picked.clone().map(|(_, words, bad)| (words, bad)).unwrap_or_default(),
            _ if s.stay => (format!("{}. You picked it, so the popup doesn't mention newer ones.", s.version), false),
            _ => match &s.update {
                Some(update) => (format!("Latest (you have {}, and {} is ready)", s.version, update.version), false),
                None => (format!("Latest (you have {})", s.version), false),
            },
        };
        let busy = s.updating || self.picked.as_ref().is_some_and(|p| !p.2);
        let toggle = if matches!(self.versions, Versions::Closed | Versions::Failed) { "Choose" } else { "Hide" };
        let mut actions = vec![action(Id::Versions, toggle, false)];
        if s.stay && s.update.is_some() {
            actions.insert(0, action(Id::Latest, "Use latest", busy));
        }
        y += self.worded(rect(x, y, wide, 0.0), false, None, "Version", Id::VersionsNote, &words, bad, &actions);
        let listed = self.listed();
        let shown = if self.more { listed.len() } else { listed.len().min(FEW) };
        for (i, version) in listed.iter().take(shown).enumerate() {
            let (words, bad) = match self.picked.as_ref().filter(|p| p.0 == version.version) {
                Some((_, words, bad)) => (words.clone(), *bad),
                None => (format!("{} \u{B7} {}", past::ago(version.at, past::now()), version.first_note()), false),
            };
            let current = version.version == s.version;
            let name = match (i == 0, current) {
                (true, true) => format!("{} (latest, installed)", version.version),
                (true, false) => format!("{} (latest)", version.version),
                (false, true) => format!("{} (installed)", version.version),
                _ => version.version.clone(),
            };
            let actions = if current { vec![] } else { vec![action(Id::Release(i), "Install", busy)] };
            y += self.worded(rect(x, y, wide, 0.0), false, None, &name, Id::ReleaseNote(i), &words, bad, &actions);
        }
        if shown < listed.len() {
            let words = format!("{} more", listed.len() - shown);
            y += self.worded(rect(x, y, wide, 0.0), false, None, "Older versions", Id::Label(3), &words, false, &[action(Id::MoreReleases, "Show all", false)]);
        }
        y - from
    }

    /// The themes, each as a small sample of itself.
    fn samples(&mut self, b: Rect) -> f64 {
        let t = self.fonts.theme;
        let heading = self.fonts.text("Theme", t.strong, None);
        self.items.push(Item::Text(heading, b.x + 16.0, b.y + 12.0, t.name_ink));
        let y = b.y + 12.0 + t.strong.line + 8.0;
        for (i, area) in share(rect(b.x + 13.0, y, b.w - 26.0, 44.0), THEMES.len(), 6.0).enumerate() {
            self.items.push(Item::Sample(i, area));
            self.nodes.push(Node::new(Id::Theme(i), Role::Choice, area, format!("{} theme", THEMES[i].name)).on(THEMES[i] == *t));
        }
        let text = self.fonts.text(&format!("{}. {}.", t.name, t.about), t.small, Some(b.w - 32.0));
        let tall = text.height;
        self.items.push(Item::Text(text, b.x + 16.0, y + 52.0, t.soft));
        12.0 + t.strong.line + 8.0 + 52.0 + tall + 14.0
    }

    fn switch(&mut self, b: Rect, first: bool, name: &str, words: &str, id: Id, on: bool) -> f64 {
        let t = self.fonts.theme;
        let text = self.fonts.text(words, t.small, Some(b.w - 30.0 - 54.0));
        let tall = text.height;
        let done = self.line(b, first, None, name, vec![Item::Text(text, 0.0, 0.0, t.soft)], tall, &[], b.w - 84.0);
        let edge = if first { 0.0 } else { t.rule.0 };
        let knob = rect(b.right() - 14.0 - 42.0, b.y + edge + (done - edge) / 2.0 - 12.0, 42.0, 24.0);
        self.items.push(Item::Switch(id, knob));
        self.nodes.push(Node::new(id, Role::Switch, rect(b.x, b.y, b.w, done), name).on(on));
        done
    }

    /// Ends a card that began at `from` by putting its ground under what was added since.
    fn card(&mut self, at: usize, b: Rect, news: bool) {
        self.items.insert(at, Item::Card(b, news));
    }

    fn lay_out(&mut self, now: f64) {
        self.items.clear();
        self.nodes.clear();
        let wide = (self.size.0.min(560.0) - 36.0).max(100.0);
        let x = ((self.size.0 - wide) / 2.0).max(18.0);
        let mut y = 18.0;
        let (s, t) = (self.now.clone(), self.fonts.theme);
        let button = |id, words: &str, look| Action { id, words: words.into(), look, off: false };

        let heading = self.fonts.text("Sagestone", t.heading, None);
        let version = self.fonts.text(&s.version, t.small, None);
        let (over, under) = (self.fonts.base(t.heading), self.fonts.base(t.small));
        self.nodes.push(Node::new(Id::Version, Role::Words, rect(x + 4.0, y, 200.0, t.heading.line), format!("Sagestone {}", s.version)));
        let after = x + 4.0 + heading.width + 10.0;
        self.items.push(Item::Text(heading, x + 4.0, y, t.title_ink));
        self.items.push(Item::Text(version, after, y + over - under, t.soft));
        let link = self.fonts.text("GitHub", t.button(), None).width + 20.0;
        self.items.push(Item::Button(Id::Site, Look::Quiet));
        self.nodes.push(Node::new(Id::Site, Role::Button, rect(x + wide - link, y + (t.heading.line - 30.0) / 2.0, link, 30.0), "GitHub"));
        y += t.heading.line + 14.0;

        if let Some(update) = &s.update {
            let at = self.items.len();
            let b = rect(x, y, wide, 0.0);
            let words = self.update_words.clone().unwrap_or_else(|| update.notes.clone());
            let action = Action {
                id: Id::Install, words: if self.update_failed { "Try again" } else { "Install" }.into(), look: Look::Main,
                off: s.updating || (self.update_words.is_some() && !self.update_failed),
            };
            let room = wide - 30.0 - self.button_width(&action) - 12.0;
            let mut notes = self.fonts.text(&words, t.small, Some(room));
            if notes.height > NOTES {
                notes = self.fonts.text(&words, t.small, Some(room - 10.0));
            }
            let shown = notes.height.min(NOTES);
            self.notes_most = notes.height - shown;
            self.notes_scroll = self.notes_scroll.min(self.notes_most);
            let name = format!("Version {} is ready", update.version);
            let area = rect(0.0, 0.0, room, shown);
            let tall = self.line(b, true, None, &name, vec![Item::Notes(notes, area)], shown, &[action], room);
            if let Some(area) = self.items[at..].iter().find_map(|i| if let Item::Notes(_, area) = i { Some(*area) } else { None }) {
                self.nodes.push(Node::new(Id::Notes, Role::Told, area, format!("{name}. {words}")));
            }
            self.card(at, rect(x, y, wide, tall), true);
            y += tall + 12.0;
        }

        let at = self.items.len();
        let top = y;
        let (mark, words, action) = claude_looks(&self.claude);
        let problem = self.claude_problem.clone();
        let mark = if problem.is_empty() || mark == Mark::Busy { mark } else { Mark::Bad };
        let words = if problem.is_empty() || mark == Mark::Busy { words.to_string() } else { problem };
        let action: Vec<Action> = action.map(|(w, main)| button(Id::ClaudeGo, w, if main { Look::Main } else { Look::Plain })).into_iter().collect();
        y += self.worded(rect(x, y, wide, 0.0), true, Some(mark), "Claude", Id::ClaudeNote, &words, false, &action);
        let (mark, words, action) = if !s.addon.problem.is_empty() {
            (Mark::Bad, s.addon.problem.as_str(), Some(button(Id::AddonGo, "Choose folder", Look::Main)))
        } else if !s.addon.installed {
            (Mark::Busy, "Looking for WoW...", None)
        } else {
            let words = match s.addon.then {
                "restart" => "Installed. Restart WoW, then set your key under Options > Keybindings > Sagestone.",
                "reload" => "Updated. Type /reload in WoW to use it.",
                _ => "Installed and up to date",
            };
            (Mark::Good, words, Some(button(Id::AddonGo, "Change folder", Look::Plain)))
        };
        let action: Vec<Action> = action.into_iter().collect();
        y += self.worded(rect(x, y, wide, 0.0), false, Some(mark), "WoW addon", Id::AddonNote, words, false, &action);
        self.card(at, rect(x, top, wide, y - top), false);
        y += 12.0;

        let (at, top) = (self.items.len(), y);
        y += self.switch(rect(x, y, wide, 0.0), true, "Start with Windows", "Waits by the clock until you ask something", Id::Startup, s.startup);
        y += self.switch(rect(x, y, wide, 0.0), false, "Pause", "Stops reading what you copy", Id::Paused, s.paused);
        self.card(at, rect(x, top, wide, y - top), false);
        y += 12.0;

        let (at, top) = (self.items.len(), y);
        y += self.samples(rect(x, y, wide, 0.0));
        self.card(at, rect(x, top, wide, y - top), false);
        y += 12.0;

        let (at, top) = (self.items.len(), y);
        y += self.choice(rect(x, y, wide, 0.0), true, "Model", Id::Model, &MODELS, &s.model, None);
        y += self.choice(rect(x, y, wide, 0.0), false, "Thinking effort", Id::Effort, &EFFORTS, &s.effort, Some("Higher is slower and uses more of your plan."));
        self.card(at, rect(x, top, wide, y - top), false);
        y += 12.0;

        let (at, top) = (self.items.len(), y);
        let (keys, words, bad) = if self.capturing {
            ("Press keys...".into(), "Hold Ctrl or Alt and press another key. Esc keeps the old ones.", false)
        } else if !self.keys_problem.is_empty() {
            (keys_words(s.keys), self.keys_problem.as_str(), true)
        } else if s.shortcut_taken {
            (keys_words(s.keys), "Another program uses these keys. Pick others.", true)
        } else {
            (keys_words(s.keys), "Shows or hides the popup", false)
        };
        let words = words.to_string();
        y += self.worded(rect(x, y, wide, 0.0), true, None, "Shortcut", Id::KeysNote, &words, bad, &[button(Id::Keys, &keys, Look::Plain)]);
        let mut actions = vec![button(Id::Try, "Show it", Look::Plain)];
        if s.moved {
            actions.insert(0, button(Id::Spot, "Reset place", Look::Plain));
        }
        y += self.worded(rect(x, y, wide, 0.0), false, None, "Popup", Id::Label(1), "Drag its top edge to move it", false, &actions);
        self.card(at, rect(x, top, wide, y - top), false);
        y += 12.0;

        let (at, top) = (self.items.len(), y);
        let help = if s.beta {
            "You get new versions early, before they're fully tested."
        } else if s.version.contains("-beta") {
            "You keep this beta until a newer finished version is out."
        } else {
            "Beta gives you new versions early, before they're fully tested."
        };
        y += self.choice(rect(x, y, wide, 0.0), true, "Updates", Id::Channel, &CHANNELS, CHANNELS[usize::from(s.beta)], Some(help));
        y += self.version_rows(x, y, wide);
        let (words, bad) = self.place_words.clone();
        let words = if words.is_empty() { s.place.clone() } else { words };
        let mut actions = [button(Id::PlaceOpen, "Open", Look::Plain), button(Id::PlaceMove, "Move", Look::Plain)];
        actions[1].off = s.updating;
        y += self.worded(rect(x, y, wide, 0.0), false, None, "Installed in", Id::PlaceNote, &words, bad, &actions);
        self.card(at, rect(x, top, wide, y - top), false);
        y += 12.0;

        let check = self.fonts.text("Check for updates", t.button(), None).width + 20.0;
        self.items.push(Item::Button(Id::Check, Look::Quiet));
        self.nodes.push(Node::new(Id::Check, Role::Button, rect(x - 6.0, y, check, 34.0), "Check for updates"));
        let (words, bad) = self.check_words.clone();
        let text = self.fonts.text(&words, t.small, Some((wide - check).max(1.0)));
        let line = y + 17.0 - t.button().line / 2.0 + self.fonts.base(t.button()) - under;
        if !words.is_empty() {
            self.nodes.push(Node::new(Id::CheckNote, Role::Told, rect(x - 6.0 + check, line, text.width, text.height), words));
        }
        self.items.push(Item::Text(text, x - 6.0 + check, line, if bad { t.bad } else { t.soft }));
        y += 40.0;
        let about = "You can close this window. Sagestone stays by the clock. Unofficial: not made or approved by Anthropic or Blizzard.";
        let text = self.fonts.text(about, t.small, Some(wide - 8.0));
        self.nodes.push(Node::new(Id::Label(2), Role::Words, rect(x + 4.0, y, text.width, text.height), about));
        let tall = text.height;
        self.items.push(Item::Text(text, x + 4.0, y, t.soft));
        self.tall = y + tall + 22.0;

        // By their place on screen from here on.
        let most = (self.tall - self.size.1).max(0.0);
        if self.scroll.target() > most {
            self.scroll.jump(most);
        }
        let up = self.scroll.at(now);
        self.nodes.iter_mut().for_each(|n| n.area.y -= up);
        self.nodes.sort_by(|a, b| a.area.y.total_cmp(&b.area.y).then(a.area.x.total_cmp(&b.area.x)));
        if self.thumb(now).is_some() {
            self.nodes.push(Node::new(Id::Bar, Role::Track, rect(self.size.0 - 12.0, 0.0, 12.0, self.size.1), ""));
        }
        if self.focus.is_some_and(|id| !self.nodes.iter().any(|n| n.id == id)) {
            self.focus = None;
        }
    }

    fn thumb(&self, now: f64) -> Option<Rect> {
        let most = self.tall - self.size.1;
        if most <= 0.5 {
            return None;
        }
        let tall = (self.size.1 * self.size.1 / self.tall).max(30.0);
        Some(rect(self.size.0 - 12.0, self.scroll.at(now) / most * (self.size.1 - tall), 12.0, tall))
    }

    // ---- what you do ----

    fn target(&self, x: f64, y: f64) -> Option<Id> {
        let on_bar = self.nodes.iter().any(|n| n.role == Role::Track && n.area.has(x, y));
        self.nodes.iter().find(|n| !on_bar && n.pressable() && n.area.has(x, y)).map(|n| n.id)
    }

    pub fn input(&mut self, now: f64, input: Input) {
        match input {
            Input::Focus(on) => {
                self.focused = on;
                if !on {
                    self.press = None;
                    self.stop_capturing(None);
                }
            }
            Input::Down { x, y, .. } => {
                self.grip = None;
                if self.nodes.iter().any(|n| n.id == Id::Bar && n.area.has(x, y)) {
                    if let Some(thumb) = self.thumb(now) {
                        self.grip = Some(if thumb.has(x, y) { y - thumb.y } else { thumb.h / 2.0 });
                        self.input(now, Input::Move { x, y });
                    }
                    return;
                }
                self.press = self.target(x, y);
                self.focus = self.press;
                self.ringed = false;
            }
            Input::Move { x, y } => {
                self.mouse = Some((x, y));
                if let (Some(grip), Some(thumb)) = (self.grip, self.thumb(now)) {
                    let share = ((y - grip) / (self.size.1 - thumb.h).max(1.0)).clamp(0.0, 1.0);
                    self.scroll.jump(share * (self.tall - self.size.1));
                }
                let hot = self.target(x, y);
                self.glow.point(hot, now, self.feel.still);
            }
            Input::Up { x, y } => {
                self.grip = None;
                let press = self.press.take();
                if press.is_some() && self.target(x, y) == press {
                    self.activate(press.unwrap_or(Id::Label(0)), now);
                }
            }
            Input::Cancel => (self.grip, self.press) = (None, None),
            Input::Leave => self.glow.point(None, now, self.feel.still),
            Input::Wheel { notches } => {
                let over_notes = self.notes_most > 0.0
                    && self.nodes.iter().any(|n| n.id == Id::Notes && self.mouse.is_some_and(|(x, y)| n.area.has(x, y)));
                let to = self.notes_scroll - notches * 60.0;
                if over_notes && ((notches < 0.0 && self.notes_scroll < self.notes_most) || (notches > 0.0 && self.notes_scroll > 0.0)) {
                    self.notes_scroll = to.clamp(0.0, self.notes_most);
                } else {
                    self.scroll_to(self.scroll.target() - notches * 100.0, now);
                }
            }
            Input::Raw(key, held) => self.captured(key, held),
            Input::Key(key, held) => self.key(now, key, held),
            Input::Typed(_) | Input::Pasted(_) => {}
        }
        self.lay_out(now);
    }

    fn scroll_to(&mut self, to: f64, now: f64) {
        let time = if self.feel.still { 0.0 } else { 150.0 };
        self.scroll.go(to.clamp(0.0, (self.tall - self.size.1).max(0.0)), now, time, OUT);
    }

    fn captured(&mut self, key: u32, held: Held) {
        if !self.capturing || matches!(key, 0x10..=0x12 | 0x5B | 0x5C | 0xA0..=0xA5 | 0x14 | 0x90) {
            return;
        }
        let bits = if held.ctrl { 2 } else { 0 } | if held.alt { 1 } else { 0 } | if held.shift { 4 } else { 0 };
        let known = if key_word(key).is_some() { key } else { 0 };
        self.stop_capturing((key != 0x1B).then_some((bits, known)));
    }

    /// Ends choosing keys, with new ones or keeping the old.
    fn stop_capturing(&mut self, keys: Option<(u32, u32)>) {
        if self.capturing {
            self.capturing = false;
            let keys = keys.unwrap_or(self.now.keys);
            self.out.push(Do::Choose("keys", json!([keys.0, keys.1])));
        }
    }

    pub fn activate(&mut self, id: Id, now: f64) {
        if self.capturing && id != Id::Keys {
            self.stop_capturing(None);
        }
        match id {
            Id::ClaudeGo => {
                let (busy, what) = match self.claude.as_str() {
                    "missing" => ("installing", "install"),
                    "signed out" => ("signing", "sign in"),
                    _ => ("testing", "test"),
                };
                self.claude(now, busy, "");
                self.out.push(Do::Claude(what));
            }
            Id::AddonGo => self.out.push(Do::ChooseWow),
            Id::Site => self.out.push(Do::OpenSite),
            Id::PlaceOpen => self.out.push(Do::OpenPlace),
            Id::PlaceMove => {
                self.place_words = Default::default();
                self.out.push(Do::Relocate);
            }
            Id::Model(i) => self.out.push(Do::Choose("model", MODELS[i].into())),
            Id::Effort(i) => self.out.push(Do::Choose("effort", EFFORTS[i].into())),
            Id::Theme(i) => self.out.push(Do::Choose("theme", THEMES[i].key.into())),
            Id::Keys if !self.capturing => {
                self.capturing = true;
                self.keys_problem.clear();
                self.out.push(Do::Choose("keys", Value::Null)); // off meanwhile, so the old ones can be pressed too
            }
            Id::Spot => self.out.push(Do::Choose("spot", Value::Null)),
            Id::Try => self.out.push(Do::TryPopup),
            Id::Paused => self.out.push(Do::Choose("paused", (!self.now.paused).into())),
            Id::Startup => self.out.push(Do::Choose("startup", (!self.now.startup).into())),
            Id::Install => {
                self.update_words = Some("Downloading. Sagestone closes and opens again by itself.".into());
                self.update_failed = false;
                self.out.push(Do::InstallUpdate);
            }
            Id::Channel(i) if (i == 1) != self.now.beta => {
                self.check_words = ("Checking...".into(), false);
                (self.update_words, self.update_failed) = (None, false);
                self.out.push(Do::Choose("channel", CHANNELS[i].into()));
            }
            Id::Versions => {
                self.more = false;
                self.picked = self.picked.take().filter(|p| !p.2); // an old problem is gone, a download goes on
                if matches!(self.versions, Versions::Closed | Versions::Failed) {
                    self.versions = Versions::Loading;
                    self.out.push(Do::Versions);
                } else {
                    self.versions = Versions::Closed;
                }
            }
            Id::Latest => {
                if let Some(update) = &self.now.update {
                    self.picked = Some((update.version.clone(), "Downloading. Sagestone closes and opens again by itself.".into(), false));
                    self.out.push(Do::InstallUpdate);
                }
            }
            Id::MoreReleases => self.more = true,
            Id::Release(i) => {
                if let Some(version) = self.listed().get(i).map(|u| u.version.clone()) {
                    self.picked = Some((version.clone(), "Downloading. Sagestone closes and opens again by itself.".into(), false));
                    self.out.push(Do::InstallVersion(version));
                }
            }
            Id::Check => {
                self.check_words = ("Checking...".into(), false);
                self.out.push(Do::CheckUpdate);
            }
            _ => {}
        }
        self.lay_out(now);
    }

    fn key(&mut self, now: f64, key: Key, held: Held) {
        match (key, self.focus) {
            (Key::Tab, from) => {
                if let Some(next) = tab_from(&self.nodes, from, held.shift) {
                    self.focus_on(next, now);
                }
            }
            (Key::Left | Key::Right, Some(id @ (Id::Model(i) | Id::Effort(i) | Id::Theme(i) | Id::Channel(i)))) => {
                let to = if key == Key::Right { i + 1 } else { i.wrapping_sub(1) };
                let next = match id { Id::Model(_) => Id::Model(to), Id::Theme(_) => Id::Theme(to), Id::Channel(_) => Id::Channel(to), _ => Id::Effort(to) };
                if self.nodes.iter().any(|n| n.id == next) {
                    self.activate(next, now);
                    (self.focus, self.ringed) = (Some(next), true);
                }
            }
            (Key::Enter | Key::Space, Some(id)) if self.nodes.iter().any(|n| n.id == id && n.pressable()) => {
                if !(key == Key::Enter && matches!(id, Id::Paused | Id::Startup)) {
                    self.activate(id, now);
                }
            }
            (Key::Up, _) => self.scroll_to(self.scroll.target() - 40.0, now),
            (Key::Down, _) => self.scroll_to(self.scroll.target() + 40.0, now),
            (Key::PageUp, _) => self.scroll_to(self.scroll.target() - self.size.1 * 0.875, now),
            (Key::PageDown | Key::Space, _) => self.scroll_to(self.scroll.target() + self.size.1 * 0.875, now),
            (Key::Home, _) => self.scroll_to(0.0, now),
            (Key::End, _) => self.scroll_to(1e9, now),
            _ => {}
        }
    }

    pub fn focus_on(&mut self, id: Id, now: f64) {
        (self.focus, self.ringed) = (Some(id), true);
        self.reveal(id, now);
    }

    /// Scrolls so that something the Tab key reached can be seen.
    fn reveal(&mut self, id: Id, now: f64) {
        let Some(area) = self.nodes.iter().find(|n| n.id == id).map(|n| n.area) else { return };
        if area.y < 8.0 {
            self.scroll_to(self.scroll.at(now) + area.y - 40.0, now);
        } else if area.bottom() > self.size.1 - 8.0 {
            self.scroll_to(self.scroll.at(now) + area.bottom() - self.size.1 + 40.0, now);
        }
    }

    // ---- time ----

    pub fn tick(&mut self, now: f64) -> Next {
        let busy = self.items.iter().any(|i| matches!(i, Item::Dot(_, _, Mark::Busy)));
        let moving = self.scroll.moving(now) || self.glow.moving(now) || self.switches.iter().any(|s| s.moving(now));
        self.lay_out(now);
        self.fonts.sweep();
        if moving { Next::Frame } else if busy && !self.feel.still { Next::At(now + 33.0) } else { Next::Never }
    }

    pub fn paint(&mut self, c: &mut Canvas, now: f64) {
        let t = self.fonts.theme;
        let ground = 0xFF00_0000 | (t.ground.r as u32) << 16 | (t.ground.g as u32) << 8 | t.ground.b as u32;
        c.clear(ground);
        let up = self.scroll.at(now);
        let area_of = |id: Id| self.nodes.iter().find(|n| n.id == id);
        c.dy = -up;
        for item in &self.items {
            match item {
                Item::Card(b, news) => {
                    let fill = if *news { Some(Paint::Flat(t.fresh)) } else { t.card.fill };
                    Face { fill, over: t.fresh, ..t.card }.draw(c, *b, 14.0, 0.0);
                }
                Item::Rule(b) => {
                    let inset = if t.card.edge.is_some() { 1.0 } else { 0.0 };
                    rule(c, t, b.x + inset, b.y, b.w - 2.0 * inset);
                }
                Item::Text(text, x, y, color) => self.fonts.draw(c, text, *x, *y, *color),
                Item::Trough(b) => t.trough.draw(c, *b, 10.0, 0.0),
                Item::Notes(text, area) => {
                    let (fonts, scrolled) = (&mut self.fonts, self.notes_scroll);
                    c.clipped(*area, |c| fonts.draw(c, text, area.x, area.y - scrolled, t.notes));
                    if self.notes_most > 0.0 {
                        let tall = area.h * area.h / text.height;
                        let at = area.y + scrolled / self.notes_most * (area.h - tall);
                        c.fill(rect(area.right() - 5.0, at, 4.0, tall), 2.0, t.edge);
                    }
                }
                Item::Dot(x, y, mark) => {
                    let color = match mark { Mark::Good => t.good, Mark::Bad => t.bad, Mark::Busy => t.busy };
                    let part = (now / 1000.0).rem_euclid(1.0) * 2.0;
                    let pulse = if *mark == Mark::Busy && !self.feel.still { 0.7 * IN_OUT.at(if part < 1.0 { part } else { 2.0 - part }) } else { 0.0 };
                    c.dot(*x, *y, 5.0, color.fade(1.0 - pulse));
                }
                Item::Button(id, look) => {
                    let Some(n) = area_of(*id) else { continue };
                    let b = Rect { y: n.area.y + up, ..n.area };
                    let (lit, alpha) = (self.glow.at(*id, now), c.alpha);
                    if n.off {
                        c.alpha *= 0.5;
                    }
                    let (size, color) = match look {
                        Look::Main => { t.main.draw(c, b, 9.0, lit); (t.strong, t.on_main) }
                        Look::Plain => { t.plain.draw(c, b, 9.0, lit); (t.button(), t.ink) }
                        Look::Quiet => { c.fill(b, t.plain.round(9.0), t.over.fade(lit)); (t.button(), t.soft) }
                    };
                    let text = self.fonts.text(&n.name, size, None);
                    centered(c, &mut self.fonts, &text, b, color);
                    c.alpha = alpha;
                }
                Item::Switch(id, b) => {
                    let at = self.switches[usize::from(*id == Id::Startup)].at(now);
                    c.fill(*b, 12.0, t.track[0].mix(t.track[1], at));
                    c.dot(b.x + 12.0 + 18.0 * at, b.y + 12.0, 9.0, t.knob);
                }
                Item::Sample(i, b) => {
                    let (on, [inside, frame, button]) = (THEMES[*i] == *t, THEMES[*i].sample);
                    let lit = self.glow.at(Id::Theme(*i), now);
                    if on || lit > 0.0 {
                        c.border(*b, 8.0, 2.0, if on { t.title_ink } else { t.edge.fade(lit) });
                    }
                    let b = b.grow(-5.0);
                    c.fill(b, 5.0, frame);
                    c.fill(b.grow(-4.0), 2.0, inside);
                    c.fill(rect(b.right() - 23.0, b.bottom() - 14.0, 16.0, 7.0), 2.0, button);
                }
            }
        }
        c.dy = 0.0;
        let options: Vec<Node> = self.nodes.iter().filter(|n| n.role == Role::Choice && !matches!(n.id, Id::Theme(_))).cloned().collect();
        choices(c, &mut self.fonts, &options, &self.glow, now, 8.0, t.over);
        if self.ringed && self.focused {
            if let Some(n) = self.focus.and_then(|id| self.nodes.iter().find(|n| n.id == id)) {
                let knob = self.items.iter().find_map(|i| if let Item::Switch(id, b) = i { (*id == n.id).then(|| Rect { y: b.y - up, ..*b }) } else { None });
                let r = if knob.is_some() { 12.0 } else if matches!(n.id, Id::Theme(_)) { 8.0 } else if n.role == Role::Choice { t.on.round(8.0) } else { t.plain.round(9.0) };
                ring(c, knob.unwrap_or(n.area), r, 2.0, t.ring);
            }
        }
        if let Some(thumb) = self.thumb(now) {
            c.fill(rect(thumb.x + 3.0, thumb.y + 3.0, 6.0, thumb.h - 6.0), 3.0, t.edge);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::pretend_update;

    const NONE: Held = Held { ctrl: false, shift: false, alt: false };

    fn new(change: impl FnOnce(&mut Status)) -> Settings {
        let mut s = Settings::new(Fonts::new(1.0).unwrap(), Feel { still: true, blink: 0.0 });
        let mut status = Status { version: "1.2.3".into(), model: "sonnet".into(), effort: "medium".into(), keys: (6, 0x20), ..Default::default() };
        status.addon.installed = true;
        change(&mut status);
        s.status(0.0, &status);
        s.claude(0.0, "ready", "");
        s.input(0.0, Input::Focus(true));
        s
    }

    fn click(s: &mut Settings, id: Id) -> Vec<Do> {
        let b = s.nodes.iter().find(|n| n.id == id).unwrap_or_else(|| panic!("{id:?} isn't there")).area;
        let (x, y) = (b.x + b.w / 2.0, b.y + b.h / 2.0);
        s.input(0.0, Input::Down { x, y, times: 1, shift: false });
        s.input(0.0, Input::Up { x, y });
        std::mem::take(&mut s.out)
    }

    fn told(s: &Settings, id: Id) -> String {
        s.nodes.iter().find(|n| n.id == id).map(|n| n.name.clone()).unwrap_or_default()
    }

    #[test]
    fn every_button_asks_for_its_thing() {
        let mut s = new(|s| s.moved = true);
        for (id, wish) in [
            (Id::Site, Do::OpenSite), (Id::Theme(4), Do::Choose("theme", "forge".into())), (Id::Model(2), Do::Choose("model", "opus".into())), (Id::Effort(4), Do::Choose("effort", "max".into())), (Id::AddonGo, Do::ChooseWow),
            (Id::Spot, Do::Choose("spot", Value::Null)), (Id::Try, Do::TryPopup), (Id::Paused, Do::Choose("paused", true.into())),
            (Id::Startup, Do::Choose("startup", true.into())), (Id::Channel(1), Do::Choose("channel", "beta".into())), (Id::Versions, Do::Versions), (Id::PlaceOpen, Do::OpenPlace), (Id::PlaceMove, Do::Relocate), (Id::Check, Do::CheckUpdate), (Id::ClaudeGo, Do::Claude("test")),
        ] {
            if matches!(id, Id::Channel(_) | Id::Versions | Id::PlaceOpen | Id::PlaceMove | Id::Check) {
                s.input(0.0, Input::Key(Key::End, NONE));
            }
            assert_eq!(click(&mut s, id), [wish]);
        }
        assert_eq!(told(&s, Id::CheckNote), "Checking...");
        s.checked(0.0, true);
        assert_eq!(told(&s, Id::CheckNote), "You have the newest version.");
        s.checked(0.0, false);
        assert!(told(&s, Id::CheckNote).contains("Couldn't reach"));
        assert!(told(&s, Id::ClaudeNote).contains("Asking Claude"));
        s.claude(0.0, "works", "");
        assert!(told(&s, Id::ClaudeNote).contains("Works. Claude answered."));
        s.claude(0.0, "ready", "Not signed in yet.");
        assert!(told(&s, Id::ClaudeNote).contains("Not signed in yet."));
        s.claude(0.0, "missing", "");
        assert_eq!(click(&mut s, Id::ClaudeGo), [Do::Claude("install")]);
        s.claude(0.0, "signed out", "");
        assert_eq!(click(&mut s, Id::ClaudeGo), [Do::Claude("sign in")]);
    }

    #[test]
    fn everything_fits_in_every_theme() {
        for theme in &THEMES {
            let mut s = new(|s| (s.theme, s.moved, s.update) = (theme.key, true, Some(pretend_update("1.3.0", "- Something new"))));
            s.now.place = format!("C:\\Users\\{}\\AppData\\Local\\Sagestone", "averylongname".repeat(5)); // one word, longer than a line
            s.claude(0.0, "missing", "");
            for size in [SIZE, LEAST] {
                s.resize(0.0, size);
                for n in s.nodes.iter().filter(|n| n.role != Role::Track) {
                    assert!(n.area.x >= 0.0 && n.area.right() <= size.0 - 12.0, "{theme:?}: {:?} sticks out", n.id);
                }
            }
            assert!(s.nodes.iter().any(|n| n.on && n.name == format!("{} theme", theme.name)));
        }
    }

    #[test]
    fn choosing_new_keys() {
        let mut s = new(|_| {});
        let keys = |a: u32, b: u32| Do::Choose("keys", json!([a, b]));
        let held = |ctrl, alt, shift| Held { ctrl, alt, shift };
        assert_eq!(told(&s, Id::Keys), "Ctrl+Shift+Space");
        assert_eq!(click(&mut s, Id::Keys), [Do::Choose("keys", Value::Null)]);
        assert!(s.capturing() && told(&s, Id::Keys) == "Press keys...");
        s.input(0.0, Input::Raw(0x11, held(true, false, false))); // only Ctrl so far
        assert!(s.capturing() && s.out.is_empty());
        s.input(0.0, Input::Raw(0x78, held(true, true, false)));
        assert_eq!(std::mem::take(&mut s.out), [keys(3, 0x78)]);
        click(&mut s, Id::Keys);
        s.input(0.0, Input::Raw(0x1B, NONE)); // Esc keeps the old ones
        assert_eq!(std::mem::take(&mut s.out), [keys(6, 0x20)]);
        click(&mut s, Id::Keys);
        s.input(0.0, Input::Focus(false)); // so does clicking away
        assert_eq!(std::mem::take(&mut s.out), [keys(6, 0x20)]);
        assert!(!s.capturing());
        s.keys_problem(0.0, "Use Ctrl or Alt with another key.");
        assert!(told(&s, Id::KeysNote).contains("Use Ctrl"));
        assert_eq!((keys_words((3, 0x78)), keys_words((0, 0x61)), keys_words((2, 0xBA))), ("Ctrl+Alt+F9".into(), "Num 1".into(), "Ctrl+key 186".into()));
    }

    #[test]
    fn updating() {
        let mut s = new(|s| s.update = Some(pretend_update("1.3.0", &"- Something new\n".repeat(20))));
        assert!(told(&s, Id::Notes).contains("Version 1.3.0 is ready") && s.notes_most > 0.0);
        let b = s.nodes.iter().find(|n| n.id == Id::Notes).unwrap().area;
        s.input(0.0, Input::Move { x: b.x + 5.0, y: b.y + 5.0 });
        s.input(0.0, Input::Wheel { notches: -1.0 });
        assert!(s.notes_scroll > 0.0 && s.scroll.target() == 0.0);
        assert_eq!(click(&mut s, Id::Install), [Do::InstallUpdate]);
        assert!(told(&s, Id::Notes).contains("Downloading") && click(&mut s, Id::Install).is_empty()); // once is enough
        s.install_failed(0.0, "The download was damaged. Try again.");
        assert!(told(&s, Id::Notes).contains("damaged") && told(&s, Id::Install) == "Try again");
        assert_eq!(click(&mut s, Id::Install), [Do::InstallUpdate]);
    }

    #[test]
    fn everything_works_from_the_keyboard() {
        let mut s = new(|_| {});
        s.resize(0.0, (460.0, 430.0));
        let mut order = Vec::new();
        for _ in 0..15 {
            s.input(0.0, Input::Key(Key::Tab, NONE));
            let id = s.focus().unwrap();
            let b = s.nodes.iter().find(|n| n.id == id).unwrap().area;
            assert!(b.y >= 0.0 && b.bottom() <= 430.0, "{id:?} was scrolled into view");
            order.push(id);
        }
        assert_eq!(order, [Id::Site, Id::ClaudeGo, Id::AddonGo, Id::Startup, Id::Paused, Id::Theme(0), Id::Model(1), Id::Effort(1), Id::Keys, Id::Try, Id::Channel(0), Id::Versions, Id::PlaceOpen, Id::PlaceMove, Id::Check]);
        for _ in 0..10 {
            s.input(0.0, Input::Key(Key::Tab, Held { shift: true, ..NONE }));
        }
        s.input(0.0, Input::Key(Key::Space, NONE));
        assert_eq!(std::mem::take(&mut s.out), [Do::Choose("paused", true.into())]);
    }

    fn pixels(s: &mut Settings) -> Vec<u32> {
        let (w, h) = (s.size.0 as usize, s.size.1 as usize);
        let (mut pixels, mut shadows) = (vec![0u32; w * h], Vec::new());
        s.paint(&mut Canvas::new(&mut pixels, w as i32, h as i32, 1.0, &mut shadows), 0.0);
        pixels
    }

    #[test]
    fn everything_you_can_press_shows_its_words() {
        for theme in &THEMES {
            let mut s = new(|s| (s.theme, s.place, s.moved) = (theme.key, "C:\\Apps\\Sagestone".into(), true));
            s.resize(0.0, (460.0, 2000.0));
            let with = pixels(&mut s);
            let words = |n: &Node| matches!(n.role, Role::Button | Role::Choice) && !matches!(n.id, Id::Theme(_));
            let all: Vec<usize> = (0..s.nodes.len()).filter(|i| words(&s.nodes[*i])).collect();
            for id in [Id::Channel(0), Id::Channel(1), Id::PlaceOpen, Id::PlaceMove] {
                assert!(all.iter().any(|i| s.nodes[*i].id == id), "{id:?} isn't there");
            }
            for i in all {
                let name = std::mem::take(&mut s.nodes[i].name);
                let changed = pixels(&mut s).iter().zip(&with).filter(|(a, b)| a != b).count();
                assert!(changed > 20, "{theme:?}: {:?} doesn't show \"{name}\"", s.nodes[i].id);
                s.nodes[i].name = name;
            }
        }
    }

    #[test]
    fn moving_to_another_folder() {
        let mut s = new(|s| s.place = "C:\\Apps\\Sagestone".into());
        assert_eq!(told(&s, Id::PlaceNote), "Installed in: C:\\Apps\\Sagestone");
        s.moving(0.0, "Sagestone is already in that folder.", true);
        assert!(told(&s, Id::PlaceNote).contains("already"));
        s.input(0.0, Input::Key(Key::End, NONE));
        assert_eq!(click(&mut s, Id::PlaceMove), [Do::Relocate]);
        assert!(told(&s, Id::PlaceNote).contains("Apps")); // the old problem is gone
        s.moving(0.0, "Moving to D:\\Sagestone.", false);
        let status = Status { updating: true, ..s.now.clone() };
        s.status(0.0, &status);
        s.input(0.0, Input::Key(Key::End, NONE));
        assert!(click(&mut s, Id::PlaceMove).is_empty() && told(&s, Id::PlaceNote).contains("Moving to D:")); // once is enough
    }

    #[test]
    fn going_to_another_version() {
        let all = || Some(["1.3.0-beta.2", "1.3.0-beta.1", "1.2.3", "1.2.2", "1.2.1", "1.2.0", "1.1.0", "1.0.0"].map(|v| pretend_update(v, "- Something new")).to_vec());
        let names = |s: &Settings| s.nodes.iter().filter(|n| matches!(n.id, Id::ReleaseNote(_))).map(|n| n.name.split(':').next().unwrap().to_string()).collect::<Vec<_>>();
        for theme in &THEMES {
            let mut s = new(|s| (s.theme, s.beta) = (theme.key, true));
            s.resize(0.0, (420.0, 2400.0));
            s.versions(0.0, all()); // nobody asked
            assert!(names(&s).is_empty());
            assert_eq!(click(&mut s, Id::Versions), [Do::Versions]);
            assert!(told(&s, Id::VersionsNote).contains("Getting"));
            s.versions(0.0, None);
            assert!(told(&s, Id::VersionsNote).contains("Couldn't reach"));
            assert_eq!(click(&mut s, Id::Versions), [Do::Versions]);
            s.versions(0.0, all());
            assert_eq!(names(&s), ["1.3.0-beta.2 (latest)", "1.3.0-beta.1", "1.2.3 (installed)", "1.2.2", "1.2.1"]);
            assert!(!s.nodes.iter().any(|n| n.id == Id::Release(2)) && s.nodes.iter().all(|n| n.area.right() <= 420.0));
            click(&mut s, Id::MoreReleases);
            assert!(names(&s).len() == 8 && !s.nodes.iter().any(|n| n.id == Id::MoreReleases));
            assert_eq!(click(&mut s, Id::Release(1)), [Do::InstallVersion("1.3.0-beta.1".into())]);
            assert!(told(&s, Id::ReleaseNote(1)).contains("Downloading") && click(&mut s, Id::Release(3)).is_empty()); // one at a time
            s.install_failed(0.0, "The download was damaged. Try again.");
            assert!(told(&s, Id::ReleaseNote(1)).contains("damaged") && s.update_words.is_none());
            // Stable has only the finished ones.
            let status = Status { beta: false, stay: true, ..s.now.clone() };
            s.status(0.0, &status);
            assert_eq!(names(&s)[..2], ["1.2.3 (latest, installed)", "1.2.2"]);
            assert!(told(&s, Id::VersionsNote).contains("You picked it"));
            assert_eq!(click(&mut s, Id::Release(1)), [Do::InstallVersion("1.2.2".into())]);
            click(&mut s, Id::Versions);
            assert!(names(&s).is_empty());
        }
        // The latest is the usual one, and one press away after picking another.
        let mut s = new(|_| {});
        assert_eq!(told(&s, Id::VersionsNote), "Version: Latest (you have 1.2.3)");
        let status = Status { update: Some(pretend_update("1.3.0", "- New")), ..s.now.clone() };
        s.resize(0.0, (420.0, 2400.0));
        s.status(0.0, &status);
        assert!(told(&s, Id::VersionsNote).contains("1.3.0 is ready") && !s.nodes.iter().any(|n| n.id == Id::Latest));
        s.status(0.0, &Status { stay: true, ..status });
        assert!(s.nodes.iter().all(|n| n.area.x >= 0.0 && n.area.right() <= 420.0));
        assert_eq!(click(&mut s, Id::Latest), [Do::InstallUpdate]);
        assert!(told(&s, Id::VersionsNote).contains("Downloading") && click(&mut s, Id::Latest).is_empty());
        s.install_failed(0.0, "The download was damaged. Try again.");
        assert!(told(&s, Id::VersionsNote).contains("damaged") && click(&mut s, Id::Latest) == [Do::InstallUpdate]);
    }

    #[test]
    fn choosing_a_channel() {
        let mut s = new(|_| {});
        s.input(0.0, Input::Key(Key::End, NONE));
        assert!(click(&mut s, Id::Channel(0)).is_empty()); // it is that already
        assert_eq!(click(&mut s, Id::Channel(1)), [Do::Choose("channel", "beta".into())]);
        assert_eq!(told(&s, Id::CheckNote), "Checking...");
        let on = |s: &Settings, id| s.nodes.iter().any(|n| n.id == id && n.on);
        assert!(on(&s, Id::Channel(0)) && !on(&s, Id::Channel(1))); // until the app says so
        let mut s = new(|s| s.beta = true);
        assert!(on(&s, Id::Channel(1)));
        s.input(0.0, Input::Key(Key::End, NONE));
        assert_eq!(click(&mut s, Id::Channel(0)), [Do::Choose("channel", "stable".into())]);
    }

    #[test]
    fn nothing_moves_when_nothing_happens() {
        let mut s = new(|_| {});
        assert_eq!(s.tick(1.0), Next::Never);
        s.feel(Feel { still: false, blink: 0.0 });
        s.claude(2.0, "checking", "");
        assert_eq!(s.tick(3.0), Next::At(36.0)); // its mark breathes
    }
}
