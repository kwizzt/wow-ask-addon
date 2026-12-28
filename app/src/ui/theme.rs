//! The looks you can pick from: colours, letters, and what the popup's frame is made of.
use super::draw::{place, rect, rgb, tint, Canvas, Color, Grain, Paint, Place, Rect, Stops};
use super::text::{fancy, lined, style, Style};

/// How a button, a field or a panel looks.
#[derive(Clone, Copy)]
pub struct Face {
    pub fill: Option<Paint>,
    pub over: Color, // under the mouse: what a plain colour turns into, or a tint on anything else
    pub edge: Option<Color>,
    pub r: Option<f64>, // where a theme has its own idea of round corners
    pub shine: Option<Color>, // a lit line along the top
    pub deep: bool, // sunken in
    pub drop: Option<Color>, // a small shadow under it
}

const FACE: Face = Face { fill: None, over: tint(0, 0.0), edge: None, r: None, shine: None, deep: false, drop: None };

impl Face {
    pub fn round(&self, usual: f64) -> f64 {
        self.r.unwrap_or(usual)
    }

    /// `lit` is how much the mouse lights it up.
    pub fn draw(&self, c: &mut Canvas, b: Rect, usual: f64, lit: f64) {
        let r = self.round(usual);
        if let Some(color) = self.drop {
            c.shadow(b, r, 2.0, 4.0, color);
        }
        match &self.fill {
            Some(Paint::Flat(color)) => c.fill(b, r, color.mix(self.over, lit)),
            other => {
                if let Some(paint) = other {
                    c.paint(b, r, paint, None);
                }
                c.fill(b, r, self.over.fade(lit));
            }
        }
        if self.deep {
            for (i, a) in [0.5, 0.32, 0.18, 0.08].into_iter().enumerate() {
                let i = i as f64;
                let side = 1.0 + (r - i).max(0.0) * 0.5;
                c.fill(rect(b.x + side, b.y + 1.0 + i, b.w - 2.0 * side, 1.0), 0.0, tint(0, a));
            }
        }
        if let Some(color) = self.shine {
            c.fill(rect(b.x + 1.0 + r * 0.6, b.y + 1.0, b.w - 2.0 - r * 1.2, 1.0), 0.0, color);
        }
        if let Some(color) = self.edge {
            c.border(b, r, 1.0, color);
        }
    }
}

pub struct Theme {
    pub key: &'static str,
    pub name: &'static str,
    pub about: &'static str,
    // letters
    pub body: Style,
    pub strong: Style,
    pub small: Style,
    pub title: Style,
    pub item: Style,
    pub heading: Style, // the settings' own
    pub choice: Style,
    pub family: &'static str, // empty for Windows' own letters
    pub fancy: &'static str,
    pub fonts: &'static [&'static [u8]],
    // words
    pub ink: Color,
    pub name_ink: Color,
    pub title_ink: Color,
    pub quiet: Color, // buttons without a face
    pub loud: Color,  // and under the mouse
    pub soft: Color,
    pub hint: Color,
    pub item_ink: Color,
    pub quest_ink: Color,
    pub up: Color,
    pub bad: Color,
    pub marks: bool, // verdicts have drawn marks
    // things
    pub rule: (f64, Color, Option<Color>), // a line between parts: its height, and a second one under it
    pub edge: Color,
    pub over: Color,
    pub go: Color,
    pub ring: Color,
    pub main: Face, // Send, and other buttons that matter
    pub on_main: Color,
    pub plain: Face,
    pub field: Face,
    pub menu: Face,
    pub trough: Face,
    pub on: Face, // the choice that is on
    pub on_ink: Color,
    pub off_ink: Color,
    pub bubble: Color,
    pub newer: [Color; 4], // the update button and its arrow, and both under the mouse
    pub chosen: [Color; 2], // behind chosen words, and when the window isn't in use
    pub ground: Color, // of the settings
    pub card: Face,
    pub fresh: Color, // the card about an update
    pub notes: Color,
    pub good: Color,
    pub busy: Color,
    pub track: [Color; 2],
    pub knob: Color,
    pub sample: [Color; 3], // for the picker: inside, frame, button
    // the popup
    pub room: Room,
    pub bar: (f64, f64), // the line that runs out: how far in and up
    pub frame: fn(&mut Canvas, Rect),
    pub mark: fn(&mut Canvas, f64, f64, f64, f64),
}

/// How far a frame reaches out of the panel. The window is exactly that much larger.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Room {
    pub side: f64,
    pub top: f64,
    pub below: f64,
}

pub static THEMES: [Theme; 5] = [MIDNIGHT, GILDED, PARCHMENT, ARCANE, FORGE];

pub fn named(key: &str) -> &'static Theme {
    THEMES.iter().find(|t| t.key == key).unwrap_or(&THEMES[0])
}

impl Theme {
    /// The letters on buttons that don't matter most.
    pub fn button(&self) -> Style {
        if self.choice.bold { Style { bold: false, ..self.choice } } else { self.body }
    }

    /// The same for the model at the top of the popup.
    pub fn pick(&self) -> Style {
        if self.choice.bold { self.button() } else { self.small }
    }

    /// How round a button without a face is while the mouse lights it up.
    pub fn flat_round(&self) -> f64 {
        self.on.round(9.0).min(9.0)
    }
}

impl PartialEq for Theme {
    fn eq(&self, other: &Theme) -> bool {
        self.key == other.key
    }
}

impl std::fmt::Debug for Theme {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(self.name)
    }
}

const BLUE: Color = rgb(0x0078D7);
const SANS: &[u8] = include_bytes!("../../fonts/sans.ttf");
const SANS_BOLD: &[u8] = include_bytes!("../../fonts/sansbold.ttf");
const DOWN: f64 = 180.0;

// ---- Midnight ----

