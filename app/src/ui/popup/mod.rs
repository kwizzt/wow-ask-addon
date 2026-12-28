//! The popup over the game: what it shows, how it moves, and what you can do in it.
//! It knows nothing about windows, so tests can drive it with a clock of their own.
mod input;
mod layout;
mod paint;
#[cfg(test)]
mod tests;
mod turn;

use super::anim::{breath, Anim, IN, LINEAR, OUT, SETTLE};
use super::answer::State;
use super::draw::{rect, Rect};
use super::field::Field;
use super::text::{Fonts, Text};
use super::theme::{self, Room, Theme};
use super::view::*;
use super::{Choice, Do, Feel, Say, NAME};
use crate::past::{Brief, Turn as PastTurn};
use crate::protocol::{Item, EFFORTS, MODELS};
use std::rc::Rc;
use turn::{Piece, Turn};

pub const WIDTH: f64 = 412.0; // of the panel. What a theme's frame adds around it is in the theme's `room`
const X: f64 = 1.0; // inside the panel's edge
const Y: f64 = 1.0;
const INNER: f64 = WIDTH - 2.0;
const LISTED: f64 = 42.0; // the line above the past chats
const SLIDE: f64 = 24.0; // how far from the right it comes in
const HEAD: f64 = 46.0;
const FIXED: f64 = 110.0; // the panel without the chat: edges, header, field and bar
const TRACK: f64 = 8.0;
const FADE: f64 = 180.0;
const GROW: f64 = 280.0;
const RISE: f64 = 240.0; // how long a new turn takes to appear
const ROW_RISE: f64 = 280.0; // and a row of its answer
const LINGER: f64 = 20000.0;
const FRAME: f64 = 1000.0 / 60.0;

struct Placed {
    top: f64,
    height: f64,
    pieces: Vec<Piece>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
struct Place {
    turn: usize,
    at: usize,
}

#[derive(Clone, Copy, PartialEq)]
enum Press {
    Nothing,
    On(Id),
    Words,
    Field,
    Thumb(f64), // where in the thumb it was taken
}

pub struct Popup {
    pub fonts: Fonts,
    pub out: Vec<Do>,
    pub nodes: Vec<Node>,
    feel: Feel,
    room: f64,
    open: bool,
    used: bool,
    busy: bool,
    over: bool,
    focused: bool,
    long: bool,
    slide: Anim,
    fade: Anim,
    height: Anim,
    scroll: Anim,
    stick: bool,
    turns: Vec<Turn>,
    placed: Vec<Placed>,
    count: usize,
    writing: bool, // the last turn is still being answered
    first: Option<usize>, // the turn the visible part starts with
    title: String,
    notice: Option<f64>,
    newer: bool,
    empty: bool,
    model: String,
    effort: String,
    answered_with: Option<(String, String)>,
    past: Option<Vec<Brief>>, // the past chats, while they are shown instead of the chat
    sure: Option<f64>, // when "Delete all" was pressed once
    menu: Anim,
    faded_at: Option<f64>,
    counting: Option<f64>,
    dimmed: Anim,
    flow: f64,
    pub field: Field,
    focus: Option<Id>,
    pressed_by_key: bool, // the space that pressed a button isn't typed as well
    ringed: bool, // the focus came from the keyboard, so it is shown
    glow: Glow,
    hint: Option<f64>, // when the words for the button under the mouse appear
    press: Press,
    chosen: Option<(Place, Place)>,
    caret: Rect,
    menu_nodes: Vec<Node>,
    ground: ([u64; 6], Vec<u32>), // the empty panel as last painted, and what it was painted for
}

impl Popup {
    pub fn new(fonts: Fonts, feel: Feel) -> Popup {
        let mut popup = Popup {
            fonts, out: Vec::new(), nodes: Vec::new(), feel, room: 560.0, open: false, used: false, busy: false, over: false, focused: false,
            long: false, slide: Anim::still(SLIDE), fade: Anim::still(0.0), height: Anim::still(112.0), scroll: Anim::still(0.0), stick: true,
            turns: Vec::new(), placed: Vec::new(), count: 0, writing: false, first: None, title: NAME.into(), notice: None, newer: false,
            empty: true, model: "sonnet".into(), effort: "medium".into(), answered_with: None, past: None, sure: None, menu: Anim::still(0.0), faded_at: None,
            counting: None, dimmed: Anim::still(0.5), flow: 0.0, field: Field::default(), focus: None, pressed_by_key: false, ringed: false, glow: Glow::default(), hint: None,
            press: Press::Nothing, chosen: None, caret: Rect::default(), menu_nodes: Vec::new(), ground: Default::default(),
        };
        popup.lay_out(0.0);
        popup
    }

