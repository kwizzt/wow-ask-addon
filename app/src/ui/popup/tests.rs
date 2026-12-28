//! Drives the popup with a clock that only moves when told to.
use super::turn::What;
use super::*;
use crate::ui::draw::Canvas;
use crate::ui::text::Style;
use crate::ui::Status;

/// A popup with a clock that only moves when told to.
struct Test {
    p: Popup,
    now: f64,
}

const A: &str = "VERDICT | Ret | UPGRADE | You gain 9 Strength, 1% crit and 1% hit over Flame Wrath. You lose its fire proc.\nVERDICT | Prot | SKIP | It's two-handed, so you'd have to give up your shield.\n\nKeep Flame Wrath for big pulls.";

impl Test {
    fn new() -> Test {
        let mut t = Test { p: Popup::new(Fonts::new(1.0).unwrap(), Feel { still: false, blink: 530.0 }), now: 5000.0 };
        t.say(Say::Room(560.0));
        t
    }
    fn wait(&mut self, time: f64) {
        let end = self.now + time;
        while self.now < end {
            self.now += FRAME;
            self.p.tick(self.now);
        }
    }
    fn say(&mut self, say: Say) {
        self.p.say(self.now, &say);
    }
    fn show(&mut self, summoned: bool) {
        self.say(Say::Show { summoned, empty: self.p.turns.is_empty() });
        if summoned {
            self.send(Input::Focus(true));
        }
    }
    fn ask(&mut self, text: &str, item: Option<(&str, &str)>, fresh: bool) {
        let item = item.map(|(name, note)| Item { name: name.into(), note: note.into(), quest: false });
        self.say(Say::Question { text: text.into(), item, fresh, again: false, model: "sonnet".into(), effort: "medium".into() });
    }
    fn answer(&mut self, text: &str) {
        self.say(Say::Answer { text: text.into(), failed: false, saved: None });
    }
    fn send(&mut self, input: Input) {
        self.p.input(self.now, input);
    }
    fn at(&self, id: Id) -> (f64, f64) {
        let b = self.p.nodes.iter().find(|n| n.id == id).unwrap_or_else(|| panic!("{id:?} isn't there")).area;
        (b.x + b.w / 2.0, b.y + b.h / 2.0)
    }
    fn there(&self, id: Id) -> bool {
        self.p.nodes.iter().any(|n| n.id == id)
    }
    fn press(&mut self, x: f64, y: f64, times: u32) {
        self.send(Input::Move { x, y });
        self.send(Input::Down { x, y, times, shift: false });
        self.send(Input::Up { x, y });
    }
    fn click(&mut self, id: Id) {
        let (x, y) = self.at(id);
        self.press(x, y, 1);
    }
    fn key(&mut self, key: Key, held: Held) {
        self.send(Input::Key(key, held));
    }
    fn out(&mut self) -> Vec<Do> {
        std::mem::take(&mut self.p.out)
    }
    fn height(&self) -> f64 {
        self.p.height.at(self.now)
    }
    /// Everything that can be read in the chat right now.
    fn seen(&self) -> String {
        self.p.nodes.iter().filter(|n| matches!(n.id, Id::Said(..) | Id::Words(_))).map(|n| n.name.as_str()).collect::<Vec<_>>().join("\n")
    }
    fn note(&self) -> String {
        self.p.nodes.iter().find(|n| n.id == Id::Note).map(|n| n.name.clone()).unwrap_or_default()
    }
}