const MIDNIGHT: Theme = Theme {
    key: "midnight", name: "Midnight", about: "Plain and dark",
    body: style(14.0, false), strong: style(14.0, true), small: style(13.0, false), title: style(14.0, true), item: style(17.0, true),
    heading: style(20.0, true), choice: style(14.0, false), family: "", fancy: "", fonts: &[],
    ink: rgb(0xECEAF0), name_ink: rgb(0xECEAF0), title_ink: rgb(0xECEAF0), quiet: rgb(0xB7B3C0), loud: rgb(0xECEAF0), soft: rgb(0xB7B3C0), hint: rgb(0xA6A1AF),
    item_ink: rgb(0x7DB8FF), quest_ink: rgb(0xFFD36B), up: rgb(0x6FD3BF), bad: rgb(0xF0A08A), marks: false,
    rule: (1.0, rgb(0x38353F), None), edge: rgb(0x57525F), over: rgb(0x34313A), go: rgb(0x4FB8A5), ring: rgb(0x4FB8A5),
    main: Face { fill: Some(Paint::Flat(rgb(0x4FB8A5))), over: rgb(0x6BCBB9), ..FACE }, on_main: rgb(0x10211D),
    plain: Face { over: rgb(0x34313A), edge: Some(rgb(0x57525F)), ..FACE },
    field: Face { fill: Some(Paint::Flat(rgb(0x27252B))), over: rgb(0x27252B), edge: Some(rgb(0x57525F)), ..FACE },
    menu: Face { fill: Some(Paint::Flat(rgb(0x2A2830))), over: rgb(0x2A2830), edge: Some(rgb(0x57525F)), ..FACE },
    trough: Face { fill: Some(Paint::Flat(rgb(0x18161C))), over: rgb(0x18161C), ..FACE },
    on: Face { fill: Some(Paint::Flat(rgb(0x2C5A51))), over: rgb(0x2C5A51), ..FACE }, on_ink: rgb(0xFFFFFF), off_ink: rgb(0xCFCCD6),
    bubble: rgb(0x3A3643), newer: [rgb(0x24433D), rgb(0x8FD9CA), rgb(0x2F574F), rgb(0xD5F3EC)], chosen: [BLUE, rgb(0x57525F)],
    ground: rgb(0x18161C), card: Face { fill: Some(Paint::Flat(rgb(0x232128))), over: rgb(0x232128), ..FACE }, fresh: rgb(0x1F3631), notes: rgb(0xA9D5CB),
    good: rgb(0x4FB8A5), busy: rgb(0x6D6877), track: [rgb(0x5B5764), rgb(0x2F8F7E)], knob: rgb(0xFFFFFF),
    sample: [rgb(0x18161C), rgb(0x4A4652), rgb(0x4FB8A5)], room: Room { side: 0.0, top: 0.0, below: 0.0 }, bar: (0.0, 3.0), frame: midnight_frame, mark: midnight_mark,
};

fn midnight_frame(c: &mut Canvas, panel: Rect) {
    c.fill(panel, 16.0, rgb(0x18161C).fade(0.96));
    c.border(panel, 16.0, 1.0, rgb(0x4A4652));
}

fn midnight_mark(c: &mut Canvas, x: f64, y: f64, size: f64, strength: f64) {
    c.dot(x, y, 4.0 * size, rgb(0x4FB8A5).fade(strength));
}

// ---- what the others share ----

/// The strip with the title and buttons, part of the frame because it never changes.
fn head(c: &mut Canvas, panel: Rect, light: Color, dark: (f64, Color), lit: Color) {
    if light.a > 0.0 {
        c.fill(rect(panel.x + 1.0, panel.y + 1.0, panel.w - 2.0, 45.0), 0.0, light);
    }
    c.fill(rect(panel.x + 1.0, panel.y + 47.0 - dark.0, panel.w - 2.0, dark.0), 0.0, dark.1);
    c.fill(rect(panel.x + 1.0, panel.y + 47.0, panel.w - 2.0, 1.0), 0.0, lit);
}

/// The same drawing in all four corners. `out` is how far it sticks out.
fn corners(b: Rect, out: f64, k: f64, mut draw: impl FnMut(Place)) {
    for (x, kx) in [(b.x - out, k), (b.right() + out, -k)] {
        for (y, ky) in [(b.y - out, k), (b.bottom() + out, -k)] {
            draw(Place { x, y, kx, ky });
        }
    }
}

/// A mark's drawing, 14 units large, around its middle.
fn small(x: f64, y: f64, size: f64) -> Place {
    place(x - 7.0 * size, y - 7.0 * size, size)
}

// ---- Gilded ----

const GOLD: Stops = &[(0.0, rgb(0xF6DC92)), (0.16, rgb(0xC08C37)), (0.44, rgb(0x75491A)), (0.7, rgb(0xAA7830)), (1.0, rgb(0x462A0C))];
const CREST: Stops = &[(0.0, rgb(0xFFEEB4)), (0.45, rgb(0xCF9B41)), (1.0, rgb(0x6F4517))];
const GILDED_IN: Stops = &[(0.0, rgb(0x392D23)), (0.56, rgb(0x1F1813)), (1.0, rgb(0x14100C))];

