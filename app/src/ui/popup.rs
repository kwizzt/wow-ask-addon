//! The popup over the game: what it shows, how it moves, and what you can do in it.
//! It knows nothing about windows, so tests can drive it with a clock of their own.
use super::anim::{Anim, IN, IN_OUT, LINEAR, OUT, SETTLE};
use super::answer::{self, Fate, Kind, Row, State};
use super::draw::{place, rect, rgb, Canvas, Color, Paint, Rect};
use super::field::{word_at, Field, Wish};
use super::text::{Fonts, Style, Text};
use super::theme::{self, Room, Theme};
use super::view::*;
use super::{Do, Feel, Say};
use crate::past::{Brief, Turn as PastTurn};
use std::rc::Rc;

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
const LINGER: f64 = 20000.0;
const FRAME: f64 = 1000.0 / 60.0;
const MARK: f64 = 24.0; // the round number of a quest in a chain

fn tag_style(look: &Theme) -> Style {
    Style { size: 11.5, bold: true, line: 18.0, ..look.small }
}

/// What was asked, unless the heading above the answer says enough.
fn bubble(asked: &str, item: Option<&Item>) -> Option<String> {
    match item {
        Some(item) if answer::usual(asked, item.quest) => None,
        Some(_) => Some(answer::without_link(asked).to_string()),
        None => Some(asked.to_string()),
    }
}

/// Under the name of a quest in a chain: its level and where to go.
fn step_where(step: &answer::Step) -> String {
    let level = step.level.map(|level| format!("Level {level}"));
    level.into_iter().chain((!step.place.is_empty()).then(|| step.place.clone())).collect::<Vec<_>>().join(" \u{B7} ")
}

fn step_tags(step: &answer::Step, look: &Theme) -> impl Iterator<Item = (&'static str, Color)> {
    let now = (step.state == State::Now).then_some(("You're here", look.up));
    now.into_iter().chain(step.needs.map(|needs| (needs, look.bad)))
}

/// The colours of the borders the addon puts on the items in your bags.
fn fate_color(fate: Fate, look: &Theme) -> Color {
    match fate {
        Fate::Keep => look.quest_ink,
        Fate::Sell => look.soft,
        Fate::Auction => look.item_ink,
        Fate::Destroy => look.bad,
    }
}

const NAME: &str = "Sagestone";
const BESIDE: f64 = 18.0; // from a verdict's drawing to its words

#[derive(Clone, Debug, Default)]
pub struct Item {
    pub name: String,
    pub note: String,
    pub quest: bool,
}

struct Turn {
    number: usize,
    item: Option<Item>,
    asked: Option<String>,
    full: Vec<char>,
    shown: usize,
    done: bool,
    failed: bool,
    rows: Vec<(Row, f64)>, // and when each appeared
    rest: String,
    saved: Option<String>, // how long ago, for an answer that was given before
    born: f64,
}

/// One piece of text or a line in the chat, placed from the top of its turn.
struct Piece {
    x: f64,
    y: f64,
    kind: What,
    row: Option<usize>,
}

enum What {
    Line,
    Bubble(Rc<Text>, f64),
    Text(Rc<Text>, Color),
    Mark(Rc<Text>, Color, &'static str), // with a drawing in front
    Words(Rc<Text>, Color),
    /// The number of a quest in a chain, and how far it is to the next one.
    Number(Rc<Text>, State, Option<f64>),
    Tag(Rc<Text>, Color),
    Saved(Rc<Text>, String),
    Fresh(Rc<Text>),
}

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
    ground: ([u64; 7], Vec<u32>), // the empty panel as last painted, and what it was painted for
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

    /// The room the theme's frame needs around the panel.
    pub fn frame_room(&self) -> Room {
        self.fonts.theme.room
    }

    /// Where the model and effort are picked.
    fn menu_box(&self) -> Rect {
        let line = self.fonts.theme.strong.line;
        rect(X + 11.0, Y + 48.0, 388.0, 2.0 * (line + 56.0) + 60.0)
    }

    fn time(&self, time: f64) -> f64 {
        if self.feel.still { 0.0 } else { time }
    }

    // ---- what the app says ----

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

