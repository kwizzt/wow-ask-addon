//! Paints rounded shapes and shadows straight into memory. The graphics card is left to the game.

use std::cell::RefCell;
use std::rc::Rc;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: f32,
}

pub const fn rgb(hex: u32) -> Color {
    Color { r: (hex >> 16) as u8, g: (hex >> 8) as u8, b: hex as u8, a: 1.0 }
}

/// See-through, from 0 to 1.
pub const fn tint(hex: u32, a: f32) -> Color {
    Color { a, ..rgb(hex) }
}

impl Color {
    pub fn fade(self, by: f64) -> Color {
        Color { a: self.a * by as f32, ..self }
    }

    pub fn mix(self, other: Color, t: f64) -> Color {
        let part = |a: u8, b: u8| (a as f64 + (b as f64 - a as f64) * t).round() as u8;
        Color { r: part(self.r, other.r), g: part(self.g, other.g), b: part(self.b, other.b), a: self.a + (other.a - self.a) * t as f32 }
    }
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

pub const fn rect(x: f64, y: f64, w: f64, h: f64) -> Rect {
    Rect { x, y, w, h }
}

impl Rect {
    pub fn right(self) -> f64 {
        self.x + self.w
    }

    pub fn bottom(self) -> f64 {
        self.y + self.h
    }

    pub fn has(self, x: f64, y: f64) -> bool {
        x >= self.x && x < self.right() && y >= self.y && y < self.bottom()
    }

    pub fn grow(self, by: f64) -> Rect {
        rect(self.x - by, self.y - by, self.w + 2.0 * by, self.h + 2.0 * by)
    }

    pub fn meet(self, o: Rect) -> Rect {
        let (x, y) = (self.x.max(o.x), self.y.max(o.y));
        rect(x, y, (self.right().min(o.right()) - x).max(0.0), (self.bottom().min(o.bottom()) - y).max(0.0))
    }
}

/// A rounded box in real pixels.
#[derive(Clone, Copy)]
struct Shape {
    cx: f32,
    cy: f32,
    hw: f32,
    hh: f32,
    r: f32,
}

impl Shape {
    fn new(b: Rect, r: f64) -> Shape {
        let r = r.clamp(0.0, b.w.min(b.h) / 2.0);
        Shape { cx: (b.x + b.w / 2.0) as f32, cy: (b.y + b.h / 2.0) as f32, hw: (b.w / 2.0) as f32, hh: (b.h / 2.0) as f32, r: r as f32 }
    }

    /// How much of a pixel the shape covers, 0 to 1.
    fn cover(&self, x: i32, y: i32) -> f32 {
        let qx = (x as f32 + 0.5 - self.cx).abs() - self.hw + self.r;
        let qy = (y as f32 + 0.5 - self.cy).abs() - self.hh + self.r;
        let d = if qx > 0.0 && qy > 0.0 { (qx * qx + qy * qy).sqrt() } else { qx.max(qy) } - self.r;
        (0.5 - d).clamp(0.0, 1.0)
    }
}

pub type Stops = &'static [(f32, Color)];

/// What a shape is filled with. Gradients are measured on the box they fill.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Paint {
    Flat(Color),
    Slant(f64, Stops), // the direction in degrees, as in CSS: 180 goes down
    Round { at: (f64, f64), reach: (f64, f64), stops: Stops },
}

/// A fine pattern over a fill, such as stone or paper: smooth noise, stretched as wanted.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Grain {
    pub color: Color,
    pub strength: f32,
    pub across: f64, // waves in a unit
    pub down: f64,
    pub seed: u32,
}

const TILE: (usize, usize) = (512, 256); // real pixels, after which the pattern repeats

impl Grain {
    /// How strongly the pattern shows at each pixel. Worked out once for each screen scale.
    fn tile(&self, scale: f64) -> Rc<Vec<u8>> {
        thread_local!(static MADE: RefCell<Vec<((Grain, u64), Rc<Vec<u8>>)>> = const { RefCell::new(Vec::new()) });
        let key = (*self, scale.to_bits());
        MADE.with(|made| {
            let mut made = made.borrow_mut();
            if let Some((_, tile)) = made.iter().find(|(k, _)| *k == key) {
                return tile.clone();
            }
            if made.len() > 3 {
                made.remove(0);
            }
            made.push((key, Rc::new(self.weave(scale))));
            made[made.len() - 1].1.clone()
        })
    }

