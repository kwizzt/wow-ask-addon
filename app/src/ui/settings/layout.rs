//! The settings' page, from the top down: cards with lines, and the words on them.
use super::*;
use crate::past;

const CHANNELS: [&str; 2] = ["stable", "beta"];
const FEW: usize = 5; // versions listed before you ask for more
const NOTES: f64 = 130.0; // the most room for an update's notes, which scroll beyond that
const GAP: f64 = 12.0; // between cards, and between buttons
const ABOUT: &str = "You can close this window. Sagestone stays by the clock. Unofficial: not made or approved by Anthropic or Blizzard.";

/// A button at the right of a line.
struct Action<'a> {
    id: Id,
    words: &'a str,
    look: Look,
    off: bool,
}

fn plain(id: Id, words: &str) -> Action<'_> {
    Action { id, words, look: Look::Plain, off: false }
}

fn main(id: Id, words: &str) -> Action<'_> {
    Action { look: Look::Main, ..plain(id, words) }
}

/// How the line about Claude Code looks: its mark, its words, and its button.
fn claude_looks(state: Claude) -> (Mark, &'static str, Option<Action<'static>>) {
    match state {
        Claude::Checking => (Mark::Busy, "Checking...", None),
        Claude::Missing => (Mark::Bad, "Claude Code isn't installed. It's made by Anthropic and takes a few minutes.", Some(main(Id::ClaudeGo, "Install"))),
        Claude::Installing => (Mark::Busy, "Installing Claude Code. This can take a few minutes.", None),
        Claude::SignedOut => (Mark::Bad, "Sign in with the account that has your Claude plan.", Some(main(Id::ClaudeGo, "Sign in"))),
        Claude::SigningIn => (Mark::Busy, "Finish signing in with your browser.", None),
        Claude::Ready => (Mark::Good, "Signed in, using your plan", Some(plain(Id::ClaudeGo, "Test"))),
        Claude::Testing => (Mark::Busy, "Asking Claude...", None),
        Claude::Works => (Mark::Good, "Works. Claude answered.", Some(plain(Id::ClaudeGo, "Test"))),
    }
}

impl Settings {
    pub(super) fn lay_out(&mut self, now: f64) {
        self.items.clear();
        self.nodes.clear();
        let wide = (self.size.0.min(560.0) - 36.0).max(100.0);
        self.next = rect(((self.size.0 - wide) / 2.0).max(18.0), 18.0, wide, 0.0);
        self.title();
        if let Some(update) = self.now.update.clone() {
            self.card(true, |s| s.news(&update));
        }
        self.card(false, |s| {
            s.claude_line();
            s.addon_line();
        });
        self.card(false, |s| {
            s.switch("Start with Windows", "Waits by the clock until you ask something", Id::Startup, s.now.startup);
            s.switch("Pause", "Stops reading what you copy", Id::Paused, s.now.paused);
        });
        self.card(false, Self::samples);
        self.card(false, |s| {
            let (model, effort) = (s.now.model.clone(), s.now.effort.clone());
            s.choice("Model", Id::Model, &MODELS, &model, None);
            s.choice("Thinking effort", Id::Effort, &EFFORTS, &effort, Some("Higher is slower and uses more of your plan."));
        });
        self.card(false, |s| {
            s.keys_line();
            s.popup_line();
        });
        self.card(false, |s| {
            s.channel();
            s.version_lines();
            s.place_line();
        });
        self.below();
        self.scrolled(now);
    }

    /// Puts the page where it is scrolled to. From here on, everything you can point at has its place on screen.
    fn scrolled(&mut self, now: f64) {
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
        if self.focus.is_some_and(|id| self.node(id).is_none()) {
            self.focus = None;
        }
    }

    pub(super) fn thumb(&self, now: f64) -> Option<Rect> {
        let most = self.tall - self.size.1;
        if most <= 0.5 {
            return None;
        }
        let tall = (self.size.1 * self.size.1 / self.tall).max(30.0);
        Some(rect(self.size.0 - 12.0, self.scroll.at(now) / most * (self.size.1 - tall), 12.0, tall))
    }

