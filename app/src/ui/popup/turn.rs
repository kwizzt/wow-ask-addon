//! One question and its answer in the chat: what was asked, what has been written so far, and where each piece of it goes.
use crate::protocol::Item;
use crate::ui::answer::{self, Fate, Kind, Row, State, Step};
use crate::ui::draw::Color;
use crate::ui::text::{Fonts, Style, Text};
use crate::ui::theme::Theme;
use std::rc::Rc;

pub const MARK: f64 = 24.0; // the round number of a quest in a chain
pub const TAG: f64 = 14.0; // how much wider than its words a tag is
pub const SIDE: f64 = 16.0; // left free at both sides of the chat

pub struct Turn {
    pub number: usize,
    pub item: Option<Item>,
    pub asked: Option<String>,
    pub full: Vec<char>,
    pub shown: usize, // how much of it has flowed out
    pub done: bool,
    pub failed: bool,
    pub rows: Vec<(Row, f64)>, // and when each appeared
    pub rest: String,
    pub saved: Option<String>, // how long ago, for an answer that was given before
    pub born: f64,
}

/// One piece of text or a line in the chat, placed from the top of its turn.
pub struct Piece {
    pub x: f64,
    pub y: f64,
    pub kind: What,
    pub said: String, // what it is for a screen reader
    pub row: Option<usize>,
}

pub enum What {
    Line,
    Bubble(Rc<Text>, f64),
    Text(Rc<Text>, Color),
    Mark(Rc<Text>, Color, &'static str), // with a drawing in front
    Words(Rc<Text>, Color),
    /// The number of a quest in a chain, and how far it is to the next one.
    Number(Rc<Text>, State, Option<f64>),
    Tag(Rc<Text>, Color),
    Saved(Rc<Text>),
    Fresh(Rc<Text>),
}

impl Turn {
    pub fn new(number: usize, asked: &str, item: Option<Item>, born: f64) -> Turn {
        Turn {
            number, asked: bubble(asked, item.as_ref()), item, full: Vec::new(), shown: 0, done: false, failed: false, rows: Vec::new(), rest: String::new(),
            saved: None, born,
        }
    }

    /// Whether the whole answer is there and has flowed out.
    pub fn finished(&self) -> bool {
        self.done && self.shown >= self.full.len()
    }

    /// What Claude has written up to now. It may also have started over.
    pub fn write(&mut self, words: &str, done: bool, failed: bool) {
        let full: Vec<char> = words.chars().collect();
        if self.full.len() < self.shown || full.len() < self.shown || full[..self.shown] != self.full[..self.shown] {
            self.shown = 0;
        }
        (self.full, self.done, self.failed) = (full, done, failed);
    }

    /// Works out what to show from the part of the answer that has flowed out so far.
    pub fn read(&mut self, now: f64) {
        let words: String = self.full[..self.shown.min(self.full.len())].iter().collect();
        let whole = self.finished();
        let (rows, rest) = answer::read(&words, whole);
        if whole {
            self.rows.truncate(rows.len());
        }
        for (i, row) in rows.into_iter().enumerate() {
            match self.rows.get_mut(i) {
                Some(old) => old.0 = row,
                None => self.rows.push((row, now)),
            }
        }
        self.rest = rest;
    }

