//! Paints rounded shapes and shadows straight into memory. The graphics card is left to the game.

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
        Canvas { pixels, width, height, scale, dx: 0.0, dy: 0.0, alpha: 1.0, lcd: false, clip: (0, 0, width, height), round: None, shadows }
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
                if a > 0 {
                    let p = &mut self.pixels[(y * self.width + x) as usize];
                    *p = over(*p, c, a.min(255));
                }
                x += 1;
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
    fn a_shadow_fades_outwards_and_stays_outside() {
        let (mut pixels, mut shadows) = (vec![0u32; 200 * 200], Vec::new());
        Canvas::new(&mut pixels, 200, 200, 1.0, &mut shadows).shadow(rect(40.0, 40.0, 120.0, 120.0), 16.0, 8.0, 22.0, rgb(0).fade(0.45));
        let a = |x: usize, y: usize| pixels[y * 200 + x] >> 24;
        assert_eq!(a(100, 100), 0);
        assert!(a(100, 162) > a(100, 170) && a(100, 170) > a(100, 185) && a(100, 162) > a(100, 37) && a(100, 37) > 0, "{} {}", a(100, 162), a(100, 37));
        assert_eq!(a(38, 100), a(161, 100));
    }
}