    fn weave(&self, scale: f64) -> Vec<u8> {
        let mix = |x: u32, y: u32, z: u32| {
            let mut v = x.wrapping_mul(0x9E37_79B1) ^ y.wrapping_mul(0x85EB_CA77) ^ z.wrapping_mul(0xC2B2_AE3D) ^ self.seed.wrapping_mul(0x27D4_EB2F);
            v = (v ^ v >> 15).wrapping_mul(0x2C1B_3C6D);
            v = (v ^ v >> 12).wrapping_mul(0x297A_2D39);
            v ^ v >> 15
        };
        let smooth = |t: f32| t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
        let mut sum = vec![0f32; TILE.0 * TILE.1];
        for octave in 0..3u32 {
            let part = (1u32 << octave) as f32;
            let cells = |waves: f64, size: usize| ((waves * size as f64 / scale * part as f64).round() as u32).clamp(1, size as u32);
            let (nx, ny) = (cells(self.across, TILE.0), cells(self.down, TILE.1));
            let slopes: Vec<(f32, f32)> = (0..ny).flat_map(|y| (0..nx).map(move |x| (x, y))).map(|(x, y)| {
                let angle = mix(x, y, octave) as f32 / u32::MAX as f32 * std::f32::consts::TAU;
                angle.sin_cos()
            }).collect();
            let columns: Vec<(usize, usize, f32, f32)> = (0..TILE.0).map(|x| {
                let at = (x as f32 + 0.5) * nx as f32 / TILE.0 as f32;
                let cell = at as usize;
                (cell, (cell + 1) % nx as usize, at - cell as f32, smooth(at - cell as f32))
            }).collect();
            for y in 0..TILE.1 {
                let at = (y as f32 + 0.5) * ny as f32 / TILE.1 as f32;
                let (cell, fy) = (at as usize, at - (at as usize) as f32);
                let (upper, lower) = (cell * nx as usize, (cell + 1) % ny as usize * nx as usize);
                let ey = smooth(fy);
                for (x, (left, right, fx, ex)) in columns.iter().enumerate() {
                    let dot = |g: (f32, f32), dx: f32, dy: f32| g.0 * dx + g.1 * dy;
                    let a = dot(slopes[upper + left], *fx, fy);
                    let b = dot(slopes[upper + right], fx - 1.0, fy);
                    let c = dot(slopes[lower + left], *fx, fy - 1.0);
                    let d = dot(slopes[lower + right], fx - 1.0, fy - 1.0);
                    let (top, bottom) = (a + (b - a) * ex, c + (d - c) * ex);
                    sum[y * TILE.0 + x] += (top + (bottom - top) * ey) / part;
                }
            }
        }
        sum.iter().map(|v| (((v + 1.0) / 2.0 - 0.42) * self.strength * 255.0).clamp(0.0, 255.0) as u8).collect()
    }
}

fn whole(c: Color) -> u32 {
    0xFF00_0000 | (c.r as u32) << 16 | (c.g as u32) << 8 | c.b as u32
}

/// A fill worked out for one place on the screen.
struct Shade {
    flat: bool,
    steps: Vec<u32>, // 256 of them
    round: bool,
    at: (f32, f32), // where it starts, or its middle
    by: (f32, f32), // how far one pixel goes along it
}

impl Shade {
    fn new(paint: &Paint, b: Rect) -> Shade {
        let stops = match paint {
            Paint::Flat(color) => return Shade { flat: true, steps: vec![whole(*color)], round: false, at: (0.0, 0.0), by: (0.0, 0.0) },
            Paint::Slant(_, stops) | Paint::Round { stops, .. } => stops,
        };
        let steps = (0..256).map(|i| {
            let t = i as f32 / 255.0;
            let next = stops.iter().position(|(at, _)| *at >= t).unwrap_or(stops.len() - 1);
            let ((from, a), (to, b)) = (stops[next.saturating_sub(1)], stops[next]);
            let color = if to > from { a.mix(b, ((t - from) / (to - from)).clamp(0.0, 1.0) as f64) } else { b };
            whole(color)
        }).collect();
        let (cx, cy) = (b.x + b.w / 2.0, b.y + b.h / 2.0);
        match paint {
            Paint::Round { at, reach, .. } => Shade {
                flat: false, steps, round: true, at: ((b.x + b.w * at.0) as f32, (b.y + b.h * at.1) as f32),
                by: ((255.0 / (b.w * reach.0)) as f32, (255.0 / (b.h * reach.1)) as f32),
            },
            Paint::Slant(degrees, _) => {
                let (sin, cos) = degrees.to_radians().sin_cos();
                let (dx, dy) = (if sin.abs() < 1e-9 { 0.0 } else { sin }, -cos);
                let long = (b.w * dx).abs() + (b.h * dy).abs();
                Shade { flat: false, steps, round: false, at: ((cx - dx * long / 2.0) as f32, (cy - dy * long / 2.0) as f32), by: ((dx * 255.0 / long) as f32, (dy * 255.0 / long) as f32) }
            }
            Paint::Flat(_) => unreachable!(),
        }
    }

    fn step(&self, x: i32, y: i32) -> u32 {
        let (dx, dy) = ((x as f32 + 0.5 - self.at.0) * self.by.0, (y as f32 + 0.5 - self.at.1) * self.by.1);
        let t = if self.round { (dx * dx + dy * dy).sqrt() } else { dx + dy };
        self.steps[(t.clamp(0.0, 255.0) + 0.5) as usize]
    }

    /// Paints a stretch of a row, from the pixel at `x`. `places` is room to work in.
    fn run(&self, line: &mut [u32], x: i32, y: i32, same: Option<u32>, grain: Option<(&[u8], u32)>, places: &mut Vec<u8>) {
        if let Some(c) = same {
            line.fill(c);
        } else {
            // First how far along the fill each pixel is, in a loop simple enough to do several at once.
            let (dx, dy) = ((x as f32 + 0.5 - self.at.0) * self.by.0, (y as f32 + 0.5 - self.at.1) * self.by.1);
            places.clear();
            if self.round {
                let down = dy * dy;
                places.extend((0..line.len() as i32).map(|i| { let across = dx + i as f32 * self.by.0; ((across * across + down).sqrt() + 0.5) as u8 }));
            } else {
                places.extend((0..line.len() as i32).map(|i| (dx + dy + i as f32 * self.by.0 + 0.5) as u8));
            }
            line.iter_mut().zip(places.iter()).for_each(|(p, at)| *p = self.steps[*at as usize]);
        }
        let Some((tile, ink)) = grain else { return };
        let row = &tile[(y as usize % TILE.1) * TILE.0..][..TILE.0];
        let (ink_rb, ink_g) = (ink & 0xFF00FF, ink >> 8 & 255);
        let mut at = x as usize % TILE.0;
        let mut rest = line;
        while !rest.is_empty() {
            let (now, later) = rest.split_at_mut(rest.len().min(TILE.0 - at));
            for (p, g) in now.iter_mut().zip(&row[at..]) {
                // Red and blue are far enough apart to be mixed in one go.
                let g = *g as u32 + (*g as u32 >> 7);
                let rb = ((*p & 0xFF00FF) * (256 - g) + ink_rb * g) >> 8 & 0xFF00FF;
                let green = ((*p >> 8 & 255) * (256 - g) + ink_g * g) & 0xFF00;
                *p = 0xFF00_0000 | rb | green;
            }
            (rest, at) = (later, 0);
        }
    }

