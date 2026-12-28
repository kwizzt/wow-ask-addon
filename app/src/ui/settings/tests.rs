//! Drives the settings as Windows would.
use super::*;

fn new(change: impl FnOnce(&mut Status)) -> Settings {
    let mut s = Settings::new(Fonts::new(1.0).unwrap(), Feel { still: true, blink: 0.0 });
    let mut status = Status { version: "1.2.3".into(), model: "sonnet".into(), effort: "medium".into(), keys: (6, 0x20), ..Default::default() };
    status.addon.installed = true;
    change(&mut status);
    s.status(0.0, &status);
    s.claude(0.0, Claude::Ready, "");
    s.input(0.0, Input::Focus(true));
    s
}

fn click(s: &mut Settings, id: Id) -> Vec<Do> {
    let b = s.nodes.iter().find(|n| n.id == id).unwrap_or_else(|| panic!("{id:?} isn't there")).area;
    let (x, y) = (b.x + b.w / 2.0, b.y + b.h / 2.0);
    s.input(0.0, Input::Down { x, y, times: 1, shift: false });
    s.input(0.0, Input::Up { x, y });
    std::mem::take(&mut s.out)
}

fn told(s: &Settings, id: Id) -> String {
    s.nodes.iter().find(|n| n.id == id).map(|n| n.name.clone()).unwrap_or_default()
}

#[test]
fn every_button_asks_for_its_thing() {
    let mut s = new(|s| s.moved = true);
    for (id, wish) in [
        (Id::Site, Do::OpenSite), (Id::Theme(4), Do::Choose(Choice::Theme("forge"))), (Id::Model(2), Do::Choose(Choice::Model("opus"))), (Id::Effort(4), Do::Choose(Choice::Effort("max"))), (Id::AddonGo, Do::ChooseWow),
        (Id::Spot, Do::Choose(Choice::UsualSpot)), (Id::Try, Do::TryPopup), (Id::Paused, Do::Choose(Choice::Paused(true))),
        (Id::Startup, Do::Choose(Choice::Startup(true))), (Id::Channel(1), Do::Choose(Choice::Beta(true))), (Id::Versions, Do::Versions), (Id::PlaceOpen, Do::OpenPlace), (Id::PlaceMove, Do::Relocate), (Id::Check, Do::CheckUpdate), (Id::ClaudeGo, Do::Claude(ClaudeStep::Test)),
    ] {
        if matches!(id, Id::Channel(_) | Id::Versions | Id::PlaceOpen | Id::PlaceMove | Id::Check) {
            s.input(0.0, Input::Key(Key::End, Held::NONE));
        }
        assert_eq!(click(&mut s, id), [wish]);
    }
    assert_eq!(told(&s, Id::CheckNote), "Checking...");
    s.checked(0.0, true);
    assert_eq!(told(&s, Id::CheckNote), "You have the newest version.");
    s.checked(0.0, false);
    assert!(told(&s, Id::CheckNote).contains("Couldn't reach"));
    assert!(told(&s, Id::ClaudeNote).contains("Asking Claude"));
    s.claude(0.0, Claude::Works, "");
    assert!(told(&s, Id::ClaudeNote).contains("Works. Claude answered."));
    s.claude(0.0, Claude::Ready, "Not signed in yet.");
    assert!(told(&s, Id::ClaudeNote).contains("Not signed in yet."));
    s.claude(0.0, Claude::Missing, "");
    assert_eq!(click(&mut s, Id::ClaudeGo), [Do::Claude(ClaudeStep::Install)]);
    s.claude(0.0, Claude::SignedOut, "");
    assert_eq!(click(&mut s, Id::ClaudeGo), [Do::Claude(ClaudeStep::SignIn)]);
}

