//! What the popup and the settings window have in common: things you can point at, press or read.
use super::anim::{Anim, OUT};
use super::draw::{Canvas, Color, Rect};
use super::text::{Fonts, Style, Text};
use super::theme::Theme;
use std::rc::Rc;

pub fn nice(word: &str) -> String {
    word[..1].to_uppercase() + &word[1..]
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Id {
    // the popup
    Title,
    Pick,
    Newer,
    New,
    Past,
    PastNote,
    Chat(usize), // in the list of past chats
    Forget(usize),
    ForgetAll,
    Saved(usize), // that an answer was given before
    Fresh,
    Close,
    Words(usize), // an answer's text, which can be chosen and copied
    Said(usize, usize),
    Bar,
    Text,
    Send,
    Again,
    Note,
    // both
    Model(usize),
    Effort(usize),
    // the settings
    Theme(usize),
    Version,
    Site,
    Notes,
    Install,
    ClaudeNote,
    ClaudeGo,
    AddonNote,
    AddonGo,
    KeysNote,
    Keys,
    Spot,
    PopupNote,
    Try,
    Paused,
    Startup,
    Channel(usize),
    Versions,
    VersionsNote,
    Latest,
    Release(usize),
    ReleaseNote(usize),
    MoreReleases,
    MoreNote,
    PlaceNote,
    PlaceOpen,
    PlaceMove,
    Check,
    CheckNote,
    About,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Role {
    Button,
    Choice, // one of a few, side by side
    Switch,
    Field,
    Words,
    Told, // words that are read out when they change
    Track, // a scrollbar
}

/// Something in a window, for the mouse, the Tab key and screen readers.
#[derive(Clone, PartialEq, Debug)]
pub struct Node {
    pub id: Id,
    pub role: Role,
    pub area: Rect, // where it shows, which can be less than all of it
    pub name: String,
    pub on: bool, // chosen, switched on or opened
    pub off: bool, // can't be used now
    pub tab: bool,
    pub value: Option<String>, // what is in a field
}

impl Node {
    pub fn new(id: Id, role: Role, area: Rect, name: impl Into<String>) -> Node {
        let tab = matches!(role, Role::Button | Role::Switch | Role::Field);
        Node { id, role, area, name: name.into(), on: false, off: false, tab, value: None }
    }

    pub fn on(mut self, on: bool) -> Node {
        self.on = on;
        if self.role == Role::Choice {
            self.tab = on; // the arrow keys reach the others
        }
        self
    }

    pub fn off(mut self, off: bool) -> Node {
        self.off = off;
        self
    }

    pub fn pressable(&self) -> bool {
        matches!(self.role, Role::Button | Role::Choice | Role::Switch | Role::Field) && !self.off
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Key {
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
    PageUp,
    PageDown,
    Back,
    Delete,
    Enter,
    Space,
    Tab,
    Escape,
    Letter(char), // with Ctrl held
}

#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Held {
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
}

#[cfg(test)]
impl Held {
    pub const NONE: Held = Held { ctrl: false, shift: false, alt: false };
    pub const CTRL: Held = Held { ctrl: true, ..Held::NONE };
    pub const SHIFT: Held = Held { shift: true, ..Held::NONE };
}

#[derive(Clone, PartialEq, Debug)]
pub enum Input {
    Down { x: f64, y: f64, times: u32, shift: bool },
    Move { x: f64, y: f64 },
    Up { x: f64, y: f64 },
    /// Something else took the mouse while a button was held.
    Cancel,
    Leave,
    Wheel { notches: f64 },
    Key(Key, Held),
    /// A key by its Windows number, while new shortcut keys are being chosen.
    Raw(u32, Held),
    Typed(String),
    Pasted(String),
    Focus(bool),
}

/// When a window wants to be painted next.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Next {
    Frame,
    At(f64),
    Never,
}

impl Next {
    pub fn sooner(self, other: Next) -> Next {
        match (self, other) {
            (Next::Frame, _) | (_, Next::Frame) => Next::Frame,
            (Next::At(a), Next::At(b)) => Next::At(a.min(b)),
            (Next::At(a), _) | (_, Next::At(a)) => Next::At(a),
            _ => Next::Never,
        }
    }
}

/// The next stop for the Tab key.
pub fn tab_from(nodes: &[Node], from: Option<Id>, back: bool) -> Option<Id> {
    let stops: Vec<Id> = nodes.iter().filter(|n| n.tab && !n.off).map(|n| n.id).collect();
    if stops.is_empty() {
        return None;
    }
    let last = stops.len() - 1;
    Some(match from.and_then(|id| stops.iter().position(|s| *s == id)) {
        Some(at) if back => stops[if at == 0 { last } else { at - 1 }],
        Some(at) => stops[if at == last { 0 } else { at + 1 }],
        None => stops[if back { last } else { 0 }],
    })
}

/// How strongly each thing under the mouse is lit, so it lights up softly.
#[derive(Default)]
pub struct Glow {
    lit: Vec<(Id, Anim)>,
    hot: Option<Id>,
}

impl Glow {
    pub fn point(&mut self, hot: Option<Id>, now: f64, still: bool) {
        if hot == self.hot {
            return;
        }
        let time = if still { 0.0 } else { 120.0 };
        for (id, to) in [(self.hot, 0.0), (hot, 1.0)] {
            let Some(id) = id else { continue };
            let at = self.lit.iter().position(|(lit, _)| *lit == id).unwrap_or_else(|| {
                self.lit.push((id, Anim::still(0.0)));
                self.lit.len() - 1
            });
            self.lit[at].1.go(to, now, time, OUT);
        }
        self.hot = hot;
        self.lit.retain(|(id, a)| Some(*id) == hot || a.moving(now));
    }

    pub fn hot(&self) -> Option<Id> {
        self.hot
    }

    pub fn at(&self, id: Id, now: f64) -> f64 {
        self.lit.iter().find(|(lit, _)| *lit == id).map_or(0.0, |(_, a)| a.at(now))
    }

    pub fn moving(&self, now: f64) -> bool {
        self.lit.iter().any(|(_, a)| a.moving(now))
    }
}

/// Text in the middle of a box.
pub fn centered(c: &mut Canvas, fonts: &mut Fonts, text: &Rc<Text>, b: Rect, color: Color) {
    fonts.draw(c, text, b.x + (b.w - text.width) / 2.0, b.y + (b.h - text.height) / 2.0, color);
}

/// The choices among these things, with the ones that are on standing out.
pub fn choices<'a>(c: &mut Canvas, fonts: &mut Fonts, nodes: impl Iterator<Item = &'a Node>, glow: &Glow, now: f64, r: f64, over: Color) {
    let t = fonts.theme;
    for n in nodes.filter(|n| n.role == Role::Choice) {
        if n.on {
            t.on.draw(c, n.area, r, 0.0);
        } else {
            c.fill(n.area, t.on.round(r), over.fade(glow.at(n.id, now)));
        }
        let text = fonts.text(&n.name, Style { bold: n.on || t.choice.bold, ..t.choice }, None);
        centered(c, fonts, &text, n.area, if n.on { t.on_ink } else { t.off_ink });
    }
}

/// A line between two parts.
pub fn rule(c: &mut Canvas, t: &Theme, x: f64, y: f64, wide: f64) {
    let (tall, color, under) = t.rule;
    c.fill(Rect { x, y, w: wide, h: tall }, 0.0, color);
    if let Some(under) = under {
        c.fill(Rect { x, y: y + tall, w: wide, h: 1.0 }, 0.0, under);
    }
}

/// The boxes of `count` choices that share a width, with a small gap.
pub fn share(b: Rect, count: usize, gap: f64) -> impl Iterator<Item = Rect> {
    let each = (b.w - gap * (count - 1) as f64) / count as f64;
    (0..count).map(move |i| Rect { x: b.x + i as f64 * (each + gap), w: each, ..b })
}

pub fn ring(c: &mut Canvas, b: Rect, r: f64, gap: f64, color: Color) {
    c.border(b.grow(gap + 2.0), r + gap + 2.0, 2.0, color);
}
