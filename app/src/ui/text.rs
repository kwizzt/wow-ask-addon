//! Text, laid out and drawn by DirectWrite, the text engine that comes with Windows.
use super::draw::{over, rect, Canvas, Color, Rect};
use super::theme::{Theme, THEMES};
use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::c_void;
use std::rc::Rc;
use windows::core::{implement, w, Interface, Ref, Result, BOOL, PCWSTR};
use windows::Win32::Foundation::{E_NOTIMPL, RECT};
use windows::Win32::Graphics::DirectWrite::*;

/// Sizes are in the same units as the rest of the interface; the screen's scale is applied here.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Style {
    pub size: f64,
    pub bold: bool,
    pub line: f64, // from one line to the next
    pub fancy: bool, // in the theme's letters for names, not those for reading
}

pub const fn style(size: f64, bold: bool) -> Style {
    lined(size, bold, 1.45)
}

/// `line` is how many times its size a line is high.
pub const fn lined(size: f64, bold: bool, line: f64) -> Style {
    Style { size, bold, line: size * line, fancy: false }
}

pub const fn fancy(size: f64, line: f64) -> Style {
    Style { size, bold: false, line: size * line, fancy: true }
}

struct Run {
    face: IDWriteFontFace,
    size: f32,
    glyphs: Vec<(u16, f32, f32)>, // number, place
    color: Option<Color>,         // parts of an emoji bring their own
}

/// A piece of laid out text.
pub struct Text {
    layout: IDWriteTextLayout,
    runs: Vec<Run>,
    scale: f64,
    pub width: f64,
    pub height: f64,
    pub length: usize, // in UTF-16 units, as Windows counts
}

#[implement(IDWriteTextRenderer)]
struct Collector {
    factory: IDWriteFactory2,
    runs: Rc<RefCell<Vec<Run>>>,
}

fn gather(run: &DWRITE_GLYPH_RUN, x: f32, y: f32, color: Option<Color>) -> Option<Run> {
    let face = run.fontFace.as_ref()?.clone();
    let count = run.glyphCount as usize;
    let slice = |p: *const f32| unsafe { std::slice::from_raw_parts(p, count) };
    if count == 0 || run.glyphIndices.is_null() || run.glyphAdvances.is_null() {
        return None;
    }
    let (numbers, advances) = (unsafe { std::slice::from_raw_parts(run.glyphIndices, count) }, slice(run.glyphAdvances));
    let offsets = (!run.glyphOffsets.is_null()).then(|| unsafe { std::slice::from_raw_parts(run.glyphOffsets, count) });
    let back = run.bidiLevel & 1 == 1; // right to left
    let mut at = x;
    let glyphs = (0..count).map(|i| {
        if back { at -= advances[i] }
        let o = offsets.map_or((0.0, 0.0), |o| (o[i].advanceOffset, o[i].ascenderOffset));
        let place = (numbers[i], at + if back { -o.0 } else { o.0 }, y - o.1);
        if !back { at += advances[i] }
        place
    });
    Some(Run { face, size: run.fontEmSize, glyphs: glyphs.collect(), color })
}

impl IDWritePixelSnapping_Impl for Collector_Impl {
    fn IsPixelSnappingDisabled(&self, _: *const c_void) -> Result<BOOL> {
        Ok(true.into())
    }
    fn GetCurrentTransform(&self, _: *const c_void, transform: *mut DWRITE_MATRIX) -> Result<()> {
        unsafe { *transform = DWRITE_MATRIX { m11: 1.0, m22: 1.0, ..Default::default() } };
        Ok(())
    }
    fn GetPixelsPerDip(&self, _: *const c_void) -> Result<f32> {
        Ok(1.0)
    }
}