    fn same_along_a_row(&self) -> bool {
        self.flat || (!self.round && self.by.0 == 0.0)
    }
}

/// Where a drawing goes, how large its units are, and whether it is mirrored (a size below 0).
#[derive(Clone, Copy)]
pub struct Place {
    pub x: f64,
    pub y: f64,
    pub kx: f64,
    pub ky: f64,
}

pub fn place(x: f64, y: f64, k: f64) -> Place {
    Place { x, y, kx: k, ky: k }
}

type Points = Vec<(f64, f64)>;

/// Reads the part of SVG's path language that the drawings here use: M, L, H, V, C, S and Z, all with absolute places.
fn trace(drawing: &str, to: Place) -> Vec<(Points, bool)> {
    let mut numbers = Vec::new(); // of the current command
    let mut out: Vec<(Points, bool)> = Vec::new();
    let (mut at, mut before) = ((0.0, 0.0), (0.0, 0.0)); // the pen, and the last curve's handle
    let mut run = |command: char, n: &[f64]| {
        let mut n = n.to_vec();
        if command == 'Z' {
            if let Some(last) = out.last_mut() {
                last.1 = true;
                at = last.0.first().copied().unwrap_or(at);
            }
        }
        while !n.is_empty() {
            let take = match command { 'H' | 'V' => 1, 'C' => 6, 'S' => 4, _ => 2 }.min(n.len());
            let p: Vec<f64> = n.drain(..take).collect();
            if command == 'M' {
                out.push((vec![(p[0], p[1])], false));
                (at, before) = ((p[0], p[1]), (p[0], p[1]));
                continue;
            }
            let line = &mut out.last_mut().expect("a path starts with M").0;
            match command {
                'C' | 'S' => {
                    let (a, rest) = if command == 'C' { ((p[0], p[1]), &p[2..]) } else { ((2.0 * at.0 - before.0, 2.0 * at.1 - before.1), &p[..]) };
                    let (b, end) = ((rest[0], rest[1]), (rest[2], rest[3]));
                    for i in 1..=12 {
                        let t = i as f64 / 12.0;
                        let u = 1.0 - t;
                        let mix = |s: f64, a: f64, b: f64, e: f64| u * u * u * s + 3.0 * u * u * t * a + 3.0 * u * t * t * b + t * t * t * e;
                        line.push((mix(at.0, a.0, b.0, end.0), mix(at.1, a.1, b.1, end.1)));
                    }
                    (at, before) = (end, b);
                }
                _ => {
                    at = match command { 'H' => (p[0], at.1), 'V' => (at.0, p[0]), _ => (p[0], p[1]) };
                    before = at;
                    line.push(at);
                }
            }
        }
    };
    let (mut command, mut word) = (' ', String::new());
    for letter in drawing.chars().chain(['Z']) {
        if letter.is_ascii_digit() || letter == '.' || (letter == '-' && word.is_empty()) {
            word.push(letter);
            continue;
        }
        if !word.is_empty() {
            numbers.push(word.parse().expect("a number"));
            word.clear();
        }
        if letter == '-' {
            word.push(letter);
        } else if letter.is_ascii_uppercase() {
            if command != ' ' {
                run(command, &numbers);
                numbers.clear();
            }
            command = letter;
        }
    }
    out.iter_mut().for_each(|(points, _)| points.iter_mut().for_each(|p| *p = (to.x + p.0 * to.kx, to.y + p.1 * to.ky)));
    out
}

pub struct Shadow {
    key: (u64, u64, u64),
    size: usize, // of the corner kept, whose last row and column repeat along the sides
    reach: i32,
    corner: Vec<u8>,
}

