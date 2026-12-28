//! How the settings look.
use super::*;

impl Settings {
    pub fn paint(&mut self, c: &mut Canvas, now: f64) {
        let t = self.fonts.theme;
        c.clear(t.ground);
        let up = self.scroll.at(now);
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
                    let pulse = if *mark == Mark::Busy && !self.feel.still { 0.7 * breath(now) } else { 0.0 };
                    c.dot(*x, *y, 5.0, color.fade(1.0 - pulse));
                }
                Item::Button(id, look) => {
                    let Some(n) = self.nodes.iter().find(|n| n.id == *id) else { continue };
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
        let options = self.nodes.iter().filter(|n| !matches!(n.id, Id::Theme(_)));
        choices(c, &mut self.fonts, options, &self.glow, now, 8.0, t.over);
        if let Some(n) = self.focus().filter(|_| self.ringed).and_then(|id| self.node(id)) {
            let knob = self.items.iter().find_map(|i| if let Item::Switch(id, b) = i { (*id == n.id).then_some(Rect { y: b.y - up, ..*b }) } else { None });
            let r = match (n.id, n.role) {
                _ if knob.is_some() => 12.0,
                (Id::Theme(_), _) => 8.0,
                (_, Role::Choice) => t.on.round(8.0),
                _ => t.plain.round(9.0),
            };
            ring(c, knob.unwrap_or(n.area), r, 2.0, t.ring);
        }
        if let Some(thumb) = self.thumb(now) {
            c.fill(rect(thumb.x + 3.0, thumb.y + 3.0, 6.0, thumb.h - 6.0), 3.0, t.edge);
        }
    }
}