const GILDED: Theme = Theme {
    key: "gilded", name: "Gilded", about: "Dark stone, gold frame",
    body: lined(16.0, false, 1.42), strong: lined(16.0, true, 1.42), small: lined(14.0, false, 1.42), title: fancy(18.0, 1.42), item: fancy(22.0, 1.3),
    heading: fancy(22.0, 1.42), choice: lined(15.0, true, 1.2), family: "Sagestone Sans", fancy: "Sagestone Gilded",
    fonts: &[SANS, SANS_BOLD, include_bytes!("../../fonts/gilded.ttf")],
    ink: rgb(0xF4EAD8), name_ink: rgb(0xFFD977), title_ink: rgb(0xFFD977), quiet: rgb(0xDCCAA4), loud: rgb(0xFFF4D6), soft: rgb(0xCFBD9B), hint: rgb(0xCFBD9B),
    item_ink: rgb(0x79BBFF), quest_ink: rgb(0xFFD977), up: rgb(0x8AE35C), bad: rgb(0xFF9479), marks: true,
    rule: (1.0, rgb(0x0E0A07), Some(rgb(0x57401F))), edge: rgb(0x83622F), over: tint(0xFFD977, 0.14), go: rgb(0xFFD977), ring: rgb(0xFFE7A0),
    main: Face {
        fill: Some(Paint::Slant(DOWN, &[(0.0, rgb(0xB83427)), (0.52, rgb(0x8A1B13)), (1.0, rgb(0x65100A))])), over: tint(0xFFB080, 0.2), edge: Some(rgb(0xDDB052)),
        r: Some(4.0), shine: Some(rgb(0xEA8A70)), drop: Some(tint(0, 0.6)), ..FACE
    }, on_main: rgb(0xFFE9AE),
    plain: Face {
        fill: Some(Paint::Slant(DOWN, &[(0.0, rgb(0x3F3226)), (1.0, rgb(0x2A211A))])), over: tint(0xFFD977, 0.14), edge: Some(rgb(0x83622F)), r: Some(4.0),
        shine: Some(rgb(0x6A5236)), ..FACE
    },
    field: Face { fill: Some(Paint::Flat(rgb(0x0E0B08))), over: rgb(0x0E0B08), edge: Some(rgb(0x83622F)), r: Some(4.0), deep: true, ..FACE },
    menu: Face { fill: Some(Paint::Flat(rgb(0x2B221B))), over: rgb(0x2B221B), edge: Some(rgb(0xA57A34)), r: Some(6.0), ..FACE },
    trough: Face { fill: Some(Paint::Flat(rgb(0x110D0A))), over: rgb(0x110D0A), r: Some(5.0), ..FACE },
    on: Face { fill: Some(Paint::Slant(DOWN, &[(0.0, rgb(0x86622A)), (1.0, rgb(0x604415))])), r: Some(4.0), ..FACE }, on_ink: rgb(0xFFF4D6), off_ink: rgb(0xDCCAA4),
    bubble: rgb(0x463828), newer: [rgb(0x4A3515), rgb(0xFFD977), rgb(0x63481D), rgb(0xFFF0C0)], chosen: [rgb(0x2B66A8), rgb(0x5A4C3B)],
    ground: rgb(0x1B1510), card: Face { fill: Some(Paint::Flat(rgb(0x282019))), over: rgb(0x282019), edge: Some(rgb(0x6B4E23)), r: Some(6.0), ..FACE },
    fresh: rgb(0x40301A), notes: rgb(0xF0DDB4), good: rgb(0x8AE35C), busy: rgb(0x8C7A5E), track: [rgb(0x5A4C3B), rgb(0xB08335)], knob: rgb(0xFFF4D6),
    sample: [rgb(0x1F1813), rgb(0xC99440), rgb(0xA3221A)], room: Room { side: 15.0, top: 31.0, below: 15.0 }, bar: (6.0, 5.0), frame: gilded_frame, mark: gilded_mark,
};

fn gilded_frame(c: &mut Canvas, panel: Rect) {
    let out = panel.grow(11.0);
    c.around(panel, |c| {
        c.paint(out.grow(2.0), 10.0, &Paint::Flat(rgb(0x241405)), None);
        c.paint(out, 8.0, &Paint::Slant(165.0, GOLD), None);
        c.border(out, 8.0, 4.0, rgb(0x67411A));
        c.border(out, 8.0, 1.0, rgb(0xFFEEBB));
        c.paint(panel.grow(2.0), 5.0, &Paint::Flat(rgb(0x241405)), None);
    });
    let stone = Grain { color: rgb(0xEEDDC2), strength: 0.16, across: 0.8, down: 0.8, seed: 3 };
    c.paint(panel, 3.0, &Paint::Round { at: (0.5, 0.0), reach: (1.3, 0.8), stops: GILDED_IN }, Some(&stone));
    head(c, panel, tint(0xFFDEA0, 0.06), (1.0, rgb(0x0E0A07)), rgb(0x674A20));
    c.border(panel, 3.0, 1.0, rgb(0x7E5B27));
    corners(out, 4.0, 44.0 / 48.0, |to| {
        c.draw("M1 47V13L13 1H47L40 10H19L10 19V40Z", to, &Paint::Flat(rgb(0x241405)));
        c.draw("M3.5 41V14L14 3.5H41L37 8H18L8 18V37Z", to, &Paint::Flat(rgb(0xDCAE4E)));
        c.draw("M4.5 39V14.5L14.5 4.5H39L38 5.8H15.2L5.8 15.2V37.8Z", to, &Paint::Flat(rgb(0xFFF0BD)));
    });
    let to = place(panel.x + panel.w / 2.0 - 74.0, out.y - 21.0, 1.0);
    let flat = |hex| Paint::Flat(rgb(hex));
    c.draw("M2 33C22 32 36 26 46 16C54 7 62 2 74 2S94 7 102 16C112 26 126 32 146 33Z", to, &flat(0x241405));
    c.draw("M12 31C29 29 40 24 49 15.5C57 8 64 5 74 5S91 8 99 15.5C108 24 119 29 136 31Z", to, &Paint::Slant(DOWN, CREST));
    c.draw_line("M30 29C41 26 48 21 54 15.5C61 9.5 67 8 74 8", to, 1.2, rgb(0xFFF3C8));
    c.draw("M74 8L86 19L74 30L62 19Z", to, &flat(0x241405));
    c.draw("M74 11L83 19L74 27L65 19Z", to, &flat(0xB3221F));
    c.draw("M74 11L83 19H65Z", to, &flat(0xF0705A));
    c.draw("M74 11L78 19H70Z", to, &flat(0xFFC4AE));
}