impl Shadow {
    /// One corner of a blurred rounded box.
    fn new(key: (u64, u64, u64), r: f64, blur: f64) -> Shadow {
        let sigma = (blur / 2.0).max(0.01);
        let reach = (sigma * 3.0).ceil() as usize;
        let size = r.ceil() as usize + 2 * reach + 1;
        let whole = 2 * size + 1;
        let shape = Shape::new(rect(reach as f64, reach as f64, (whole - 2 * reach) as f64, (whole - 2 * reach) as f64), r);
        let mut taps: Vec<f32> = (0..=2 * reach).map(|i| (-((i as f64 - reach as f64).powi(2)) / (2.0 * sigma * sigma)).exp() as f32).collect();
        let sum: f32 = taps.iter().sum();
        taps.iter_mut().for_each(|t| *t /= sum);
        // Across first, for every row that is needed, then down.
        let rows = size + reach;
        let mut across = vec![0f32; rows * size];
        let mut line = vec![0f32; size + 2 * reach];
        for y in 0..rows {
            for (x, v) in line.iter_mut().enumerate() {
                *v = if x < reach { 0.0 } else { shape.cover(x as i32 - reach as i32, y as i32) };
            }
            for x in 0..size {
                across[y * size + x] = taps.iter().zip(&line[x..]).map(|(t, v)| t * v).sum();
            }
        }
        let mut corner = vec![0u8; size * size];
        for y in 0..size {
            for x in 0..size {
                let mut v = 0.0;
                for (i, t) in taps.iter().enumerate() {
                    let at = y as i32 + i as i32 - reach as i32;
                    if at >= 0 && (at as usize) < rows {
                        v += t * across[at as usize * size + x];
                    }
                }
                corner[y * size + x] = (v * 255.0 + 0.5) as u8;
            }
        }
        Shadow { key, size, reach: reach as i32, corner }
    }
}

/// Memory to paint into: 0xAARRGGBB with the colours already multiplied by the opacity, as Windows wants it.
pub struct Canvas<'a> {
    pub pixels: &'a mut [u32],
    pub width: i32,
    pub height: i32,
    pub scale: f64,
    pub dx: f64,
    pub dy: f64,
    pub alpha: f64,
    pub lcd: bool, // text may use the screen's colour stripes
    pub(super) clip: (i32, i32, i32, i32),
    round: Option<Shape>,
    hole: Option<(i32, i32, i32, i32)>, // left alone by large fills, because it is painted over anyway
    pub shadows: &'a mut Vec<Shadow>,
}

pub fn over(under: u32, c: [u32; 3], a: u32) -> u32 {
    let left = 255 - a;
    // The same as dividing by 255, but much quicker.
    let part = |v: u32, shift: u32| { let sum = v * a + (under >> shift & 255) * left + 128; (sum + (sum >> 8)) >> 8 };
    part(255, 24) << 24 | part(c[0], 16) << 16 | part(c[1], 8) << 8 | part(c[2], 0)
}

impl<'a> Canvas<'a> {
    pub fn new(pixels: &'a mut [u32], width: i32, height: i32, scale: f64, shadows: &'a mut Vec<Shadow>) -> Self {
        assert!(pixels.len() >= (width * height) as usize);
        Canvas { pixels, width, height, scale, dx: 0.0, dy: 0.0, alpha: 1.0, lcd: false, clip: (0, 0, width, height), round: None, hole: None, shadows }
    }

    pub fn clear(&mut self, value: u32) {
        self.pixels.fill(value);
    }

    /// In real pixels, on their edges, so straight sides are sharp.
    fn snap(&self, b: Rect) -> Rect {
        let near = |v: f64, d: f64| ((v + d) * self.scale + 1e-4).round();
        let (x, y) = (near(b.x, self.dx), near(b.y, self.dy));
        rect(x, y, near(b.right(), self.dx) - x, near(b.bottom(), self.dy) - y)
    }

    /// Runs with everything outside the box left alone.
    pub fn clipped(&mut self, b: Rect, paint: impl FnOnce(&mut Self)) {
        let (b, before) = (self.snap(b), self.clip);
        self.clip = (before.0.max(b.x as i32), before.1.max(b.y as i32), before.2.min(b.right() as i32), before.3.min(b.bottom() as i32));
        if self.clip.0 < self.clip.2 && self.clip.1 < self.clip.3 {
            paint(self);
        }
        self.clip = before;
    }

    /// The same with round corners, for shapes only.
    pub fn clipped_round(&mut self, b: Rect, r: f64, paint: impl FnOnce(&mut Self)) {
        let before = self.round.replace(Shape::new(self.snap(b), r * self.scale));
        paint(self);
        self.round = before;
    }

    fn shape(&mut self, b: Rect, edge: f32, color: Color, cover: impl Fn(i32, i32) -> f32) {
        let (left, top) = ((b.x.floor() as i32).max(self.clip.0), (b.y.floor() as i32).max(self.clip.1));
        let (right, bottom) = ((b.right().ceil() as i32).min(self.clip.2), (b.bottom().ceil() as i32).min(self.clip.3));
        let strength = color.a * self.alpha as f32 * 255.0;
        if left >= right || top >= bottom || strength < 0.5 {
            return;
        }
        let c = [color.r as u32, color.g as u32, color.b as u32];
        // Between the corners a row looks the same all along.
        let (from, to) = (((b.x as f32 + edge).ceil() as i32 + 1).max(left), ((b.right() as f32 - edge).floor() as i32 - 1).min(right));
        for y in top..bottom {
            let row = (y * self.width) as usize;
            let mut x = left;
            while x < right {
                let until = if x >= from && x < to && self.round.is_none() { to } else { x + 1 };
                let mut v = cover(x, y);
                if let Some(round) = self.round {
                    v *= round.cover(x, y);
                }
                let a = (v * strength + 0.5) as u32;
                let line = &mut self.pixels[row + x as usize..row + until as usize];
                if a >= 255 {
                    line.fill(0xFF00_0000 | c[0] << 16 | c[1] << 8 | c[2]);
                } else if a > 0 {
                    // Mostly the ground is one colour, and then so is the result.
                    let first = line[0];
                    if line.iter().all(|p| *p == first) {
                        line.fill(over(first, c, a));
                    } else {
                        line.iter_mut().for_each(|p| *p = over(*p, c, a));
                    }
                }
                x = until;
            }
        }
    }