    // ---- the parts of a card ----

    /// Puts a card under everything that `fill` adds.
    fn card(&mut self, news: bool, fill: impl FnOnce(&mut Self)) {
        let (at, from) = (self.items.len(), self.next);
        self.first = true;
        fill(self);
        self.items.insert(at, Item::Card(Rect { h: self.next.y - from.y, ..from }, news));
        self.next.y += GAP;
    }

    /// A rule above everything in a card but the first. Gives how much room it takes.
    fn rule(&mut self) -> f64 {
        if std::mem::take(&mut self.first) {
            return 0.0;
        }
        self.items.push(Item::Rule(Rect { h: 1.0, ..self.next }));
        self.fonts.theme.rule.0
    }

    fn button_width(&mut self, action: &Action) -> f64 {
        let t = self.fonts.theme;
        self.fonts.text(action.words, if action.look == Look::Main { t.strong } else { t.button() }, None).width + 28.0
    }

    /// A line with a heading and something under it, maybe a mark before them, and buttons after them. `under` is told where
    /// it goes, and so is the caller.
    fn line(&mut self, mark: Option<Mark>, name: &str, wide: f64, under: (f64, impl FnOnce(f64, f64) -> Item), actions: &[Action]) -> (f64, f64) {
        let (b, t, (under_tall, under)) = (self.next, self.fonts.theme, under);
        let edge = self.rule();
        let tall = (t.strong.line + under_tall + 20.0 + edge).max(60.0);
        self.next.y += tall;
        let middle = b.y + edge + (tall - edge) / 2.0;
        let mut x = b.x + 16.0;
        if let Some(mark) = mark {
            self.items.push(Item::Dot(x + 5.0, middle, mark));
            x += 22.0;
        }
        let top = middle - (t.strong.line + under_tall) / 2.0;
        let y = top + t.strong.line;
        let heading = self.fonts.text(name, t.strong, Some(wide.max(1.0)));
        self.items.push(Item::Text(heading, x, top, t.name_ink));
        self.items.push(under(x, y));
        let mut right = b.right() - 14.0;
        for action in actions.iter().rev() {
            let wide = self.button_width(action);
            self.items.push(Item::Button(action.id, action.look));
            self.nodes.push(Node::new(action.id, Role::Button, rect(right - wide, middle - 17.0, wide, 34.0), action.words).off(action.off));
            right -= wide + GAP;
        }
        (x, y)
    }

    /// The same, with these words under the heading.
    fn worded(&mut self, mark: Option<Mark>, name: &str, id: Id, told: &Told, actions: &[Action]) {
        let t = self.fonts.theme;
        let taken: f64 = actions.iter().map(|a| self.button_width(a) + GAP).sum();
        let wide = self.next.w - 30.0 - taken - if mark.is_some() { 22.0 } else { 0.0 };
        let text = self.fonts.text(&told.words, t.small, Some(wide.max(1.0)));
        let (w, h, color) = (text.width, text.height, if told.bad { t.bad } else { t.soft });
        let (x, y) = self.line(mark, name, wide, (h, |x, y| Item::Text(text, x, y, color)), actions);
        self.nodes.push(Node::new(id, Role::Told, rect(x, y, w, h), format!("{name}: {}", told.words)));
    }

    fn switch(&mut self, name: &str, words: &str, id: Id, on: bool) {
        let (from, t) = (self.next, self.fonts.theme);
        let edge = if self.first { 0.0 } else { t.rule.0 };
        let wide = from.w - 84.0;
        let text = self.fonts.text(words, t.small, Some(wide));
        self.line(None, name, wide, (text.height, |x, y| Item::Text(text, x, y, t.soft)), &[]);
        let area = Rect { h: self.next.y - from.y, ..from };
        self.items.push(Item::Switch(id, rect(area.right() - 56.0, area.y + edge + (area.h - edge) / 2.0 - 12.0, 42.0, 24.0)));
        self.nodes.push(Node::new(id, Role::Switch, area, name).on(on));
    }