fn gilded_mark(c: &mut Canvas, x: f64, y: f64, size: f64, strength: f64) {
    let to = small(x, y, size);
    c.draw("M7 0.5L13.5 7L7 13.5L0.5 7Z", to, &Paint::Flat(rgb(0x3B0A08).fade(strength)));
    c.draw("M7 2.2L11.8 7L7 11.8L2.2 7Z", to, &Paint::Flat(rgb(0xC22A24).fade(strength)));
    c.draw("M7 2.2L11.8 7H2.2Z", to, &Paint::Flat(rgb(0xFF8F78).fade(strength)));
}

// ---- Parchment ----

const LEATHER: Stops = &[(0.0, rgb(0x7A4A2B)), (0.48, rgb(0x55311B)), (1.0, rgb(0x3A2011))];
const PAPER: Stops = &[(0.0, rgb(0xF3E4BE)), (0.66, rgb(0xEAD4A2)), (1.0, rgb(0xDBBD86))];

const PARCHMENT: Theme = Theme {
    key: "parchment", name: "Parchment", about: "Ink on paper, leather cover",
    body: lined(16.0, false, 1.42), strong: lined(16.0, true, 1.42), small: lined(14.0, false, 1.42), title: fancy(20.0, 1.42), item: fancy(25.0, 1.2),
    heading: fancy(24.0, 1.3), choice: lined(15.0, true, 1.2), family: "Sagestone Text", fancy: "Sagestone Parchment",
    fonts: &[include_bytes!("../../fonts/text.ttf"), include_bytes!("../../fonts/textbold.ttf"), include_bytes!("../../fonts/parchment.ttf")],
    ink: rgb(0x2F1D0E), name_ink: rgb(0x6D1C10), title_ink: rgb(0x6D1C10), quiet: rgb(0x573719), loud: rgb(0x2F1D0E), soft: rgb(0x5F4022), hint: rgb(0x5F4022),
    item_ink: rgb(0x1D4585), quest_ink: rgb(0x6A4300), up: rgb(0x24570F), bad: rgb(0x941E0E), marks: true,
    rule: (1.0, tint(0x5E3414, 0.34), None), edge: rgb(0x8A5C2C), over: tint(0x6D3C14, 0.14), go: rgb(0x8C2317), ring: rgb(0x8C2317),
    main: Face {
        fill: Some(Paint::Slant(DOWN, &[(0.0, rgb(0x9B2A1B)), (1.0, rgb(0x76190F))])), over: tint(0xFFB080, 0.18), edge: Some(rgb(0x4A0F08)), r: Some(4.0),
        shine: Some(rgb(0xD27A63)), drop: Some(tint(0x3C1908, 0.45)), ..FACE
    }, on_main: rgb(0xFFF0D2),
    plain: Face { fill: Some(Paint::Flat(rgb(0xF3E4BE))), over: rgb(0xE6CF9C), edge: Some(rgb(0x8A5C2C)), r: Some(4.0), drop: Some(tint(0x3C1908, 0.3)), ..FACE },
    field: Face { fill: Some(Paint::Flat(rgb(0xF8EFD6))), over: rgb(0xF8EFD6), edge: Some(rgb(0x8A5C2C)), r: Some(3.0), ..FACE },
    menu: Face { fill: Some(Paint::Flat(rgb(0xF5E9C9))), over: rgb(0xF5E9C9), edge: Some(rgb(0x7A4D22)), r: Some(4.0), ..FACE },
    trough: Face { fill: Some(Paint::Flat(rgb(0xD9BD87))), over: rgb(0xD9BD87), r: Some(4.0), ..FACE },
    on: Face { fill: Some(Paint::Flat(rgb(0x6B3F20))), over: rgb(0x6B3F20), r: Some(3.0), ..FACE }, on_ink: rgb(0xFFF0D2), off_ink: rgb(0x3F260F),
    bubble: rgb(0xD9BD87), newer: [rgb(0xD9BD87), rgb(0x6D1C10), rgb(0xCBA868), rgb(0x4A0F08)], chosen: [rgb(0xA9C2E6), rgb(0xD0BC94)],
    ground: rgb(0xEAD4A2), card: Face { fill: Some(Paint::Flat(rgb(0xF4E7C5))), over: rgb(0xF4E7C5), edge: Some(tint(0x6E421A, 0.55)), r: Some(5.0), ..FACE },
    fresh: rgb(0xF3D99A), notes: rgb(0x4A2C10), good: rgb(0x24570F), busy: rgb(0x9C7B4E), track: [rgb(0x9C7B4E), rgb(0x7B3F1C)], knob: rgb(0xFFF8E6),
    sample: [rgb(0xEAD4A2), rgb(0x5D371E), rgb(0x8C2317)], room: Room { side: 18.0, top: 18.0, below: 52.0 }, bar: (14.0, 6.0), frame: parchment_frame, mark: parchment_mark,
};

/// A box whose edges were torn by hand. Each edge keeps its shape while the popup grows.
fn torn(b: Rect) -> Vec<(f64, f64)> {
    let rough = |at: f64, side: u32| {
        let hash = |n: i64| {
            let v = (n as u32).wrapping_mul(0x9E37_79B1) ^ side.wrapping_mul(0x85EB_CA77);
            ((v ^ v >> 13).wrapping_mul(0xC2B2_AE3D) >> 12 & 0xFFF) as f64 / 2047.5 - 1.0
        };
        let wave = |long: f64| {
            let (cell, t) = ((at / long).floor(), (at / long).fract());
            let t = t * t * (3.0 - 2.0 * t);
            hash(cell as i64) * (1.0 - t) + hash(cell as i64 + 1) * t
        };
        1.9 * wave(17.0) + 1.1 * wave(5.0) + 0.6 * wave(2.3)
    };
    let steps = |long: f64| (0..=(long / 1.6) as usize).map(|i| i as f64 * 1.6);
    let mut line: Vec<(f64, f64)> = steps(b.w).map(|s| (b.x + s, b.y + rough(s, 1))).collect();
    line.extend(steps(b.h).map(|s| (b.right() + rough(s, 2), b.y + s)));
    line.extend(steps(b.w).map(|s| (b.x + s, b.bottom() + rough(s, 3))).collect::<Vec<_>>().into_iter().rev());
    line.extend(steps(b.h).map(|s| (b.x + rough(s, 4), b.y + s)).collect::<Vec<_>>().into_iter().rev());
    line
}