    pub fn fill(&mut self, b: Rect, r: f64, color: Color) {
        let b = self.snap(b);
        let shape = Shape::new(b, r * self.scale);
        self.shape(b, shape.r, color, |x, y| shape.cover(x, y));
    }

    /// A line just inside the box's edge.
    pub fn border(&mut self, b: Rect, r: f64, width: f64, color: Color) {
        let b = self.snap(b);
        let width = (width * self.scale).floor().max(1.0);
        let (outer, inner) = (Shape::new(b, r * self.scale), Shape::new(b.grow(-width), (r * self.scale - width).max(0.0)));
        self.shape(b, outer.r.max(width as f32 + 1.0), color, |x, y| outer.cover(x, y) - inner.cover(x, y));
    }

    pub fn dot(&mut self, cx: f64, cy: f64, r: f64, color: Color) {
        let at = |v: f64, d: f64| (v + d) * self.scale;
        let r = r * self.scale;
        let b = rect(at(cx, self.dx) - r, at(cy, self.dy) - r, 2.0 * r, 2.0 * r);
        let shape = Shape::new(b, r);
        self.shape(b.grow(1.0), 1e6, color, |x, y| shape.cover(x, y));
    }

    /// Runs without painting what lies well inside the box.
    pub fn around(&mut self, b: Rect, paint: impl FnOnce(&mut Self)) {
        let b = self.snap(b);
        self.hole = Some((b.x as i32, b.y as i32, b.right() as i32, b.bottom() as i32));
        paint(self);
        self.hole = None;
    }

    /// Fills a shape with any paint. `cover` says how much of each pixel in a row belongs to it.
    fn spread(&mut self, b: Rect, on: Rect, paint: &Paint, grain: Option<&Grain>, mut cover: impl FnMut(i32, i32, &mut [f32])) {
        let (left, top) = ((b.x.floor() as i32).max(self.clip.0), (b.y.floor() as i32).max(self.clip.1));
        let (right, bottom) = ((b.right().ceil() as i32).min(self.clip.2), (b.bottom().ceil() as i32).min(self.clip.3));
        let alpha = if let Paint::Flat(color) = paint { color.a } else { 1.0 };
        let strength = alpha * self.alpha as f32 * 255.0;
        if left >= right || top >= bottom || strength < 0.5 {
            return;
        }
        let shade = Shade::new(paint, on);
        let grain = grain.map(|g| (g.tile(self.scale), whole(g.color)));
        let mut covered = vec![0f32; (right - left) as usize];
        let mut places = Vec::new();
        for y in top..bottom {
            covered.fill(0.0);
            cover(y, left, &mut covered);
            let row = (y * self.width) as usize;
            let same = shade.same_along_a_row().then(|| if shade.flat { shade.steps[0] } else { shade.step(left, y) });
            let hole = self.hole.filter(|h| y >= h.1 && y < h.3).map_or((right, right), |h| (h.0.max(left), h.2));
            let mut x = left;
            while x < right {
                if x >= hole.0 && x < hole.1 {
                    x = hole.1;
                    continue;
                }
                let v = covered[(x - left) as usize];
                // Most of it is covered whole, and then needs no mixing with what is under it.
                if v >= 1.0 && strength >= 255.0 && self.round.is_none() {
                    let end = if x < hole.0 { hole.0.min(right) } else { right };
                    let long = covered[(x - left) as usize..(end - left) as usize].iter().take_while(|v| **v >= 1.0).count();
                    let line = &mut self.pixels[row + x as usize..row + x as usize + long];
                    shade.run(line, x, y, same, grain.as_ref().map(|(tile, ink)| (tile.as_slice(), *ink)), &mut places);
                    x += long as i32;
                    continue;
                }
                let v = v * self.round.map_or(1.0, |round| round.cover(x, y));
                let a = (v * strength + 0.5) as u32;
                if a > 0 {
                    let mut one = [0u32];
                    shade.run(&mut one, x, y, same, grain.as_ref().map(|(tile, ink)| (tile.as_slice(), *ink)), &mut places);
                    let p = &mut self.pixels[row + x as usize];
                    *p = if a >= 255 { one[0] } else { over(*p, [one[0] >> 16 & 255, one[0] >> 8 & 255, one[0] & 255], a) };
                }
                x += 1;
            }
        }
    }

    /// A box with round corners, filled with any paint.
    pub fn paint(&mut self, b: Rect, r: f64, paint: &Paint, grain: Option<&Grain>) {
        let b = self.snap(b);
        let shape = Shape::new(b, r * self.scale);
        let (from, to) = ((b.x as f32 + shape.r).ceil() as i32 + 1, (b.right() as f32 - shape.r).floor() as i32 - 1);
        self.spread(b, b, paint, grain, |y, left, row| {
            let middle = shape.cover((from + to) / 2, y);
            for (i, v) in row.iter_mut().enumerate() {
                let x = left + i as i32;
                *v = if x >= from && x < to { middle } else { shape.cover(x, y) };
            }
        });
    }

    fn real(&self, p: (f64, f64)) -> (f64, f64) {
        ((p.0 + self.dx) * self.scale, (p.1 + self.dy) * self.scale)
    }

