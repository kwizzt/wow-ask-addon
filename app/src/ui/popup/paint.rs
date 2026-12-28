//! How the popup looks.
use super::turn::{What, MARK, SIDE, TAG};
use super::*;
use crate::ui::draw::{place, rgb, Canvas, Color, Paint};

const BESIDE: f64 = 18.0; // from a verdict's drawing to its words

/// The box around "Ask again" under a saved answer.
pub(super) fn fresh_box(words: Rect) -> Rect {
    rect(words.x - 6.0, words.y - 3.0, words.w + 12.0, words.h + 6.0)
}

/// Lights up a button without a face, and gives the colour for what is on it.
fn hover(c: &mut Canvas, t: &Theme, b: Rect, lit: f64) -> Color {
    c.fill(b, t.flat_round(), t.over.fade(lit));
    t.quiet.mix(t.loud, lit)
}

fn cross(c: &mut Canvas, x: f64, y: f64, reach: f64, width: f64, color: Color) {
    c.strokes(&[&[(x - reach, y - reach), (x + reach, y + reach)], &[(x + reach, y - reach), (x - reach, y + reach)]], width, color);
}

/// The number of a quest in a chain, with a line down to the next one.
fn number(c: &mut Canvas, fonts: &mut Fonts, text: &Rc<Text>, state: State, next: Option<f64>, x: f64, y: f64) {
    let (t, r, b) = (fonts.theme, MARK / 2.0, rect(x, y, MARK, MARK));
    let (mx, my) = (x + r, y + r);
    if let Some(next) = next {
        c.fill(rect(mx - 1.0, y + MARK + 4.0, 2.0, next - MARK - 8.0), 1.0, if state == State::Done { t.go.fade(0.5) } else { t.edge.fade(0.6) });
    }
    match state {
        State::Done => {
            c.dot(mx, my, r, t.go.fade(0.22));
            c.lines(&[(mx - 4.5, my + 0.5), (mx - 1.5, my + 3.5), (mx + 4.5, my - 3.5)], 1.8, t.up);
        }
        State::Now => {
            match &t.main.fill {
                Some(paint) => c.paint(b, r, paint, None),
                None => c.dot(mx, my, r, t.go),
            }
            centered(c, fonts, text, b, t.on_main);
        }
        State::Later => {
            c.border(b, r, 1.5, t.edge);
            centered(c, fonts, text, b, t.ink);
        }
    }
}

impl Popup {
    pub fn paint(&mut self, c: &mut Canvas, now: f64) {
        let (t, slide) = (self.fonts.theme, self.slide.at(now));
        (c.dx, c.dy) = (t.room.side, t.room.top);
        let (panel, empty) = (self.panel(now), c.pixels[0]);
        self.paint_ground(c, panel);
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
        if let Some(n) = self.focus().filter(|_| self.ringed).and_then(|id| self.node(id)).filter(|n| n.role != Role::Field) {
            let r = if n.role == Role::Choice { t.on.round(9.0) } else { t.plain.round(9.0) };
            c.clipped(panel.grow(-1.0), |c| ring(c, n.area, r, 1.0, t.ring));
        }
        (c.dx, c.dy) = (0.0, 0.0);
    }

    /// The panel itself takes the most work and rarely changes, so it is kept.
    fn paint_ground(&mut self, c: &mut Canvas, panel: Rect) {
        let t = self.fonts.theme;
        let key = [c.width as u64, c.height as u64, c.scale.to_bits(), panel.h.to_bits(), c.pixels[0] as u64, t.key.as_ptr() as u64];
        if self.ground.0 == key && self.ground.1.len() == c.pixels.len() {
            return c.pixels.copy_from_slice(&self.ground.1);
        }
        (t.frame)(c, panel);
        // Kept once it is the same twice, not while it grows.
        self.ground.1.clear();
        if self.ground.0 == key {
            self.ground.1.extend_from_slice(c.pixels);
        }
        self.ground.0 = key;
    }