#[test]
fn every_theme_works_the_same() {
    for theme in &theme::THEMES {
        let mut t = Test::new();
        t.say(Say::Status(Box::new(Status { theme: theme.key, model: "sonnet".into(), effort: "medium".into(), ..Default::default() })));
        t.show(true);
        t.ask("[x] upgrade", Some(("Tooth of Eranikus", "37.1 DPS")), true);
        t.answer(A);
        t.wait(1500.0);
        assert!(t.seen().contains("Upgrade") && t.seen().contains("Skip") && t.seen().contains("Keep Flame Wrath"), "{theme:?}: {}", t.seen());
        t.click(Id::Pick);
        t.wait(400.0);
        t.click(Id::Model(2));
        assert!(t.out().contains(&Do::Choose(Choice::Model("opus"))), "{theme:?}");
        t.wait(400.0);
        let menu = t.p.menu_box();
        for n in &t.p.nodes {
            let home = if matches!(n.id, Id::Model(_) | Id::Effort(_) | Id::Again) { menu } else { t.p.panel(t.now) };
            assert!(n.area.x >= home.x && n.area.right() <= home.right() && n.area.y >= home.y && n.area.bottom() <= home.bottom(), "{theme:?}: {:?} sticks out", n.id);
        }
        // The words in the menu's rows fit their buttons.
        for (id, words) in [(Id::Effort(1), "Medium"), (Id::Model(1), "Sonnet")] {
            let wide = t.p.fonts.text(words, Style { bold: true, ..theme.choice }, None).width;
            assert!(wide < t.p.node(id).unwrap().area.w, "{theme:?}: {words} is too wide");
        }
        let (w, h) = t.p.size(t.now);
        let (w, h) = ((w * 1.25) as i32, (h * 1.25) as i32);
        let (mut pixels, mut shadows) = (vec![0u32; (w * h) as usize], Vec::new());
        t.p.rescale(1.25, t.now);
        t.p.paint(&mut Canvas::new(&mut pixels, w, h, 1.25, &mut shadows), t.now);
        assert!(pixels.iter().any(|p| p >> 24 == 255), "{theme:?} isn't painted");
    }
}

#[test]
fn a_question_from_the_game_from_start_to_finish() {
    let mut t = Test::new();
    t.show(false);
    t.ask("[Flameslash Crescent] Is this an upgrade for any of my equipment sets?", Some(("Flameslash Crescent", "50.6 DPS")), true);
    t.wait(400.0);
    assert_eq!((t.p.title.as_str(), t.p.opacity(t.now), t.p.slide.at(t.now)), ("Thinking", 1.0, 0.0));
    let short = t.height();
    assert!(!t.seen().contains("upgrade")); // the heading says enough
    t.say(Say::Partial("Let me look that up".into()));
    t.wait(300.0);
    t.say(Say::Searching);
    assert_eq!(t.p.title, "Searching");
    for end in (0..A.len()).step_by(23) {
        t.say(Say::Partial(A[..end + 23.min(A.len() - end)].into()));
        t.wait(60.0);
        assert!(!t.seen().contains("VERDICT") && !t.seen().contains(" | "), "{}", t.seen());
        assert!(end < 60 || !t.seen().contains("Let me"), "{}", t.seen());
    }
    assert_eq!(t.p.title, "Answering");
    t.ask("[x] upgrade", Some(("B", "")), true);
    t.answer(A); // all at once
    for _ in 0..40 {
        t.wait(FRAME);
        assert!(!t.seen().contains("VERDICT") && !t.seen().contains(" | "), "{}", t.seen());
    }
    t.wait(700.0);
    assert!(t.p.title == NAME && t.p.counting.is_some() && t.height() > short + 80.0);
    assert!(t.seen().contains("\u{2191} Upgrade") && t.seen().contains("\u{2715} Skip") && t.seen().contains("Keep Flame Wrath"));
    assert_eq!(t.p.size(t.now), (WIDTH, t.height())); // nothing invisible around it
    // Nobody touches it, so it goes away by itself.
    t.wait(19000.0);
    assert!(t.p.is_open());
    t.wait(1500.0);
    assert!(!t.p.is_open());
    assert_eq!(t.out(), [Do::Closing, Do::Faded]);
    assert_eq!(t.p.tick(t.now), Next::Never); // and then nothing happens anymore
}

#[test]
fn stays_while_it_is_used() {
    let mut t = Test::new();
    t.show(false);
    t.ask("x upgrade", Some(("A", "b")), true);
    t.answer("Yes.");
    t.wait(700.0);
    let (x, y) = t.at(Id::Title);
    t.send(Input::Move { x, y }); // pointing at it stops the clock
    assert!(t.p.counting.is_none());
    t.send(Input::Leave);
    assert!(t.p.counting.is_some());
    t.click(Id::Words(0)); // and using it keeps it
    assert_eq!(t.out(), [Do::Engage]);
    t.send(Input::Focus(true));
    t.send(Input::Leave);
    t.wait(25000.0);
    assert!(t.p.is_open() && t.p.counting.is_none());
}