    /// A heading that takes the whole width, with something under it.
    fn heading(&mut self, name: &str) {
        let t = self.fonts.theme;
        self.next.y += self.rule() + 12.0;
        let heading = self.fonts.text(name, t.strong, None);
        self.items.push(Item::Text(heading, self.next.x + 16.0, self.next.y, t.name_ink));
        self.next.y += t.strong.line + 8.0;
    }

    /// Words that take the whole width, at the end of such a part.
    fn help(&mut self, words: &str) {
        let t = self.fonts.theme;
        let text = self.fonts.text(words, t.small, Some(self.next.w - 32.0));
        self.next.y += 8.0;
        let y = self.next.y;
        self.next.y += text.height;
        self.items.push(Item::Text(text, self.next.x + 16.0, y, t.soft));
    }

    /// A few values side by side, one of which is chosen.
    fn choice(&mut self, name: &str, id: fn(usize) -> Id, values: &[&str], chosen: &str, help: Option<&str>) {
        self.heading(name);
        let trough = rect(self.next.x + 16.0, self.next.y, self.next.w - 32.0, 40.0);
        self.items.push(Item::Trough(trough));
        for (i, area) in share(trough.grow(-3.0), values.len(), 3.0).enumerate() {
            self.nodes.push(Node::new(id(i), Role::Choice, area, nice(values[i])).on(values[i] == chosen));
        }
        self.next.y += trough.h;
        if let Some(help) = help {
            self.help(help);
        }
        self.next.y += 14.0;
    }

    // ---- what is on them ----

    /// The app's name and version, and a link to its page.
    fn title(&mut self) {
        let (b, t) = (self.next, self.fonts.theme);
        let heading = self.fonts.text(NAME, t.heading, None);
        let version = self.fonts.text(&self.now.version, t.small, None);
        let down = self.fonts.base(t.heading) - self.fonts.base(t.small);
        self.nodes.push(Node::new(Id::Version, Role::Words, rect(b.x + 4.0, b.y, 200.0, t.heading.line), format!("{} {}", NAME, self.now.version)));
        self.items.push(Item::Text(version, b.x + 4.0 + heading.width + 10.0, b.y + down, t.soft));
        self.items.push(Item::Text(heading, b.x + 4.0, b.y, t.title_ink));
        let wide = self.fonts.text("GitHub", t.button(), None).width + 20.0;
        self.quiet(Id::Site, "GitHub", rect(b.right() - wide, b.y + (t.heading.line - 30.0) / 2.0, wide, 30.0));
        self.next.y += t.heading.line + 14.0;
    }

    /// A button without a face.
    fn quiet(&mut self, id: Id, words: &str, area: Rect) {
        self.items.push(Item::Button(id, Look::Quiet));
        self.nodes.push(Node::new(id, Role::Button, area, words));
    }

    /// That an update is ready, with what is new in it or how installing it goes.
    fn news(&mut self, update: &Update) {
        let t = self.fonts.theme;
        let failed = self.install.as_ref().is_some_and(|told| told.bad);
        let words = self.install.as_ref().map_or(&update.notes, |told| &told.words).clone();
        let action = Action { off: self.now.updating || (self.install.is_some() && !failed), ..main(Id::Install, if failed { "Try again" } else { "Install" }) };
        let room = self.next.w - 30.0 - self.button_width(&action) - GAP;
        let mut notes = self.fonts.text(&words, t.small, Some(room));
        if notes.height > NOTES {
            notes = self.fonts.text(&words, t.small, Some(room - 10.0)); // beside a scrollbar
        }
        let shown = notes.height.min(NOTES);
        self.notes_most = notes.height - shown;
        self.notes_scroll = self.notes_scroll.min(self.notes_most);
        let name = format!("Version {} is ready", update.version);
        let (x, y) = self.line(None, &name, room, (shown, |x, y| Item::Notes(notes, rect(x, y, room, shown))), &[action]);
        self.nodes.push(Node::new(Id::Notes, Role::Told, rect(x, y, room, shown), format!("{name}. {words}")));
    }