    pub fn feel(&mut self, feel: Feel) {
        self.feel = feel;
    }

    /// For another screen: everything is laid out anew at its scale.
    pub fn rescale(&mut self, scale: f64, now: f64) {
        self.fonts.forget(scale);
        self.fit(now);
        self.lay_out(now);
    }

    /// Gives memory back while the popup is hidden.
    pub fn rest(&mut self) {
        self.fonts.forget(self.fonts.scale);
        self.ground = Default::default();
        self.place_turns();
    }

    fn time(&self, time: f64) -> f64 {
        if self.feel.still { 0.0 } else { time }
    }

    fn node(&self, id: Id) -> Option<&Node> {
        self.nodes.iter().find(|n| n.id == id)
    }

    pub fn focus(&self) -> Option<Id> {
        self.focus.filter(|_| self.focused)
    }

    pub fn focus_on(&mut self, id: Id, ringed: bool, now: f64) {
        self.focus = Some(id);
        self.ringed = ringed;
        self.field.since = now;
    }

    /// Where the caret is, for the window that typing helpers such as Chinese input open.
    pub fn caret(&self) -> Option<Rect> {
        (self.focused && self.focus == Some(Id::Text)).then_some(self.caret)
    }

    /// How opaque the whole popup is.
    pub fn opacity(&self, now: f64) -> f64 {
        self.fade.at(now)
    }

    #[cfg(test)]
    pub fn is_open(&self) -> bool {
        self.open
    }

    fn menu_open(&self) -> bool {
        self.menu.target() == 1.0
    }

    pub fn say(&mut self, now: f64, say: &Say) {
        match say {
            Say::Room(room) => self.room = *room,
            Say::Show { summoned, empty } => self.show(now, *summoned, *empty),
            Say::Hide => self.hide(now),
            Say::Question { text, item, fresh, again, model, effort } => {
                if !model.is_empty() {
                    self.answered_with = Some((model.clone(), effort.clone()));
                }
                self.question(now, text, item.clone(), *fresh, *again);
            }
            Say::Searching => {
                if self.writing {
                    if let Some(turn) = self.turns.last_mut() {
                        turn.full.clear();
                    }
                    self.title = "Searching".into();
                }
            }
            Say::Partial(words) => self.write(now, words, false, false),
            Say::Answer { text, failed, saved } => {
                if let Some(turn) = self.turns.last_mut().filter(|_| self.writing) {
                    turn.saved = saved.clone();
                }
                self.write(now, text, true, *failed);
            }
            Say::Past(chats) => self.list(now, chats.clone()),
            Say::Open(turns) => self.open_past(now, turns),
            Say::Newer(newer) => self.newer = newer.is_some(),
            Say::Notice(words) => {
                self.title = words.clone();
                self.notice = Some(now + 5000.0);
            }
            Say::Status(s) => {
                (self.model, self.effort) = (s.model.clone(), s.effort.clone());
                let theme = theme::named(s.theme);
                if theme != self.fonts.theme {
                    self.fonts.dress(theme);
                    self.ground = Default::default();
                    self.fit(now);
                    self.height.jump(self.height.target());
                }
            }
            Say::Sent => self.field.clear(),
        }
        self.lay_out(now);
    }