    /// Fills the space inside closed lines, given in real pixels.
    fn inside(&mut self, paths: &[Points], paint: &Paint, grain: Option<&Grain>) {
        let all = || paths.iter().flatten();
        let (x0, x1) = (all().fold(f64::MAX, |m, p| m.min(p.0)), all().fold(f64::MIN, |m, p| m.max(p.0)));
        let (y0, y1) = (all().fold(f64::MAX, |m, p| m.min(p.1)), all().fold(f64::MIN, |m, p| m.max(p.1)));
        if x0 > x1 {
            return;
        }
        let b = rect(x0, y0, x1 - x0, y1 - y0);
        let mut sides: Vec<((f64, f64), (f64, f64))> = paths.iter().flat_map(|p| p.iter().copied().zip(p.iter().copied().cycle().skip(1))).filter(|(a, b)| a.1 != b.1).collect();
        sides.sort_by(|a, b| a.0.1.min(a.1.1).total_cmp(&b.0.1.min(b.1.1)));
        let (mut later, mut near) = (0, Vec::new()); // rows come from the top down, so only the sides around the current one matter
        let (mut sums, mut touched) = (Vec::new(), Vec::new());
        self.spread(b, b, paint, grain, |y, left, row| {
            // Each side adds what lies to its right, up or down. Added up along the row, only the inside is left.
            sums.resize(row.len() + 2, 0f64);
            let (top, bottom) = (y as f64, y as f64 + 1.0);
            while later < sides.len() && sides[later].0.1.min(sides[later].1.1) < bottom {
                near.push(sides[later]);
                later += 1;
            }
            near.retain(|(a, b)| a.1.max(b.1) > top);
            for &(a, b) in &near {
                let (up, a, b) = if a.1 < b.1 { (1.0, a, b) } else { (-1.0, b, a) };
                let (from, to) = (a.1.max(top), b.1.min(bottom));
                if from >= to {
                    continue;
                }
                let slope = (b.0 - a.0) / (b.1 - a.1);
                let ends = (a.0 + (from - a.1) * slope - left as f64, a.0 + (to - a.1) * slope - left as f64);
                let (low, high) = (ends.0.min(ends.1), ends.0.max(ends.1));
                let whole = (to - from) * up;
                let mut x = low;
                loop {
                    let next = (x.floor() + 1.0).min(high);
                    let part = if high > low { (next - x) / (high - low) * whole } else { whole };
                    let middle = ((x + next) / 2.0).clamp(0.0, row.len() as f64);
                    let cell = middle.floor();
                    sums[cell as usize] += part * (1.0 - (middle - cell));
                    sums[cell as usize + 1] += part * (middle - cell);
                    touched.extend([cell as usize, cell as usize + 1]);
                    x = next;
                    if x >= high {
                        break;
                    }
                }
            }
            // Between the places where something was added, a row looks the same all along.
            touched.sort_unstable();
            touched.dedup();
            let mut sum = 0.0;
            for (i, at) in touched.iter().enumerate() {
                sum += std::mem::take(&mut sums[*at]);
                let end = touched.get(i + 1).copied().unwrap_or(row.len()).min(row.len());
                if *at < end {
                    row[*at..end].fill(if sum.abs() > 0.9999 { 1.0 } else { sum.abs() as f32 });
                }
            }
            touched.clear();
        });
    }

    /// Fills a drawing written in SVG's path language.
    pub fn draw(&mut self, drawing: &str, to: Place, paint: &Paint) {
        let paths: Vec<Points> = trace(drawing, to).into_iter().map(|(points, _)| points.into_iter().map(|p| self.real(p)).collect()).collect();
        self.inside(&paths, paint, None);
    }

    /// Draws along its lines instead, with round ends.
    pub fn draw_line(&mut self, drawing: &str, to: Place, width: f64, color: Color) {
        let paths: Vec<Points> = trace(drawing, to).into_iter().map(|(mut points, closed)| {
            if closed { points.push(points[0]) }
            points
        }).collect();
        self.strokes(&paths.iter().map(Vec::as_slice).collect::<Vec<_>>(), width, color);
    }

    pub fn shape_of(&mut self, points: &[(f64, f64)], paint: &Paint, grain: Option<&Grain>) {
        let points = points.iter().map(|p| self.real(*p)).collect();
        self.inside(&[points], paint, grain);
    }

    /// A box with its corners cut off.
    pub fn cut(&mut self, b: Rect, by: f64, paint: &Paint, grain: Option<&Grain>) {
        let b = self.snap(b);
        let n = (by * self.scale).round();
        let (l, t, r, d) = (b.x, b.y, b.right(), b.bottom());
        self.inside(&[vec![(l + n, t), (r - n, t), (r, t + n), (r, d - n), (r - n, d), (l + n, d), (l, d - n), (l, t + n)]], paint, grain);
    }

    /// A thin circle. With `dots` it is made of that many dots.
    pub fn circle(&mut self, x: f64, y: f64, r: f64, width: f64, dots: Option<u32>, color: Color) {
        let ((cx, cy), r, half) = (self.real((x, y)), (r * self.scale) as f32, (width * self.scale / 2.0) as f32);
        let (cx, cy) = (cx as f32, cy as f32);
        let reach = half + 1.0;
        let cover = |x: i32, y: i32| {
            let (dx, dy) = (x as f32 + 0.5 - cx, y as f32 + 0.5 - cy);
            let off = (dx * dx + dy * dy).sqrt() - r;
            if off.abs() > half + 0.5 {
                return 0.0;
            }
            let along = dots.map_or(0.0, |dots| {
                let part = std::f32::consts::TAU / dots as f32;
                let angle = dy.atan2(dx) / part;
                (angle - angle.round()) * part * r
            });
            (half - off.hypot(along) + 0.5).clamp(0.0, 1.0)
        };
        // Each row crosses the line at most twice, so only those two places are looked at.
        for y in ((cy - r - reach).floor() as i32).max(self.clip.1)..((cy + r + reach).ceil() as i32).min(self.clip.3) {
            let dy = (y as f32 + 0.5 - cy).abs();
            let chord = |r: f32| (r * r - dy * dy).max(0.0).sqrt();
            let (far, near) = (chord(r + reach) + 1.0, chord((r - reach).max(0.0)) - 1.0);
            let mut part = |from: f32, to: f32| self.shape(rect(from.floor() as f64, y as f64, (to.ceil() - from.floor()) as f64, 1.0), 1e6, color, cover);
            if near <= 1.0 {
                part(cx - far, cx + far);
            } else {
                part(cx - far, cx - near);
                part(cx + near, cx + far);
            }
        }
    }