#[test]
fn typing_and_following_up() {
    let mut t = Test::new();
    t.show(true);
    t.send(Input::Typed("Is it worth 40g?".into()));
    t.key(Key::Enter, Held::NONE);
    assert_eq!(t.out(), [Do::Typed("Is it worth 40g?".into())]);
    t.say(Say::Sent);
    assert!(t.p.field.is_empty());
    t.ask("Is it worth 40g?", None, false);
    t.send(Input::Typed("And".into()));
    t.key(Key::Enter, Held::NONE); // one at a time
    assert_eq!((t.out(), t.p.field.words()), (vec![], "And".into()));
    let long = "Yes. ".to_string() + &"This is a longer answer that keeps going for a while. ".repeat(22);
    t.say(Say::Partial(long[..300].into()));
    t.wait(300.0);
    t.answer(&long);
    t.wait(1600.0);
    assert!(t.height() == 560.0 && t.p.long);
    assert_eq!(t.p.scroll.at(t.now), 0.0); // a long first answer is read from its top
    t.ask("So?", None, false);
    t.wait(50.0);
    assert!((t.p.scroll.at(t.now) - t.p.most(t.now)).abs() < 1.0, "a follow-up is in view");
    t.answer("Yes.");
    t.wait(300.0);
    t.key(Key::Letter('A'), Held::CTRL);
    t.key(Key::Back, Held::NONE);
    t.click(Id::Send);
    assert_eq!(t.out(), []); // nothing to send
    let send = |t: &Test| (!t.p.nodes.iter().find(|n| n.id == Id::Send).unwrap().off, t.p.dimmed.target());
    assert_eq!(send(&t), (false, 0.5));
    t.send(Input::Typed("  ".into()));
    assert_eq!(send(&t), (false, 0.5)); // spaces are nothing
    t.send(Input::Typed("why?".into()));
    assert_eq!(send(&t), (true, 1.0));
    t.click(Id::Send);
    assert_eq!(t.out(), [Do::Typed("why?".into())]);
    t.say(Say::Sent);
    assert_eq!(send(&t), (false, 0.5));
}

#[test]
fn a_new_item_starts_its_own_view() {
    let mut t = Test::new();
    t.show(true);
    t.ask("[x] Is this an upgrade?", Some(("Freezing Band", "needs level 47")), true);
    t.answer(A);
    t.wait(1100.0);
    t.ask("[x] Is this an upgrade?", Some(("Tooth of Eranikus", "37.1 DPS")), true);
    t.answer("KEEP | Prot | Already in this set.");
    t.wait(900.0);
    assert!(!t.seen().contains("Freezing Band") && t.seen().contains("Tooth of Eranikus") && t.seen().contains("\u{2713} In use"));
    assert!(t.height() < 300.0 && !t.p.long);
    t.ask("Why?", None, false);
    t.answer("Because.");
    t.wait(700.0);
    assert!(t.seen().contains("Tooth of Eranikus") && t.seen().contains("Because."));
    t.send(Input::Wheel { notches: 5.0 }); // older ones are a scroll away
    t.wait(200.0);
    assert!(t.seen().contains("Freezing Band"), "{}", t.seen());
}

#[test]
fn one_question_right_after_another() {
    let mut t = Test::new();
    t.show(false);
    t.ask("one", None, true);
    t.answer("First answer in full.");
    t.ask("two", None, false);
    t.wait(60.0);
    assert!(t.seen().contains("First answer in full.") && t.p.title == "Thinking");
    t.answer("Second.");
    t.wait(400.0);
    assert!(t.seen().contains("Second.") && t.p.title == NAME);
}

