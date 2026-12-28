//! Where everything in the popup goes, and how large it is.
use super::paint::fresh_box;
use super::turn::{What, SIDE};
use super::*;

impl Popup {
    /// The room the theme's frame needs around the panel.
    pub fn frame_room(&self) -> Room {
        self.fonts.theme.room
    }

    /// Where the model and effort are picked.
    pub(super) fn menu_box(&self) -> Rect {
        let line = self.fonts.theme.strong.line;
        rect(X + 11.0, Y + 48.0, 388.0, 2.0 * (line + 56.0) + 60.0)
    }

    pub(super) fn panel(&self, now: f64) -> Rect {
        rect(0.0, 0.0, WIDTH, self.height.at(now))
    }

    pub(super) fn view(&self, now: f64) -> Rect {
        rect(X, Y + HEAD, INNER, (self.height.at(now) - FIXED).max(0.0))
    }

    pub(super) fn field_box(&self, now: f64) -> Rect {
        rect(X + 12.0, self.panel(now).bottom() - 53.0, 316.0, 38.0)
    }

    /// The part of it that the text is in.
    pub(super) fn field_text(&self, now: f64) -> Rect {
        let b = self.field_box(now);
        rect(b.x + 13.0, b.y + 1.0, b.w - 26.0, b.h - 2.0)
    }

    pub(super) fn send_box(&self, now: f64) -> Rect {
        let b = self.field_box(now);
        rect(b.right() + 8.0, b.y, 62.0, b.h)
    }

    pub(super) fn content(&self) -> f64 {
        INNER - if self.long { TRACK } else { 0.0 }
    }

    /// The window is no larger than what is drawn, so the game around it can be clicked. Only while it slides in or out
    /// is there room for that at the right, and that part is empty.
    pub fn size(&self, now: f64) -> (f64, f64) {
        let (room, slide) = (self.frame_room(), if self.slide.at(now) > 0.0 { SLIDE } else { 0.0 });
        (WIDTH + 2.0 * room.side + slide, self.height.at(now).ceil() + room.top + room.below)
    }

    pub(super) fn place_turns(&mut self) {
        let (wide, last) = (self.content(), self.turns.len().saturating_sub(1));
        let mut top = 0.0;
        self.placed = self.turns.iter().enumerate().map(|(i, turn)| {
            let (pieces, height) = turn.place(&mut self.fonts, wide, i == 0, i == last);
            top += height;
            Placed { top: top - height, height, pieces }
        }).collect();
    }

    pub(super) fn chat_row(&self) -> f64 {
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

    /// The panel's height follows what is in it, up to the room there is.
    pub(super) fn fit(&mut self, now: f64) {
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

    pub(super) fn most(&self, now: f64) -> f64 {
        (self.total() - self.view(now).h).max(0.0)
    }

    /// A question from the game shows from its top, and so does a quest chain. Another follow-up keeps its end in view.
    fn keep_place(&mut self, now: f64) {
        let most = self.most(now);
        if self.stick && self.past.is_none() {
            let follow_up = self.first != self.turns.last().map(|t| t.number);
            let chain = self.turns.last().is_some_and(|t| t.rows.iter().any(|(row, _)| row.step.is_some()));
            let to = match (follow_up, chain) {
                (true, true) => self.placed.last().map_or(most, |p| p.top.round() + 1.0),
                (true, false) => most,
                _ => self.first_top().filter(|top| *top > 0.0).map_or(0.0, |top| top + 1.0),
            };
            self.scroll.jump(to.min(most));
        } else if self.scroll.target() > most {
            self.scroll.jump(most);
        }
    }

    pub(super) fn thumb(&self, now: f64) -> Option<Rect> {
        let (view, total) = (self.view(now), self.total());
        if !self.long || total <= view.h + 0.5 {
            return None;
        }
        let tall = (view.h * view.h / total).max(24.0);
        let at = self.scroll.at(now) / self.most(now).max(1.0) * (view.h - tall);
        Some(rect(view.right() - TRACK, view.y + at, TRACK, tall))
    }

    /// Everything that can be pointed at or read, where it is now.
    pub(super) fn lay_out(&mut self, now: f64) {
        self.keep_place(now);
        self.dim_send(now);
        let mut nodes = Vec::new();
        self.lay_out_head(&mut nodes);
        let (view, scroll) = (self.view(now), self.scroll.at(now));
        if self.past.is_some() {
            self.lay_out_past(&mut nodes, view, scroll);
        } else {
            self.lay_out_chat(&mut nodes, view, scroll);
        }
        if self.long && self.thumb(now).is_some() {
            nodes.push(Node::new(Id::Bar, Role::Track, rect(view.right() - TRACK, view.y, TRACK, view.h), ""));
        }
        let field = self.field_box(now);
        nodes.push(Node { value: Some(self.field.words()), ..Node::new(Id::Text, Role::Field, field, "Your question") });
        nodes.push(Node::new(Id::Send, Role::Button, self.send_box(now), "Send").off(!self.can_send()));
        self.menu_nodes = self.lay_out_menu();
        if self.menu_open() {
            nodes.extend(self.menu_nodes.iter().cloned());
        }
        self.nodes = nodes;
        if self.focus.is_some_and(|id| !self.nodes.iter().any(|n| n.id == id)) {
            self.focus = None;
        }
    }

    /// The title and the buttons beside it, from the right.
    fn lay_out_head(&mut self, nodes: &mut Vec<Node>) {
        let middle = Y + HEAD / 2.0;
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
    }

    fn lay_out_chat(&self, nodes: &mut Vec<Node>, view: Rect, scroll: f64) {
        for (i, placed) in self.placed.iter().enumerate() {
            for (n, piece) in placed.pieces.iter().enumerate() {
                let (id, role, text) = match &piece.kind {
                    What::Line | What::Number(..) => continue,
                    What::Bubble(text, _) | What::Text(text, _) | What::Mark(text, ..) | What::Tag(text, _) => (Id::Said(i, n), Role::Words, text),
                    What::Words(text, _) => (Id::Words(i), Role::Told, text),
                    What::Saved(text) => (Id::Saved(i), Role::Words, text),
                    What::Fresh(text) => (Id::Fresh, Role::Button, text),
                };
                let wide = if role == Role::Told { self.content() - 2.0 * SIDE } else { text.width };
                let area = rect(view.x + piece.x, view.y + placed.top + piece.y - scroll, wide, text.height);
                let area = if id == Id::Fresh { fresh_box(area) } else { area }.meet(view);
                if area.h > 0.0 {
                    nodes.push(Node::new(id, role, area, piece.said.clone()).off(id == Id::Fresh && self.busy));
                }
            }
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
            let words = self.forget_words();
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

    pub(super) fn pick_words(&self) -> String {
        format!("{}, {}", nice(&self.model), self.effort)
    }

    pub(super) fn forget_words(&self) -> &'static str {
        if self.sure.is_some() { "Really delete all?" } else { "Delete all" }
    }

    pub(super) fn note(&self) -> (String, bool) {
        let Some((model, effort)) = &self.answered_with else { return ("Used for your next question".into(), false) };
        if (model, effort) != (&self.model, &self.effort) {
            return ("Used from your next question on".into(), true);
        }
        (format!("This {} {}, {effort}", if self.busy { "question uses" } else { "answer used" }, nice(model)), false)
    }
}
