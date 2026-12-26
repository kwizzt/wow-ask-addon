//! Paints the popup's animations as a strip of pictures. Usage: film <folder>
#[cfg(windows)]
fn main() {
    use ask_claude::ui::{draw::Canvas, popup::{Item, Popup}, text::Fonts, view::*, Feel, Say};
    let folder = std::env::args().nth(1).unwrap();
    let mut p = Popup::new(Fonts::new(1.0).unwrap(), Feel { still: false, blink: 530.0 });
    let mut now = 1000.0;
    p.say(now, &Say::Room(560.0));
    p.say(now, &Say::Show { summoned: false, empty: true });
    p.say(now, &Say::Question { text: "x upgrade".into(), item: Some(Item { name: "Tooth of Eranikus".into(), note: "37.1 DPS, needs level 51".into(), quest: false }), fresh: true, again: false, model: "sonnet".into(), effort: "medium".into() });
    let answer = "VERDICT | Ret | UPGRADE | You gain 9 Strength, 1% crit and 1% hit over Flame Wrath. You lose its fire proc.\nVERDICT | Prot | SKIP | It's two-handed, so you'd have to give up your shield.\n\nKeep Flame Wrath for big pulls.";
    let mut n = 0;
    let mut worst = 0.0f64;
    let mut frame = |p: &mut Popup, now: f64, keep: bool| {
        let began = std::time::Instant::now();
        p.tick(now);
        let (w, h) = (460, 420);
        let (mut pixels, mut shadows) = (vec![0u32; (w * h) as usize], Vec::new());
        let mut c = Canvas::new(&mut pixels, w, h, 1.0, &mut shadows);
        p.paint(&mut c, now);
        worst = worst.max(began.elapsed().as_secs_f64() * 1000.0);
        if keep {
            let o = p.opacity(now);
            let bytes: Vec<u8> = pixels.iter().flat_map(|v| {
                let a = (v >> 24) as f64 / 255.0 * o;
                [(16, 0x5A), (8, 0x44), (0, 0x38)].map(|(s, g)| ((v >> s & 255) as f64 * o + g as f64 * (1.0 - a)).min(255.0) as u8)
            }).collect();
            let mut png = png::Encoder::new(std::fs::File::create(format!("{folder}/{n:03}.png")).unwrap(), w as u32, h as u32);
            png.set_color(png::ColorType::Rgb);
            png.write_header().unwrap().write_image_data(&bytes).unwrap();
            n += 1;
        }
    };
    for i in 0..24 { now += 16.67; frame(&mut p, now, i % 4 == 0); }
    p.say(now, &Say::Answer { text: answer.into(), failed: false });
    for i in 0..60 { now += 16.67; frame(&mut p, now, i % 8 == 2); }
    let pick = p.nodes.iter().find(|n| n.id == Id::Pick).unwrap().area;
    p.input(now, Input::Down { x: pick.x + 9.0, y: pick.y + 9.0, times: 1, shift: false });
    p.input(now, Input::Up { x: pick.x + 9.0, y: pick.y + 9.0 });
    for i in 0..12 { now += 16.67; frame(&mut p, now, i % 3 == 0); }
    p.hide(now);
    for i in 0..12 { now += 16.67; frame(&mut p, now, i % 3 == 0); }
    println!("{n} pictures, slowest frame {worst:.1} ms");
}
#[cfg(not(windows))]
fn main() {}