#[test]
fn everything_fits_in_every_theme() {
    for theme in &THEMES {
        let mut s = new(|s| (s.theme, s.moved, s.update) = (theme.key, true, Some(Update::pretend("1.3.0", "- Something new"))));
        s.now.place = format!("C:\\Users\\{}\\AppData\\Local\\Sagestone", "averylongname".repeat(5)); // one word, longer than a line
        s.claude(0.0, Claude::Missing, "");
        for size in [SIZE, LEAST] {
            s.resize(0.0, size);
            for n in s.nodes.iter().filter(|n| n.role != Role::Track) {
                assert!(n.area.x >= 0.0 && n.area.right() <= size.0 - 12.0, "{theme:?}: {:?} sticks out", n.id);
            }
        }
        assert!(s.nodes.iter().any(|n| n.on && n.name == format!("{} theme", theme.name)));
    }
}

#[test]
fn choosing_new_keys() {
    let mut s = new(|_| {});
    let keys = |a: u32, b: u32| Do::Choose(Choice::Keys((a, b)));
    let held = |ctrl, alt, shift| Held { ctrl, alt, shift };
    assert_eq!(told(&s, Id::Keys), "Ctrl+Shift+Space");
    assert_eq!(click(&mut s, Id::Keys), [Do::Choose(Choice::NoKeys)]);
    assert!(s.capturing() && told(&s, Id::Keys) == "Press keys...");
    s.input(0.0, Input::Raw(0x11, held(true, false, false))); // only Ctrl so far
    assert!(s.capturing() && s.out.is_empty());
    s.input(0.0, Input::Raw(0x78, held(true, true, false)));
    assert_eq!(std::mem::take(&mut s.out), [keys(3, 0x78)]);
    click(&mut s, Id::Keys);
    s.input(0.0, Input::Raw(0x1B, Held::NONE)); // Esc keeps the old ones
    assert_eq!(std::mem::take(&mut s.out), [keys(6, 0x20)]);
    click(&mut s, Id::Keys);
    s.input(0.0, Input::Focus(false)); // so does clicking away
    assert_eq!(std::mem::take(&mut s.out), [keys(6, 0x20)]);
    assert!(!s.capturing());
    s.keys_problem(0.0, "Use Ctrl or Alt with another key.");
    assert!(told(&s, Id::KeysNote).contains("Use Ctrl"));
    assert_eq!((keys_words((3, 0x78)), keys_words((0, 0x61)), keys_words((2, 0xBA))), ("Ctrl+Alt+F9".into(), "Num 1".into(), "Ctrl+key 186".into()));
}

#[test]
fn updating() {
    let mut s = new(|s| s.update = Some(Update::pretend("1.3.0", &"- Something new\n".repeat(20))));
    assert!(told(&s, Id::Notes).contains("Version 1.3.0 is ready") && s.notes_most > 0.0);
    let b = s.nodes.iter().find(|n| n.id == Id::Notes).unwrap().area;
    s.input(0.0, Input::Move { x: b.x + 5.0, y: b.y + 5.0 });
    s.input(0.0, Input::Wheel { notches: -1.0 });
    assert!(s.notes_scroll > 0.0 && s.scroll.target() == 0.0);
    assert_eq!(click(&mut s, Id::Install), [Do::InstallUpdate]);
    assert!(told(&s, Id::Notes).contains("Downloading") && click(&mut s, Id::Install).is_empty()); // once is enough
    s.install_failed(0.0, "The download was damaged. Try again.");
    assert!(told(&s, Id::Notes).contains("damaged") && told(&s, Id::Install) == "Try again");
    assert_eq!(click(&mut s, Id::Install), [Do::InstallUpdate]);
}

#[test]
fn everything_works_from_the_keyboard() {
    let mut s = new(|_| {});
    s.resize(0.0, (460.0, 430.0));
    let mut order = Vec::new();
    for _ in 0..15 {
        s.input(0.0, Input::Key(Key::Tab, Held::NONE));
        let id = s.focus().unwrap();
        let b = s.nodes.iter().find(|n| n.id == id).unwrap().area;
        assert!(b.y >= 0.0 && b.bottom() <= 430.0, "{id:?} was scrolled into view");
        order.push(id);
    }
    assert_eq!(order, [Id::Site, Id::ClaudeGo, Id::AddonGo, Id::Startup, Id::Paused, Id::Theme(0), Id::Model(1), Id::Effort(1), Id::Keys, Id::Try, Id::Channel(0), Id::Versions, Id::PlaceOpen, Id::PlaceMove, Id::Check]);
    for _ in 0..10 {
        s.input(0.0, Input::Key(Key::Tab, Held::SHIFT));
    }
    s.input(0.0, Input::Key(Key::Space, Held::NONE));
    assert_eq!(std::mem::take(&mut s.out), [Do::Choose(Choice::Paused(true))]);
}