#[test]
fn choosing_a_model_and_asking_again() {
    let mut t = Test::new();
    t.show(true);
    t.wait(400.0);
    let small = t.height();
    let (x, _) = t.at(Id::Pick);
    assert!((x - WIDTH / 2.0).abs() < 1.0);
    t.click(Id::Pick);
    t.wait(400.0);
    assert!(t.height() > small + 80.0 && t.note() == "Used for your next question" && !t.there(Id::Again));
    t.key(Key::Escape, Held::NONE);
    t.wait(400.0);
    assert!(t.height() == small && t.p.is_open());
    t.ask("[x] Is this an upgrade?", Some(("A", "b")), true);
    t.click(Id::Pick);
    assert_eq!(t.note(), "This question uses Sonnet, medium");
    t.answer(A);
    t.wait(1200.0);
    assert_eq!(t.note(), "This answer used Sonnet, medium");
    t.say(Say::Newer(Some("9.9.9".into())));
    t.out();
    t.click(Id::Model(2));
    t.click(Id::Effort(2));
    assert_eq!(t.out(), [Do::Choose(Choice::Model("opus")), Do::Choose(Choice::Effort("high"))]);
    assert!(t.there(Id::Again) && t.note() == "Used from your next question on");
    let area = |id| t.p.nodes.iter().find(|n| n.id == id).unwrap().area;
    assert!(area(Id::Newer).x >= area(Id::Pick).right() && area(Id::Pick).x >= X + 33.0 + 76.0);
    t.click(Id::Again);
    assert!(t.out() == [Do::Again] && !t.p.menu_open());
    let turns = t.p.turns.len();
    t.say(Say::Question { text: "[x] Is this an upgrade?".into(), item: Some(Item { name: "A".into(), ..Default::default() }), fresh: true, again: true,
                          model: "opus".into(), effort: "high".into() });
    assert_eq!(t.p.turns.len(), turns); // the new answer takes the old one's place
    t.answer("KEEP | Ret | Same.");
    t.wait(900.0);
    t.say(Say::Status(Box::new(Status { model: "haiku".into(), effort: "low".into(), ..Default::default() })));
    assert_eq!(t.p.pick_words(), "Haiku, low"); // changed in the settings window
    t.click(Id::Pick);
    t.wait(400.0);
    t.click(Id::Send); // anywhere else closes the menu
    assert!(!t.p.menu_open());
}

#[test]
fn everything_works_from_the_keyboard() {
    let mut t = Test::new();
    t.show(true);
    assert_eq!(t.p.focus(), Some(Id::Text));
    let mut order = Vec::new();
    for _ in 0..5 {
        t.key(Key::Tab, Held::NONE);
        order.push(t.p.focus().unwrap());
    }
    assert_eq!(order, [Id::Pick, Id::Past, Id::New, Id::Close, Id::Text]); // Send joins them once there is something to send
    t.key(Key::Tab, Held::SHIFT);
    t.key(Key::Tab, Held::SHIFT);
    t.key(Key::Tab, Held::SHIFT);
    t.key(Key::Tab, Held::SHIFT);
    assert_eq!(t.p.focus(), Some(Id::Pick));
    t.key(Key::Space, Held::NONE);
    t.send(Input::Typed(" ".into()));
    assert!(t.p.menu_open() && t.p.field.is_empty());
    t.key(Key::Tab, Held::SHIFT);
    assert_eq!(t.p.focus(), Some(Id::Effort(1)));
    t.out();
    t.key(Key::Right, Held::NONE);
    assert_eq!((t.out(), t.p.focus()), (vec![Do::Choose(Choice::Effort("high"))], Some(Id::Effort(2))));
    t.key(Key::Escape, Held::NONE);
    t.key(Key::Escape, Held::NONE);
    assert!(!t.p.is_open());
}

#[test]
fn a_new_chat_and_small_things() {
    let mut t = Test::new();
    t.show(true);
    t.ask("one", None, false);
    t.answer("Answer.");
    t.wait(600.0);
    t.say(Say::Notice("I'll answer that one next".into()));
    assert!(!t.there(Id::Pick) && t.p.title == "I'll answer that one next");
    t.wait(5100.0);
    assert!(t.there(Id::Pick) && t.p.title == NAME);
    t.out();
    t.click(Id::New);
    t.wait(400.0);
    assert!(t.out() == [Do::NewChat] && t.height() == 110.0 && t.p.empty && t.p.focus() == Some(Id::Text));
    t.answer("Too late."); // of a chat that is gone
    assert!(t.seen().is_empty());
    t.press(X + 60.0, Y + 20.0, 1); // on the title
    assert_eq!(t.out(), [Do::Drag(X + 60.0, Y + 20.0)]);
    t.click(Id::Close);
    assert_eq!(t.out(), [Do::Closing]);
    t.show(false); // shown again before it has faded
    t.wait(400.0);
    assert!(t.p.opacity(t.now) == 1.0 && t.out().is_empty());
}