fn parchment_frame(c: &mut Canvas, panel: Rect) {
    let out = panel.grow(14.0);
    let flat = |hex| Paint::Flat(rgb(hex));
    let hide = Grain { color: rgb(0x5D4026), strength: 0.8, across: 0.5, down: 0.5, seed: 7 };
    c.around(panel.grow(-3.0), |c| {
        c.paint(out.grow(1.0), 10.0, &flat(0x241206), None);
        c.paint(out, 9.0, &Paint::Slant(165.0, LEATHER), Some(&hide));
    });
    c.fill(rect(out.x + 8.0, out.y, out.w - 16.0, 1.0), 0.0, rgb(0xA8754E));
    // the ribbon hangs out below
    let to = place(out.x + 46.0, out.bottom() - 14.0, 1.0);
    c.draw("M1 0H25V52L13 41L1 52Z", to, &flat(0x3A0C07));
    c.draw("M3 0H23V46.5L13 37.5L3 46.5Z", to, &flat(0x8C2317));
    c.draw("M3 0H8V42.5L3 46.5Z", to, &flat(0xB13C2A));
    // stitches
    let (seam, thread) = (out.grow(-5.0), tint(0xCFA574, 0.7));
    for i in 0..((seam.w - 12.0) / 8.0) as usize {
        let x = seam.x + 8.0 + i as f64 * 8.0;
        c.fill(rect(x, seam.y, 5.0, 1.5), 0.0, thread);
        c.fill(rect(x, seam.bottom() - 1.5, 5.0, 1.5), 0.0, thread);
    }
    for i in 0..((seam.h - 12.0) / 8.0) as usize {
        let y = seam.y + 8.0 + i as f64 * 8.0;
        c.fill(rect(seam.x, y, 1.5, 5.0), 0.0, thread);
        c.fill(rect(seam.right() - 1.5, y, 1.5, 5.0), 0.0, thread);
    }
    let mut sheet = torn(panel.grow(2.0));
    sheet.iter_mut().for_each(|p| p.1 += 2.0);
    c.around(panel.grow(-6.0), |c| c.shape_of(&sheet, &Paint::Flat(tint(0x2A1508, 0.55)), None));
    sheet.iter_mut().for_each(|p| p.1 -= 2.0);
    let fibres = Grain { color: rgb(0xB89356), strength: 0.3, across: 0.012, down: 0.35, seed: 5 };
    c.shape_of(&sheet, &Paint::Round { at: (0.45, 0.38), reach: (1.1, 1.1), stops: PAPER }, Some(&fibres));
    head(c, panel, tint(0, 0.0), (1.0, tint(0x5E3414, 0.5)), tint(0, 0.0));
    corners(out, 3.0, 38.0 / 48.0, |to| {
        c.draw("M0 0H42C29 5 21 11 17 17S5 29 0 42Z", to, &flat(0x2B1709));
        c.draw("M1.5 1.5H37C26 5.5 19.5 10 15.5 15.5S5.5 26 1.5 37Z", to, &flat(0xC4954A));
        c.draw_line("M2.5 2.5H33C24 6 17 10 14 14", to, 1.0, rgb(0xF3DBA0));
        let at = |x: f64, y: f64| (to.x + x * to.kx, to.y + y * to.ky);
        c.dot(at(9.5, 9.5).0, at(9.5, 9.5).1, 2.6, rgb(0x5A3913));
        c.dot(at(9.0, 9.0).0, at(9.0, 9.0).1, 1.4, rgb(0xF3DBA0));
    });
}

fn parchment_mark(c: &mut Canvas, x: f64, y: f64, size: f64, strength: f64) {
    let wax = "M7 0.8C9 0.3 10.3 1.8 11.6 2.9C13.3 4.2 13.5 6 12.9 7.7C13.1 9.8 11.7 11.2 10 11.9C8.6 13.3 6.6 13.5 5.1 12.7C3 12.6 1.5 11.2 1.2 9.3C0.2 7.6 0.5 5.5 1.7 4.2C2.5 2.2 4.8 0.6 7 0.8Z";
    c.draw(wax, small(x, y, size), &Paint::Flat(rgb(0x8C2317).fade(strength)));
    c.circle(x, y, 3.2 * size, 1.2 * size, None, rgb(0xE2937D).fade(strength));
}

// ---- Arcane ----

const SILVER: Stops = &[(0.0, rgb(0xF2F5FF)), (0.24, rgb(0xA9B3D3)), (0.52, rgb(0x59628C)), (0.78, rgb(0xC3CCE6)), (1.0, rgb(0x6A7299))];
const NIGHT: Stops = &[(0.0, rgb(0x252A5E)), (0.48, rgb(0x181B43)), (1.0, rgb(0x101230))];