    /// Puts everything in its place, for a chat this wide. Gives the pieces and how tall they are together.
    pub fn place(&self, fonts: &mut Fonts, width: f64, first: bool, last: bool) -> (Vec<Piece>, f64) {
        let look = fonts.theme;
        let line = look.rule.0 + if look.rule.2.is_some() { 1.0 } else { 0.0 };
        let mut p = Placer { fonts, look, width, line, y: 0.0, row: None, all: Vec::new() };
        if !first {
            p.line();
            p.y += 10.0;
        } else if look.marks {
            p.y += 8.0; // under the line below the title
        }
        if let Some(item) = &self.item {
            p.heading(item);
        }
        if let Some(asked) = &self.asked {
            p.asked(asked);
        }
        for (n, (row, _)) in self.rows.iter().enumerate() {
            p.row = Some(n);
            match (&row.step, row.fate) {
                (Some(step), _) => p.quest(row, step, self.rows.get(n + 1).is_some_and(|(next, _)| next.step.is_some())),
                (_, Some(fate)) => p.bag_item(row, fate),
                _ => p.part(row),
            }
        }
        p.row = None;
        if !self.rest.is_empty() {
            p.rest(&self.rest, self.failed, !self.rows.is_empty());
        }
        if let Some(ago) = self.saved.as_ref().filter(|_| self.finished()) {
            p.saved(ago, self.rest.is_empty(), last);
        }
        (p.all, p.y + 4.0)
    }
}

/// What was asked, unless the heading above the answer says enough.
fn bubble(asked: &str, item: Option<&Item>) -> Option<String> {
    match item {
        Some(item) if answer::usual(asked, item.quest) => None,
        Some(_) => Some(answer::without_link(asked).to_string()),
        None => Some(asked.to_string()),
    }
}

fn tag_style(look: &Theme) -> Style {
    Style { size: 11.5, bold: true, line: 18.0, ..look.small }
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

/// Places one piece after another, from the top down.
struct Placer<'a> {
    fonts: &'a mut Fonts,
    look: &'static Theme,
    width: f64,
    line: f64, // how tall a line between two parts is
    y: f64,
    row: Option<usize>,
    all: Vec<Piece>,
}

impl Placer<'_> {
    fn put(&mut self, x: f64, y: f64, kind: What, said: impl Into<String>) {
        self.all.push(Piece { x, y, kind, said: said.into(), row: self.row });
    }

    fn line(&mut self) {
        self.put(0.0, self.y, What::Line, "");
        self.y += self.line;
    }

    /// Words that can take several lines. What comes next goes under them.
    fn words(&mut self, x: f64, words: &str, style: Style, wide: f64, color: Color, said: impl Into<String>) {
        let text = self.fonts.text(words, style, Some(wide));
        let y = self.y;
        self.y += text.height;
        self.put(x, y, What::Text(text, color), said);
    }

    /// The item or quest it is about.
    fn heading(&mut self, item: &Item) {
        let (look, wide) = (self.look, self.width - 2.0 * SIDE);
        self.words(SIDE, &item.name, look.item, wide, if item.quest { look.quest_ink } else { look.item_ink }, &item.name);
        if !item.note.is_empty() {
            self.words(SIDE, &item.note, Style { line: look.body.line, ..look.small }, wide, look.soft, &item.note);
        }
        self.y += 10.0;
    }

    fn asked(&mut self, asked: &str) {
        let words = self.fonts.text(asked, self.look.body, Some(264.0));
        let wide = if words.height > self.look.body.line * 1.5 { 290.0 } else { words.width + 26.0 };
        let y = self.y;
        self.y += words.height + 26.0;
        self.put(self.width - SIDE - wide, y, What::Bubble(words, wide), asked);
    }

    /// A quest of a chain: its number, its name with tags at the right, where to go and what to do.
    fn quest(&mut self, row: &Row, step: &Step, more: bool) {
        let (look, x, wide, top) = (self.look, 52.0, self.width - 68.0, self.y);
        let done = step.state == State::Done;
        let number = self.fonts.text(&step.number.to_string(), Style { bold: true, ..look.small }, None);
        let mark = self.all.len();
        self.put(SIDE, top, What::Number(number, step.state, None), "");

        let now = (step.state == State::Now).then_some(("You're here", look.up));
        let mut tags = Vec::new();
        let mut end = self.width - SIDE;
        for (words, color) in now.into_iter().chain(step.needs.map(|needs| (needs, look.bad))) {
            let tag = self.fonts.text(words, tag_style(look), None);
            end -= tag.width + TAG;
            tags.push((end, What::Tag(tag, color), words));
            end -= 6.0;
        }
        self.y += ((MARK - look.strong.line) / 2.0).max(0.0);
        let said = format!("{}. {}{}", step.number, row.name, if done { ", done" } else { "" });
        self.words(x, &row.name, look.strong, end - x, if done { look.soft } else { look.quest_ink }, said);
        for (x, tag, words) in tags {
            self.put(x, top + 2.0, tag, words);
        }

        let level = step.level.map(|level| format!("Level {level}"));
        let place = level.into_iter().chain((!step.place.is_empty()).then(|| step.place.clone())).collect::<Vec<_>>().join(" \u{B7} ");
        if !place.is_empty() {
            self.words(x, &place, look.small, wide, look.soft, &place);
        }
        if !row.words.is_empty() {
            self.y += 1.0;
            self.words(x, &row.words, look.body, wide, if done { look.soft } else { look.ink }, &row.words);
        }
        self.y = self.y.max(top + MARK) + 14.0;
        if let (true, What::Number(_, _, next)) = (more, &mut self.all[mark].kind) {
            *next = Some(self.y - top);
        }
    }