    /// Joined lines with round ends.
    pub fn lines(&mut self, points: &[(f64, f64)], width: f64, color: Color) {
        self.strokes(&[points], width, color);
    }

    pub fn strokes(&mut self, paths: &[&[(f64, f64)]], width: f64, color: Color) {
        let real = |p: &(f64, f64)| (((p.0 + self.dx) * self.scale) as f32, ((p.1 + self.dy) * self.scale) as f32);
        let paths: Vec<Vec<(f32, f32)>> = paths.iter().map(|path| path.iter().map(real).collect()).collect();
        let half = (width * self.scale / 2.0) as f32;
        let all = || paths.iter().flatten();
        let (x0, x1) = (all().fold(f32::MAX, |m, p| m.min(p.0)), all().fold(f32::MIN, |m, p| m.max(p.0)));
        let (y0, y1) = (all().fold(f32::MAX, |m, p| m.min(p.1)), all().fold(f32::MIN, |m, p| m.max(p.1)));
        let b = rect(x0 as f64, y0 as f64, (x1 - x0) as f64, (y1 - y0) as f64).grow(half as f64 + 1.0);
        self.shape(b, 1e6, color, |x, y| {
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            let mut near = f32::MAX;
            for ends in paths.iter().flat_map(|path| path.windows(2)) {
                let (a, b) = (ends[0], ends[1]);
                let (dx, dy) = (b.0 - a.0, b.1 - a.1);
                let t = (((px - a.0) * dx + (py - a.1) * dy) / (dx * dx + dy * dy).max(1e-6)).clamp(0.0, 1.0);
                near = near.min((px - a.0 - t * dx).hypot(py - a.1 - t * dy));
            }
            (half - near + 0.5).clamp(0.0, 1.0)
        });
    }

