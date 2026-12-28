//! What you can do in the settings with the mouse and the keyboard.
use super::*;

impl Settings {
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
                if self.node(Id::Bar).is_some_and(|n| n.area.has(x, y)) {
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
                if let Some(press) = self.press.take().filter(|press| self.target(x, y) == Some(*press)) {
                    self.activate(press, now);
                }
            }
            Input::Cancel => (self.grip, self.press) = (None, None),
            Input::Leave => self.glow.point(None, now, self.feel.still),
            Input::Wheel { notches } => {
                let over_notes = self.notes_most > 0.0
                    && self.node(Id::Notes).is_some_and(|n| self.mouse.is_some_and(|(x, y)| n.area.has(x, y)));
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

    fn target(&self, x: f64, y: f64) -> Option<Id> {
        let on_bar = self.node(Id::Bar).is_some_and(|n| n.area.has(x, y));
        self.nodes.iter().find(|n| !on_bar && n.pressable() && n.area.has(x, y)).map(|n| n.id)
    }

    fn scroll_to(&mut self, to: f64, now: f64) {
        let time = self.time(150.0);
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
            self.out.push(Do::Choose(Choice::Keys(keys.unwrap_or(self.now.keys))));
        }
    }

    pub fn activate(&mut self, id: Id, now: f64) {
        if self.capturing && id != Id::Keys {
            self.stop_capturing(None);
        }
        match id {
            Id::ClaudeGo => {
                let (busy, step) = match self.claude {
                    Claude::Missing => (Claude::Installing, ClaudeStep::Install),
                    Claude::SignedOut => (Claude::SigningIn, ClaudeStep::SignIn),
                    _ => (Claude::Testing, ClaudeStep::Test),
                };
                self.claude(now, busy, "");
                self.out.push(Do::Claude(step));
            }
            Id::AddonGo => self.out.push(Do::ChooseWow),
            Id::Site => self.out.push(Do::OpenSite),
            Id::PlaceOpen => self.out.push(Do::OpenPlace),
            Id::PlaceMove => {
                self.moving = Told::default();
                self.out.push(Do::Relocate);
            }
            Id::Model(i) => self.out.push(Do::Choose(Choice::Model(MODELS[i]))),
            Id::Effort(i) => self.out.push(Do::Choose(Choice::Effort(EFFORTS[i]))),
            Id::Theme(i) => self.out.push(Do::Choose(Choice::Theme(THEMES[i].key))),
            Id::Keys if !self.capturing => {
                self.capturing = true;
                self.keys_problem.clear();
                self.out.push(Do::Choose(Choice::NoKeys)); // off meanwhile, so the old ones can be pressed too
            }
            Id::Spot => self.out.push(Do::Choose(Choice::UsualSpot)),
            Id::Try => self.out.push(Do::TryPopup),
            Id::Paused => self.out.push(Do::Choose(Choice::Paused(!self.now.paused))),
            Id::Startup => self.out.push(Do::Choose(Choice::Startup(!self.now.startup))),
            Id::Install => {
                self.install = Some(Told::downloading());
                self.out.push(Do::InstallUpdate);
            }
            Id::Channel(i) if (i == 1) != self.now.beta => {
                self.check = Told::good("Checking...");
                self.install = None;
                self.out.push(Do::Choose(Choice::Beta(i == 1)));
            }
            Id::Versions => {
                self.more = false;
                self.picked = self.picked.take().filter(|(_, told)| !told.bad); // an old problem is gone, a download goes on
                if matches!(self.versions, Versions::Closed | Versions::Failed) {
                    self.versions = Versions::Loading;
                    self.out.push(Do::Versions);
                } else {
                    self.versions = Versions::Closed;
                }
            }
            Id::Latest => {
                if let Some(update) = &self.now.update {
                    self.picked = Some((update.version.clone(), Told::downloading()));
                    self.out.push(Do::InstallUpdate);
                }
            }
            Id::MoreReleases => self.more = true,
            Id::Release(i) => {
                if let Some(version) = self.listed().get(i).map(|u| u.version.clone()) {
                    self.picked = Some((version.clone(), Told::downloading()));
                    self.out.push(Do::InstallVersion(version));
                }
            }
            Id::Check => {
                self.check = Told::good("Checking...");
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
                if self.node(next).is_some() {
                    self.activate(next, now);
                    (self.focus, self.ringed) = (Some(next), true);
                }
            }
            (Key::Enter, Some(Id::Paused | Id::Startup)) => {} // only Space turns a switch
            (Key::Enter | Key::Space, Some(id)) if self.node(id).is_some_and(Node::pressable) => self.activate(id, now),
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
        let Some(area) = self.node(id).map(|n| n.area) else { return };
        if area.y < 8.0 {
            self.scroll_to(self.scroll.at(now) + area.y - 40.0, now);
        } else if area.bottom() > self.size.1 - 8.0 {
            self.scroll_to(self.scroll.at(now) + area.bottom() - self.size.1 + 40.0, now);
        }
    }
}