#[test]
fn a_quest_chain_is_a_numbered_list() {
    const CHAIN: &str = "STEP | The First and the Last | DONE 54 | Stormwind | Turn it in to Mathias Shaw.\nSTEP | Honor the Dead | NOW 55 GROUP | Stormwind | Talk to Shaw again.\nSTEP | Flint Shadowmore | TODO 56 | | Go to Flint.\n\nFrom Classic sources.";
    let mut t = Test::new();
    t.show(true);
    t.ask("what's the whole chain?", None, false);
    for end in 1..CHAIN.len() {
        t.say(Say::Partial(CHAIN[..end].into()));
        t.wait(FRAME);
        assert!(!t.seen().contains("STEP") && !t.seen().contains('|'), "{}", t.seen());
    }
    t.answer(CHAIN);
    t.wait(900.0);
    assert_eq!(t.seen(), "what's the whole chain?\n1. The First and the Last, done\nLevel 54 \u{B7} Stormwind\nTurn it in to Mathias Shaw.\n\
        2. Honor the Dead\nYou're here\nGroup\nLevel 55 \u{B7} Stormwind\nTalk to Shaw again.\n3. Flint Shadowmore\nLevel 56\nGo to Flint.\nFrom Classic sources.");
    let rails: Vec<bool> = t.p.placed[0].pieces.iter().filter_map(|p| if let What::Number(_, _, next) = &p.kind { Some(next.is_some()) } else { None }).collect();
    assert_eq!(rails, [true, true, false]);
    // A long one starts at its first quest.
    t.ask("and the other one?", None, false);
    t.answer(&CHAIN.replace("\n\n", "\n").replace("From Classic sources.", CHAIN).repeat(3));
    t.wait(3000.0);
    assert!(t.p.scroll.at(t.now) < t.p.most(t.now) && t.p.scroll.at(t.now) == t.p.placed[1].top.round() + 1.0);
}

#[test]
fn items_from_the_bags_get_labels() {
    const BAGS: &str = "BAG | Close Helm | KEEP | More Strength than your Ret helm.\nBAG | Odd Trinket | SELL | Its healing doesn't help you.\nBAG | Rough Sack | AUCTION | Others buy them.\nBAG | Old Letter | DESTROY | Nothing needs it.";
    for theme in &theme::THEMES {
        let mut t = Test::new();
        t.say(Say::Status(Box::new(Status { theme: theme.key, model: "sonnet".into(), effort: "medium".into(), ..Default::default() })));
        t.show(true);
        t.ask("What should I do with these 4 items from my bags?", None, true);
        for end in 1..BAGS.len() {
            t.say(Say::Partial(BAGS[..end].into()));
            t.wait(FRAME);
            assert!(!t.seen().contains("BAG") && !t.seen().contains('|'), "{}", t.seen());
        }
        t.answer(BAGS);
        t.wait(1500.0);
        assert_eq!(t.seen(), "What should I do with these 4 items from my bags?\nKeep\nClose Helm\nMore Strength than your Ret helm.\n\
            Sell\nOdd Trinket\nIts healing doesn't help you.\nAuction\nRough Sack\nOthers buy them.\nDestroy\nOld Letter\nNothing needs it.");
        // The labels end before the names start.
        for piece in &t.p.placed[0].pieces {
            if let What::Tag(text, _) = &piece.kind {
                assert!(piece.x + text.width + 14.0 < 88.0, "{theme:?}: a label is {} wide", text.width);
            }
        }
    }
}