const ARCANE: Theme = Theme {
    key: "arcane", name: "Arcane", about: "Night sky, silver and moons",
    body: lined(16.0, false, 1.42), strong: lined(16.0, true, 1.42), small: lined(14.0, false, 1.42), title: fancy(15.0, 1.42), item: fancy(18.0, 1.4),
    heading: fancy(20.0, 1.42), choice: lined(15.0, true, 1.2), family: "Sagestone Sans", fancy: "Sagestone Arcane",
    fonts: &[SANS, SANS_BOLD, include_bytes!("../../fonts/arcane.ttf")],
    ink: rgb(0xEEF0FF), name_ink: rgb(0xF4EFD8), title_ink: rgb(0xF4EFD8), quiet: rgb(0xCDD3F0), loud: rgb(0xFFFFFF), soft: rgb(0xC2C9EA), hint: rgb(0xC2C9EA),
    item_ink: rgb(0xDCB0FF), quest_ink: rgb(0xFFDF94), up: rgb(0x8CF0C6), bad: rgb(0xFFA9C0), marks: true,
    rule: (1.0, rgb(0x0F1233), Some(rgb(0x3A427C))), edge: rgb(0x6A75B5), over: tint(0xCDD3F0, 0.16), go: rgb(0xF4EFD8), ring: rgb(0xF4EFD8),
    main: Face {
        fill: Some(Paint::Slant(DOWN, &[(0.0, rgb(0xFFFFFF)), (0.6, rgb(0xC3CCEA)), (1.0, rgb(0xA4AFD6))])), over: tint(0xFFFFFF, 0.4), edge: Some(rgb(0xFFFFFF)),
        r: Some(19.0), drop: Some(tint(0x04061E, 0.6)), ..FACE
    }, on_main: rgb(0x171A44),
    plain: Face { fill: Some(Paint::Flat(rgb(0x232857))), over: rgb(0x343A72), edge: Some(rgb(0x6A75B5)), r: Some(17.0), ..FACE },
    field: Face { fill: Some(Paint::Flat(rgb(0x0C0E26))), over: rgb(0x0C0E26), edge: Some(rgb(0x6A75B5)), r: Some(19.0), deep: true, ..FACE },
    menu: Face { fill: Some(Paint::Flat(rgb(0x1D214E))), over: rgb(0x1D214E), edge: Some(rgb(0x7F8AC6)), r: Some(16.0), ..FACE },
    trough: Face { fill: Some(Paint::Flat(rgb(0x0D1029))), over: rgb(0x0D1029), r: Some(19.0), ..FACE },
    on: Face { fill: Some(Paint::Flat(rgb(0xDFE5F8))), over: rgb(0xDFE5F8), r: Some(16.0), ..FACE }, on_ink: rgb(0x171A44), off_ink: rgb(0xCDD3F0),
    bubble: rgb(0x323879), newer: [rgb(0x2C3270), rgb(0xF4EFD8), rgb(0x3E4690), rgb(0xFFFFFF)], chosen: [rgb(0x4C5FC4), rgb(0x4C5488)],
    ground: rgb(0x141739), card: Face { fill: Some(Paint::Flat(rgb(0x1F2450))), over: rgb(0x1F2450), edge: Some(rgb(0x444D8C)), r: Some(16.0), ..FACE },
    fresh: rgb(0x2C3270), notes: rgb(0xDFE4FF), good: rgb(0x8CF0C6), busy: rgb(0x7F88BE), track: [rgb(0x4C5488), rgb(0xA9B6E6)], knob: rgb(0xFFFFFF),
    sample: [rgb(0x181B43), rgb(0xB4BDDB), rgb(0xF4EFD8)], room: Room { side: 8.0, top: 15.0, below: 8.0 }, bar: (17.0, 4.0), frame: arcane_frame, mark: arcane_mark,
};

fn arcane_frame(c: &mut Canvas, panel: Rect) {
    let out = panel.grow(5.0);
    let flat = |hex| Paint::Flat(rgb(hex));
    c.around(rect(panel.x, panel.y + 20.0, panel.w, panel.h - 40.0), |c| {
        c.paint(out.grow(2.0), 24.0, &flat(0x0C1024), None);
        c.paint(out, 22.0, &Paint::Slant(160.0, SILVER), None);
        c.paint(panel.grow(2.0), 19.0, &flat(0x0C1024), None);
    });
    c.paint(panel, 17.0, &Paint::Slant(DOWN, NIGHT), None);
    head(c, panel, tint(0, 0.0), (1.0, rgb(0x0E1130)), rgb(0x444D8C));
    // orbits, cut off at the corner
    let (x, y) = (panel.right() - 300.0, panel.bottom() - 200.0);
    c.clipped(rect(panel.x, panel.y + 48.0, panel.w, panel.h - 48.0), |c| c.clipped_round(panel, 17.0, |c| {
        let (line, stone) = (tint(0xB9C4FF, 0.2), tint(0xC9D2EA, 0.55));
        for r in [62.0, 104.0, 148.0] {
            c.circle(x + 262.0, y + 212.0, r, 1.3, None, line);
        }
        c.circle(x + 262.0, y + 212.0, 192.0, 1.6, Some(110), line);
        for (dx, dy, r) in [(203.0, 194.0, 4.0), (293.0, 112.0, 5.5), (139.0, 130.0, 3.5)] {
            c.dot(x + dx, y + dy, r, stone);
        }
    }));
    c.border(panel, 17.0, 1.0, rgb(0x4D5698));
    // the moon's phases along the top
    let (x, y) = (panel.x + panel.w / 2.0, out.y + 1.0);
    c.fill(rect(x - 66.0, y - 4.5, 132.0, 9.0), 4.5, rgb(0x0C1024));
    let (moon, rim) = (rgb(0xF4EFD8), rgb(0xC9D2EA));
    for (at, r) in [(-48.0, 5.0), (-24.0, 6.0), (24.0, 6.0), (48.0, 5.0)] {
        let side = if at < 0.0 { 1.0 } else { -1.0 };
        c.dot(x + at, y, r + 1.5, rgb(0x0C1024));
        let to = Place { x: x + at, y, kx: r * side, ky: r };
        let shape = if r > 5.5 { "M0 -1C0.55 -1 1 -0.55 1 0S0.55 1 0 1Z" } else { "M0 -1C0.55 -1 1 -0.55 1 0S0.55 1 0 1C0.3 0.6 0.4 0.3 0.4 0S0.3 -0.6 0 -1Z" };
        c.draw(shape, to, &Paint::Flat(moon));
        c.circle(x + at, y, r, 1.2, None, rim);
    }
    c.dot(x, y, 10.0, rgb(0x0C1024));
    c.dot(x, y, 8.5, moon);
    c.dot(x - 2.5, y - 2.0, 1.8, rgb(0xD9D1AE));
    c.dot(x + 2.8, y + 2.5, 1.3, rgb(0xD9D1AE));
}