fn pixels(s: &mut Settings) -> Vec<u32> {
    let (w, h) = (s.size.0 as usize, s.size.1 as usize);
    let (mut pixels, mut shadows) = (vec![0u32; w * h], Vec::new());
    s.paint(&mut Canvas::new(&mut pixels, w as i32, h as i32, 1.0, &mut shadows), 0.0);
    pixels
}

#[test]
fn everything_you_can_press_shows_its_words() {
    for theme in &THEMES {
        let mut s = new(|s| (s.theme, s.place, s.moved) = (theme.key, "C:\\Apps\\Sagestone".into(), true));
        s.resize(0.0, (460.0, 2000.0));
        let with = pixels(&mut s);
        let words = |n: &Node| matches!(n.role, Role::Button | Role::Choice) && !matches!(n.id, Id::Theme(_));
        let all: Vec<usize> = (0..s.nodes.len()).filter(|i| words(&s.nodes[*i])).collect();
        for id in [Id::Channel(0), Id::Channel(1), Id::PlaceOpen, Id::PlaceMove] {
            assert!(all.iter().any(|i| s.nodes[*i].id == id), "{id:?} isn't there");
        }
        for i in all {
            let name = std::mem::take(&mut s.nodes[i].name);
            let changed = pixels(&mut s).iter().zip(&with).filter(|(a, b)| a != b).count();
            assert!(changed > 20, "{theme:?}: {:?} doesn't show \"{name}\"", s.nodes[i].id);
            s.nodes[i].name = name;
        }
    }
}

#[test]
fn moving_to_another_folder() {
    let mut s = new(|s| s.place = "C:\\Apps\\Sagestone".into());
    assert_eq!(told(&s, Id::PlaceNote), "Installed in: C:\\Apps\\Sagestone");
    s.moving(0.0, "Sagestone is already in that folder.", true);
    assert!(told(&s, Id::PlaceNote).contains("already"));
    s.input(0.0, Input::Key(Key::End, Held::NONE));
    assert_eq!(click(&mut s, Id::PlaceMove), [Do::Relocate]);
    assert!(told(&s, Id::PlaceNote).contains("Apps")); // the old problem is gone
    s.moving(0.0, "Moving to D:\\Sagestone.", false);
    let status = Status { updating: true, ..s.now.clone() };
    s.status(0.0, &status);
    s.input(0.0, Input::Key(Key::End, Held::NONE));
    assert!(click(&mut s, Id::PlaceMove).is_empty() && told(&s, Id::PlaceNote).contains("Moving to D:")); // once is enough
}