#[test]
fn answers_can_be_copied() {
    let mut t = Test::new();
    t.show(true);
    t.ask("one", None, false);
    t.answer("Keep it for later.");
    t.ask("two", None, false);
    t.answer("Sell it now.");
    t.wait(900.0);
    let area = |t: &Test, i| t.p.nodes.iter().find(|n| n.id == Id::Words(i)).unwrap().area;
    let b = area(&t, 1);
    t.press(b.x + 8.0, b.y + 8.0, 2);
    t.out();
    t.key(Key::Letter('C'), Held::CTRL);
    assert_eq!(t.out(), [Do::Copy("Sell".into())]);
    t.key(Key::Letter('A'), Held::CTRL);
    t.key(Key::Letter('C'), Held::CTRL);
    assert_eq!(t.out(), [Do::Copy("Keep it for later.\nSell it now.".into())]);
    t.send(Input::Down { x: b.x, y: b.y + 8.0, times: 1, shift: false });
    t.send(Input::Move { x: b.right(), y: b.y + 8.0 });
    t.send(Input::Up { x: b.right(), y: b.y + 8.0 });
    t.out();
    t.key(Key::Letter('C'), Held::CTRL);
    assert_eq!(t.out(), [Do::Copy("Sell it now.".into())]);
    t.click(Id::Text);
    assert!(t.p.chosen.is_none());
}

#[test]
fn the_scrollbar_can_be_dragged() {
    let mut t = Test::new();
    t.show(true);
    t.ask("one", None, false);
    t.answer(&"A line of words.\n".repeat(80));
    t.wait(2500.0);
    assert!(t.there(Id::Bar));
    let thumb = t.p.thumb(t.now).unwrap();
    let (x, y) = (thumb.x + 4.0, thumb.y + 5.0);
    t.send(Input::Down { x, y, times: 1, shift: false });
    t.send(Input::Move { x, y: y + 100.0 });
    let there = t.p.scroll.at(t.now);
    assert!(there > 100.0, "{there}");
    t.send(Input::Move { x, y: y + 5000.0 });
    assert_eq!(t.p.scroll.at(t.now), t.p.most(t.now));
    t.send(Input::Up { x, y });
    t.send(Input::Wheel { notches: 100.0 });
    t.wait(300.0);
    assert_eq!(t.p.scroll.at(t.now), 0.0);
}

#[test]
fn without_animations_everything_is_there_at_once() {
    let mut t = Test::new();
    t.p.feel(Feel { still: true, blink: 0.0 });
    t.show(true);
    assert_eq!((t.p.opacity(t.now), t.p.slide.at(t.now)), (1.0, 0.0));
    t.ask("one", None, false);
    t.answer("Answer.");
    t.wait(40.0);
    assert!(t.seen().contains("Answer.") && !t.p.busy);
    assert_eq!(t.p.tick(t.now), Next::Never);
}

#[test]
fn fits_another_screen() {
    let mut t = Test::new();
    t.show(true);
    t.ask("one", None, false);
    t.answer("Answer.");
    t.wait(600.0);
    let size = |t: &Test| t.p.placed[0].pieces.iter().find_map(|p| if let What::Words(text, _) = &p.kind { Some(text.glyph_size()) } else { None }).unwrap();
    let before = (size(&t), t.height());
    t.p.rescale(2.0, t.now);
    t.wait(400.0);
    assert!((size(&t) - 2.0 * before.0).abs() < 0.1 && (t.height() - before.1).abs() <= 1.0);
}