    /// The soft shadow around a box, moved down a little. Nothing is painted under the box itself.
    pub fn shadow(&mut self, b: Rect, r: f64, down: f64, blur: f64, color: Color) {
        let s = self.scale;
        let key = ((r * s).to_bits(), (blur * s).to_bits(), 0);
        let at = self.shadows.iter().position(|w| w.key == key).unwrap_or_else(|| {
            if self.shadows.len() > 3 {
                self.shadows.remove(0);
            }
            self.shadows.push(Shadow::new(key, r * s, blur * s));
            self.shadows.len() - 1
        });
        let shadow = std::mem::take(&mut self.shadows[at].corner);
        let (size, reach) = (self.shadows[at].size as i32, self.shadows[at].reach);
        let own = Shape::new(self.snap(b), r * s);
        let cast = self.snap(rect(b.x, b.y + down, b.w, b.h)).grow(reach as f64);
        let (left, top, right, bottom) = (cast.x as i32, cast.y as i32, cast.right() as i32, cast.bottom() as i32);
        let (inside, strength) = (self.snap(b).grow(-(r * s).ceil() - 1.0), color.a * self.alpha as f32);
        let c = [color.r as u32, color.g as u32, color.b as u32];
        let middle = (top + size).max(inside.y as i32)..(bottom - size).min(inside.bottom() as i32); // these rows are all alike
        let mut like: Option<usize> = None;
        let (from, to) = (left.max(self.clip.0) as usize, right.min(self.clip.2) as usize);
        let straight = ((own.cx - own.hw + own.r).ceil() as i32 + 1).max(left + size)..((own.cx + own.hw - own.r).floor() as i32 - 1).min(right - size); // so are these columns
        let empty = self.clip == (0, 0, self.width, self.height); // nothing is painted yet, so a row can be copied whole
        for y in top.max(self.clip.1)..bottom.min(self.clip.3) {
            let row = (y * self.width) as usize;
            if let Some(like) = like.filter(|_| empty && middle.contains(&y)) {
                self.pixels.copy_within(like + from..like + to, row + from);
                continue;
            }
            if middle.contains(&y) {
                like = Some(row);
            }
            let sy = (y - top).min(bottom - 1 - y).min(size - 1);
            let deep = y as f64 >= inside.y && (y as f64) < inside.bottom();
            let mut x = left.max(self.clip.0);
            while x < right.min(self.clip.2) {
                if deep && x as f64 >= inside.x && (x as f64) < inside.right() {
                    x = inside.right() as i32;
                    continue;
                }
                let v = shadow[(sy * size + (x - left).min(right - 1 - x).min(size - 1)) as usize] as f32;
                let a = (v * strength * (1.0 - own.cover(x, y)) + 0.5) as u32;
                let end = if straight.contains(&x) && !deep { straight.end.min(self.clip.2) } else { x + 1 };
                if a > 0 {
                    let line = &mut self.pixels[row + x as usize..row + end as usize];
                    let first = line[0];
                    if line.iter().all(|p| *p == first) {
                        line.fill(over(first, c, a.min(255)));
                    } else {
                        line.iter_mut().for_each(|p| *p = over(*p, c, a.min(255)));
                    }
                }
                x = end;
            }
        }
        self.shadows[at].corner = shadow;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paints_where_it_should() {
        let (mut pixels, mut shadows) = (vec![0u32; 100 * 80], Vec::new());
        let mut c = Canvas::new(&mut pixels, 100, 80, 1.0, &mut shadows);
        c.fill(rect(10.0, 10.0, 60.0, 40.0), 8.0, rgb(0x102030));
        c.border(rect(10.0, 10.0, 60.0, 40.0), 8.0, 1.0, rgb(0xFFFFFF));
        c.clipped(rect(0.0, 0.0, 50.0, 80.0), |c| c.fill(rect(40.0, 60.0, 30.0, 10.0), 0.0, rgb(0xFF0000).fade(0.5)));
        c.dot(90.0, 40.0, 4.0, rgb(0x00FF00));
        c.lines(&[(80.0, 70.0), (90.0, 70.0)], 2.0, rgb(0x0000FF));
        let at = |x: usize, y: usize| pixels[y * 100 + x];
        assert_eq!((at(40, 30), at(40, 10), at(10, 30), at(69, 30), at(70, 30)), (0xFF102030, 0xFFFFFFFF, 0xFFFFFFFF, 0xFFFFFFFF, 0));
        assert_eq!((at(10, 10), at(45, 65), at(55, 65), at(90, 40), at(85, 70)), (0, 0x80800000, 0, 0xFF00FF00, 0xFF0000FF));
    }

    #[test]
    fn paints_drawings_and_gradients() {
        const DOWN: Stops = &[(0.0, rgb(0x000000)), (0.5, rgb(0x640000)), (1.0, rgb(0xC80000))];
        let (mut pixels, mut shadows) = (vec![0u32; 100 * 100], Vec::new());
        let mut c = Canvas::new(&mut pixels, 100, 100, 1.0, &mut shadows);
        c.paint(rect(0.0, 0.0, 20.0, 100.0), 0.0, &Paint::Slant(180.0, DOWN), None);
        c.draw("M30 10H50V30H30ZM40 50L50 60L40 70L30 60Z", place(0.0, 0.0, 1.0), &Paint::Flat(rgb(0x00FF00)));
        c.draw("M10 0C10 5.5 5.5 10 0 10S-10 5.5 -10 0S-5.5 -10 0 -10S10 -5.5 10 0Z", place(75.0, 25.0, 1.5), &Paint::Flat(rgb(0x0000FF)));
        c.cut(rect(60.0, 60.0, 30.0, 30.0), 10.0, &Paint::Flat(rgb(0xFFFFFF)), None);
        c.around(rect(35.0, 80.0, 5.0, 10.0), |c| c.paint(rect(30.0, 80.0, 20.0, 10.0), 0.0, &Paint::Flat(rgb(0xFFFFFF)), None));
        c.circle(50.5, 50.5, 48.0, 2.0, None, rgb(0xFF00FF));
        let at = |x: usize, y: usize| pixels[y * 100 + x];
        assert!((at(10, 50) >> 16 & 255).abs_diff(100) <= 1 && at(10, 99) >> 16 & 255 > 195 && at(2, 20) == at(10, 20));
        assert_eq!((at(30, 10), at(49, 29), at(50, 20), at(40, 60), at(31, 51)), (0xFF00FF00, 0xFF00FF00, 0, 0xFF00FF00, 0));
        assert_eq!((at(75, 25), at(62, 25), at(75, 38), at(88, 12)), (0xFF0000FF, 0xFF0000FF, 0xFF0000FF, 0));
        assert_eq!((at(61, 61), at(75, 61), at(89, 75), at(65, 65) >> 24), (0, 0xFFFFFFFF, 0xFFFFFFFF, 128));
        assert_eq!((at(32, 85), at(37, 85), at(45, 85), at(50, 2)), (0xFFFFFFFF, 0, 0xFFFFFFFF, 0xFFFF00FF));
        let grain = Grain { color: rgb(0xFFFFFF), strength: 0.5, across: 0.1, down: 0.1, seed: 3 };
        let tile = grain.tile(1.0);
        let mean = tile.iter().map(|v| *v as f64).sum::<f64>() / tile.len() as f64;
        assert!(mean > 5.0 && mean < 30.0 && tile.iter().any(|v| *v == 0), "{mean}");
    }

    #[test]
    fn a_shadow_fades_outwards_and_stays_outside() {
        let (mut pixels, mut shadows) = (vec![0u32; 200 * 200], Vec::new());
        Canvas::new(&mut pixels, 200, 200, 1.0, &mut shadows).shadow(rect(40.0, 40.0, 120.0, 120.0), 16.0, 8.0, 22.0, rgb(0).fade(0.45));
        let a = |x: usize, y: usize| pixels[y * 200 + x] >> 24;
        assert_eq!(a(100, 100), 0);
        assert!(a(100, 162) > a(100, 170) && a(100, 170) > a(100, 185) && a(100, 162) > a(100, 37) && a(100, 37) > 0, "{} {}", a(100, 162), a(100, 37));
        assert_eq!(a(38, 100), a(161, 100));
    }
}