fn arcane_mark(c: &mut Canvas, x: f64, y: f64, size: f64, strength: f64) {
    c.draw("M7 0L8.7 5.3L14 7L8.7 8.7L7 14L5.3 8.7L0 7L5.3 5.3Z", small(x, y, size), &Paint::Flat(rgb(0xF4EFD8).fade(strength)));
}

// ---- Forge ----

/// Iron that warms up towards the fire under it.
const PLATE: Stops = &[(0.0, rgb(0x7B746E)), (0.14, rgb(0x4A4541)), (0.6, rgb(0x312D2A)), (0.86, rgb(0x3D2F27)), (1.0, rgb(0x6E3419))];
const FORGE_IN: Stops = &[(0.0, rgb(0x2C2825)), (0.62, rgb(0x1E1A18)), (1.0, rgb(0x2A1710))];

const FORGE: Theme = Theme {
    key: "forge", name: "Forge", about: "Riveted iron over embers",
    body: lined(16.0, false, 1.42), strong: lined(16.0, true, 1.42), small: lined(14.0, false, 1.42), title: fancy(19.0, 1.2), item: fancy(24.0, 1.2),
    heading: fancy(24.0, 1.2), choice: lined(15.0, true, 1.2), family: "Sagestone Sans", fancy: "Sagestone Forge",
    fonts: &[SANS, SANS_BOLD, include_bytes!("../../fonts/forge.ttf")],
    ink: rgb(0xF1E9E0), name_ink: rgb(0xFFB766), title_ink: rgb(0xFFB766), quiet: rgb(0xD8CABC), loud: rgb(0xFFE6CC), soft: rgb(0xCABBAC), hint: rgb(0xCABBAC),
    item_ink: rgb(0x8BC6FF), quest_ink: rgb(0xFFC777), up: rgb(0x9BE676), bad: rgb(0xFF9379), marks: true,
    rule: (2.0, rgb(0x110E0C), Some(rgb(0x463D35))), edge: rgb(0x6B5E52), over: tint(0xFFB766, 0.14), go: rgb(0xFFA24A), ring: rgb(0xFFC46B),
    main: Face {
        fill: Some(Paint::Slant(DOWN, &[(0.0, rgb(0xFFAE47)), (0.5, rgb(0xF07F2C)), (1.0, rgb(0xDC6118))])), over: tint(0xFFE0A0, 0.28), edge: Some(rgb(0xFFCF8A)),
        r: Some(2.0), drop: Some(tint(0, 0.6)), ..FACE
    }, on_main: rgb(0x220B02),
    plain: Face {
        fill: Some(Paint::Slant(DOWN, &[(0.0, rgb(0x48413C)), (1.0, rgb(0x332E2A))])), over: tint(0xFFB766, 0.14), edge: Some(rgb(0x6B5E52)), r: Some(2.0),
        shine: Some(rgb(0x6C635B)), ..FACE
    },
    field: Face { fill: Some(Paint::Flat(rgb(0x120E0C))), over: rgb(0x120E0C), edge: Some(rgb(0x6B5E52)), r: Some(2.0), deep: true, ..FACE },
    menu: Face { fill: Some(Paint::Flat(rgb(0x2B2622))), over: rgb(0x2B2622), edge: Some(rgb(0x7A6C5F)), r: Some(3.0), ..FACE },
    trough: Face { fill: Some(Paint::Flat(rgb(0x120E0C))), over: rgb(0x120E0C), r: Some(3.0), ..FACE },
    on: Face { fill: Some(Paint::Slant(DOWN, &[(0.0, rgb(0x6B6058)), (1.0, rgb(0x4D443D))])), r: Some(2.0), ..FACE }, on_ink: rgb(0xFFD9A6), off_ink: rgb(0xD8CABC),
    bubble: rgb(0x443B34), newer: [rgb(0x4A2A14), rgb(0xFFB766), rgb(0x63381A), rgb(0xFFD9A6)], chosen: [rgb(0x2B66A8), rgb(0x574D45)],
    ground: rgb(0x1C1816), card: Face { fill: Some(Paint::Flat(rgb(0x2A2521))), over: rgb(0x2A2521), edge: Some(rgb(0x51473F)), r: Some(3.0), ..FACE },
    fresh: rgb(0x3E2716), notes: rgb(0xF0CFAE), good: rgb(0x9BE676), busy: rgb(0x8C7D70), track: [rgb(0x574D45), rgb(0xC9581A)], knob: rgb(0xF6EEE6),
    sample: [rgb(0x221E1B), rgb(0x7B746E), rgb(0xEE7424)], room: Room { side: 16.0, top: 16.0, below: 20.0 }, bar: (13.0, 5.0), frame: forge_frame, mark: forge_mark,
};

fn forge_frame(c: &mut Canvas, panel: Rect) {
    let out = rect(panel.x - 15.0, panel.y - 15.0, panel.w + 30.0, panel.h + 34.0);
    let flat = |hex| Paint::Flat(rgb(hex));
    let cast = Grain { color: rgb(0x382E2A), strength: 0.9, across: 0.35, down: 0.35, seed: 11 };
    c.around(rect(panel.x, panel.y + 14.0, panel.w, panel.h - 28.0), |c| {
        c.cut(out, 19.0, &flat(0x0F0C0A), None);
        c.cut(out.grow(-2.0), 18.0, &Paint::Slant(DOWN, PLATE), Some(&cast));
        c.cut(panel.grow(2.0), 13.0, &flat(0x0F0C0A), None);
    });
    let iron = Grain { color: rgb(0xDDD5CD), strength: 0.2, across: 0.11, down: 0.13, seed: 9 };
    c.cut(panel, 12.0, &Paint::Slant(DOWN, FORGE_IN), Some(&iron));
    c.fill(rect(panel.x, panel.y + 12.0, panel.w, 33.0), 0.0, tint(0xFFFFFF, 0.04));
    head(c, panel, tint(0, 0.0), (2.0, rgb(0x0F0C0A)), rgb(0x4F463E));
    for (x, y) in [(36.0, 7.0), (7.0, 36.0), (7.0, out.h - 40.0)] {
        for x in [out.x + x, out.right() - x] {
            let y = out.y + y;
            c.dot(x, y, 5.0, rgb(0x0F0C0A));
            c.dot(x, y, 3.7, rgb(0x8D857D));
            c.dot(x - 1.0, y - 1.2, 1.5, rgb(0xE6DFD7));
        }
    }
}