impl IDWriteTextRenderer_Impl for Collector_Impl {
    fn DrawGlyphRun(&self, _: *const c_void, x: f32, y: f32, mode: DWRITE_MEASURING_MODE, run: *const DWRITE_GLYPH_RUN,
                    about: *const DWRITE_GLYPH_RUN_DESCRIPTION, _: Ref<windows::core::IUnknown>) -> Result<()> {
        let mut runs = self.runs.borrow_mut();
        unsafe {
            let colored = (*run).fontFace.as_ref().and_then(|f| f.cast::<IDWriteFontFace2>().ok()).is_some_and(|f| f.IsColorFont().as_bool());
            if colored {
                if let Ok(layers) = self.factory.TranslateColorGlyphRun(x, y, run, Some(about), mode, None, 0) {
                    while layers.MoveNext().is_ok_and(|more| more.as_bool()) {
                        let layer = &*layers.GetCurrentRun()?;
                        let c = layer.runColor;
                        let byte = |v: f32| (v * 255.0).round() as u8;
                        let own = (layer.paletteIndex != 0xFFFF).then(|| Color { r: byte(c.r), g: byte(c.g), b: byte(c.b), a: c.a });
                        runs.extend(gather(&layer.glyphRun, layer.baselineOriginX, layer.baselineOriginY, own));
                    }
                    return Ok(());
                }
            }
            runs.extend(gather(&*run, x, y, None));
        }
        Ok(())
    }
    fn DrawUnderline(&self, _: *const c_void, _: f32, _: f32, _: *const DWRITE_UNDERLINE, _: Ref<windows::core::IUnknown>) -> Result<()> {
        Ok(())
    }
    fn DrawStrikethrough(&self, _: *const c_void, _: f32, _: f32, _: *const DWRITE_STRIKETHROUGH, _: Ref<windows::core::IUnknown>) -> Result<()> {
        Ok(())
    }
    fn DrawInlineObject(&self, _: *const c_void, _: f32, _: f32, _: Ref<IDWriteInlineObject>, _: BOOL, _: BOOL,
                        _: Ref<windows::core::IUnknown>) -> Result<()> {
        E_NOTIMPL.ok()
    }
}

/// The shape of one glyph as opacities, one or three per pixel.
struct Mask {
    left: i32,
    top: i32,
    width: i32,
    height: i32,
    data: Vec<u8>,
}

/// A simple, quick hash: glyphs are looked up thousands of times for every picture.
#[derive(Default)]
struct Quick(u64);

impl std::hash::Hasher for Quick {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, bytes: &[u8]) {
        bytes.iter().for_each(|b| self.write_u64(*b as u64));
    }
    fn write_u8(&mut self, v: u8) {
        self.write_u64(v as u64);
    }
    fn write_u16(&mut self, v: u16) {
        self.write_u64(v as u64);
    }
    fn write_u32(&mut self, v: u32) {
        self.write_u64(v as u64);
    }
    fn write_u64(&mut self, v: u64) {
        self.0 = (self.0.rotate_left(5) ^ v).wrapping_mul(0x517C_C1B7_2722_0A95);
    }
    fn write_usize(&mut self, v: usize) {
        self.write_u64(v as u64);
    }
}

type GlyphKey = (usize, u32, u16, u8, bool);
type TextKey = (String, u64, bool, u64, u64, bool);
type FormatKey = (u64, bool, u64, u64, bool);

/// A family of letters, from Windows or from a theme.
#[derive(Clone)]
struct Family {
    name: Vec<u16>,
    of: IDWriteFontCollection,
}