    // ---- the chat ----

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
            let item = t.item.clone().map(|(name, note, quest)| Item { name, note, quest });
            let (rows, rest) = answer::read(&t.answer, true);
            let full: Vec<char> = t.answer.chars().collect();
            Turn { number: self.count, asked: bubble(&t.shown, item.as_ref()), item, shown: full.len(), full, done: true, failed: false,
                   rows: rows.into_iter().map(|row| (row, born)).collect(), rest, saved: None, born }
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
            }
            self.read(now);
        }
        if again {
            if let Some(old) = self.turns.pop() {
                self.first = self.first.filter(|first| *first != old.number);
            }
        }
        self.unlist();
        let bubble = bubble(asked, item.as_ref());
        self.count += 1;
        self.turns.push(Turn {
            number: self.count, item, asked: bubble, full: Vec::new(), shown: 0, done: false, failed: false, rows: Vec::new(),
            rest: String::new(), saved: None, born: now,
        });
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
        if !self.writing {
            return;
        }
        let Some(turn) = self.turns.last_mut() else { return };
        let full: Vec<char> = words.chars().collect();
        if turn.full.len() < turn.shown || full.len() < turn.shown || full[..turn.shown] != turn.full[..turn.shown] {
            turn.shown = 0; // it started over
        }
        (turn.full, turn.done, turn.failed) = (full, done, failed);
        if !done {
            self.title = "Answering".into();
            self.notice = None;
        }
        self.flow = self.flow.max(now - FRAME);
    }

    /// Works out what to show from the part of the answer that has flowed out so far.
    fn read(&mut self, now: f64) {
        let Some(turn) = self.turns.last_mut() else { return };
        let words: String = turn.full[..turn.shown.min(turn.full.len())].iter().collect();
        let whole = turn.done && turn.shown >= turn.full.len();
        let (rows, rest) = answer::read(&words, whole);
        if whole {
            turn.rows.truncate(rows.len());
        }
        for (i, row) in rows.into_iter().enumerate() {
            match turn.rows.get_mut(i) {
                Some(old) => old.0 = row,
                None => turn.rows.push((row, now)),
            }
        }
        turn.rest = rest;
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
            let finished = turn.done && turn.shown >= turn.full.len();
            if left == 0 && !finished {
                return;
            }
            self.read(now);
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

    // ---- sizes and places ----

    fn content(&self) -> f64 {
        INNER - if self.long { TRACK } else { 0.0 }
    }

    fn place_turn(&mut self, i: usize) -> (Vec<Piece>, f64) {
        let (width, fonts, t) = (self.content(), &mut self.fonts, &self.turns[i]);
        let look = fonts.theme;
        let line = look.rule.0 + if look.rule.2.is_some() { 1.0 } else { 0.0 };
        let (mut all, mut y) = (Vec::new(), 0.0);
        let text = |text, color| What::Text(text, color);
        if i > 0 {
            all.push(Piece { x: 0.0, y, kind: What::Line, row: None });
            y += 10.0 + line;
        } else if look.marks {
            y += 8.0; // under the line below the title
        }
        if let Some(item) = &t.item {
            let name = fonts.text(&item.name, look.item, Some(width - 32.0));
            let at = y;
            y += name.height;
            all.push(Piece { x: 16.0, y: at, kind: text(name, if item.quest { look.quest_ink } else { look.item_ink }), row: None });
            if !item.note.is_empty() {
                let note = fonts.text(&item.note, Style { line: look.body.line, ..look.small }, Some(width - 32.0));
                let at = y;
                y += note.height;
                all.push(Piece { x: 16.0, y: at, kind: text(note, look.soft), row: None });
            }
            y += 10.0;
        }
        if let Some(asked) = &t.asked {
            let words = fonts.text(asked, look.body, Some(264.0));
            let wide = if words.height > look.body.line * 1.5 { 290.0 } else { words.width + 26.0 };
            let height = words.height + 16.0;
            all.push(Piece { x: width - 16.0 - wide, y, kind: What::Bubble(words, wide), row: None });
            y += height + 10.0;
        }
        for (n, (row, _)) in t.rows.iter().enumerate() {
            if let Some(step) = &row.step {
                let (x, wide, top) = (52.0, width - 68.0, y);
                let number = fonts.text(&step.number.to_string(), Style { bold: true, ..look.small }, None);
                let mark = all.len();
                all.push(Piece { x: 16.0, y, kind: What::Number(number, step.state, None), row: Some(n) });
                // Tags stand at the right of the name.
                let mut tags = Vec::new();
                let mut end = width - 16.0;
                for (words, color) in step_tags(step, look) {
                    let tag = fonts.text(words, tag_style(look), None);
                    end -= tag.width + 14.0;
                    tags.push(Piece { x: end, y: y + 2.0, kind: What::Tag(tag, color), row: Some(n) });
                    end -= 6.0;
                }
                let name = fonts.text(&row.name, look.strong, Some(end - x));
                y += ((MARK - look.strong.line) / 2.0).max(0.0);
                all.push(Piece { x, y, kind: text(name.clone(), if step.state == State::Done { look.soft } else { look.quest_ink }), row: Some(n) });
                y += name.height;
                all.extend(tags);
                let place = step_where(step);
                if !place.is_empty() {
                    let place = fonts.text(&place, look.small, Some(wide));
                    let at = y;
                    y += place.height;
                    all.push(Piece { x, y: at, kind: text(place, look.soft), row: Some(n) });
                }
                if !row.words.is_empty() {
                    let words = fonts.text(&row.words, look.body, Some(wide));
                    let at = y + 1.0;
                    y = at + words.height;
                    all.push(Piece { x, y: at, kind: text(words, if step.state == State::Done { look.soft } else { look.ink }), row: Some(n) });
                }
                y = y.max(top + MARK) + 14.0;
                if t.rows.get(n + 1).is_some_and(|(next, _)| next.step.is_some()) {
                    if let What::Number(_, _, next) = &mut all[mark].kind {
                        *next = Some(y - top);
                    }
                }
                continue;
            }
            if let Some(fate) = row.fate {
                let (x, wide, top) = (90.0, width - 106.0, y + 8.0 + line);
                all.push(Piece { x: 0.0, y, kind: What::Line, row: Some(n) });
                let tag = fonts.text(fate.words(), tag_style(look), None);
                all.push(Piece { x: 16.0, y: top + 1.0, kind: What::Tag(tag, fate_color(fate, look)), row: Some(n) });
                let name = fonts.text(&row.name, look.strong, Some(wide));
                y = top + name.height;
                all.push(Piece { x, y: top, kind: text(name, look.name_ink), row: Some(n) });
                if !row.words.is_empty() {
                    let words = fonts.text(&row.words, look.small, Some(wide));
                    let at = y;
                    y += words.height;
                    all.push(Piece { x, y: at, kind: text(words, look.soft), row: Some(n) });
                }
                y += 8.0;
                continue;
            }
            let side = if row.kind.is_some() { 100.0 } else { 84.0 };
            all.push(Piece { x: 0.0, y, kind: What::Line, row: Some(n) });
            let name = fonts.text(&row.name, look.strong, Some(side - 8.0));
            let mut left = name.height;
            all.push(Piece { x: 16.0, y: y + 10.0 + line, kind: text(name, look.name_ink), row: Some(n) });
            if let Some(kind) = row.kind {
                let words = if look.marks { kind.words().split_once(' ').map_or("", |(_, words)| words) } else { kind.words() };
                let size = if look.marks { Style { bold: true, ..look.button() } } else { Style { bold: true, ..look.small } };
                let mark = fonts.text(words, Style { line: size.line.max(look.small.line), ..size }, Some(side - 8.0));
                let color = match kind {
                    Kind::Upgrade | Kind::Keep => look.up,
                    Kind::Skip => look.bad,
                    Kind::Sidegrade => look.soft,
                };
                let at = y + 10.0 + line + left;
                left += mark.height;
                all.push(Piece { x: 16.0, y: at, kind: if look.marks { What::Mark(mark, color, kind.drawing()) } else { text(mark, color) }, row: Some(n) });
            }
            let words = fonts.text(&row.words, look.body, Some(width - 32.0 - side));
            let tall = left.max(if row.words.is_empty() { 0.0 } else { words.height });
            all.push(Piece { x: 16.0 + side, y: y + 10.0 + line, kind: text(words, look.ink), row: Some(n) });
            y += tall + 20.0 + line;
        }
        if !t.rest.is_empty() {
            if t.rows.is_empty() {
                y += 2.0;
            } else {
                all.push(Piece { x: 0.0, y, kind: What::Line, row: None });
                y += 9.0 + line;
            }
            let words = fonts.text(&t.rest, look.body, Some(width - 32.0));
            let at = y;
            y += words.height + 8.0;
            all.push(Piece { x: 16.0, y: at, kind: What::Words(words, if t.failed { look.bad } else { look.ink }), row: None });
        }
        if let Some(ago) = t.saved.as_ref().filter(|_| t.done && t.shown >= t.full.len()) {
            if t.rest.is_empty() {
                all.push(Piece { x: 0.0, y, kind: What::Line, row: None });
                y += 8.0 + line;
            }
            let words = format!("Saved answer, {ago}");
            let text = fonts.text(&words, look.small, None);
            let (at, wide) = (y, text.width);
            y += text.height + 6.0;
            all.push(Piece { x: 16.0, y: at, kind: What::Saved(text, words), row: None });
            if i + 1 == self.turns.len() {
                let again = fonts.text("Ask again", Style { bold: true, ..look.small }, None);
                all.push(Piece { x: 16.0 + wide + 14.0, y: at, kind: What::Fresh(again), row: None });
            }
        }
        (all, y + 4.0)
    }

    fn place_turns(&mut self) {
        let mut top = 0.0;
        self.placed = (0..self.turns.len()).map(|i| {
            let (pieces, height) = self.place_turn(i);
            top += height;
            Placed { top: top - height, height, pieces }
        }).collect();
    }

    fn chat_row(&self) -> f64 {
        let t = self.fonts.theme;
        t.strong.line + t.small.line + 16.0
    }

    fn total(&self) -> f64 {
        if let Some(past) = &self.past {
            return LISTED + if past.is_empty() { self.fonts.theme.body.line + 16.0 } else { past.len() as f64 * self.chat_row() };
        }
        self.placed.last().map_or(0.0, |p| p.top + p.height)
    }

    fn first_top(&self) -> Option<f64> {
        if self.past.is_some() {
            return None;
        }
        let at = self.turns.iter().position(|t| Some(t.number) == self.first)?;
        self.placed.get(at).map(|p| p.top.round())
    }

    fn menu_open(&self) -> bool {
        self.menu.target() == 1.0
    }

    /// The panel's height follows what is in it, up to the room there is.
    fn fit(&mut self, now: f64) {
        self.place_turns();
        let above = self.first_top().unwrap_or(0.0); // older questions stay out of sight: scroll up for them
        let least = if self.menu_open() { (self.menu_box().h + 60.4).ceil() } else { 0.0 };
        let height = (FIXED + self.total().round() - above).ceil().max(least).min(self.room);
        let long = height == self.room;
        if long != self.long {
            self.long = long;
            self.place_turns();
        }
        let time = self.time(GROW);
        self.height.go(height, now, time, SETTLE);
    }

    fn view(&self, now: f64) -> Rect {
        rect(X, Y + HEAD, INNER, (self.height.at(now) - FIXED).max(0.0))
    }

    fn most(&self, now: f64) -> f64 {
        (self.total() - self.view(now).h).max(0.0)
    }

    /// A question from the game shows from its top, and so does a quest chain. Another follow-up keeps its end in view.
    fn keep_place(&mut self, now: f64) {
        let most = self.most(now);
        if self.stick && self.past.is_none() {
            let follow_up = self.first != self.turns.last().map(|t| t.number);
            let chain = self.turns.last().is_some_and(|t| t.rows.iter().any(|(row, _)| row.step.is_some()));
            let to = if follow_up && chain { self.placed.last().map_or(most, |p| p.top.round() + 1.0) } else if follow_up { most } else { self.first_top().map_or(0.0, |top| if top > 0.0 { top + 1.0 } else { 0.0 }) };
            self.scroll.jump(to.min(most));
        } else if self.scroll.target() > most {
            self.scroll.jump(most);
        }
    }

    fn thumb(&self, now: f64) -> Option<Rect> {
        let (view, total) = (self.view(now), self.total());
        if !self.long || total <= view.h + 0.5 {
            return None;
        }
        let tall = (view.h * view.h / total).max(24.0);
        let at = self.scroll.at(now) / self.most(now).max(1.0) * (view.h - tall);
        Some(rect(view.right() - TRACK, view.y + at, TRACK, tall))
    }

    fn panel(&self, now: f64) -> Rect {
        rect(0.0, 0.0, WIDTH, self.height.at(now))
    }

    fn field_box(&self, now: f64) -> Rect {
        rect(X + 12.0, self.panel(now).bottom() - 53.0, 316.0, 38.0)
    }

    /// The window is no larger than what is drawn, so the game around it can be clicked. Only while it slides in or out
    /// is there room for that at the right, and that part is empty.
    pub fn size(&self, now: f64) -> (f64, f64) {
        let (room, slide) = (self.frame_room(), if self.slide.at(now) > 0.0 { SLIDE } else { 0.0 });
        (WIDTH + 2.0 * room.side + slide, self.height.at(now).ceil() + room.top + room.below)
    }

    /// How opaque the whole popup is.
    pub fn opacity(&self, now: f64) -> f64 {
        self.fade.at(now)
    }

    /// Where the caret is, for the window that typing helpers such as Chinese input open.
    pub fn caret(&self) -> Option<Rect> {
        (self.focused && self.focus == Some(Id::Text)).then_some(self.caret)
    }

    pub fn focus(&self) -> Option<Id> {
        self.focus.filter(|_| self.focused)
    }

    #[cfg(test)]
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Everything that can be pointed at or read, where it is now.
    fn lay_out(&mut self, now: f64) {
        self.keep_place(now);
        self.dim_send(now);
        let mut nodes = Vec::new();
        let middle = Y + HEAD / 2.0;
        // From the right.
        let close = rect(X + INNER - 40.0, middle - 16.0, 34.0, 32.0);
        let new = rect(close.x - 32.0, middle - 16.0, 32.0, 32.0);
        let past = rect(new.x - 32.0, middle - 16.0, 32.0, 32.0);
        let newer = rect(past.x - 32.0, middle - 16.0, 32.0, 32.0);
        let end = if self.newer { newer.x } else { past.x };
        nodes.push(Node::new(Id::Title, Role::Told, rect(X + 33.0, middle - 10.0, (end - X - 33.0).max(0.0), 20.0), self.title.clone()));
        if self.notice.is_none() {
            let words = self.pick_words();
            let wide = self.fonts.text(&words, self.fonts.theme.pick(), None).width + 33.0;
            nodes.push(Node::new(Id::Pick, Role::Button, rect((X + INNER / 2.0 - wide / 2.0).min(end - wide), middle - 14.0, wide, 28.0), words).on(self.menu_open()));
        }
        if self.newer {
            nodes.push(Node::new(Id::Newer, Role::Button, newer, "Update"));
        }
        nodes.push(Node::new(Id::Past, Role::Button, past, "Past chats").on(self.past.is_some()));
        nodes.push(Node::new(Id::New, Role::Button, new, "New chat"));
        nodes.push(Node::new(Id::Close, Role::Button, close, "Close"));

        let (view, scroll) = (self.view(now), self.scroll.at(now));
        if self.past.is_some() {
            self.lay_out_past(&mut nodes, view, scroll);
        }
        for (i, placed) in self.placed.iter().enumerate().filter(|_| self.past.is_none()) {
            for (n, piece) in placed.pieces.iter().enumerate() {
                let (text, id, role) = match &piece.kind {
                    What::Line | What::Number(..) => continue,
                    What::Bubble(text, _) | What::Text(text, _) | What::Mark(text, ..) | What::Tag(text, _) => (text, Id::Said(i, n), Role::Words),
                    What::Words(text, _) => (text, Id::Words(i), Role::Told),
                    What::Saved(text, _) => (text, Id::Saved(i), Role::Words),
                    What::Fresh(text) => {
                        let area = rect(view.x + piece.x - 6.0, view.y + placed.top + piece.y - scroll - 3.0, text.width + 12.0, text.height + 6.0).meet(view);
                        if area.h > 0.0 {
                            nodes.push(Node::new(Id::Fresh, Role::Button, area, "Ask again").off(self.busy));
                        }
                        continue;
                    }
                };
                let wide = if role == Role::Told { self.content() - 32.0 } else { text.width };
                let area = rect(view.x + piece.x, view.y + placed.top + piece.y - scroll, wide, text.height).meet(view);
                if area.h > 0.0 {
                    nodes.push(Node::new(id, role, area, self.words_of(i, n)));
                }
            }
        }
        if self.long && self.thumb(now).is_some() {
            nodes.push(Node::new(Id::Bar, Role::Track, rect(view.right() - TRACK, view.y, TRACK, view.h), ""));
        }
        let field = self.field_box(now);
        nodes.push(Node { value: Some(self.field.words()), ..Node::new(Id::Text, Role::Field, field, "Your question") });
        nodes.push(Node::new(Id::Send, Role::Button, rect(field.right() + 8.0, field.y, 62.0, 38.0), "Send").off(!self.can_send()));
        self.menu_nodes = self.lay_out_menu();
        if self.menu_open() {
            nodes.extend(self.menu_nodes.iter().cloned());
        }
        self.nodes = nodes;
        if self.focus.is_some_and(|id| !self.nodes.iter().any(|n| n.id == id)) {
            self.focus = None;
        }
    }

    fn lay_out_past(&mut self, nodes: &mut Vec<Node>, view: Rect, scroll: f64) {
        let Some(past) = &self.past else { return };
        let (wide, tall) = (self.content(), self.chat_row());
        let mut add = |node: Node| {
            let area = node.area.meet(view);
            if area.h > 0.0 {
                nodes.push(Node { area, ..node });
            }
        };
        let words = if past.is_empty() { "No past chats yet" } else { "Past chats" };
        add(Node::new(Id::PastNote, Role::Told, rect(view.x + 16.0, view.y - scroll, 180.0, LISTED), words));
        if !past.is_empty() {
            let words = if self.sure.is_some() { "Really delete all?" } else { "Delete all" };
            let w = self.fonts.text(words, self.fonts.theme.pick(), None).width + 16.0;
            add(Node::new(Id::ForgetAll, Role::Button, rect(view.x + wide - 8.0 - w, view.y - scroll + 7.0, w, 28.0), words));
        }
        // The Tab key stops once in the list, and the arrow keys go through it.
        let first = ((scroll - LISTED) / tall).ceil().max(0.0) as usize;
        let stop = match self.focus { Some(Id::Chat(i)) => i, _ => first };
        for (i, chat) in past.iter().enumerate() {
            let row = rect(view.x, view.y - scroll + LISTED + i as f64 * tall, wide, tall);
            let node = Node::new(Id::Chat(i), Role::Button, row, format!("{}, {}", chat.title, chat.about)).off(self.busy);
            add(Node { tab: i == stop, ..node });
            let node = Node::new(Id::Forget(i), Role::Button, rect(row.right() - 42.0, row.y + (tall - 32.0) / 2.0, 34.0, 32.0), format!("Delete {}", chat.title));
            add(Node { tab: false, ..node });
        }
    }

    fn lay_out_menu(&mut self) -> Vec<Node> {
        let menu = self.menu_box();
        let (x, y, wide, line) = (menu.x + 14.0, menu.y + 13.0, menu.w - 28.0, self.fonts.theme.strong.line);
        let row = |y: f64| rect(x + 3.0, y + 3.0, wide - 6.0, 32.0);
        let mut nodes = Vec::new();
        for (i, b) in share(row(y + line + 6.0), MODELS.len(), 3.0).enumerate() {
            nodes.push(Node::new(Id::Model(i), Role::Choice, b, nice(MODELS[i])).on(MODELS[i] == self.model));
        }
        for (i, b) in share(row(y + 2.0 * line + 62.0), EFFORTS.len(), 3.0).enumerate() {
            nodes.push(Node::new(Id::Effort(i), Role::Choice, b, nice(EFFORTS[i])).on(EFFORTS[i] == self.effort));
        }
        let (note, changed) = self.note();
        nodes.push(Node::new(Id::Note, Role::Words, rect(x, y + 2.0 * line + 112.0, wide, 34.0), note));
        if changed && !self.busy {
            let button = self.fonts.text("Ask again", self.fonts.theme.strong, None).width + 26.0;
            nodes.push(Node::new(Id::Again, Role::Button, rect(x + wide - button, y + 2.0 * line + 112.0, button, 34.0), "Ask again"));
        }
        nodes
    }

    fn words_of(&self, turn: usize, piece: usize) -> String {
        let t = &self.turns[turn];
        let p = &self.placed[turn].pieces[piece];
        match (&p.kind, p.row) {
            (What::Words(..), _) => t.rest.clone(),
            (What::Saved(_, words), _) => words.clone(),
            (What::Bubble(..), _) => t.asked.clone().unwrap_or_default(),
            (_, Some(n)) => {
                // The heading, its mark and the words, in that order.
                let before = self.placed[turn].pieces[..piece].iter().filter(|q| q.row == Some(n)).count();
                let row = &t.rows[n].0;
                if let Some(step) = &row.step {
                    let mut said = vec![format!("{}. {}{}", step.number, row.name, if step.state == State::Done { ", done" } else { "" })];
                    said.extend(step_tags(step, self.fonts.theme).map(|(words, _)| words.to_string()));
                    said.extend([step_where(step), row.words.clone()].into_iter().filter(|w| !w.is_empty()));
                    return said.swap_remove(before - 1);
                }
                if let Some(fate) = row.fate {
                    // What to do stands in front of the item's name.
                    return match before {
                        1 => fate.words().to_string(),
                        2 => row.name.clone(),
                        _ => row.words.clone(),
                    };
                }
                match (before, row.kind) {
                    (1, _) => row.name.clone(),
                    (2, Some(kind)) => kind.words().to_string(),
                    _ => row.words.clone(),
                }
            }
            _ => t.item.as_ref().map(|item| if piece == usize::from(turn > 0) { item.name.clone() } else { item.note.clone() }).unwrap_or_default(),
        }
    }

    fn pick_words(&self) -> String {
        format!("{}, {}", nice(&self.model), self.effort)
    }

    fn note(&self) -> (String, bool) {
        let Some((model, effort)) = &self.answered_with else { return ("Used for your next question".into(), false) };
        if (model, effort) != (&self.model, &self.effort) {
            return ("Used from your next question on".into(), true);
        }
        (format!("This {} {}, {effort}", if self.busy { "question uses" } else { "answer used" }, nice(model)), false)
    }

    // ---- what you do ----

    fn open_menu(&mut self, on: bool, now: f64) {
        if on == self.menu_open() {
            return;
        }
        let time = self.time(180.0);
        self.menu.go(if on { 1.0 } else { 0.0 }, now, time, LINEAR);
        if self.open {
            self.fit(now);
        }
    }

    pub fn focus_on(&mut self, id: Id, ringed: bool, now: f64) {
        self.focus = Some(id);
        self.ringed = ringed;
        self.field.since = now;
    }

    fn hit(&self, x: f64, y: f64) -> Option<&Node> {
        let over_menu = self.menu_open() && self.menu_box().has(x, y);
        let in_menu = |id: Id| matches!(id, Id::Model(_) | Id::Effort(_) | Id::Again | Id::Note);
        self.nodes.iter().rev().find(|n| n.area.has(x, y) && in_menu(n.id) == over_menu && n.role != Role::Words && n.id != Id::Title)
    }

    /// What the mouse is over, if it can be pressed.
    fn target(&self, x: f64, y: f64) -> Option<Id> {
        self.hit(x, y).filter(|n| n.pressable()).map(|n| n.id)
    }

    pub fn over_text(&self, x: f64, y: f64) -> bool {
        matches!(self.press, Press::Words | Press::Field) || self.hit(x, y).is_some_and(|n| matches!(n.id, Id::Words(_) | Id::Text))
    }

    fn words_at(&self, x: f64, y: f64, now: f64) -> Option<Place> {
        let y = y - self.view(now).y + self.scroll.at(now);
        let mut nearest: Option<(f64, Place)> = None;
        for (i, placed) in self.placed.iter().enumerate() {
            for piece in &placed.pieces {
                let What::Words(text, _) = &piece.kind else { continue };
                let top = placed.top + piece.y;
                let off = (top - y).max(y - top - text.height).max(0.0);
                if nearest.is_none_or(|(best, _)| off < best) {
                    let at = if y < top { 0 } else if y > top + text.height { text.length } else { text.at(x - X - piece.x, y - top) };
                    nearest = Some((off, Place { turn: i, at }));
                }
            }
        }
        nearest.map(|(_, place)| place)
    }

    fn chosen_in(&self, turn: usize, length: usize) -> (usize, usize) {
        let Some((a, b)) = self.chosen else { return (0, 0) };
        let (a, b) = if (b.turn, b.at) < (a.turn, a.at) { (b, a) } else { (a, b) };
        if turn < a.turn || turn > b.turn {
            return (0, 0);
        }
        (if turn == a.turn { a.at } else { 0 }, if turn == b.turn { b.at } else { length })
    }

    fn chosen_words(&self) -> String {
        let parts = self.turns.iter().enumerate().map(|(i, t)| {
            let units: Vec<u16> = t.rest.encode_utf16().collect();
            let (from, to) = self.chosen_in(i, units.len());
            String::from_utf16_lossy(&units[from.min(units.len())..to.min(units.len())])
        });
        parts.filter(|p| !p.is_empty()).collect::<Vec<_>>().join("\n")
    }

    pub fn input(&mut self, now: f64, input: Input) {
        match input {
            Input::Focus(on) => {
                self.focused = on;
                self.field.since = now;
                if !on {
                    self.press = Press::Nothing;
                }
            }
            Input::Down { x, y, times, shift } => self.down(now, x, y, times, shift),
            Input::Move { x, y } => self.moved(now, x, y),
            Input::Up { x, y } => {
                let press = std::mem::replace(&mut self.press, Press::Nothing);
                if let Press::On(id) = press {
                    if self.target(x, y) == Some(id) {
                        self.activate(id, now);
                    }
                }
                self.moved(now, x, y);
            }
            Input::Cancel => self.press = Press::Nothing,
            Input::Leave => {
                self.glow.point(None, now, self.feel.still);
                self.hint = None;
                if self.over && self.press == Press::Nothing {
                    self.over = false;
                    self.linger(now);
                }
            }
            Input::Wheel { notches } => {
                self.stick = false;
                let to = (self.scroll.target() - notches * 100.0).clamp(0.0, self.most(now));
                let time = self.time(150.0);
                self.scroll.go(to, now, time, OUT);
            }
            Input::Key(key, held) => self.key(now, key, held),
            Input::Typed(words) => {
                if self.focus.is_none() && !words.trim().is_empty() {
                    self.focus_on(Id::Text, false, now); // typing goes to the only place it can
                }
                if self.focus == Some(Id::Text) && !std::mem::take(&mut self.pressed_by_key) {
                    self.field.insert(&words, true);
                    self.field.since = now;
                }
            }
            Input::Pasted(words) => {
                if self.focus == Some(Id::Text) {
                    self.field.insert(&words, false);
                    self.field.since = now;
                }
            }
            Input::Raw(..) => {}
        }
        self.lay_out(now);
    }

    fn down(&mut self, now: f64, x: f64, y: f64, times: u32, shift: bool) {
        if !self.open || !self.panel(now).has(x, y) {
            return;
        }
        let id = self.hit(x, y).map(|n| n.id);
        if !matches!(id, Some(Id::Close | Id::Newer)) {
            if !self.used || !self.focused {
                self.out.push(Do::Engage);
            }
            self.using();
            if id != Some(Id::Pick) && !(self.menu_open() && self.menu_box().has(x, y)) {
                self.open_menu(false, now);
            }
        }
        if !matches!(id, Some(Id::Words(_))) {
            self.chosen = None;
        }
        match id {
            Some(Id::Words(turn)) => {
                self.focus = None;
                let Some(at) = self.words_at(x, y, now) else { return };
                self.press = Press::Words;
                self.chosen = Some(match (times, self.chosen) {
                    (1, Some((from, _))) if shift => (from, at),
                    (1, _) => (at, at),
                    (2, _) => {
                        let units: Vec<u16> = self.turns[turn].rest.encode_utf16().collect();
                        let (from, to) = word_at(&units, at.at);
                        (Place { turn, at: from }, Place { turn, at: to })
                    }
                    _ => (Place { turn, at: 0 }, Place { turn, at: self.turns[turn].rest.encode_utf16().count() }),
                });
            }
            Some(Id::Text) => {
                self.focus_on(Id::Text, false, now);
                let from = self.field_box(now).x + 13.0;
                self.field.press(&mut self.fonts, x - from, times, shift);
                self.press = Press::Field;
            }
            Some(Id::Bar) => {
                self.stick = false;
                if let Some(thumb) = self.thumb(now) {
                    let within = thumb.has(x, y);
                    self.press = Press::Thumb(if within { y - thumb.y } else { thumb.h / 2.0 });
                    if !within {
                        self.moved(now, x, y);
                    }
                }
            }
            Some(id) if self.target(x, y) == Some(id) => {
                self.focus_on(id, false, now);
                self.press = Press::On(id);
            }
            _ => {
                self.focus = None;
                if y < Y + HEAD {
                    self.out.push(Do::Drag(x, y));
                }
            }
        }
    }

    fn moved(&mut self, now: f64, x: f64, y: f64) {
        let inside = self.open && self.panel(now).has(x, y);
        if inside && !self.over {
            self.over = true;
            self.counting = None;
        } else if !inside && self.over && self.press == Press::Nothing {
            self.over = false;
            self.linger(now);
        }
        let hot = if inside { self.target(x, y) } else { None };
        if hot != self.glow.hot() {
            self.hint = hot.filter(|id| self.hint_words(*id).is_some()).map(|_| now + 500.0);
        }
        self.glow.point(hot, now, self.feel.still);
        match self.press {
            Press::Words => {
                if let (Some((from, _)), Some(to)) = (self.chosen, self.words_at(x, y, now)) {
                    self.chosen = Some((from, to));
                    // Dragging past the edge brings more into view.
                    let view = self.view(now);
                    let past = (y - view.bottom()).max(0.0) - (view.y - y).max(0.0);
                    if past != 0.0 && self.long {
                        self.stick = false;
                        self.scroll.jump((self.scroll.at(now) + past.clamp(-12.0, 12.0)).clamp(0.0, self.most(now)));
                    }
                }
            }
            Press::Field => {
                let from = self.field_box(now).x + 13.0;
                self.field.drag(&mut self.fonts, x - from);
                self.field.since = now;
            }
            Press::Thumb(taken) => {
                if let Some(thumb) = self.thumb(now) {
                    let view = self.view(now);
                    let share = (y - taken - view.y) / (view.h - thumb.h).max(1.0);
                    self.scroll.jump(share.clamp(0.0, 1.0) * self.most(now));
                }
            }
            _ => {}
        }
    }

    fn submit(&mut self) {
        if self.can_send() {
            self.out.push(Do::Typed(self.field.words().trim().to_string()));
        }
    }

    pub fn activate(&mut self, id: Id, now: f64) {
        match id {
            Id::Close => self.hide(now),
            Id::Newer => {
                self.out.push(Do::Settings);
                self.hide(now);
            }
            Id::Pick => {
                self.using();
                let on = !self.menu_open();
                self.open_menu(on, now);
            }
            Id::New => {
                self.out.push(Do::NewChat);
                self.unlist();
                self.turns.clear();
                self.writing = false;
                self.first = None;
                self.chosen = None;
                self.answered_with = None;
                self.open_menu(false, now);
                self.set_busy(false, now);
                self.empty = true;
                self.using();
                self.stick = true;
                self.fit(now);
                self.focus_on(Id::Text, false, now);
            }
            Id::Send => {
                self.using();
                self.open_menu(false, now);
                self.submit();
            }
            Id::Text => self.focus_on(Id::Text, false, now),
            Id::Model(i) => {
                self.model = MODELS[i].into();
                self.out.push(Do::Choose("model", MODELS[i].into()));
            }
            Id::Effort(i) => {
                self.effort = EFFORTS[i].into();
                self.out.push(Do::Choose("effort", EFFORTS[i].into()));
            }
            Id::Past => {
                self.using();
                self.open_menu(false, now);
                if self.past.is_some() {
                    self.unlist();
                    self.fit(now);
                } else {
                    self.out.push(Do::Past);
                }
            }
            Id::Chat(i) => {
                if let Some(chat) = self.past.as_ref().and_then(|p| p.get(i)).filter(|_| !self.busy) {
                    self.out.push(Do::OpenPast(chat.id));
                }
            }
            Id::Forget(i) => {
                if let Some(chat) = self.past.as_ref().and_then(|p| p.get(i)) {
                    self.out.push(Do::Forget(Some(chat.id)));
                }
            }
            Id::ForgetAll if self.sure.is_none() => self.sure = Some(now),
            Id::ForgetAll if self.sure.is_some_and(|since| now < since + 500.0) => {} // a double click isn't a yes
            Id::ForgetAll => self.out.push(Do::Forget(None)),
            Id::Fresh => self.out.push(Do::Again),
            Id::Again => {
                self.open_menu(false, now);
                self.out.push(Do::Again);
            }
            _ => {}
        }
        self.lay_out(now);
    }

    fn key(&mut self, now: f64, key: Key, held: Held) {
        self.pressed_by_key = false;
        match (key, self.focus) {
            (Key::Escape, _) => if self.menu_open() {
                self.open_menu(false, now);
            } else if self.past.is_some() {
                self.unlist();
                self.fit(now);
            } else {
                self.hide(now);
            },
            (Key::Up | Key::Down, Some(Id::Chat(i))) => {
                let count = self.past.as_ref().map_or(0, Vec::len);
                let to = if key == Key::Down { (i + 1).min(count.saturating_sub(1)) } else { i.saturating_sub(1) };
                // Brought into view first: only what is in view can have the focus.
                let (tall, room) = (self.chat_row(), self.view(now).h);
                let top = LISTED + to as f64 * tall;
                let at = self.scroll.at(now);
                self.scroll.jump(if to == 0 { 0.0 } else { at.clamp((top + tall - room).max(0.0).min(top), top) });
                self.focus_on(Id::Chat(to), true, now);
            }
            (Key::Delete, Some(Id::Chat(i))) => self.activate(Id::Forget(i), now),
            (Key::Tab, from) => {
                if let Some(next) = tab_from(&self.nodes, from, held.shift) {
                    self.focus_on(next, true, now);
                }
            }
            (Key::Enter, Some(Id::Text)) => {
                self.using();
                self.open_menu(false, now);
                self.submit();
            }
            (Key::Left | Key::Right, Some(id @ (Id::Model(i) | Id::Effort(i)))) => {
                let to = if key == Key::Right { i + 1 } else { i.wrapping_sub(1) };
                let next = if matches!(id, Id::Model(_)) { Id::Model(to) } else { Id::Effort(to) };
                if self.nodes.iter().any(|n| n.id == next) {
                    self.activate(next, now);
                    self.focus_on(next, true, now);
                }
            }
            (Key::Letter('C'), _) if !self.chosen_words().is_empty() => self.out.push(Do::Copy(self.chosen_words())),
            (_, Some(Id::Text)) => {
                self.field.since = now;
                match self.field.key(&mut self.fonts, key, held) {
                    Wish::Copy(words) => self.out.push(Do::Copy(words)),
                    Wish::Paste => self.out.push(Do::Paste),
                    Wish::Nothing => {}
                }
            }
            (Key::Enter | Key::Space, Some(id)) if self.nodes.iter().any(|n| n.id == id && n.pressable()) => {
                self.activate(id, now);
                self.pressed_by_key = key == Key::Space;
            }
            (Key::Letter('A'), None) if self.turns.iter().any(|t| !t.rest.is_empty()) => {
                let last = self.turns.len() - 1;
                self.chosen = Some((Place { turn: 0, at: 0 }, Place { turn: last, at: self.turns[last].rest.encode_utf16().count() }));
            }
            (Key::Up | Key::Down | Key::PageUp | Key::PageDown | Key::Home | Key::End, _) => {
                self.stick = false;
                let (page, most) = (self.view(now).h * 0.875, self.most(now));
                let to = self.scroll.target() + match key { Key::Up => -40.0, Key::Down => 40.0, Key::PageUp => -page, Key::PageDown => page, Key::Home => -1e9, _ => 1e9 };
                let time = self.time(150.0);
                self.scroll.go(to.clamp(0.0, most), now, time, OUT);
            }
            _ => {}
        }
    }

    /// What a button without words is for.
    fn hint_words(&self, id: Id) -> Option<&'static str> {
        match id {
            Id::Newer => Some("A new version is ready"),
            Id::Past => Some("Past chats"),
            Id::New => Some("New chat"),
            _ => None,
        }
    }

    fn paint_hint(&mut self, c: &mut Canvas, now: f64) {
        let Some(id) = self.glow.hot().filter(|_| self.hint.is_some_and(|at| now >= at) && self.press == Press::Nothing) else { return };
        let (Some(words), Some((b, _))) = (self.hint_words(id), self.node(id)) else { return };
        let t = self.fonts.theme;
        let text = self.fonts.text(words, t.small, None);
        let wide = text.width + 18.0;
        let area = rect((b.x + b.w / 2.0 - wide / 2.0).min(X + INNER - 6.0 - wide), b.bottom() + 4.0, wide, 27.0);
        c.fill(area, 7.0, t.bubble);
        c.border(area, 7.0, 1.0, t.edge);
        self.fonts.draw(c, &text, area.x + 9.0, area.y + (27.0 - text.height) / 2.0, t.ink);
    }

    // ---- time ----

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
        let moving = [&self.slide, &self.fade, &self.height, &self.scroll, &self.menu, &self.dimmed].iter().any(|a| a.moving(now))
            || self.glow.moving(now) || self.turns.iter().any(|t| now < t.born + 240.0 || t.rows.iter().any(|(_, born)| now < born + 280.0));
        let rising = !self.feel.still && self.turns.last().is_some_and(|t| now < t.born + 260.0 || t.rows.last().is_some_and(|(_, born)| now < born + 300.0));
        let waiting = self.turns.last().is_some_and(|t| self.writing && (t.shown < t.full.len() || t.done));
        let mut next = Next::Never;
        if self.open || self.faded_at.is_some() {
            if (moving && !self.feel.still) || rising || waiting {
                next = Next::Frame;
            } else if self.busy && !self.feel.still {
                next = Next::At(now + 33.0); // only the dot breathes
            }
            if self.counting.is_some() {
                next = next.sooner(Next::At(now + if self.feel.still { 200.0 } else { 40.0 }));
            }
            if self.focused && self.focus == Some(Id::Text) && self.feel.blink > 0.0 {
                let gone = (now - self.field.since).max(0.0);
                next = next.sooner(Next::At(self.field.since + ((gone / self.feel.blink).floor() + 1.0) * self.feel.blink));
            }
        } else if waiting {
            next = Next::Frame;
        }
        if let Some(at) = self.hint.filter(|at| *at > now) {
            next = next.sooner(Next::At(at));
        }
        for at in [self.faded_at, self.notice, self.counting.map(|since| since + LINGER)].into_iter().flatten() {
            next = next.sooner(Next::At(at));
        }
        self.lay_out(now);
        self.fonts.sweep();
        next
    }

    pub fn paint(&mut self, c: &mut Canvas, now: f64) {
        let (t, slide) = (self.fonts.theme, self.slide.at(now));
        (c.dx, c.dy) = (t.room.side, t.room.top);
        let panel = self.panel(now);
        // The panel itself takes the most work and rarely changes, so it is kept.
        let empty = c.pixels[0];
        let key = [c.width as u64, c.height as u64, c.scale.to_bits(), panel.h.to_bits(), empty as u64, t.key.as_ptr() as u64, t.room.side.to_bits()];
        if self.ground.0 == key && self.ground.1.len() == c.pixels.len() {
            c.pixels.copy_from_slice(&self.ground.1);
        } else {
            (t.frame)(c, panel);
            // Kept once it is the same twice, not while it grows.
            self.ground.1.clear();
            if self.ground.0 == key {
                self.ground.1.extend_from_slice(c.pixels);
            }
            self.ground.0 = key;
        }
        let right = ((slide * c.scale).round() as usize).min(c.width as usize);
        if right > 0 {
            for row in c.pixels.chunks_exact_mut(c.width as usize) {
                row.copy_within(..c.width as usize - right, right);
                row[..right].fill(empty);
            }
        }
        c.dx += slide;
        self.paint_chat(c, now);
        self.paint_head(c, now);
        self.paint_field(c, now);
        if let Some(since) = self.counting {
            let left = 1.0 - ((now - since) / LINGER).clamp(0.0, 1.0);
            let (inset, up) = t.bar;
            let line = rect(X + inset, panel.bottom() - up, (INNER - 2.0 * inset) * left, 2.0);
            if inset > 0.0 { c.fill(line, 1.0, t.go) } else { c.clipped_round(panel.grow(-1.0), 15.0, |c| c.fill(line, 0.0, t.go)) }
        }
        self.paint_menu(c, now);
        self.paint_hint(c, now);
        if self.ringed && self.focused {
            let shown = self.focus.and_then(|id| self.nodes.iter().find(|n| n.id == id && n.role != Role::Field));
            if let Some(n) = shown {
                let inner = panel.grow(-1.0);
                c.clipped(inner, |c| ring(c, n.area, if n.role == Role::Choice { t.on.round(9.0) } else { t.plain.round(9.0) }, 1.0, t.ring));
            }
        }
        (c.dx, c.dy) = (0.0, 0.0);
    }

    fn node(&self, id: Id) -> Option<(Rect, String)> {
        self.nodes.iter().find(|n| n.id == id).map(|n| (n.area, n.name.clone()))
    }

    fn paint_head(&mut self, c: &mut Canvas, now: f64) {
        let (t, middle) = (self.fonts.theme, Y + HEAD / 2.0);
        let (mut size, mut strength) = (1.0, 1.0);
        if self.busy && !self.feel.still {
            let part = (now / 1000.0).rem_euclid(1.0) * 2.0;
            let k = IN_OUT.at(if part < 1.0 { part } else { 2.0 - part });
            size = 1.0 - 0.3 * k;
            strength = 1.0 - 0.65 * k;
        }
        (t.mark)(c, X + 20.0, middle, size, strength);
        if let Some((b, words)) = self.node(Id::Title) {
            let text = self.fonts.short(&words, t.title, b.w);
            self.fonts.draw(c, &text, b.x, middle - text.height / 2.0, t.title_ink);
        }
        if let Some((b, words)) = self.node(Id::Pick) {
            let turned = SETTLE.at(self.menu.at(now));
            let lit = self.glow.at(Id::Pick, now).max(self.menu.at(now).min(1.0));
            let color = t.quiet.mix(t.loud, lit);
            c.fill(b, t.on.round(9.0).min(9.0), t.over.fade(lit));
            let text = self.fonts.text(&words, t.pick(), None);
            self.fonts.draw(c, &text, b.x + 8.0, b.y + (b.h - text.height) / 2.0, color);
            let (cx, cy, angle) = (b.right() - 13.0, b.y + b.h / 2.0, turned * std::f64::consts::PI);
            let turn = |x: f64, y: f64| (cx + x * angle.cos() - y * angle.sin(), cy + x * angle.sin() + y * angle.cos());
            c.lines(&[turn(-4.0, -2.0), turn(0.0, 2.0), turn(4.0, -2.0)], 1.6, color);
        }
        if let Some((b, _)) = self.node(Id::Newer) {
            let lit = self.glow.at(Id::Newer, now);
            c.fill(b, t.on.round(9.0).min(9.0), t.newer[0].mix(t.newer[2], lit));
            let (x, y) = (b.x + 10.0, b.y + 9.0);
            c.strokes(&[&[(x + 6.0, y + 1.0), (x + 6.0, y + 9.0)], &[(x + 2.5, y + 6.0), (x + 6.0, y + 9.5), (x + 9.5, y + 6.0)],
                        &[(x + 1.0, y + 13.0), (x + 11.0, y + 13.0)]], 1.8, t.newer[1].mix(t.newer[3], lit));
        }
        if let Some((b, _)) = self.node(Id::Past) {
            let lit = self.glow.at(Id::Past, now).max(if self.past.is_some() { 1.0 } else { 0.0 });
            c.fill(b, t.on.round(9.0).min(9.0), t.over.fade(lit));
            let (x, y, color) = (b.x + b.w / 2.0, b.y + b.h / 2.0, t.quiet.mix(t.loud, lit));
            c.circle(x, y, 6.5, 1.5, None, color);
            c.lines(&[(x, y - 3.5), (x, y + 0.3), (x + 2.8, y + 1.8)], 1.5, color);
        }
        if let Some((b, _)) = self.node(Id::New) {
            let lit = self.glow.at(Id::New, now);
            c.fill(b, t.on.round(9.0).min(9.0), t.over.fade(lit));
            let (x, y) = (b.x + b.w / 2.0, b.y + b.h / 2.0);
            c.strokes(&[&[(x - 5.5, y), (x + 5.5, y)], &[(x, y - 5.5), (x, y + 5.5)]], 1.6, t.quiet.mix(t.loud, lit));
        }
        if let Some((b, _)) = self.node(Id::Close) {
            let lit = self.glow.at(Id::Close, now);
            c.fill(b, t.on.round(9.0).min(9.0), t.over.fade(lit));
            let (x, y) = (b.x + 11.0, b.y + 10.0);
            c.strokes(&[&[(x + 1.5, y + 1.5), (x + 10.5, y + 10.5)], &[(x + 10.5, y + 1.5), (x + 1.5, y + 10.5)]], 1.6, t.quiet.mix(t.loud, lit));
        }
    }

    fn paint_past(&mut self, c: &mut Canvas, now: f64) {
        let (view, scroll, wide, tall) = (self.view(now), self.scroll.at(now), self.content(), self.chat_row());
        let t = self.fonts.theme;
        let (Some(past), fonts, glow, busy) = (&self.past, &mut self.fonts, &self.glow, self.busy) else { return };
        let top = view.y - scroll;
        c.clipped(view, |c| {
            let text = fonts.text("Past chats", t.strong, None);
            fonts.draw(c, &text, view.x + 16.0, top + (LISTED - text.height) / 2.0, t.name_ink);
            if past.is_empty() {
                let text = fonts.text("Your questions and answers will be here.", t.body, None);
                fonts.draw(c, &text, view.x + 16.0, top + LISTED, t.soft);
                return;
            }
            let text = fonts.text(if self.sure.is_some() { "Really delete all?" } else { "Delete all" }, t.pick(), None);
            let b = rect(view.x + wide - 24.0 - text.width, top + 7.0, text.width + 16.0, 28.0);
            let lit = glow.at(Id::ForgetAll, now);
            c.fill(b, t.on.round(9.0).min(9.0), t.over.fade(lit));
            centered(c, fonts, &text, b, if self.sure.is_some() { t.bad } else { t.quiet.mix(t.loud, lit) });
            for (i, chat) in past.iter().enumerate() {
                let y = top + LISTED + i as f64 * tall;
                if y > view.bottom() || y + tall < view.y {
                    continue;
                }
                let (lit, cross) = (glow.at(Id::Chat(i), now), glow.at(Id::Forget(i), now));
                c.fill(rect(view.x, y, wide, tall), 0.0, t.over.fade(lit));
                rule(c, t, view.x, y, wide);
                let title = fonts.short(&chat.title, t.strong, wide - 66.0);
                fonts.draw(c, &title, view.x + 16.0, y + 8.0, if busy { t.soft } else { t.ink });
                let about = fonts.short(&chat.about, t.small, wide - 66.0);
                fonts.draw(c, &about, view.x + 16.0, y + 8.0 + t.strong.line, t.soft);
                let b = rect(view.x + wide - 42.0, y + (tall - 32.0) / 2.0, 34.0, 32.0);
                c.fill(b, t.on.round(9.0).min(9.0), t.over.fade(cross));
                let (x, y) = (b.x + 17.0, b.y + 16.0);
                c.strokes(&[&[(x - 4.0, y - 4.0), (x + 4.0, y + 4.0)], &[(x + 4.0, y - 4.0), (x - 4.0, y + 4.0)]], 1.5, t.quiet.mix(t.loud, cross));
            }
        });
        if let Some(thumb) = self.thumb(now) {
            c.fill(thumb.grow(-2.0), 2.0, t.edge);
        }
    }

    fn paint_chat(&mut self, c: &mut Canvas, now: f64) {
        if self.past.is_some() {
            return self.paint_past(c, now);
        }
        let fresh = self.glow.at(Id::Fresh, now);
        let (view, scroll, wide) = (self.view(now), self.scroll.at(now), self.content());
        let still = self.feel.still;
        let rise = |born: f64, time: f64| if still { 1.0 } else { SETTLE.at(((now - born) / time).clamp(0.0, 1.0)) };
        let chosen: Vec<(usize, usize)> = (0..self.turns.len()).map(|i| self.chosen_in(i, usize::MAX)).collect();
        let t = self.fonts.theme;
        let (look, fonts, turns, placed) = (t, &mut self.fonts, &self.turns, &self.placed);
        c.clipped(view, |c| {
            for (i, (t, p)) in turns.iter().zip(placed).enumerate() {
                let top = view.y + p.top - scroll;
                if top > view.bottom() || top + p.height < view.y {
                    continue;
                }
                let whole = rise(t.born, 240.0);
                for piece in &p.pieces {
                    let part = piece.row.map_or(1.0, |n| rise(t.rows[n].1, 280.0));
                    let (before_alpha, before_y) = (c.alpha, c.dy);
                    c.alpha *= whole * part;
                    c.dy += 6.0 * (2.0 - whole - part);
                    let (x, y) = (view.x + piece.x, top + piece.y);
                    match &piece.kind {
                        What::Line => rule(c, look, x, y, wide),
                        What::Bubble(text, w) => {
                            c.fill(rect(x, y, *w, text.height + 16.0), look.field.round(13.0).max(6.0).min(13.0), look.bubble);
                            fonts.draw(c, text, x + 13.0, y + 8.0, look.ink);
                        }
                        What::Text(text, color) => fonts.draw(c, text, x, y, *color),
                        What::Number(number, state, next) => {
                            let (r, mx, my) = (MARK / 2.0, x + MARK / 2.0, y + MARK / 2.0);
                            if let Some(next) = next {
                                c.fill(rect(mx - 1.0, y + MARK + 4.0, 2.0, next - MARK - 8.0), 1.0, if *state == State::Done { look.go.fade(0.5) } else { look.edge.fade(0.6) });
                            }
                            match state {
                                State::Done => {
                                    c.dot(mx, my, r, look.go.fade(0.22));
                                    c.lines(&[(mx - 4.5, my + 0.5), (mx - 1.5, my + 3.5), (mx + 4.5, my - 3.5)], 1.8, look.up);
                                }
                                State::Now => match &look.main.fill {
                                    Some(paint) => c.paint(rect(x, y, MARK, MARK), r, paint, None),
                                    None => c.dot(mx, my, r, look.go),
                                },
                                State::Later => c.border(rect(x, y, MARK, MARK), r, 1.5, look.edge),
                            }
                            if *state != State::Done {
                                centered(c, fonts, number, rect(x, y, MARK, MARK), if *state == State::Now { look.on_main } else { look.ink });
                            }
                        }
                        What::Tag(text, color) => {
                            c.fill(rect(x, y, text.width + 14.0, text.height), text.height / 2.0, color.fade(0.16));
                            fonts.draw(c, text, x + 7.0, y, *color);
                        }
                        What::Saved(text, _) => fonts.draw(c, text, x, y, look.soft),
                        What::Fresh(text) => {
                            c.fill(rect(x - 6.0, y - 3.0, text.width + 12.0, text.height + 6.0), look.on.round(9.0).min(9.0), look.over.fade(fresh));
                            fonts.draw(c, text, x, y, look.up);
                        }
                        What::Mark(text, color, drawing) => {
                            c.draw_line(drawing, place(x, y + text.height / 2.0 - 6.0, 1.0), 1.9, *color);
                            fonts.draw(c, text, x + BESIDE, y, *color);
                        }
                        What::Words(text, color) => {
                            for b in text.boxes(chosen[i].0, chosen[i].1.min(text.length)) {
                                c.fill(rect(x + b.x, y + b.y, b.w, b.h), 0.0, look.chosen[0]);
                            }
                            fonts.draw(c, text, x, y, *color);
                        }
                    }
                    (c.alpha, c.dy) = (before_alpha, before_y);
                }
            }
        });
        if let Some(thumb) = self.thumb(now) {
            c.fill(thumb.grow(-2.0), 2.0, t.edge);
        }
    }

    fn paint_field(&mut self, c: &mut Canvas, now: f64) {
        let b = self.field_box(now);
        let focused = self.focused && self.focus == Some(Id::Text);
        let t = self.fonts.theme;
        t.field.draw(c, b, 10.0, 0.0);
        let hint = if self.empty { "Ask a question" } else { "Ask a follow-up" };
        let inner = rect(b.x + 13.0, b.y + 1.0, b.w - 26.0, b.h - 2.0);
        self.caret = self.field.paint(c, &mut self.fonts, inner, hint, focused, now, self.feel.blink);
        if focused {
            ring(c, b, t.field.round(10.0), 1.0, t.ring);
        }
        let (alpha, send) = (c.alpha, rect(b.right() + 8.0, b.y, 62.0, 38.0));
        c.alpha *= self.dimmed.at(now);
        t.main.draw(c, send, 10.0, self.glow.at(Id::Send, now));
        let text = self.fonts.text("Send", t.strong, None);
        centered(c, &mut self.fonts, &text, send, t.on_main);
        c.alpha = alpha;
    }

    fn paint_menu(&mut self, c: &mut Canvas, now: f64) {
        let at = self.menu.at(now);
        if at <= 0.0 {
            return;
        }
        let (alpha, dy) = (c.alpha, c.dy);
        c.alpha *= OUT.at((at / 0.78).min(1.0));
        c.dy -= 6.0 * (1.0 - SETTLE.at(at));
        let inner = self.panel(now).grow(-1.0);
        let (t, b) = (self.fonts.theme, self.menu_box());
        let (x, y) = (b.x + 14.0, b.y + 13.0);
        let nodes = &self.menu_nodes;
        let (note, _) = self.note();
        let (fonts, glow) = (&mut self.fonts, &self.glow);
        c.clipped(inner, |c| {
            c.shadow(b, t.menu.round(13.0), 8.0, 20.0, rgb(0).fade(0.45));
            t.menu.draw(c, b, 13.0, 0.0);
            let line = t.strong.line;
            for (words, at) in [("Model", y), ("Thinking effort", y + line + 56.0)] {
                let text = fonts.text(words, t.strong, None);
                fonts.draw(c, &text, x, at, t.name_ink);
                t.trough.draw(c, rect(x, at + line + 6.0, b.w - 28.0, 38.0), 10.0, 0.0);
            }
            let options: Vec<Node> = nodes.iter().filter(|n| n.role == Role::Choice).cloned().collect();
            let over = if let Some(Paint::Flat(plain)) = t.menu.fill.filter(|_| !t.choice.bold) { plain } else { t.over };
            choices(c, fonts, &options, glow, now, 9.0, over);
            let text = fonts.text(&note, t.small, None);
            fonts.draw(c, &text, x, y + 2.0 * line + 112.0 + (34.0 - text.height) / 2.0, t.soft);
            if let Some(again) = nodes.iter().find(|n| n.id == Id::Again) {
                t.main.draw(c, again.area, 9.0, glow.at(Id::Again, now));
                let text = fonts.text("Ask again", t.strong, None);
                centered(c, fonts, &text, again.area, t.on_main);
            }
        });
        (c.alpha, c.dy) = (alpha, dy);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A popup with a clock that only moves when told to.
    struct Test {
        p: Popup,
        now: f64,
    }

    const NONE: Held = Held { ctrl: false, shift: false, alt: false };
    const CTRL: Held = Held { ctrl: true, shift: false, alt: false };
    const SHIFT: Held = Held { ctrl: false, shift: true, alt: false };
    const A: &str = "VERDICT | Ret | UPGRADE | You gain 9 Strength, 1% crit and 1% hit over Flame Wrath. You lose its fire proc.\nVERDICT | Prot | SKIP | It's two-handed, so you'd have to give up your shield.\n\nKeep Flame Wrath for big pulls.";

    impl Test {
        fn new() -> Test {
            let mut t = Test { p: Popup::new(Fonts::new(1.0).unwrap(), Feel { still: false, blink: 530.0 }), now: 5000.0 };
            t.say(Say::Room(560.0));
            t
        }
        fn wait(&mut self, time: f64) {
            let end = self.now + time;
            while self.now < end {
                self.now += FRAME;
                self.p.tick(self.now);
            }
        }
        fn say(&mut self, say: Say) {
            self.p.say(self.now, &say);
        }
        fn show(&mut self, summoned: bool) {
            self.say(Say::Show { summoned, empty: self.p.turns.is_empty() });
            if summoned {
                self.send(Input::Focus(true));
            }
        }
        fn ask(&mut self, text: &str, item: Option<(&str, &str)>, fresh: bool) {
            let item = item.map(|(name, note)| Item { name: name.into(), note: note.into(), quest: false });
            self.say(Say::Question { text: text.into(), item, fresh, again: false, model: "sonnet".into(), effort: "medium".into() });
        }
        fn answer(&mut self, text: &str) {
            self.say(Say::Answer { text: text.into(), failed: false, saved: None });
        }
        fn send(&mut self, input: Input) {
            self.p.input(self.now, input);
        }
        fn at(&self, id: Id) -> (f64, f64) {
            let b = self.p.nodes.iter().find(|n| n.id == id).unwrap_or_else(|| panic!("{id:?} isn't there")).area;
            (b.x + b.w / 2.0, b.y + b.h / 2.0)
        }
        fn there(&self, id: Id) -> bool {
            self.p.nodes.iter().any(|n| n.id == id)
        }
        fn press(&mut self, x: f64, y: f64, times: u32) {
            self.send(Input::Move { x, y });
            self.send(Input::Down { x, y, times, shift: false });
            self.send(Input::Up { x, y });
        }
        fn click(&mut self, id: Id) {
            let (x, y) = self.at(id);
            self.press(x, y, 1);
        }
        fn key(&mut self, key: Key, held: Held) {
            self.send(Input::Key(key, held));
        }
        fn out(&mut self) -> Vec<Do> {
            std::mem::take(&mut self.p.out)
        }
        fn height(&self) -> f64 {
            self.p.height.at(self.now)
        }
        /// Everything that can be read in the chat right now.
        fn seen(&self) -> String {
            self.p.nodes.iter().filter(|n| matches!(n.id, Id::Said(..) | Id::Words(_))).map(|n| n.name.as_str()).collect::<Vec<_>>().join("\n")
        }
        fn note(&self) -> String {
            self.p.nodes.iter().find(|n| n.id == Id::Note).map(|n| n.name.clone()).unwrap_or_default()
        }
    }

    #[test]
    fn every_theme_works_the_same() {
        for theme in &theme::THEMES {
            let mut t = Test::new();
            t.say(Say::Status(Box::new(crate::ui::Status { theme: theme.key, model: "sonnet".into(), effort: "medium".into(), ..Default::default() })));
            t.show(true);
            t.ask("[x] upgrade", Some(("Tooth of Eranikus", "37.1 DPS")), true);
            t.answer(A);
            t.wait(1500.0);
            assert!(t.seen().contains("Upgrade") && t.seen().contains("Skip") && t.seen().contains("Keep Flame Wrath"), "{theme:?}: {}", t.seen());
            t.click(Id::Pick);
            t.wait(400.0);
            t.click(Id::Model(2));
            assert!(t.out().contains(&Do::Choose("model", "opus".into())), "{theme:?}");
            t.wait(400.0);
            let menu = t.p.menu_box();
            for n in &t.p.nodes {
                let home = if matches!(n.id, Id::Model(_) | Id::Effort(_) | Id::Again) { menu } else { t.p.panel(t.now) };
                assert!(n.area.x >= home.x && n.area.right() <= home.right() && n.area.y >= home.y && n.area.bottom() <= home.bottom(), "{theme:?}: {:?} sticks out", n.id);
            }
            // The words in the menu's rows fit their buttons.
            for (id, words) in [(Id::Effort(1), "Medium"), (Id::Model(1), "Sonnet")] {
                let wide = t.p.fonts.text(words, Style { bold: true, ..theme.choice }, None).width;
                assert!(wide < t.p.node(id).unwrap().0.w, "{theme:?}: {words} is too wide");
            }
            let (w, h) = t.p.size(t.now);
            let (w, h) = ((w * 1.25) as i32, (h * 1.25) as i32);
            let (mut pixels, mut shadows) = (vec![0u32; (w * h) as usize], Vec::new());
            t.p.rescale(1.25, t.now);
            t.p.paint(&mut Canvas::new(&mut pixels, w, h, 1.25, &mut shadows), t.now);
            assert!(pixels.iter().any(|p| p >> 24 == 255), "{theme:?} isn't painted");
        }
    }

    #[test]
    fn a_question_from_the_game_from_start_to_finish() {
        let mut t = Test::new();
        t.show(false);
        t.ask("[Flameslash Crescent] Is this an upgrade for any of my equipment sets?", Some(("Flameslash Crescent", "50.6 DPS")), true);
        t.wait(400.0);
        assert_eq!((t.p.title.as_str(), t.p.opacity(t.now), t.p.slide.at(t.now)), ("Thinking", 1.0, 0.0));
        let short = t.height();
        assert!(!t.seen().contains("upgrade")); // the heading says enough
        t.say(Say::Partial("Let me look that up".into()));
        t.wait(300.0);
        t.say(Say::Searching);
        assert_eq!(t.p.title, "Searching");
        for end in (0..A.len()).step_by(23) {
            t.say(Say::Partial(A[..end + 23.min(A.len() - end)].into()));
            t.wait(60.0);
            assert!(!t.seen().contains("VERDICT") && !t.seen().contains(" | "), "{}", t.seen());
            assert!(end < 60 || !t.seen().contains("Let me"), "{}", t.seen());
        }
        assert_eq!(t.p.title, "Answering");
        t.ask("[x] upgrade", Some(("B", "")), true);
        t.answer(A); // all at once
        for _ in 0..40 {
            t.wait(FRAME);
            assert!(!t.seen().contains("VERDICT") && !t.seen().contains(" | "), "{}", t.seen());
        }
        t.wait(700.0);
        assert!(t.p.title == NAME && t.p.counting.is_some() && t.height() > short + 80.0);
        assert!(t.seen().contains("\u{2191} Upgrade") && t.seen().contains("\u{2715} Skip") && t.seen().contains("Keep Flame Wrath"));
        assert_eq!(t.p.size(t.now), (WIDTH, t.height())); // nothing invisible around it
        // Nobody touches it, so it goes away by itself.
        t.wait(19000.0);
        assert!(t.p.is_open());
        t.wait(1500.0);
        assert!(!t.p.is_open());
        assert_eq!(t.out(), [Do::Closing, Do::Faded]);
        assert_eq!(t.p.tick(t.now), Next::Never); // and then nothing happens anymore
    }

    #[test]
    fn stays_while_it_is_used() {
        let mut t = Test::new();
        t.show(false);
        t.ask("x upgrade", Some(("A", "b")), true);
        t.answer("Yes.");
        t.wait(700.0);
        let (x, y) = t.at(Id::Title);
        t.send(Input::Move { x, y }); // pointing at it stops the clock
        assert!(t.p.counting.is_none());
        t.send(Input::Leave);
        assert!(t.p.counting.is_some());
        t.click(Id::Words(0)); // and using it keeps it
        assert_eq!(t.out(), [Do::Engage]);
        t.send(Input::Focus(true));
        t.send(Input::Leave);
        t.wait(25000.0);
        assert!(t.p.is_open() && t.p.counting.is_none());
    }

    #[test]
    fn typing_and_following_up() {
        let mut t = Test::new();
        t.show(true);
        t.send(Input::Typed("Is it worth 40g?".into()));
        t.key(Key::Enter, NONE);
        assert_eq!(t.out(), [Do::Typed("Is it worth 40g?".into())]);
        t.say(Say::Sent);
        assert!(t.p.field.is_empty());
        t.ask("Is it worth 40g?", None, false);
        t.send(Input::Typed("And".into()));
        t.key(Key::Enter, NONE); // one at a time
        assert_eq!((t.out(), t.p.field.words()), (vec![], "And".into()));
        let long = "Yes. ".to_string() + &"This is a longer answer that keeps going for a while. ".repeat(22);
        t.say(Say::Partial(long[..300].into()));
        t.wait(300.0);
        t.answer(&long);
        t.wait(1600.0);
        assert!(t.height() == 560.0 && t.p.long);
        assert_eq!(t.p.scroll.at(t.now), 0.0); // a long first answer is read from its top
        t.ask("So?", None, false);
        t.wait(50.0);
        assert!((t.p.scroll.at(t.now) - t.p.most(t.now)).abs() < 1.0, "a follow-up is in view");
        t.answer("Yes.");
        t.wait(300.0);
        t.key(Key::Letter('A'), CTRL);
        t.key(Key::Back, NONE);
        t.click(Id::Send);
        assert_eq!(t.out(), []); // nothing to send
        let send = |t: &Test| (!t.p.nodes.iter().find(|n| n.id == Id::Send).unwrap().off, t.p.dimmed.target());
        assert_eq!(send(&t), (false, 0.5));
        t.send(Input::Typed("  ".into()));
        assert_eq!(send(&t), (false, 0.5)); // spaces are nothing
        t.send(Input::Typed("why?".into()));
        assert_eq!(send(&t), (true, 1.0));
        t.click(Id::Send);
        assert_eq!(t.out(), [Do::Typed("why?".into())]);
        t.say(Say::Sent);
        assert_eq!(send(&t), (false, 0.5));
    }

    #[test]
    fn a_new_item_starts_its_own_view() {
        let mut t = Test::new();
        t.show(true);
        t.ask("[x] Is this an upgrade?", Some(("Freezing Band", "needs level 47")), true);
        t.answer(A);
        t.wait(1100.0);
        t.ask("[x] Is this an upgrade?", Some(("Tooth of Eranikus", "37.1 DPS")), true);
        t.answer("KEEP | Prot | Already in this set.");
        t.wait(900.0);
        assert!(!t.seen().contains("Freezing Band") && t.seen().contains("Tooth of Eranikus") && t.seen().contains("\u{2713} In use"));
        assert!(t.height() < 300.0 && !t.p.long);
        t.ask("Why?", None, false);
        t.answer("Because.");
        t.wait(700.0);
        assert!(t.seen().contains("Tooth of Eranikus") && t.seen().contains("Because."));
        t.send(Input::Wheel { notches: 5.0 }); // older ones are a scroll away
        t.wait(200.0);
        assert!(t.seen().contains("Freezing Band"), "{}", t.seen());
    }

    #[test]
    fn one_question_right_after_another() {
        let mut t = Test::new();
        t.show(false);
        t.ask("one", None, true);
        t.answer("First answer in full.");
        t.ask("two", None, false);
        t.wait(60.0);
        assert!(t.seen().contains("First answer in full.") && t.p.title == "Thinking");
        t.answer("Second.");
        t.wait(400.0);
        assert!(t.seen().contains("Second.") && t.p.title == NAME);
    }

    #[test]
    fn choosing_a_model_and_asking_again() {
        let mut t = Test::new();
        t.show(true);
        t.wait(400.0);
        let small = t.height();
        let (x, _) = t.at(Id::Pick);
        assert!((x - WIDTH / 2.0).abs() < 1.0);
        t.click(Id::Pick);
        t.wait(400.0);
        assert!(t.height() > small + 80.0 && t.note() == "Used for your next question" && !t.there(Id::Again));
        t.key(Key::Escape, NONE);
        t.wait(400.0);
        assert!(t.height() == small && t.p.is_open());
        t.ask("[x] Is this an upgrade?", Some(("A", "b")), true);
        t.click(Id::Pick);
        assert_eq!(t.note(), "This question uses Sonnet, medium");
        t.answer(A);
        t.wait(1200.0);
        assert_eq!(t.note(), "This answer used Sonnet, medium");
        t.say(Say::Newer(Some("9.9.9".into())));
        t.out();
        t.click(Id::Model(2));
        t.click(Id::Effort(2));
        assert_eq!(t.out(), [Do::Choose("model", "opus".into()), Do::Choose("effort", "high".into())]);
        assert!(t.there(Id::Again) && t.note() == "Used from your next question on");
        let area = |id| t.p.nodes.iter().find(|n| n.id == id).unwrap().area;
        assert!(area(Id::Newer).x >= area(Id::Pick).right() && area(Id::Pick).x >= X + 33.0 + 76.0);
        t.click(Id::Again);
        assert!(t.out() == [Do::Again] && !t.p.menu_open());
        let turns = t.p.turns.len();
        t.say(Say::Question { text: "[x] Is this an upgrade?".into(), item: Some(Item { name: "A".into(), ..Default::default() }), fresh: true, again: true,
                              model: "opus".into(), effort: "high".into() });
        assert_eq!(t.p.turns.len(), turns); // the new answer takes the old one's place
        t.answer("KEEP | Ret | Same.");
        t.wait(900.0);
        t.say(Say::Status(Box::new(crate::ui::Status { model: "haiku".into(), effort: "low".into(), ..Default::default() })));
        assert_eq!(t.p.pick_words(), "Haiku, low"); // changed in the settings window
        t.click(Id::Pick);
        t.wait(400.0);
        t.click(Id::Send); // anywhere else closes the menu
        assert!(!t.p.menu_open());
    }

    #[test]
    fn everything_works_from_the_keyboard() {
        let mut t = Test::new();
        t.show(true);
        assert_eq!(t.p.focus(), Some(Id::Text));
        let mut order = Vec::new();
        for _ in 0..5 {
            t.key(Key::Tab, NONE);
            order.push(t.p.focus().unwrap());
        }
        assert_eq!(order, [Id::Pick, Id::Past, Id::New, Id::Close, Id::Text]); // Send joins them once there is something to send
        t.key(Key::Tab, SHIFT);
        t.key(Key::Tab, SHIFT);
        t.key(Key::Tab, SHIFT);
        t.key(Key::Tab, SHIFT);
        assert_eq!(t.p.focus(), Some(Id::Pick));
        t.key(Key::Space, NONE);
        t.send(Input::Typed(" ".into()));
        assert!(t.p.menu_open() && t.p.field.is_empty());
        t.key(Key::Tab, SHIFT);
        assert_eq!(t.p.focus(), Some(Id::Effort(1)));
        t.out();
        t.key(Key::Right, NONE);
        assert_eq!((t.out(), t.p.focus()), (vec![Do::Choose("effort", "high".into())], Some(Id::Effort(2))));
        t.key(Key::Escape, NONE);
        t.key(Key::Escape, NONE);
        assert!(!t.p.is_open());
    }

    #[test]
    fn a_new_chat_and_small_things() {
        let mut t = Test::new();
        t.show(true);
        t.ask("one", None, false);
        t.answer("Answer.");
        t.wait(600.0);
        t.say(Say::Notice("I'll answer that one next".into()));
        assert!(!t.there(Id::Pick) && t.p.title == "I'll answer that one next");
        t.wait(5100.0);
        assert!(t.there(Id::Pick) && t.p.title == NAME);
        t.out();
        t.click(Id::New);
        t.wait(400.0);
        assert!(t.out() == [Do::NewChat] && t.height() == 110.0 && t.p.empty && t.p.focus() == Some(Id::Text));
        t.answer("Too late."); // of a chat that is gone
        assert!(t.seen().is_empty());
        t.press(X + 60.0, Y + 20.0, 1); // on the title
        assert_eq!(t.out(), [Do::Drag(X + 60.0, Y + 20.0)]);
        t.click(Id::Close);
        assert_eq!(t.out(), [Do::Closing]);
        t.show(false); // shown again before it has faded
        t.wait(400.0);
        assert!(t.p.opacity(t.now) == 1.0 && t.out().is_empty());
    }

    #[test]
    fn a_quest_chain_is_a_numbered_list() {
        const CHAIN: &str = "STEP | The First and the Last | DONE 54 | Stormwind | Turn it in to Mathias Shaw.\nSTEP | Honor the Dead | NOW 55 GROUP | Stormwind | Talk to Shaw again.\nSTEP | Flint Shadowmore | TODO 56 | | Go to Flint.\n\nFrom Classic sources.";
        let mut t = Test::new();
        t.show(true);
        t.ask("what's the whole chain?", None, false);
        for end in 1..CHAIN.len() {
            t.say(Say::Partial(CHAIN[..end].into()));
            t.wait(FRAME);
            assert!(!t.seen().contains("STEP") && !t.seen().contains('|'), "{}", t.seen());
        }
        t.answer(CHAIN);
        t.wait(900.0);
        assert_eq!(t.seen(), "what's the whole chain?\n1. The First and the Last, done\nLevel 54 \u{B7} Stormwind\nTurn it in to Mathias Shaw.\n\
            2. Honor the Dead\nYou're here\nGroup\nLevel 55 \u{B7} Stormwind\nTalk to Shaw again.\n3. Flint Shadowmore\nLevel 56\nGo to Flint.\nFrom Classic sources.");
        let rails: Vec<bool> = t.p.placed[0].pieces.iter().filter_map(|p| if let What::Number(_, _, next) = &p.kind { Some(next.is_some()) } else { None }).collect();
        assert_eq!(rails, [true, true, false]);
        // A long one starts at its first quest.
        t.ask("and the other one?", None, false);
        t.answer(&CHAIN.replace("\n\n", "\n").replace("From Classic sources.", CHAIN).repeat(3));
        t.wait(3000.0);
        assert!(t.p.scroll.at(t.now) < t.p.most(t.now) && t.p.scroll.at(t.now) == t.p.placed[1].top.round() + 1.0);
    }

    #[test]
    fn items_from_the_bags_get_labels() {
        const BAGS: &str = "BAG | Close Helm | KEEP | More Strength than your Ret helm.\nBAG | Odd Trinket | SELL | Its healing doesn't help you.\nBAG | Rough Sack | AUCTION | Others buy them.\nBAG | Old Letter | DESTROY | Nothing needs it.";
        for theme in &theme::THEMES {
            let mut t = Test::new();
            t.say(Say::Status(Box::new(crate::ui::Status { theme: theme.key, model: "sonnet".into(), effort: "medium".into(), ..Default::default() })));
            t.show(true);
            t.ask("What should I do with these 4 items from my bags?", None, true);
            for end in 1..BAGS.len() {
                t.say(Say::Partial(BAGS[..end].into()));
                t.wait(FRAME);
                assert!(!t.seen().contains("BAG") && !t.seen().contains('|'), "{}", t.seen());
            }
            t.answer(BAGS);
            t.wait(1500.0);
            assert_eq!(t.seen(), "What should I do with these 4 items from my bags?\nKeep\nClose Helm\nMore Strength than your Ret helm.\n\
                Sell\nOdd Trinket\nIts healing doesn't help you.\nAuction\nRough Sack\nOthers buy them.\nDestroy\nOld Letter\nNothing needs it.");
            // The labels end before the names start.
            for piece in &t.p.placed[0].pieces {
                if let What::Tag(text, _) = &piece.kind {
                    assert!(piece.x + text.width + 14.0 < 88.0, "{theme:?}: a label is {} wide", text.width);
                }
            }
        }
    }

    #[test]
    fn answers_can_be_copied() {
        let mut t = Test::new();
        t.show(true);
        t.ask("one", None, false);
        t.answer("Keep it for later.");
        t.ask("two", None, false);
        t.answer("Sell it now.");
        t.wait(900.0);
        let area = |t: &Test, i| t.p.nodes.iter().find(|n| n.id == Id::Words(i)).unwrap().area;
        let b = area(&t, 1);
        t.press(b.x + 8.0, b.y + 8.0, 2);
        t.out();
        t.key(Key::Letter('C'), CTRL);
        assert_eq!(t.out(), [Do::Copy("Sell".into())]);
        t.key(Key::Letter('A'), CTRL);
        t.key(Key::Letter('C'), CTRL);
        assert_eq!(t.out(), [Do::Copy("Keep it for later.\nSell it now.".into())]);
        t.send(Input::Down { x: b.x, y: b.y + 8.0, times: 1, shift: false });
        t.send(Input::Move { x: b.right(), y: b.y + 8.0 });
        t.send(Input::Up { x: b.right(), y: b.y + 8.0 });
        t.out();
        t.key(Key::Letter('C'), CTRL);
        assert_eq!(t.out(), [Do::Copy("Sell it now.".into())]);
        t.click(Id::Text);
        assert!(t.p.chosen.is_none());
    }

    #[test]
    fn the_scrollbar_can_be_dragged() {
        let mut t = Test::new();
        t.show(true);
        t.ask("one", None, false);
        t.answer(&"A line of words.\n".repeat(80));
        t.wait(2500.0);
        assert!(t.there(Id::Bar));
        let thumb = t.p.thumb(t.now).unwrap();
        let (x, y) = (thumb.x + 4.0, thumb.y + 5.0);
        t.send(Input::Down { x, y, times: 1, shift: false });
        t.send(Input::Move { x, y: y + 100.0 });
        let there = t.p.scroll.at(t.now);
        assert!(there > 100.0, "{there}");
        t.send(Input::Move { x, y: y + 5000.0 });
        assert_eq!(t.p.scroll.at(t.now), t.p.most(t.now));
        t.send(Input::Up { x, y });
        t.send(Input::Wheel { notches: 100.0 });
        t.wait(300.0);
        assert_eq!(t.p.scroll.at(t.now), 0.0);
    }

    #[test]
    fn without_animations_everything_is_there_at_once() {
        let mut t = Test::new();
        t.p.feel(Feel { still: true, blink: 0.0 });
        t.show(true);
        assert_eq!((t.p.opacity(t.now), t.p.slide.at(t.now)), (1.0, 0.0));
        t.ask("one", None, false);
        t.answer("Answer.");
        t.wait(40.0);
        assert!(t.seen().contains("Answer.") && !t.p.busy);
        assert_eq!(t.p.tick(t.now), Next::Never);
    }

    #[test]
    fn fits_another_screen() {
        let mut t = Test::new();
        t.show(true);
        t.ask("one", None, false);
        t.answer("Answer.");
        t.wait(600.0);
        let size = |t: &Test| t.p.placed[0].pieces.iter().find_map(|p| if let What::Words(text, _) = &p.kind { Some(text.glyph_size()) } else { None }).unwrap();
        let before = (size(&t), t.height());
        t.p.rescale(2.0, t.now);
        t.wait(400.0);
        assert!((size(&t) - 2.0 * before.0).abs() < 0.1 && (t.height() - before.1).abs() <= 1.0);
    }

    #[test]
    fn past_chats_can_be_opened_and_deleted() {
        for theme in &theme::THEMES {
            let mut t = Test::new();
            t.say(Say::Status(Box::new(crate::ui::Status { theme: theme.key, model: "sonnet".into(), effort: "medium".into(), ..Default::default() })));
            t.show(true);
            t.ask("one", None, false);
            t.answer("First answer.");
            t.wait(900.0);
            let small = t.height();
            t.click(Id::Past);
            assert_eq!(t.out(), [Do::Past]);
            let chats = |n: u64| (0..n).map(|i| Brief { id: 100 + i, title: format!("Chat {i} with a very long name that can't be shown in full in one line"), about: "just now".into() }).collect::<Vec<_>>();
            t.say(Say::Past(chats(30)));
            t.wait(500.0);
            assert!(t.height() == 560.0 && t.p.thumb(t.now).is_some() && t.seen().is_empty(), "{theme:?}");
            t.click(Id::Chat(1));
            assert_eq!(t.out(), [Do::OpenPast(101)]);
            t.click(Id::Forget(1));
            assert_eq!(t.out(), [Do::Forget(Some(101))]);
            t.click(Id::ForgetAll); // asks once more
            t.click(Id::ForgetAll);
            assert_eq!(t.out(), []);
            t.wait(600.0);
            t.click(Id::ForgetAll);
            assert_eq!(t.out(), [Do::Forget(None)]);
            t.p.focus_on(Id::Chat(0), true, t.now);
            for _ in 0..40 {
                t.key(Key::Down, NONE);
            }
            assert_eq!(t.p.focus(), Some(Id::Chat(29)));
            t.key(Key::Delete, NONE);
            t.key(Key::Enter, NONE);
            assert_eq!(t.out(), [Do::Forget(Some(129)), Do::OpenPast(129)]);
            let (w, h) = t.p.size(t.now);
            let (mut pixels, mut shadows) = (vec![0u32; (w * h) as usize], Vec::new());
            t.p.paint(&mut Canvas::new(&mut pixels, w as i32, h as i32, 1.0, &mut shadows), t.now);
            t.say(Say::Past(Vec::new()));
            assert!(!t.there(Id::ForgetAll) && t.p.nodes.iter().any(|n| n.name == "No past chats yet"));
            t.key(Key::Escape, NONE); // back to the chat
            t.wait(500.0);
            assert!(t.p.is_open() && t.seen().contains("First answer.") && t.height() == small);

            t.say(Say::Past(chats(2)));
            let turn = |shown: &str, item: Option<(String, String, bool)>, answer: &str| PastTurn { shown: shown.into(), item, answer: answer.into(), model: "opus".into(), effort: "low".into(), ..Default::default() };
            t.say(Say::Open(vec![turn("[A] Is this an upgrade?", Some(("A".into(), "b".into(), false)), A), turn("Why?", None, "Because.")]));
            t.wait(500.0);
            let seen = t.seen();
            assert!(!seen.contains("First answer.") && seen.contains("Upgrade") && seen.contains("Why?") && seen.ends_with("Because."), "{seen}");
            assert_eq!((t.note(), t.p.focus()), (String::new(), Some(Id::Text)));
            t.ask("And?", None, false); // goes on from there
            t.answer("So.");
            t.wait(500.0);
            assert_eq!(t.p.turns.len(), 3);
            t.say(Say::Past(chats(2)));
            t.ask("[x] upgrade", Some(("B", "")), true); // a question from the game comes first
            assert!(t.p.past.is_none() && !t.there(Id::Chat(0)));
        }
    }

    #[test]
    fn a_saved_answer_says_so() {
        let mut t = Test::new();
        t.show(true);
        t.ask("[x] upgrade", Some(("A", "b")), true);
        t.say(Say::Answer { text: A.into(), failed: false, saved: Some("2 hours ago".into()) });
        assert!(!t.there(Id::Fresh));
        t.wait(1500.0);
        assert!(t.p.nodes.iter().any(|n| n.name == "Saved answer, 2 hours ago"));
        t.click(Id::Fresh);
        assert_eq!(t.out(), [Do::Again]);
        t.ask("[x] upgrade", Some(("B", "c")), true);
        t.answer("KEEP | Ret | Same.");
        t.wait(900.0);
        assert!(!t.there(Id::Fresh));
    }

    #[test]
    fn buttons_without_words_say_what_they_do() {
        let mut t = Test::new();
        t.show(true);
        t.say(Say::Newer(Some("9.9.9".into())));
        let (x, y) = t.at(Id::Newer);
        t.send(Input::Move { x, y });
        assert_eq!(t.p.hint, Some(t.now + 500.0));
        assert!(matches!(t.p.tick(t.now + 300.0), Next::At(_)));
        let (x, y) = t.at(Id::Close);
        t.send(Input::Move { x, y });
        assert_eq!(t.p.hint, None);
    }
}
