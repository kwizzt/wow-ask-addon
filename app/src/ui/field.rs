//! One line of text you can type in.
use super::draw::{rect, Canvas, Color, Rect};
use super::text::{Fonts, Text, BODY, CHOSEN};
use super::view::{Held, Key, INK};
use std::rc::Rc;

#[derive(Default)]
pub struct Field {
    text: Vec<u16>,
    caret: usize,
    anchor: usize,
    scroll: f64,
    before: Vec<(Vec<u16>, usize)>,
    after: Vec<(Vec<u16>, usize)>,
    typing: bool, // so a run of letters is undone together
    pub since: f64, // when the caret last moved, which starts its blinking anew
}

const MOST: usize = 4000; // letters, which is far more than a question needs

/// What a key asks of the window.
#[derive(PartialEq, Debug)]
pub enum Wish {
    Nothing,
    Copy(String),
    Paste,
}

fn letter(c: u16) -> u8 {
    match char::from_u32(c as u32) {
        Some(c) if c.is_whitespace() => 0,
        Some(c) if c.is_alphanumeric() || c == '_' || c == '\'' => 1,
        None => 1, // half of a rarer letter
        _ => 2,
    }
}

/// The word around a place in the text.
pub fn word_at(text: &[u16], at: usize) -> (usize, usize) {
    let kind = text.get(at).or(text.last()).map_or(0, |c| letter(*c));
    let (mut from, mut to) = (at.min(text.len()), at.min(text.len()));
    while from > 0 && letter(text[from - 1]) == kind { from -= 1 }
    while to < text.len() && letter(text[to]) == kind { to += 1 }
    (from, to)
}

impl Field {
    pub fn words(&self) -> String {
        String::from_utf16_lossy(&self.text)
    }

    #[cfg(test)]
    pub fn is_empty(&self) -> bool {
        self.text.is_empty()
    }

    pub fn clear(&mut self) {
        *self = Field { since: self.since, ..Default::default() };
    }

    fn chosen(&self) -> (usize, usize) {
        (self.caret.min(self.anchor), self.caret.max(self.anchor))
    }

    fn remember(&mut self, typing: bool) {
        if !(typing && self.typing) {
            self.before.push((self.text.clone(), self.caret));
            if self.before.len() > 100 {
                self.before.remove(0);
            }
        }
        self.typing = typing;
        self.after.clear();
    }

    /// Puts text at the caret, in place of what is chosen.
    pub fn insert(&mut self, words: &str, typing: bool) {
        let clean: String = words.replace("\r\n", " ").chars().map(|c| if c == '\n' || c == '\r' || c == '\t' { ' ' } else { c })
            .filter(|c| !c.is_control()).take(MOST.saturating_sub(self.text.len())).collect();
        if clean.is_empty() {
            return;
        }
        let (from, to) = self.chosen();
        self.remember(typing && from == to);
        self.text.splice(from..to, clean.encode_utf16());
        self.caret = from + clean.encode_utf16().count();
        self.anchor = self.caret;
    }

    fn delete(&mut self, from: usize, to: usize) {
        if from < to {
            self.remember(false);
            self.text.drain(from..to);
            self.caret = from;
            self.anchor = from;
        }
    }

    /// The start of the word before a place, or of the one after it.
    fn word(&self, mut at: usize, back: bool) -> usize {
        let t = &self.text;
        if back {
            while at > 0 && letter(t[at - 1]) == 0 { at -= 1 }
            let kind = if at > 0 { letter(t[at - 1]) } else { 0 };
            while at > 0 && letter(t[at - 1]) == kind && kind != 0 { at -= 1 }
        } else {
            let kind = t.get(at).map_or(0, |c| letter(*c));
            while at < t.len() && letter(t[at]) == kind && kind != 0 { at += 1 }
            while at < t.len() && letter(t[at]) == 0 { at += 1 }
        }
        at
    }

    fn laid_out(&self, fonts: &mut Fonts) -> Rc<Text> {
        fonts.text(&self.words(), BODY, None)
    }

    fn step(&self, fonts: &mut Fonts, from: usize, back: bool) -> usize {
        let stops = self.laid_out(fonts).stops();
        let next = if back { stops.iter().rev().find(|s| **s < from) } else { stops.iter().find(|s| **s > from) };
        next.copied().unwrap_or(if back { 0 } else { self.text.len() })
    }