#[test]
fn past_chats_can_be_opened_and_deleted() {
    for theme in &theme::THEMES {
        let mut t = Test::new();
        t.say(Say::Status(Box::new(Status { theme: theme.key, model: "sonnet".into(), effort: "medium".into(), ..Default::default() })));
        t.show(true);
        t.ask("one", None, false);
        t.answer("First answer.");
        t.wait(900.0);
        let small = t.height();
        t.click(Id::Past);
        assert_eq!(t.out(), [Do::Past]);
        let chats = |n: u64| (0..n).map(|i| Brief { id: 100 + i, title: format!("Chat {i} with a very long name that can't be shown in full in one line"), about: "just now".into() }).collect::<Vec<_>>();
        t.say(Say::Past(chats(30)));
        t.wait(500.0);
        assert!(t.height() == 560.0 && t.p.thumb(t.now).is_some() && t.seen().is_empty(), "{theme:?}");
        t.click(Id::Chat(1));
        assert_eq!(t.out(), [Do::OpenPast(101)]);
        t.click(Id::Forget(1));
        assert_eq!(t.out(), [Do::Forget(Some(101))]);
        t.click(Id::ForgetAll); // asks once more
        t.click(Id::ForgetAll);
        assert_eq!(t.out(), []);
        t.wait(600.0);
        t.click(Id::ForgetAll);
        assert_eq!(t.out(), [Do::Forget(None)]);
        t.p.focus_on(Id::Chat(0), true, t.now);
        for _ in 0..40 {
            t.key(Key::Down, Held::NONE);
        }
        assert_eq!(t.p.focus(), Some(Id::Chat(29)));
        t.key(Key::Delete, Held::NONE);
        t.key(Key::Enter, Held::NONE);
        assert_eq!(t.out(), [Do::Forget(Some(129)), Do::OpenPast(129)]);
        let (w, h) = t.p.size(t.now);
        let (mut pixels, mut shadows) = (vec![0u32; (w * h) as usize], Vec::new());
        t.p.paint(&mut Canvas::new(&mut pixels, w as i32, h as i32, 1.0, &mut shadows), t.now);
        t.say(Say::Past(Vec::new()));
        assert!(!t.there(Id::ForgetAll) && t.p.nodes.iter().any(|n| n.name == "No past chats yet"));
        t.key(Key::Escape, Held::NONE); // back to the chat
        t.wait(500.0);
        assert!(t.p.is_open() && t.seen().contains("First answer.") && t.height() == small);

        t.say(Say::Past(chats(2)));
        let turn = |shown: &str, item: Option<Item>, answer: &str| PastTurn { shown: shown.into(), item, answer: answer.into(), model: "opus".into(), effort: "low".into(), ..Default::default() };
        t.say(Say::Open(vec![turn("[A] Is this an upgrade?", Some(Item { name: "A".into(), note: "b".into(), quest: false }), A), turn("Why?", None, "Because.")]));
        t.wait(500.0);
        let seen = t.seen();
        assert!(!seen.contains("First answer.") && seen.contains("Upgrade") && seen.contains("Why?") && seen.ends_with("Because."), "{seen}");
        assert_eq!((t.note(), t.p.focus()), (String::new(), Some(Id::Text)));
        t.ask("And?", None, false); // goes on from there
        t.answer("So.");
        t.wait(500.0);
        assert_eq!(t.p.turns.len(), 3);
        t.say(Say::Past(chats(2)));
        t.ask("[x] upgrade", Some(("B", "")), true); // a question from the game comes first
        assert!(t.p.past.is_none() && !t.there(Id::Chat(0)));
    }
}

#[test]
fn a_saved_answer_says_so() {
    let mut t = Test::new();
    t.show(true);
    t.ask("[x] upgrade", Some(("A", "b")), true);
    t.say(Say::Answer { text: A.into(), failed: false, saved: Some("2 hours ago".into()) });
    assert!(!t.there(Id::Fresh));
    t.wait(1500.0);
    assert!(t.p.nodes.iter().any(|n| n.name == "Saved answer, 2 hours ago"));
    t.click(Id::Fresh);
    assert_eq!(t.out(), [Do::Again]);
    t.ask("[x] upgrade", Some(("B", "c")), true);
    t.answer("KEEP | Ret | Same.");
    t.wait(900.0);
    assert!(!t.there(Id::Fresh));
}

#[test]
fn buttons_without_words_say_what_they_do() {
    let mut t = Test::new();
    t.show(true);
    t.say(Say::Newer(Some("9.9.9".into())));
    let (x, y) = t.at(Id::Newer);
    t.send(Input::Move { x, y });
    assert_eq!(t.p.hint, Some(t.now + 500.0));
    assert!(matches!(t.p.tick(t.now + 300.0), Next::At(_)));
    let (x, y) = t.at(Id::Close);
    t.send(Input::Move { x, y });
    assert_eq!(t.p.hint, None);
}