    fn claude_line(&mut self) {
        let (mut mark, words, action) = claude_looks(self.claude);
        let mut told = Told::good(words);
        if !self.claude_problem.is_empty() && mark != Mark::Busy {
            (mark, told) = (Mark::Bad, Told::good(self.claude_problem.clone())); // the mark says that it is bad
        }
        self.worded(Some(mark), "Claude", Id::ClaudeNote, &told, action.as_slice());
    }

    fn addon_line(&mut self) {
        let addon = self.now.addon.clone();
        let (mark, words, action) = if !addon.problem.is_empty() {
            (Mark::Bad, addon.problem.as_str(), Some(main(Id::AddonGo, "Choose folder")))
        } else if !addon.installed {
            (Mark::Busy, "Looking for WoW...", None)
        } else {
            let words = match addon.then {
                Then::SetUp => "Installed. Restart WoW, then set your key under Options > Keybindings > Sagestone.",
                Then::Restart => "Updated. Restart WoW to use it.",
                Then::Reload => "Updated. Type /reload in WoW to use it.",
                Then::Nothing => "Installed and up to date",
            };
            (Mark::Good, words, Some(plain(Id::AddonGo, "Change folder")))
        };
        self.worded(Some(mark), "WoW addon", Id::AddonNote, &Told::good(words), action.as_slice());
    }

    /// The themes, each as a small sample of itself.
    fn samples(&mut self) {
        let t = self.fonts.theme;
        self.heading("Theme");
        let row = rect(self.next.x + 13.0, self.next.y, self.next.w - 26.0, 44.0);
        for (i, area) in share(row, THEMES.len(), 6.0).enumerate() {
            self.items.push(Item::Sample(i, area));
            self.nodes.push(Node::new(Id::Theme(i), Role::Choice, area, format!("{} theme", THEMES[i].name)).on(THEMES[i] == *t));
        }
        self.next.y += row.h;
        self.help(&format!("{}. {}.", t.name, t.about));
        self.next.y += 14.0;
    }

    fn keys_line(&mut self) {
        let told = if self.capturing {
            Told::good("Hold Ctrl or Alt and press another key. Esc keeps the old ones.")
        } else if !self.keys_problem.is_empty() {
            Told::bad(self.keys_problem.clone())
        } else if self.now.shortcut_taken {
            Told::bad("Another program uses these keys. Pick others.")
        } else {
            Told::good("Shows or hides the popup")
        };
        let keys = if self.capturing { "Press keys...".into() } else { keys_words(self.now.keys) };
        self.worded(None, "Shortcut", Id::KeysNote, &told, &[plain(Id::Keys, &keys)]);
    }

    fn popup_line(&mut self) {
        let actions = [plain(Id::Spot, "Reset place"), plain(Id::Try, "Show it")];
        let actions = if self.now.moved { &actions[..] } else { &actions[1..] };
        self.worded(None, "Popup", Id::PopupNote, &Told::good("Drag its top edge to move it"), actions);
    }

    fn channel(&mut self) {
        let help = if self.now.beta {
            "You get new versions early, before they're fully tested."
        } else if self.now.version.contains("-beta") {
            "You keep this beta until a newer finished version is out."
        } else {
            "Beta gives you new versions early, before they're fully tested."
        };
        self.choice("Updates", Id::Channel, &CHANNELS, CHANNELS[usize::from(self.now.beta)], Some(help));
    }