    fn show(&mut self, now: f64, summoned: bool, empty: bool) {
        self.faded_at = None;
        if !self.open {
            self.open = true;
            self.used = false;
            self.unlist();
            self.fit(now);
            let (fade, slide) = (self.time(200.0), self.time(260.0));
            self.fade.go(1.0, now, fade, OUT);
            self.slide.go(0.0, now, slide, SETTLE);
        }
        self.empty = empty;
        if summoned {
            self.using();
            self.focus_on(Id::Text, false, now);
        } else {
            self.linger(now);
        }
    }

    pub fn hide(&mut self, now: f64) {
        if !self.open {
            return;
        }
        self.open = false;
        self.over = false;
        self.counting = None;
        self.open_menu(false, now);
        let (fade, slide) = (self.time(160.0), self.time(160.0));
        self.fade.go(0.0, now, fade, OUT);
        self.slide.go(SLIDE, now, slide, IN);
        self.focus = None;
        self.press = Press::Nothing;
        self.glow.point(None, now, self.feel.still);
        self.out.push(Do::Closing);
        self.faded_at = Some(now + self.time(FADE));
    }

    fn using(&mut self) {
        self.used = true;
        self.counting = None;
    }

    /// An answer nobody touches goes away by itself.
    fn linger(&mut self, now: f64) {
        self.counting = (self.open && !self.used && !self.busy && !self.over).then_some(now);
    }

    fn set_busy(&mut self, on: bool, now: f64) {
        self.busy = on;
        self.title = if on { "Thinking" } else { NAME }.into();
        self.notice = None;
        self.dim_send(now);
    }

    fn can_send(&self) -> bool {
        !self.busy && !self.field.words().trim().is_empty()
    }

    /// Send is dimmed while there is nothing to send, or while Claude answers.
    fn dim_send(&mut self, now: f64) {
        let to = if self.can_send() { 1.0 } else { 0.5 };
        if self.dimmed.target() != to {
            let time = self.time(120.0);
            self.dimmed.go(to, now, time, OUT);
        }
    }

    fn list(&mut self, now: f64, chats: Vec<Brief>) {
        if self.past.is_none() {
            self.scroll.jump(0.0);
            self.focus = (self.ringed && !chats.is_empty()).then_some(Id::Chat(0));
        }
        self.sure = None;
        self.past = Some(chats);
        self.fit(now);
    }

    /// Back to the chat.
    fn unlist(&mut self) {
        if self.past.take().is_some() {
            self.stick = true;
        }
    }

    fn open_past(&mut self, now: f64, turns: &[PastTurn]) {
        self.unlist();
        let born = now - 1000.0; // it was there before, so nothing moves in
        self.first = Some(self.count + 1);
        self.turns = turns.iter().map(|t| {
            self.count += 1;
            let mut turn = Turn::new(self.count, &t.shown, t.item.clone(), born);
            turn.write(&t.answer, true, false);
            turn.shown = turn.full.len();
            turn.read(born);
            turn
        }).collect();
        self.answered_with = turns.last().map(|t| (t.model.clone(), t.effort.clone()));
        self.chosen = None;
        self.writing = false;
        self.empty = false;
        self.set_busy(false, now);
        self.fit(now);
        self.stick = false; // read from its top
        self.scroll.jump(0.0);
        self.focus_on(Id::Text, false, now);
    }

    fn question(&mut self, now: f64, asked: &str, item: Option<Item>, fresh: bool, again: bool) {
        if self.writing {
            // The next one can start before the last has finished flowing.
            if let Some(turn) = self.turns.last_mut() {
                turn.shown = turn.full.len();
                turn.read(now);
            }
        }
        if again {
            if let Some(old) = self.turns.pop() {
                self.first = self.first.filter(|first| *first != old.number);
            }
        }
        self.unlist();
        self.count += 1;
        self.turns.push(Turn::new(self.count, asked, item, now));
        if self.turns.len() > 30 {
            self.turns.remove(0);
        }
        if fresh || self.first.is_none_or(|first| !self.turns.iter().any(|t| t.number == first)) {
            self.first = Some(self.count);
        }
        self.chosen = None;
        self.writing = true;
        self.stick = true;
        self.set_busy(true, now);
        self.counting = None;
        self.fit(now);
    }

