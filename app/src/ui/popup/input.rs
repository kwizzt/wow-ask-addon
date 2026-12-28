//! What you can do in the popup with the mouse and the keyboard.
use super::turn::What;
use super::*;
use crate::ui::field::{word_at, Wish};

impl Popup {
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
                self.choose_words(turn, self.words_at(x, y, now), times, shift);
            }
            Some(Id::Text) => {
                self.focus_on(Id::Text, false, now);
                let from = self.field_text(now).x;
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

    /// A press on an answer: once for a place, twice for a word, three times for all of it.
    fn choose_words(&mut self, turn: usize, at: Option<Place>, times: u32, shift: bool) {
        let Some(at) = at else { return };
        self.press = Press::Words;
        let units: Vec<u16> = self.turns[turn].rest.encode_utf16().collect();
        self.chosen = Some(match (times, self.chosen) {
            (1, Some((from, _))) if shift => (from, at),
            (1, _) => (at, at),
            (2, _) => {
                let (from, to) = word_at(&units, at.at);
                (Place { turn, at: from }, Place { turn, at: to })
            }
            _ => (Place { turn, at: 0 }, Place { turn, at: units.len() }),
        });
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
            self.hint = hot.filter(|id| Self::hint_words(*id).is_some()).map(|_| now + 500.0);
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
                let from = self.field_text(now).x;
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

    fn key(&mut self, now: f64, key: Key, held: Held) {
        self.pressed_by_key = false;
        match (key, self.focus) {
            (Key::Escape, _) if self.menu_open() => self.open_menu(false, now),
            (Key::Escape, _) if self.past.is_some() => {
                self.unlist();
                self.fit(now);
            }
            (Key::Escape, _) => self.hide(now),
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
            Id::New => self.new_chat(now),
            Id::Send => {
                self.using();
                self.open_menu(false, now);
                self.submit();
            }
            Id::Text => self.focus_on(Id::Text, false, now),
            Id::Model(i) => {
                self.model = MODELS[i].into();
                self.out.push(Do::Choose(Choice::Model(MODELS[i])));
            }
            Id::Effort(i) => {
                self.effort = EFFORTS[i].into();
                self.out.push(Do::Choose(Choice::Effort(EFFORTS[i])));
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

    fn new_chat(&mut self, now: f64) {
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

    fn submit(&mut self) {
        if self.can_send() {
            self.out.push(Do::Typed(self.field.words().trim().to_string()));
        }
    }

    pub(super) fn open_menu(&mut self, on: bool, now: f64) {
        if on == self.menu_open() {
            return;
        }
        let time = self.time(180.0);
        self.menu.go(if on { 1.0 } else { 0.0 }, now, time, LINEAR);
        if self.open {
            self.fit(now);
        }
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

    /// What a button without words is for.
    pub(super) fn hint_words(id: Id) -> Option<&'static str> {
        match id {
            Id::Newer => Some("A new version is ready"),
            Id::Past => Some("Past chats"),
            Id::New => Some("New chat"),
            _ => None,
        }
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

    pub(super) fn chosen_in(&self, turn: usize, length: usize) -> (usize, usize) {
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
}