    /// The version in use, and under it the others when they are asked for.
    fn version_lines(&mut self) {
        let Status { version: current, stay, update, updating, .. } = self.now.clone();
        let told = match (&self.versions, &self.picked) {
            (Versions::Loading, _) => Told::good("Getting the list..."),
            (Versions::Failed, _) => Told::no_github(),
            (Versions::Closed, Some((_, told))) => told.clone(),
            _ if stay => Told::good(format!("{current}. You picked it, so the popup doesn't mention newer ones.")),
            _ => Told::good(match &update {
                Some(update) => format!("Latest (you have {current}, and {} is ready)", update.version),
                None => format!("Latest (you have {current})"),
            }),
        };
        let busy = updating || self.picked.as_ref().is_some_and(|(_, told)| !told.bad);
        let toggle = if matches!(self.versions, Versions::Closed | Versions::Failed) { "Choose" } else { "Hide" };
        let actions = [Action { off: busy, ..plain(Id::Latest, "Use latest") }, plain(Id::Versions, toggle)];
        let actions = if stay && update.is_some() { &actions[..] } else { &actions[1..] };
        self.worded(None, "Version", Id::VersionsNote, &told, actions);

        let listed = self.listed();
        let shown = if self.more { listed.len() } else { listed.len().min(FEW) };
        for (i, version) in listed[..shown].iter().enumerate() {
            let told = match self.picked.as_ref().filter(|(picked, _)| *picked == version.version) {
                Some((_, told)) => told.clone(),
                None => Told::good(format!("{} \u{B7} {}", past::ago(version.at, past::now()), version.first_note())),
            };
            let installed = version.version == current;
            let name = version.version.clone() + match (i == 0, installed) {
                (true, true) => " (latest, installed)",
                (true, false) => " (latest)",
                (false, true) => " (installed)",
                _ => "",
            };
            let install = [Action { off: busy, ..plain(Id::Release(i), "Install") }];
            self.worded(None, &name, Id::ReleaseNote(i), &told, if installed { &[] } else { &install[..] });
        }
        if shown < listed.len() {
            let told = Told::good(format!("{} more", listed.len() - shown));
            self.worded(None, "Older versions", Id::MoreNote, &told, &[plain(Id::MoreReleases, "Show all")]);
        }
    }

    /// The versions the channel has, for the list. Stable has the finished ones, Beta has them all.
    pub(super) fn listed(&self) -> Vec<Update> {
        let Versions::Open(all) = &self.versions else { return Vec::new() };
        all.iter().filter(|u| self.now.beta || u.finished()).cloned().collect()
    }

    fn place_line(&mut self) {
        let told = if self.moving.words.is_empty() { Told { words: self.now.place.clone(), ..self.moving } } else { self.moving.clone() };
        let actions = [plain(Id::PlaceOpen, "Open"), Action { off: self.now.updating, ..plain(Id::PlaceMove, "Move") }];
        self.worded(None, "Installed in", Id::PlaceNote, &told, &actions);
    }

    /// What stands under the cards.
    fn below(&mut self) {
        let (b, t) = (self.next, self.fonts.theme);
        let check = self.fonts.text("Check for updates", t.button(), None).width + 20.0;
        self.quiet(Id::Check, "Check for updates", rect(b.x - 6.0, b.y, check, 34.0));
        let told = self.check.clone();
        let text = self.fonts.text(&told.words, t.small, Some((b.w - check).max(1.0)));
        let (x, y) = (b.x - 6.0 + check, b.y + 17.0 - t.button().line / 2.0 + self.fonts.base(t.button()) - self.fonts.base(t.small));
        if !told.words.is_empty() {
            self.nodes.push(Node::new(Id::CheckNote, Role::Told, rect(x, y, text.width, text.height), told.words));
        }
        self.items.push(Item::Text(text, x, y, if told.bad { t.bad } else { t.soft }));

        let text = self.fonts.text(ABOUT, t.small, Some(b.w - 8.0));
        self.nodes.push(Node::new(Id::About, Role::Words, rect(b.x + 4.0, b.y + 40.0, text.width, text.height), ABOUT));
        self.tall = b.y + 40.0 + text.height + 22.0;
        self.items.push(Item::Text(text, b.x + 4.0, b.y + 40.0, t.soft));
    }
}