    fn paint_head(&mut self, c: &mut Canvas, now: f64) {
        let (t, middle) = (self.fonts.theme, Y + HEAD / 2.0);
        let breath = if self.busy && !self.feel.still { breath(now) } else { 0.0 };
        (t.mark)(c, X + 20.0, middle, 1.0 - 0.3 * breath, 1.0 - 0.65 * breath);
        for n in &self.nodes {
            let (b, lit) = (n.area, self.glow.at(n.id, now));
            let (x, y) = (b.x + b.w / 2.0, b.y + b.h / 2.0);
            match n.id {
                Id::Title => {
                    let text = self.fonts.short(&n.name, t.title, b.w);
                    self.fonts.draw(c, &text, b.x, middle - text.height / 2.0, t.title_ink);
                }
                Id::Pick => {
                    let color = hover(c, t, b, lit.max(self.menu.at(now).min(1.0)));
                    let text = self.fonts.text(&n.name, t.pick(), None);
                    self.fonts.draw(c, &text, b.x + 8.0, b.y + (b.h - text.height) / 2.0, color);
                    let (x, angle) = (b.right() - 13.0, SETTLE.at(self.menu.at(now)) * std::f64::consts::PI);
                    let turn = |dx: f64, dy: f64| (x + dx * angle.cos() - dy * angle.sin(), y + dx * angle.sin() + dy * angle.cos());
                    c.lines(&[turn(-4.0, -2.0), turn(0.0, 2.0), turn(4.0, -2.0)], 1.6, color);
                }
                Id::Newer => {
                    let [ground, arrow, ground_lit, arrow_lit] = t.newer;
                    c.fill(b, t.flat_round(), ground.mix(ground_lit, lit));
                    let (x, y) = (b.x + 10.0, b.y + 9.0);
                    c.strokes(&[&[(x + 6.0, y + 1.0), (x + 6.0, y + 9.0)], &[(x + 2.5, y + 6.0), (x + 6.0, y + 9.5), (x + 9.5, y + 6.0)],
                                &[(x + 1.0, y + 13.0), (x + 11.0, y + 13.0)]], 1.8, arrow.mix(arrow_lit, lit));
                }
                Id::Past => {
                    let color = hover(c, t, b, if n.on { 1.0 } else { lit });
                    c.circle(x, y, 6.5, 1.5, None, color);
                    c.lines(&[(x, y - 3.5), (x, y + 0.3), (x + 2.8, y + 1.8)], 1.5, color);
                }
                Id::New => {
                    let color = hover(c, t, b, lit);
                    c.strokes(&[&[(x - 5.5, y), (x + 5.5, y)], &[(x, y - 5.5), (x, y + 5.5)]], 1.6, color);
                }
                Id::Close => {
                    let color = hover(c, t, b, lit);
                    cross(c, x, y, 4.5, 1.6, color);
                }
                _ => {}
            }
        }
    }

    /// The past chats, where the chat is otherwise.
    fn paint_past(&mut self, c: &mut Canvas, view: Rect, now: f64) {
        let (top, wide, tall, forget) = (view.y - self.scroll.at(now), self.content(), self.chat_row(), self.forget_words());
        let t = self.fonts.theme;
        let (Some(past), fonts, glow) = (&self.past, &mut self.fonts, &self.glow) else { return };
        let text = fonts.text("Past chats", t.strong, None);
        fonts.draw(c, &text, view.x + SIDE, top + (LISTED - text.height) / 2.0, t.name_ink);
        if past.is_empty() {
            let text = fonts.text("Your questions and answers will be here.", t.body, None);
            return fonts.draw(c, &text, view.x + SIDE, top + LISTED, t.soft);
        }
        let text = fonts.text(forget, t.pick(), None);
        let b = rect(view.x + wide - 24.0 - text.width, top + 7.0, text.width + 16.0, 28.0);
        let color = hover(c, t, b, glow.at(Id::ForgetAll, now));
        centered(c, fonts, &text, b, if self.sure.is_some() { t.bad } else { color });
        for (i, chat) in past.iter().enumerate() {
            let y = top + LISTED + i as f64 * tall;
            if y > view.bottom() || y + tall < view.y {
                continue;
            }
            c.fill(rect(view.x, y, wide, tall), 0.0, t.over.fade(glow.at(Id::Chat(i), now)));
            rule(c, t, view.x, y, wide);
            let title = fonts.short(&chat.title, t.strong, wide - 66.0);
            fonts.draw(c, &title, view.x + SIDE, y + 8.0, if self.busy { t.soft } else { t.ink });
            let about = fonts.short(&chat.about, t.small, wide - 66.0);
            fonts.draw(c, &about, view.x + SIDE, y + 8.0 + t.strong.line, t.soft);
            let b = rect(view.x + wide - 42.0, y + (tall - 32.0) / 2.0, 34.0, 32.0);
            let color = hover(c, t, b, glow.at(Id::Forget(i), now));
            cross(c, b.x + 17.0, b.y + 16.0, 4.0, 1.5, color);
        }
    }

    fn paint_chat(&mut self, c: &mut Canvas, now: f64) {
        let view = self.view(now);
        c.clipped(view, |c| if self.past.is_some() { self.paint_past(c, view, now) } else { self.paint_turns(c, view, now) });
        if let Some(thumb) = self.thumb(now) {
            c.fill(thumb.grow(-2.0), 2.0, self.fonts.theme.edge);
        }
    }