fn forge_mark(c: &mut Canvas, x: f64, y: f64, size: f64, strength: f64) {
    let to = small(x, y, size);
    c.draw("M4 1.5L9.5 0.8L13 5L12.3 10.3L7.8 13.3L2.5 11.8L0.8 6.3Z", to, &Paint::Flat(rgb(0x1A0B05).fade(strength)));
    c.draw("M4.7 3L9 2.4L11.5 5.5L10.9 9.5L7.5 11.7L3.5 10.5L2.3 6.5Z", to, &Paint::Flat(rgb(0xE8581A).fade(strength)));
    c.draw("M5.5 4.3L8.4 4L9.6 6.2L7.2 7.6L4.6 6.8Z", to, &Paint::Flat(rgb(0xFFD083).fade(strength)));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn light(c: Color) -> f64 {
        let part = |v: u8| { let v = v as f64 / 255.0; if v <= 0.03928 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) } };
        0.2126 * part(c.r) + 0.7152 * part(c.g) + 0.0722 * part(c.b)
    }

    fn worst(ink: Color, on: Paint) -> f64 {
        let grounds = match on { Paint::Flat(c) => vec![c], Paint::Slant(_, stops) | Paint::Round { stops, .. } => stops.iter().map(|s| s.1).collect() };
        grounds.into_iter().map(|g| { let (a, b) = (light(ink), light(g)); (a.max(b) + 0.05) / (a.min(b) + 0.05) }).fold(99.0, f64::min)
    }

    #[test]
    fn everything_can_be_read() {
        let panels = [Paint::Flat(rgb(0x18161C)), Paint::Slant(DOWN, GILDED_IN), Paint::Slant(DOWN, PAPER), Paint::Slant(DOWN, NIGHT), Paint::Slant(DOWN, FORGE_IN)];
        for (t, panel) in THEMES.iter().zip(panels) {
            let face = |f: &Face| f.fill.unwrap();
            let mut pairs = vec![("send", t.on_main, face(&t.main)), ("on", t.on_ink, face(&t.on)), ("off", t.off_ink, face(&t.trough)), ("hint", t.hint, face(&t.field)),
                ("typed", t.ink, face(&t.field)), ("bubble", t.ink, Paint::Flat(t.bubble)), ("notes", t.notes, Paint::Flat(t.fresh)), ("chosen", t.ink, Paint::Flat(t.chosen[0]))];
            for (name, ink) in [("ink", t.ink), ("name", t.name_ink), ("title", t.title_ink), ("quiet", t.quiet), ("soft", t.soft), ("bad", t.bad)] {
                pairs.extend([(name, ink, panel), (name, ink, face(&t.card)), (name, ink, Paint::Flat(t.ground)), (name, ink, face(&t.menu))]);
            }
            pairs.extend([("item", t.item_ink, panel), ("quest", t.quest_ink, panel), ("up", t.up, panel)]);
            for (name, ink, on) in pairs {
                let ratio = worst(ink, on);
                let least = if name == "chosen" { 3.0 } else { 4.5 };
                assert!(ratio >= least, "{t:?}: {name} has {ratio:.2}");
            }
        }
    }

    #[test]
    fn the_window_is_as_large_as_what_is_drawn() {
        const AROUND: f64 = 60.0;
        for t in &THEMES {
            for scale in [1.0, 1.25, 1.5, 2.0] {
                let (w, h) = (((412.0 + 2.0 * AROUND) * scale) as i32, ((300.0 + 2.0 * AROUND) * scale) as i32);
                let (mut pixels, mut shadows) = (vec![0u32; (w * h) as usize], Vec::new());
                let mut c = Canvas::new(&mut pixels, w, h, scale, &mut shadows);
                (c.dx, c.dy) = (AROUND, AROUND);
                (t.frame)(&mut c, rect(0.0, 0.0, 412.0, 300.0));
                let drawn: Vec<(i32, i32)> = (0..w * h).filter(|i| pixels[*i as usize] >> 24 > 0).map(|i| (i % w, i / w)).collect();
                let (left, right) = (drawn.iter().map(|p| p.0).min().unwrap(), drawn.iter().map(|p| p.0).max().unwrap() + 1);
                let (top, bottom) = (drawn[0].1, drawn[drawn.len() - 1].1 + 1);
                let out = |from: f64, to: f64| (to - from) / scale;
                let edge = AROUND * scale;
                let sizes = [(t.room.side, out(left as f64, edge)), (t.room.side, out((AROUND + 412.0) * scale, right as f64)),
                    (t.room.top, out(top as f64, edge)), (t.room.below, out((AROUND + 300.0) * scale, bottom as f64))];
                for (room, drawn) in sizes {
                    assert!(drawn <= room + 0.01 && room - drawn < 2.0, "{t:?} at {scale}: room is {room}, drawn is {drawn:.2}, all: {sizes:?}");
                }
            }
        }
    }

    #[test]
    fn an_unknown_theme_is_the_usual_one() {
        assert_eq!(THEMES.each_ref().map(|t| t.key), crate::store::THEMES);
        assert_eq!((named("forge").name, named("Dark").name, named("").name), ("Forge", "Midnight", "Midnight"));
    }
}
