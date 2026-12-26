//! Paints the popup and the settings window in the situations listed in test/looks.json, without opening any window.
//! Usage: shots <looks.json> <folder> <scale>
#[cfg(windows)]
fn main() {
    use ask_claude::ui::{draw::Canvas, popup::{Item, Popup}, settings::Settings, text::Fonts, view::*, Feel, Say, Status};
    use serde_json::Value;

    enum Window { Popup(Box<Popup>), Settings(Box<Settings>) }

    let args: Vec<String> = std::env::args().collect();
    let looks: Value = serde_json::from_slice(&std::fs::read(&args[1]).unwrap()).unwrap();
    let scale: f64 = args[3].parse().unwrap();
    let feel = Feel { still: true, blink: 0.0 };
    println!("font {}", Fonts::new(scale).unwrap().family());
    for look in looks["popup"].as_array().unwrap().iter().map(|l| (true, l)).chain(looks["settings"].as_array().unwrap().iter().map(|l| (false, l))) {
        let (popup, look) = look;
        let mut fonts = Fonts::new(scale).unwrap();
        if let Some((a, b)) = std::env::var("INK").ok().and_then(|v| v.split_once(',').map(|(a, b)| (a.parse().unwrap(), b.parse().unwrap()))) {
            fonts.ink = (a, b);
        }
        if let Ok(t) = std::env::var("TUNE") {
            fonts.tune = (t[..1].parse().unwrap(), &t[1..] == "s");
        }
        let mut now = 1000.0;
        let words = |v: &Value| v.as_str().unwrap_or("").to_string();
        let mut window = if popup { Window::Popup(Box::new(Popup::new(fonts, feel))) } else { Window::Settings(Box::new(Settings::new(fonts, feel))) };
        let mut size = (460.0, 660.0);
        if !popup {
            size.1 = look["height"].as_f64().unwrap_or(700.0);
            if let Window::Settings(s) = &mut window { s.resize(now, size); s.input(now, Input::Focus(true)); }
        } else if let Window::Popup(p) = &mut window {
            p.say(now, &Say::Room(560.0));
            p.input(now, Input::Focus(true));
        }
        for step in look["steps"].as_array().unwrap() {
            now += 50.0;
            let (kind, what) = (words(&step[0]), &step[1]);
            let point = |nodes: &[Node]| {
                let id = Id::named(&words(what)).unwrap();
                let area = nodes.iter().find(|n| n.id == id).unwrap_or_else(|| panic!("{id:?} isn't there")).area;
                (area.x + area.w / 2.0, area.y + area.h / 2.0)
            };
            match (&mut window, kind.as_str()) {
                (Window::Popup(p), "say") => {
                    let v = &step[2];
                    let say = match words(what).as_str() {
                        "show" => Say::Show { summoned: v["summoned"] == true, empty: v["empty"] == true },
                        "question" => Say::Question {
                            text: words(&v["text"]), fresh: v["fresh"] == true, again: v["again"] == true, model: words(&v["model"]), effort: words(&v["effort"]),
                            item: v["item"].is_object().then(|| Item { name: words(&v["item"]["name"]), note: words(&v["item"]["note"]), quest: v["item"]["quest"] == true }),
                        },
                        "partial" => Say::Partial(words(v)),
                        "answer" => Say::Answer { text: words(&v["text"]), failed: v["failed"] == true },
                        "newer" => Say::Newer(Some(words(v))),
                        "notice" => Say::Notice(words(v)),
                        other => panic!("{other}"),
                    };
                    p.say(now, &say);
                }
                (Window::Settings(s), "status") => {
                    let mut status = Status {
                        version: "0.11.0".into(), model: "sonnet".into(), effort: "medium".into(), keys: (6, 32), moved: what["moved"] == true, paused: what["paused"] == true,
                        startup: what["startup"] == true, shortcut_taken: what["shortcutTaken"] == true, ..Default::default()
                    };
                    status.addon.installed = what["addon"]["installed"] != false;
                    status.addon.problem = words(&what["addon"]["problem"]);
                    status.addon.then = match words(&what["addon"]["then"]).as_str() { "reload" => "reload", "restart" => "restart", _ => "" };
                    if what["update"].is_object() {
                        status.update = Some(ask_claude::ui::pretend_update(&words(&what["update"]["version"]), &words(&what["update"]["notes"])));
                    }
                    s.status(now, &status);
                }
                (Window::Settings(s), "claude") => s.claude(now, &words(what), ""),
                (w, "click" | "hover") => {
                    let (x, y) = point(match w { Window::Popup(p) => &p.nodes, Window::Settings(s) => &s.nodes });
                    let mut send = |i: Input| match w { Window::Popup(p) => p.input(now, i), Window::Settings(s) => s.input(now, i) };
                    send(Input::Move { x, y });
                    if kind == "click" {
                        send(Input::Down { x, y, times: 1, shift: false });
                        send(Input::Up { x, y });
                        send(Input::Move { x: 2.0, y: 655.0 });
                    }
                }
                (w, "key") => {
                    let held = Held { shift: words(what).starts_with("Shift+"), ..Default::default() };
                    let key = match words(what).trim_start_matches("Shift+") { "Tab" => Key::Tab, "End" => Key::End, "ArrowLeft" => Key::Left, "ArrowRight" => Key::Right, "Escape" => Key::Escape, k => panic!("{k}") };
                    match w { Window::Popup(p) => p.input(now, Input::Key(key, held)), Window::Settings(s) => s.input(now, Input::Key(key, held)) }
                }
                (Window::Popup(p), "type") => p.input(now, Input::Typed(words(what))),
                (_, other) => panic!("{other}"),
            }
            for _ in 0..6 {
                now += 17.0;
                match &mut window { Window::Popup(p) => { p.tick(now); } Window::Settings(s) => { s.tick(now); } }
            }
        }
        let (w, h) = ((size.0 * scale).round() as i32, (size.1 * scale).round() as i32);
        let (mut pixels, mut shadows) = (vec![0u32; (w * h) as usize], Vec::new());
        let mut c = Canvas::new(&mut pixels, w, h, scale, &mut shadows);
        c.clear(0xFF5A_4438);
        c.lcd = !popup && std::env::var("LCD").is_ok();
        match &mut window { Window::Popup(p) => p.paint(&mut c, now), Window::Settings(s) => s.paint(&mut c, now) }
        let name = format!("{}/{}-{}.png", args[2], if popup { "p" } else { "s" }, look["name"].as_str().unwrap());
        let mut png = png::Encoder::new(std::fs::File::create(name).unwrap(), w as u32, h as u32);
        png.set_color(png::ColorType::Rgb);
        let bytes: Vec<u8> = pixels.iter().flat_map(|p| [(p >> 16) as u8, (p >> 8) as u8, *p as u8]).collect();
        png.write_header().unwrap().write_image_data(&bytes).unwrap();
    }
}

#[cfg(not(windows))]
fn main() {}