    pub fn key(&mut self, fonts: &mut Fonts, key: Key, held: Held) -> Wish {
        let (from, to) = self.chosen();
        let move_to = |f: &mut Field, at: usize| {
            f.caret = at;
            if !held.shift {
                f.anchor = at;
            }
            f.typing = false;
        };
        match key {
            Key::Left | Key::Right if from != to && !held.shift && !held.ctrl => move_to(self, if key == Key::Left { from } else { to }),
            Key::Left | Key::Right => {
                let back = key == Key::Left;
                let at = if held.ctrl { self.word(self.caret, back) } else { self.step(fonts, self.caret, back) };
                move_to(self, at);
            }
            Key::Home | Key::Up => move_to(self, 0),
            Key::End | Key::Down => move_to(self, self.text.len()),
            Key::Back | Key::Delete if from != to => {
                self.delete(from, to);
            }
            Key::Back => {
                // One character at a time, so an accent can be taken off its letter.
                let one = self.caret.saturating_sub(if self.caret > 1 && (0xDC00..0xE000).contains(&self.text[self.caret - 1]) { 2 } else { 1 });
                let joined = self.step(fonts, self.caret, true);
                let start = if held.ctrl { self.word(self.caret, true) } else if self.caret - joined > 2 { joined } else { one };
                self.delete(start, self.caret);
            }
            Key::Delete => {
                let end = if held.ctrl { self.word(self.caret, false) } else { self.step(fonts, self.caret, false) };
                self.delete(self.caret, end);
            }
            Key::Letter('A') => {
                self.anchor = 0;
                self.caret = self.text.len();
            }
            Key::Letter('C') | Key::Letter('X') if from != to => {
                let words = String::from_utf16_lossy(&self.text[from..to]);
                if key == Key::Letter('X') {
                    self.delete(from, to);
                }
                return Wish::Copy(words);
            }
            Key::Letter('V') => return Wish::Paste,
            Key::Letter('Z') | Key::Letter('Y') => {
                let again = key == Key::Letter('Y') || held.shift;
                let (take, give) = if again { (&mut self.after, &mut self.before) } else { (&mut self.before, &mut self.after) };
                if let Some((text, caret)) = take.pop() {
                    give.push((std::mem::replace(&mut self.text, text), self.caret));
                    (self.caret, self.anchor) = (caret, caret);
                }
                self.typing = false;
            }
            _ => {}
        }
        Wish::Nothing
    }

    /// A press at a distance from the field's left edge: once for the caret, twice for a word, three times for all.
    pub fn press(&mut self, fonts: &mut Fonts, x: f64, times: u32, shift: bool) {
        let at = self.laid_out(fonts).at(x + self.scroll, 0.0);
        self.typing = false;
        match times {
            1 => {
                self.caret = at;
                if !shift {
                    self.anchor = at;
                }
            }
            2 => {
                let (from, to) = word_at(&self.text, at);
                (self.anchor, self.caret) = (from, to);
            }
            _ => (self.anchor, self.caret) = (0, self.text.len()),
        }
    }

    pub fn drag(&mut self, fonts: &mut Fonts, x: f64) {
        self.caret = self.laid_out(fonts).at(x + self.scroll, 0.0);
    }