#[test]
fn going_to_another_version() {
    let all = || Some(["1.3.0-beta.2", "1.3.0-beta.1", "1.2.3", "1.2.2", "1.2.1", "1.2.0", "1.1.0", "1.0.0"].map(|v| Update::pretend(v, "- Something new")).to_vec());
    let names = |s: &Settings| s.nodes.iter().filter(|n| matches!(n.id, Id::ReleaseNote(_))).map(|n| n.name.split(':').next().unwrap().to_string()).collect::<Vec<_>>();
    for theme in &THEMES {
        let mut s = new(|s| (s.theme, s.beta) = (theme.key, true));
        s.resize(0.0, (420.0, 2400.0));
        s.versions(0.0, all()); // nobody asked
        assert!(names(&s).is_empty());
        assert_eq!(click(&mut s, Id::Versions), [Do::Versions]);
        assert!(told(&s, Id::VersionsNote).contains("Getting"));
        s.versions(0.0, None);
        assert!(told(&s, Id::VersionsNote).contains("Couldn't reach"));
        assert_eq!(click(&mut s, Id::Versions), [Do::Versions]);
        s.versions(0.0, all());
        assert_eq!(names(&s), ["1.3.0-beta.2 (latest)", "1.3.0-beta.1", "1.2.3 (installed)", "1.2.2", "1.2.1"]);
        assert!(!s.nodes.iter().any(|n| n.id == Id::Release(2)) && s.nodes.iter().all(|n| n.area.right() <= 420.0));
        click(&mut s, Id::MoreReleases);
        assert!(names(&s).len() == 8 && !s.nodes.iter().any(|n| n.id == Id::MoreReleases));
        assert_eq!(click(&mut s, Id::Release(1)), [Do::InstallVersion("1.3.0-beta.1".into())]);
        assert!(told(&s, Id::ReleaseNote(1)).contains("Downloading") && click(&mut s, Id::Release(3)).is_empty()); // one at a time
        s.install_failed(0.0, "The download was damaged. Try again.");
        assert!(told(&s, Id::ReleaseNote(1)).contains("damaged") && s.install.is_none());
        // Stable has only the finished ones.
        let status = Status { beta: false, stay: true, ..s.now.clone() };
        s.status(0.0, &status);
        assert_eq!(names(&s)[..2], ["1.2.3 (latest, installed)", "1.2.2"]);
        assert!(told(&s, Id::VersionsNote).contains("You picked it"));
        assert_eq!(click(&mut s, Id::Release(1)), [Do::InstallVersion("1.2.2".into())]);
        click(&mut s, Id::Versions);
        assert!(names(&s).is_empty());
    }
    // The latest is the usual one, and one press away after picking another.
    let mut s = new(|_| {});
    assert_eq!(told(&s, Id::VersionsNote), "Version: Latest (you have 1.2.3)");
    let status = Status { update: Some(Update::pretend("1.3.0", "- New")), ..s.now.clone() };
    s.resize(0.0, (420.0, 2400.0));
    s.status(0.0, &status);
    assert!(told(&s, Id::VersionsNote).contains("1.3.0 is ready") && !s.nodes.iter().any(|n| n.id == Id::Latest));
    s.status(0.0, &Status { stay: true, ..status });
    assert!(s.nodes.iter().all(|n| n.area.x >= 0.0 && n.area.right() <= 420.0));
    assert_eq!(click(&mut s, Id::Latest), [Do::InstallUpdate]);
    assert!(told(&s, Id::VersionsNote).contains("Downloading") && click(&mut s, Id::Latest).is_empty());
    s.install_failed(0.0, "The download was damaged. Try again.");
    assert!(told(&s, Id::VersionsNote).contains("damaged") && click(&mut s, Id::Latest) == [Do::InstallUpdate]);
}

#[test]
fn choosing_a_channel() {
    let mut s = new(|_| {});
    s.input(0.0, Input::Key(Key::End, Held::NONE));
    assert!(click(&mut s, Id::Channel(0)).is_empty()); // it is that already
    assert_eq!(click(&mut s, Id::Channel(1)), [Do::Choose(Choice::Beta(true))]);
    assert_eq!(told(&s, Id::CheckNote), "Checking...");
    let on = |s: &Settings, id| s.nodes.iter().any(|n| n.id == id && n.on);
    assert!(on(&s, Id::Channel(0)) && !on(&s, Id::Channel(1))); // until the app says so
    let mut s = new(|s| s.beta = true);
    assert!(on(&s, Id::Channel(1)));
    s.input(0.0, Input::Key(Key::End, Held::NONE));
    assert_eq!(click(&mut s, Id::Channel(0)), [Do::Choose(Choice::Beta(false))]);
}

#[test]
fn nothing_moves_when_nothing_happens() {
    let mut s = new(|_| {});
    assert_eq!(s.tick(1.0), Next::Never);
    s.feel(Feel { still: false, blink: 0.0 });
    s.claude(2.0, Claude::Checking, "");
    assert_eq!(s.tick(3.0), Next::At(36.0)); // its mark breathes
}