    fn write(&mut self, now: f64, words: &str, done: bool, failed: bool) {
        let Some(turn) = self.turns.last_mut().filter(|_| self.writing) else { return };
        turn.write(words, done, failed);
        if !done {
            self.title = "Answering".into();
            self.notice = None;
        }
        self.flow = self.flow.max(now - FRAME);
    }

    /// Text arrives in bursts: this lets it out at an even pace.
    fn flowing(&mut self, now: f64) {
        while self.writing && now - self.flow >= FRAME * 0.98 {
            self.flow = if now - self.flow > 6.0 * FRAME { now } else { self.flow + FRAME };
            let still = self.feel.still || !self.open;
            let Some(turn) = self.turns.last_mut() else { return };
            let left = turn.full.len().saturating_sub(turn.shown);
            if left > 0 {
                turn.shown += if still { left } else { left.div_ceil(14).max(2).min(left) };
            }
            let finished = turn.finished();
            if left == 0 && !finished {
                return;
            }
            turn.read(now);
            if finished {
                self.writing = false;
                self.set_busy(false, now);
                self.empty = false;
            }
            self.fit(now);
            if finished {
                self.linger(now);
            }
        }
    }

    /// Moves everything on to this moment, and says when that is needed again.
    pub fn tick(&mut self, now: f64) -> Next {
        if self.faded_at.is_some_and(|at| now >= at) {
            self.faded_at = None;
            self.out.push(Do::Faded);
        }
        if self.counting.is_some_and(|since| now >= since + LINGER) {
            self.hide(now);
        }
        if self.notice.is_some_and(|until| now >= until) {
            self.title = if self.busy { "Thinking" } else { NAME }.into();
            self.notice = None;
        }
        self.flowing(now);
        let next = self.next(now);
        self.lay_out(now);
        self.fonts.sweep();
        next
    }

    fn next(&self, now: f64) -> Next {
        let shown = self.open || self.faded_at.is_some();
        let waiting = self.writing && self.turns.last().is_some_and(|t| t.shown < t.full.len() || t.done);
        let mut next = Next::Never;
        if waiting || (shown && !self.feel.still && self.moving(now)) {
            next = Next::Frame;
        } else if shown && self.busy && !self.feel.still {
            next = Next::At(now + 33.0); // only the dot breathes
        }
        if shown && self.counting.is_some() {
            next = next.sooner(Next::At(now + if self.feel.still { 200.0 } else { 40.0 }));
        }
        if shown && self.caret().is_some() && self.feel.blink > 0.0 {
            let gone = (now - self.field.since).max(0.0);
            next = next.sooner(Next::At(self.field.since + ((gone / self.feel.blink).floor() + 1.0) * self.feel.blink));
        }
        let later = [self.hint.filter(|at| *at > now), self.faded_at, self.notice, self.counting.map(|since| since + LINGER)];
        later.into_iter().flatten().fold(next, |next, at| next.sooner(Next::At(at)))
    }

    fn moving(&self, now: f64) -> bool {
        // The last one is painted once more when it has come to rest.
        let last = self.turns.len().saturating_sub(1);
        let rising = |(i, t): (usize, &Turn)| {
            let more = if i == last { 20.0 } else { 0.0 };
            now < t.born + RISE + more || t.rows.iter().any(|(_, born)| now < born + ROW_RISE + more)
        };
        self.glow.moving(now) || self.turns.iter().enumerate().any(rising)
            || [&self.slide, &self.fade, &self.height, &self.scroll, &self.menu, &self.dimmed].iter().any(|a| a.moving(now))
    }
}