    /// An item from the bags, with what to do as a tag at its left.
    fn bag_item(&mut self, row: &Row, fate: Fate) {
        let (look, x, wide) = (self.look, 90.0, self.width - 106.0);
        self.line();
        self.y += 8.0;
        let tag = self.fonts.text(fate.words(), tag_style(look), None);
        self.put(SIDE, self.y + 1.0, What::Tag(tag, fate_color(fate, look)), fate.words());
        self.words(x, &row.name, look.strong, wide, look.name_ink, &row.name);
        if !row.words.is_empty() {
            self.words(x, &row.words, look.small, wide, look.soft, &row.words);
        }
        self.y += 8.0;
    }

    /// A set with its verdict, or one part of an answer: a heading at the left and words beside it.
    fn part(&mut self, row: &Row) {
        let look = self.look;
        let side = if row.kind.is_some() { 100.0 } else { 84.0 };
        self.line();
        self.y += 10.0;
        let top = self.y;
        self.words(SIDE, &row.name, look.strong, side - 8.0, look.name_ink, &row.name);
        if let Some(kind) = row.kind {
            self.verdict(kind, side - 8.0);
        }
        let words = self.fonts.text(&row.words, look.body, Some(self.width - 2.0 * SIDE - side));
        let tall = if row.words.is_empty() { 0.0 } else { words.height };
        self.put(SIDE + side, top, What::Text(words, look.ink), &row.words);
        self.y = self.y.max(top + tall) + 10.0;
    }

    fn verdict(&mut self, kind: Kind, wide: f64) {
        let look = self.look;
        // Themes with marks of their own draw them. Otherwise they are letters.
        let words = if look.marks { kind.words().split_once(' ').map_or("", |(_, words)| words) } else { kind.words() };
        let size = Style { bold: true, ..if look.marks { look.button() } else { look.small } };
        let text = self.fonts.text(words, Style { line: size.line.max(look.small.line), ..size }, Some(wide));
        let color = match kind {
            Kind::Upgrade | Kind::Keep => look.up,
            Kind::Skip => look.bad,
            Kind::Sidegrade => look.soft,
        };
        let y = self.y;
        self.y += text.height;
        self.put(SIDE, y, if look.marks { What::Mark(text, color, kind.drawing()) } else { What::Text(text, color) }, kind.words());
    }

    /// Everything that isn't in a row. It can be chosen and copied.
    fn rest(&mut self, rest: &str, failed: bool, after_rows: bool) {
        if after_rows {
            self.line();
            self.y += 9.0;
        } else {
            self.y += 2.0;
        }
        let words = self.fonts.text(rest, self.look.body, Some(self.width - 2.0 * SIDE));
        let y = self.y;
        self.y += words.height + 8.0;
        self.put(SIDE, y, What::Words(words, if failed { self.look.bad } else { self.look.ink }), rest);
    }

    /// That the answer was given before, and a button for a new one.
    fn saved(&mut self, ago: &str, apart: bool, last: bool) {
        if apart {
            self.line();
            self.y += 8.0;
        }
        let words = format!("Saved answer, {ago}");
        let text = self.fonts.text(&words, self.look.small, None);
        let (y, wide) = (self.y, text.width);
        self.y += text.height + 6.0;
        self.put(SIDE, y, What::Saved(text), words);
        if last {
            let again = self.fonts.text("Ask again", Style { bold: true, ..self.look.small }, None);
            self.put(SIDE + wide + 14.0, y, What::Fresh(again), "Ask again");
        }
    }
}