    fn paint_turns(&mut self, c: &mut Canvas, view: Rect, now: f64) {
        let (still, scroll) = (self.feel.still, self.scroll.at(now));
        let rise = |born: f64, time: f64| if still { 1.0 } else { SETTLE.at(((now - born) / time).clamp(0.0, 1.0)) };
        for i in 0..self.turns.len() {
            let top = view.y + self.placed[i].top - scroll;
            if top > view.bottom() || top + self.placed[i].height < view.y {
                continue;
            }
            let whole = rise(self.turns[i].born, RISE);
            for n in 0..self.placed[i].pieces.len() {
                let part = self.placed[i].pieces[n].row.map_or(1.0, |row| rise(self.turns[i].rows[row].1, ROW_RISE));
                let before = (c.alpha, c.dy);
                c.alpha *= whole * part;
                c.dy += 6.0 * (2.0 - whole - part);
                self.paint_piece(c, view.x, top, (i, n), now);
                (c.alpha, c.dy) = before;
            }
        }
    }

    fn paint_piece(&mut self, c: &mut Canvas, left: f64, top: f64, (i, n): (usize, usize), now: f64) {
        let (chosen, wide) = (self.chosen_in(i, usize::MAX), self.content());
        let (fonts, piece) = (&mut self.fonts, &self.placed[i].pieces[n]);
        let (t, x, y) = (fonts.theme, left + piece.x, top + piece.y);
        match &piece.kind {
            What::Line => rule(c, t, x, y, wide),
            What::Bubble(text, w) => {
                c.fill(rect(x, y, *w, text.height + 16.0), t.field.round(13.0).clamp(6.0, 13.0), t.bubble);
                fonts.draw(c, text, x + 13.0, y + 8.0, t.ink);
            }
            What::Text(text, color) => fonts.draw(c, text, x, y, *color),
            What::Number(text, state, next) => number(c, fonts, text, *state, *next, x, y),
            What::Tag(text, color) => {
                c.fill(rect(x, y, text.width + TAG, text.height), text.height / 2.0, color.fade(0.16));
                fonts.draw(c, text, x + TAG / 2.0, y, *color);
            }
            What::Saved(text) => fonts.draw(c, text, x, y, t.soft),
            What::Fresh(text) => {
                hover(c, t, fresh_box(rect(x, y, text.width, text.height)), self.glow.at(Id::Fresh, now));
                fonts.draw(c, text, x, y, t.up);
            }
            What::Mark(text, color, drawing) => {
                c.draw_line(drawing, place(x, y + text.height / 2.0 - 6.0, 1.0), 1.9, *color);
                fonts.draw(c, text, x + BESIDE, y, *color);
            }
            What::Words(text, color) => {
                for b in text.boxes(chosen.0, chosen.1.min(text.length)) {
                    c.fill(rect(x + b.x, y + b.y, b.w, b.h), 0.0, t.chosen[0]);
                }
                fonts.draw(c, text, x, y, *color);
            }
        }
    }

    fn paint_field(&mut self, c: &mut Canvas, now: f64) {
        let (b, inner, send) = (self.field_box(now), self.field_text(now), self.send_box(now));
        let (t, focused) = (self.fonts.theme, self.focus() == Some(Id::Text));
        t.field.draw(c, b, 10.0, 0.0);
        let hint = if self.empty { "Ask a question" } else { "Ask a follow-up" };
        self.caret = self.field.paint(c, &mut self.fonts, inner, hint, focused, now, self.feel.blink);
        if focused {
            ring(c, b, t.field.round(10.0), 1.0, t.ring);
        }
        let alpha = c.alpha;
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
        let before = (c.alpha, c.dy);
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
            let over = if let Some(Paint::Flat(plain)) = t.menu.fill.filter(|_| !t.choice.bold) { plain } else { t.over };
            choices(c, fonts, nodes.iter(), glow, now, 9.0, over);
            let text = fonts.text(&note, t.small, None);
            fonts.draw(c, &text, x, y + 2.0 * line + 112.0 + (34.0 - text.height) / 2.0, t.soft);
            if let Some(again) = nodes.iter().find(|n| n.id == Id::Again) {
                t.main.draw(c, again.area, 9.0, glow.at(Id::Again, now));
                let text = fonts.text("Ask again", t.strong, None);
                centered(c, fonts, &text, again.area, t.on_main);
            }
        });
        (c.alpha, c.dy) = before;
    }

    fn paint_hint(&mut self, c: &mut Canvas, now: f64) {
        let Some(id) = self.glow.hot().filter(|_| self.hint.is_some_and(|at| now >= at) && self.press == Press::Nothing) else { return };
        let (Some(words), Some(b)) = (Self::hint_words(id), self.node(id).map(|n| n.area)) else { return };
        let t = self.fonts.theme;
        let text = self.fonts.text(words, t.small, None);
        let wide = text.width + 18.0;
        let area = rect((b.x + b.w / 2.0 - wide / 2.0).min(X + INNER - 6.0 - wide), b.bottom() + 4.0, wide, 27.0);
        c.fill(area, 7.0, t.bubble);
        c.border(area, 7.0, 1.0, t.edge);
        self.fonts.draw(c, &text, area.x + 9.0, area.y + (27.0 - text.height) / 2.0, t.ink);
    }
}