pub struct Fonts {
    factory: IDWriteFactory2,
    pub theme: &'static Theme,
    usual: Family,
    reading: Family,
    fancy: Family,
    pub scale: f64,
    formats: HashMap<FormatKey, (IDWriteTextFormat, f64)>,
    texts: HashMap<TextKey, (Rc<Text>, bool)>, // whether it was used lately
    masks: HashMap<GlyphKey, Mask, std::hash::BuildHasherDefault<Quick>>,
    faces: HashMap<usize, IDWriteFontFace>, // kept, so an address always means the same font
    tables: HashMap<u8, [u8; 256]>,
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

/// Light text on a dark ground needs a little more ink than its shape says, as browsers do it too.
fn contrast(light: u8) -> [u8; 256] {
    const GAMMA: f32 = 2.2; // both measured against Edge on Windows 11's text
    const CONTRAST: f32 = 0.5;
    let linear = |v: f32| v.powf(GAMMA);
    let text = light as f32 / 255.0;
    let ground = 1.0 - text;
    let more = CONTRAST * linear(ground);
    std::array::from_fn(|i| {
        let raw = i as f32 / 255.0;
        let a = raw + (1.0 - raw) * more * raw;
        if (ground - text).abs() < 1.0 / 256.0 {
            return (a * 255.0 + 0.5) as u8;
        }
        let out = (linear(text) * a + linear(ground) * (1.0 - a)).powf(1.0 / GAMMA);
        ((out - ground) / (text - ground) * 255.0 + 0.5).clamp(0.0, 255.0) as u8
    })
}

unsafe fn has(all: &IDWriteFontCollection, name: &str) -> bool {
    let (mut at, mut found) = (0, BOOL(0));
    all.FindFamilyName(PCWSTR(wide(name).as_ptr()), &mut at, &mut found).is_ok() && found.as_bool()
}

/// The fonts a theme brings along, read from this program itself. Each theme's are only loaded once.
unsafe fn own_fonts(factory: &IDWriteFactory2, theme: &'static Theme) -> Result<IDWriteFontCollection> {
    thread_local!(static LOADED: RefCell<HashMap<&'static str, IDWriteFontCollection>> = RefCell::new(HashMap::new()));
    if let Some(fonts) = LOADED.with(|l| l.borrow().get(theme.key).cloned()) {
        return Ok(fonts);
    }
    let factory: IDWriteFactory5 = factory.cast()?; // since Windows 10's 2017 update
    thread_local!(static LOADER: RefCell<Option<IDWriteInMemoryFontFileLoader>> = const { RefCell::new(None) });
    let ready = LOADER.with(|l| l.borrow().clone());
    let loader = match ready {
        Some(loader) => loader,
        None => {
            let loader = factory.CreateInMemoryFontFileLoader()?;
            factory.RegisterFontFileLoader(&loader)?;
            LOADER.with(|l| *l.borrow_mut() = Some(loader.clone()));
            loader
        }
    };
    let set = factory.CreateFontSetBuilder()?;
    for data in theme.fonts {
        let file = loader.CreateInMemoryFontFileReference(&factory, data.as_ptr().cast(), data.len() as u32, None)?;
        set.AddFontFile(&file)?;
    }
    let fonts: IDWriteFontCollection = factory.CreateFontCollectionFromFontSet(&set.CreateFontSet()?)?.cast()?;
    LOADED.with(|l| l.borrow_mut().insert(theme.key, fonts.clone()));
    Ok(fonts)
}

impl Fonts {
    pub fn new(scale: f64) -> Result<Fonts> {
        unsafe {
            let factory: IDWriteFactory2 = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let mut all = None;
            factory.GetSystemFontCollection(&mut all, false)?;
            let all: IDWriteFontCollection = all.ok_or(windows::core::Error::from(E_NOTIMPL))?;
            let family = ["Segoe UI Variable Text", "Segoe UI", "Inter"].into_iter().find(|f| has(&all, f)).unwrap_or("Arial");
            let usual = Family { name: wide(family), of: all };
            Ok(Fonts { factory, theme: &THEMES[0], reading: usual.clone(), fancy: usual.clone(), usual, scale, formats: HashMap::new(), texts: HashMap::new(), masks: HashMap::default(),
                       faces: HashMap::new(), tables: HashMap::new() })
        }
    }

    /// Takes on a theme's letters. Without them, on a very old Windows, its colours still work with the usual ones.
    pub fn dress(&mut self, theme: &'static Theme) {
        self.theme = theme;
        self.forget(self.scale);
        let own = if theme.fonts.is_empty() { None } else { unsafe { own_fonts(&self.factory, theme) }.ok() };
        let family = |name: &str| own.as_ref().filter(|of| unsafe { has(of, name) }).map(|of| Family { name: wide(name), of: of.clone() });
        self.reading = family(theme.family).unwrap_or(self.usual.clone());
        self.fancy = family(theme.fancy).unwrap_or(self.usual.clone());
    }

    /// Forgets everything drawn, for another screen scale or to give memory back.
    pub fn forget(&mut self, scale: f64) {
        self.scale = scale;
        (self.formats, self.texts, self.masks, self.faces) = Default::default();
    }

    /// Drops text that wasn't used since the last call.
    pub fn sweep(&mut self) {
        if self.texts.len() > 60 {
            self.texts.retain(|_, (_, used)| std::mem::take(used));
        }
        if self.masks.len() > 3000 {
            self.masks.clear();
        }
    }

    unsafe fn format(&mut self, style: Style) -> Result<(IDWriteTextFormat, f64)> {
        let key = (style.size.to_bits(), style.bold, style.line.to_bits(), self.scale.to_bits(), style.fancy);
        if let Some(format) = self.formats.get(&key) {
            return Ok(format.clone());
        }
        let size = (style.size * self.scale) as f32;
        let weight = if style.bold { DWRITE_FONT_WEIGHT_SEMI_BOLD } else { DWRITE_FONT_WEIGHT_NORMAL };
        let family = if style.fancy { &self.fancy } else { &self.reading };
        let format = self.factory.CreateTextFormat(PCWSTR(family.name.as_ptr()), &family.of, weight, DWRITE_FONT_STYLE_NORMAL,
                                                   DWRITE_FONT_STRETCH_NORMAL, size, w!("en-us"))?;
        // The line box and where text stands in it, worked out the way browsers do.
        let (mut at, mut found) = (0, BOOL(0));
        let mut m = DWRITE_FONT_METRICS::default();
        family.of.FindFamilyName(PCWSTR(family.name.as_ptr()), &mut at, &mut found)?;
        if found.as_bool() {
            family.of.GetFontFamily(at)?.GetFirstMatchingFont(weight, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL)?.GetMetrics(&mut m);
        }
        let part = |units: u16| (units as f32 * size / m.designUnitsPerEm.max(1) as f32).round();
        let (up, down, line) = (part(m.ascent), part(m.descent), (style.line * self.scale) as f32);
        let base = ((line - up - down) / 2.0).floor() + up;
        format.SetLineSpacing(DWRITE_LINE_SPACING_METHOD_UNIFORM, line, base)?;
        let made = (format, base as f64 / self.scale);
        self.formats.insert(key, made.clone());
        Ok(made)
    }

    /// How far below the top of a line its letters stand.
    pub fn base(&mut self, style: Style) -> f64 {
        unsafe { self.format(style) }.map_or(0.0, |(_, base)| base)
    }

    /// Lays text out, broken into lines that fit the width if there is one.
    pub fn text(&mut self, words: &str, style: Style, width: Option<f64>) -> Rc<Text> {
        let key = (words.to_string(), style.size.to_bits(), style.bold, style.line.to_bits(), width.unwrap_or(-1.0).to_bits(), style.fancy);
        if let Some((text, used)) = self.texts.get_mut(&key) {
            *used = true;
            return text.clone();
        }
        let text = Rc::new(unsafe { self.lay_out(words, style, width) }.expect("DirectWrite lays out text"));
        self.texts.insert(key, (text.clone(), true));
        text
    }

    unsafe fn lay_out(&mut self, words: &str, style: Style, width: Option<f64>) -> Result<Text> {
        let (format, _) = self.format(style)?;
        let units: Vec<u16> = words.encode_utf16().collect();
        let most = width.map_or(1e6, |w| (w * self.scale) as f32 + 0.01);
        let layout = self.factory.CreateTextLayout(&units, &format, most, 1e6)?;
        layout.SetWordWrapping(if width.is_some() { DWRITE_WORD_WRAPPING_WRAP } else { DWRITE_WORD_WRAPPING_NO_WRAP })?;
        let mut m = DWRITE_TEXT_METRICS::default();
        layout.GetMetrics(&mut m)?;
        let runs = Rc::new(RefCell::new(Vec::new()));
        let collector: IDWriteTextRenderer = Collector { factory: self.factory.clone(), runs: runs.clone() }.into();
        layout.Draw(None, &collector, 0.0, 0.0)?;
        let scale = self.scale;
        let height = m.lineCount as f64 * style.line;
        Ok(Text { layout, runs: runs.take(), scale, width: m.widthIncludingTrailingWhitespace as f64 / scale, height, length: units.len() })
    }

    /// One line, cut with an ellipsis where it would be too wide.
    pub fn short(&mut self, words: &str, style: Style, width: f64) -> Rc<Text> {
        let whole = self.text(words, style, None);
        if whole.width <= width + 0.01 {
            return whole;
        }
        let letters: Vec<char> = words.chars().collect();
        let cut = |n: usize| letters[..n].iter().collect::<String>().trim_end().to_string() + "\u{2026}";
        let (mut fits, mut not) = (0, letters.len());
        while not - fits > 1 {
            let n = (fits + not) / 2;
            if self.text(&cut(n), style, None).width <= width { fits = n } else { not = n }
        }
        self.text(&cut(fits), style, None)
    }

    fn mask(&mut self, face: &IDWriteFontFace, size: f32, glyph: u16, sub: u8, lcd: bool) -> &Mask {
        let address = face.as_raw() as usize;
        self.faces.entry(address).or_insert_with(|| face.clone());
        let factory = &self.factory;
        self.masks.entry((address, size.to_bits(), glyph, sub, lcd)).or_insert_with(|| {
            unsafe { shape(factory, face, size, glyph, sub, lcd) }.unwrap_or(Mask { left: 0, top: 0, width: 0, height: 0, data: Vec::new() })
        })
    }

    /// Draws text with its top left corner at the place given.
    pub fn draw(&mut self, c: &mut Canvas, text: &Text, x: f64, y: f64, color: Color) {
        let lcd = c.lcd;
        let left = ((x + c.dx) * c.scale) as f32;
        let top = ((y + c.dy) * c.scale) as f32;
        for run in &text.runs {
            let ink = run.color.map_or(color, |own| Color { a: own.a * color.a, ..own });
            let light = ((ink.r as u32 * 54 + ink.g as u32 * 183 + ink.b as u32 * 19) >> 8) as u8 & 0xF0 | 0x08;
            let table = *self.tables.entry(light).or_insert_with(|| contrast(light));
            let strength = (ink.a * c.alpha as f32 * 256.0) as u32;
            let parts = [ink.r as u32, ink.g as u32, ink.b as u32];
            for &(glyph, gx, gy) in &run.glyphs {
                let (px, py) = (left + gx, (top + gy + 0.5).floor() as i32);
                let quarter = ((px - px.floor()) * 4.0 + 0.5) as i32;
                let (px, sub) = (px.floor() as i32 + quarter / 4, (quarter % 4) as u8);
                if py + (run.size * 2.0) as i32 <= c.clip.1 || py - (run.size * 2.0) as i32 >= c.clip.3 {
                    continue;
                }
                let mask = self.mask(&run.face, run.size, glyph, sub, lcd);
                let (x0, y0) = (px + mask.left, py + mask.top);
                let (from, to) = (c.clip.0.max(x0), c.clip.2.min(x0 + mask.width));
                if from >= to {
                    continue;
                }
                let per = if lcd { 3 } else { 1 };
                let (skip, count) = ((from - x0) as usize, (to - from) as usize);
                for py in c.clip.1.max(y0)..c.clip.3.min(y0 + mask.height) {
                    let row = ((py - y0) * mask.width) as usize + skip;
                    let row = &mask.data[row * per..(row + count) * per];
                    let line = (py * c.width + from) as usize;
                    let line = &mut c.pixels[line..line + count];
                    if lcd {
                        for (under, parts_of) in line.iter_mut().zip(row.chunks_exact(3)) {
                            let mut out = 0xFF00_0000;
                            for (i, shift) in [16, 8, 0].into_iter().enumerate() {
                                let a = (table[parts_of[i] as usize] as u32 * strength) >> 8;
                                out |= ((parts[i] * a + (*under >> shift & 255) * (255 - a) + 127) / 255) << shift;
                            }
                            *under = out;
                        }
                    } else {
                        for (under, v) in line.iter_mut().zip(row) {
                            if *v > 0 {
                                *under = over(*under, parts, ((table[*v as usize] as u32 * strength) >> 8).min(255));
                            }
                        }
                    }
                }
            }
        }
    }
}

unsafe fn shape(factory: &IDWriteFactory2, face: &IDWriteFontFace, size: f32, glyph: u16, sub: u8, lcd: bool) -> Result<Mask> {
    let (advance, offset) = (0f32, DWRITE_GLYPH_OFFSET::default());
    let run = DWRITE_GLYPH_RUN {
        fontFace: std::mem::ManuallyDrop::new(Some(face.clone())), fontEmSize: size, glyphCount: 1, glyphIndices: &glyph,
        glyphAdvances: &advance, glyphOffsets: &offset, isSideways: false.into(), bidiLevel: 0,
    };
    let smooth = if lcd { DWRITE_TEXT_ANTIALIAS_MODE_CLEARTYPE } else { DWRITE_TEXT_ANTIALIAS_MODE_GRAYSCALE };
    let made = factory.CreateGlyphRunAnalysis(&run, None, DWRITE_RENDERING_MODE_NATURAL_SYMMETRIC, DWRITE_MEASURING_MODE_NATURAL,
                                              DWRITE_GRID_FIT_MODE_DEFAULT, smooth, sub as f32 / 4.0, 0.0);
    drop(std::mem::ManuallyDrop::into_inner(run.fontFace));
    let made = made?;
    let read = |kind, per: i32| -> Result<Mask> {
        let b: RECT = made.GetAlphaTextureBounds(kind)?;
        let (width, height) = (b.right - b.left, b.bottom - b.top);
        let mut data = vec![0u8; (width * height * per).max(0) as usize];
        if !data.is_empty() {
            made.CreateAlphaTexture(kind, &b, &mut data)?;
        }
        Ok(Mask { left: b.left, top: b.top, width, height, data })
    };
    if lcd {
        return read(DWRITE_TEXTURE_CLEARTYPE_3x1, 3);
    }
    let plain = read(DWRITE_TEXTURE_ALIASED_1x1, 1);
    if plain.as_ref().is_ok_and(|m| !m.data.is_empty()) {
        return plain;
    }
    // Some systems only hand out the striped kind: the middle of each three will do.
    let mut wide = read(DWRITE_TEXTURE_CLEARTYPE_3x1, 3)?;
    wide.data = wide.data.chunks(3).map(|p| ((p[0] as u32 + p[1] as u32 + p[2] as u32) / 3) as u8).collect();
    Ok(wide)
}

impl Text {
    /// The place in the text nearest to a point.
    pub fn at(&self, x: f64, y: f64) -> usize {
        let (mut after, mut inside, mut m) = (BOOL(0), BOOL(0), DWRITE_HIT_TEST_METRICS::default());
        let y = y.clamp(0.0, (self.height - 1.0).max(0.0));
        let done = unsafe { self.layout.HitTestPoint((x * self.scale) as f32, (y * self.scale) as f32, &mut after, &mut inside, &mut m) };
        if done.is_err() {
            return 0;
        }
        (m.textPosition as usize + if after.as_bool() { m.length as usize } else { 0 }).min(self.length)
    }

    /// How far from the left the caret stands before a place in the text.
    pub fn caret(&self, at: usize) -> f64 {
        let (mut x, mut y, mut m) = (0.0, 0.0, DWRITE_HIT_TEST_METRICS::default());
        let _ = unsafe { self.layout.HitTestTextPosition(at as u32, false, &mut x, &mut y, &mut m) };
        x as f64 / self.scale
    }

    /// The boxes behind a stretch of text.
    pub fn boxes(&self, from: usize, to: usize) -> Vec<Rect> {
        if from >= to {
            return Vec::new();
        }
        let mut found = vec![DWRITE_HIT_TEST_METRICS::default(); 8];
        for _ in 0..2 {
            let mut count = 0;
            let done = unsafe { self.layout.HitTestTextRange(from as u32, (to - from) as u32, 0.0, 0.0, Some(&mut found), &mut count) };
            found.resize(count as usize, Default::default());
            if done.is_ok() {
                break;
            }
        }
        let s = self.scale;
        found.iter().map(|m| rect(m.left as f64 / s, m.top as f64 / s, m.width as f64 / s, m.height as f64 / s)).collect()
    }

    /// Where the caret may stand, so it never lands inside a letter.
    pub fn stops(&self) -> Vec<usize> {
        let mut count = 0;
        let _ = unsafe { self.layout.GetClusterMetrics(None, &mut count) };
        let mut parts = vec![DWRITE_CLUSTER_METRICS::default(); count as usize];
        let _ = unsafe { self.layout.GetClusterMetrics(Some(&mut parts), &mut count) };
        let mut at = 0;
        std::iter::once(0).chain(parts.iter().map(|p| { at += p.length as usize; at })).collect()
    }

    /// How large the letters are, in real pixels.
    #[cfg(test)]
    pub fn glyph_size(&self) -> f64 {
        self.runs.first().map_or(0.0, |r| r.size as f64)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_theme_brings_its_letters() {
        let mut fonts = Fonts::new(1.0).unwrap();
        for theme in &THEMES {
            fonts.dress(theme);
            for (family, name) in [(&fonts.reading, theme.family), (&fonts.fancy, theme.fancy)] {
                assert!(name.is_empty() || family.name == wide(name), "{theme:?} lacks {name}");
            }
            // Figures all have one width, so numbers line up. Letters the theme lacks come from Windows.
            let mut width = |words: &str| fonts.text(words, theme.body, None).width;
            assert!(theme.family.is_empty() || (width("111") - width("888")).abs() < 0.01, "{theme:?}");
            assert!(width("\u{41F}\u{440}\u{438}\u{432}\u{435}\u{442}") > 20.0 && width("\u{E9}\u{DF}") > 8.0);
        }
    }
}
