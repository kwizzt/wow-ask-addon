//! How long one picture of the popup takes, with a long answer in it.
#[cfg(windows)]
fn main() {
    use ask_claude::ui::{draw::Canvas, popup::Popup, text::Fonts, view::*, Feel, Say};
    for scale in [1.0, 1.5, 2.0] {
        let mut p = Popup::new(Fonts::new(scale).unwrap(), Feel { still: true, blink: 0.0 });
        p.say(0.0, &Say::Room(560.0));
        p.say(0.0, &Say::Show { summoned: true, empty: true });
        p.say(0.0, &Say::Question { text: "one".into(), item: None, fresh: false, again: false, model: String::new(), effort: String::new() });
        p.say(0.0, &Say::Answer { text: "This is one of many words in a long answer. ".repeat(60), failed: false });
        for i in 0..5 { p.tick(20.0 * i as f64); }
        p.input(200.0, Input::Focus(true));
        let (w, h) = ((460.0 * scale) as i32, (604.0 * scale) as i32);
        let (mut pixels, mut shadows) = (vec![0u32; (w * h) as usize], Vec::new());
        let mut times: Vec<f64> = (0..60).map(|i| {
            let began = std::time::Instant::now();
            p.tick(300.0 + i as f64);
            pixels.fill(0);
            p.paint(&mut Canvas::new(&mut pixels, w, h, scale, &mut shadows), 300.0 + i as f64);
            began.elapsed().as_secs_f64() * 1000.0
        }).collect();
        times.sort_by(f64::total_cmp);
        println!("scale {scale}: {:.1} ms, slowest {:.1} ms", times[30], times[59]);
    }
}
#[cfg(not(windows))]
fn main() {}