    /// Paints the text and gives back where the caret is.
    #[allow(clippy::too_many_arguments)]
    pub fn paint(&mut self, c: &mut Canvas, fonts: &mut Fonts, b: Rect, hint: &str, hint_color: Color, focused: bool, now: f64, blink: f64) -> Rect {
        let text = self.laid_out(fonts);
        let x = text.caret(self.caret);
        // Keeps the caret in view, and no empty space at the end.
        self.scroll = self.scroll.min(x).max(x - b.w).min((text.width - b.w).max(0.0)).max(0.0);
        let top = b.y + (b.h - text.height) / 2.0 + 0.65; // where browsers put it
        let caret = rect(b.x + x - self.scroll, top + 1.0, 1.0, text.height - 2.0);
        c.clipped(rect(b.x - 0.5, b.y, b.w + 1.5, b.h), |c| {
            if self.text.is_empty() {
                let hint = fonts.text(hint, BODY, None);
                fonts.draw(c, &hint, b.x, top, hint_color);
            }
            let (from, to) = self.chosen();
            for w in text.boxes(from, to) {
                c.fill(rect(b.x + w.x - self.scroll, top, w.w, text.height), 0.0, if focused { CHOSEN } else { super::view::EDGE });
            }
            fonts.draw(c, &text, b.x - self.scroll, top, INK);
            if focused && from == to && (blink <= 0.0 || ((now - self.since) / blink) as i64 % 2 == 0) {
                c.fill(caret, 0.0, INK);
            }
        });
        caret
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NONE: Held = Held { ctrl: false, shift: false, alt: false };
    const CTRL: Held = Held { ctrl: true, shift: false, alt: false };
    const SHIFT: Held = Held { ctrl: false, shift: true, alt: false };

    #[test]
    fn types_like_any_other_field() {
        let mut fonts = Fonts::new(1.0).unwrap();
        let (f, fonts) = (&mut Field::default(), &mut fonts);
        for letter in "Is it worth 40g?".chars() {
            f.insert(&letter.to_string(), true);
        }
        f.key(fonts, Key::Left, CTRL);
        f.key(fonts, Key::Left, CTRL);
        f.insert("really ", false);
        assert_eq!(f.words(), "Is it worth really 40g?");
        f.key(fonts, Key::Back, CTRL);
        assert_eq!(f.words(), "Is it worth 40g?");
        f.key(fonts, Key::Letter('Z'), CTRL);
        f.key(fonts, Key::Letter('Z'), CTRL);
        assert_eq!(f.words(), "Is it worth 40g?");
        f.key(fonts, Key::Letter('Z'), CTRL);
        assert_eq!(f.words(), "");
        f.key(fonts, Key::Letter('Y'), CTRL);
        assert_eq!(f.words(), "Is it worth 40g?");
        f.key(fonts, Key::Home, NONE);
        f.key(fonts, Key::Right, SHIFT);
        f.key(fonts, Key::Right, SHIFT);
        assert_eq!(f.key(fonts, Key::Letter('X'), CTRL), Wish::Copy("Is".into()));
        f.key(fonts, Key::Delete, NONE);
        assert_eq!(f.words(), "it worth 40g?");
        assert_eq!(f.key(fonts, Key::Letter('V'), CTRL), Wish::Paste);
        f.key(fonts, Key::Letter('A'), CTRL);
        f.insert("two\r\nlines\u{7}", false);
        assert_eq!(f.words(), "two lines");
    }

    #[test]
    fn keeps_joined_letters_whole() {
        let mut fonts = Fonts::new(1.0).unwrap();
        let (f, fonts) = (&mut Field::default(), &mut fonts);
        f.insert("a\u{1F600}b", false);
        f.key(fonts, Key::Left, NONE);
        f.key(fonts, Key::Left, NONE);
        f.insert("x", false);
        assert_eq!(f.words(), "ax\u{1F600}b");
        f.key(fonts, Key::Delete, NONE);
        assert_eq!(f.words(), "axb");
        f.insert("\u{1F600}", false);
        f.key(fonts, Key::Back, NONE);
        assert_eq!(f.words(), "axb");
    }

    #[test]
    fn the_mouse_chooses() {
        let mut fonts = Fonts::new(1.0).unwrap();
        let (f, fonts) = (&mut Field::default(), &mut fonts);
        f.insert("one two three", false);
        let width = |fonts: &mut Fonts, s: &str| fonts.text(s, BODY, None).width;
        let x = width(fonts, "one tw");
        f.press(fonts, x, 2, false);
        assert_eq!(f.key(fonts, Key::Letter('C'), CTRL), Wish::Copy("two".into()));
        let x = width(fonts, "one");
        f.press(fonts, 0.0, 1, false);
        f.drag(fonts, x);
        assert_eq!(f.key(fonts, Key::Letter('C'), CTRL), Wish::Copy("one".into()));
        f.press(fonts, 0.0, 3, false);
        assert_eq!(f.key(fonts, Key::Letter('C'), CTRL), Wish::Copy("one two three".into()));
    }
}
