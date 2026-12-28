//! Reads Claude's answer line by line, into verdicts, parts, quest chains and plain words.

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Upgrade,
    Sidegrade,
    Skip,
    Keep,
}

const KINDS: [(&str, Kind); 4] = [("UPGRADE", Kind::Upgrade), ("SIDEGRADE", Kind::Sidegrade), ("SKIP", Kind::Skip), ("KEEP", Kind::Keep)];

impl Kind {
    pub fn words(self) -> &'static str {
        match self {
            Kind::Upgrade => "\u{2191} Upgrade",
            Kind::Sidegrade => "\u{2194} Sidegrade",
            Kind::Skip => "\u{2715} Skip",
            Kind::Keep => "\u{2713} In use",
        }
    }

    /// The mark in front of the words, drawn in a box of 12, for themes that draw their own.
    pub fn drawing(self) -> &'static str {
        match self {
            Kind::Upgrade => "M6 10.5V1.8M2.4 5.2L6 1.6L9.6 5.2",
            Kind::Sidegrade => "M1.4 6H10.6M3.8 3.4L1.2 6L3.8 8.6M8.2 3.4L10.8 6L8.2 8.6",
            Kind::Skip => "M2 2L10 10M10 2L2 10",
            Kind::Keep => "M1.6 6.5L4.7 9.6L10.5 2.6",
        }
    }
}

/// What to do with an item from the bags.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Fate {
    Keep,
    Sell,
    Auction,
    Destroy,
}

const FATES: [(&str, Fate); 4] = [("KEEP", Fate::Keep), ("SELL", Fate::Sell), ("AUCTION", Fate::Auction), ("DESTROY", Fate::Destroy)];

impl Fate {
    pub fn words(self) -> &'static str {
        match self {
            Fate::Keep => "Keep",
            Fate::Sell => "Sell",
            Fate::Auction => "Auction",
            Fate::Destroy => "Destroy",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum State {
    Done,
    Now,
    Later,
}

/// What a quest in a chain has besides its name and what to do.
#[derive(Clone, PartialEq, Debug)]
pub struct Step {
    pub number: usize,
    pub state: State,
    pub level: Option<u32>,
    pub needs: Option<&'static str>, // more than one player
    pub place: String,
}

/// A line with a heading at its left: a set and its verdict, or one part of a quest answer.
/// Or one quest of a chain, or one item from the bags.
#[derive(Clone, PartialEq, Debug)]
pub struct Row {
    pub name: String,
    pub kind: Option<Kind>,
    pub step: Option<Step>,
    pub fate: Option<Fate>,
    pub words: String,
}

const NEEDS: [(&str, &str); 3] = [("RAID", "Raid"), ("DUNGEON", "Dungeon"), ("GROUP", "Group")];

/// "STEP | quest | NOW 24 GROUP | place | what to do", where 24 is the quest's level. The number is filled in later.
fn step(parts: &[&str]) -> Option<Row> {
    let (name, marks) = (parts.get(1)?, parts.get(2)?);
    let marks: Vec<String> = marks.split([' ', ',', '/', '-', '\u{2013}']).map(bare).collect();
    let has = |word: &str| marks.iter().any(|m| m == word);
    let state = if has("DONE") { State::Done } else if has("NOW") { State::Now } else { State::Later };
    let needs = NEEDS.iter().find(|(word, _)| has(word)).map(|(_, shown)| *shown);
    let level = marks.iter().find_map(|m| m.trim_start_matches(|c: char| !c.is_ascii_digit()).parse().ok()).filter(|level| (1..100).contains(level));
    // Without a place, the last part is still what to do.
    let (place, words) = if parts.len() > 4 { (parts[3], parts[4..].join(" | ")) } else { ("", parts[3..].join(" | ")) };
    let place = if place.chars().any(char::is_alphanumeric) { place } else { "" };
    Some(Row { name: name.to_string(), kind: None, step: Some(Step { number: 0, state, level, needs, place: place.into() }), fate: None, words })
}

fn bare(part: &str) -> String {
    part.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '_').collect::<String>().to_ascii_uppercase()
}

/// "VERDICT | set | KIND | reason", but also without the first word or with the middle two swapped.
fn row(line: &str, whole: bool) -> Option<Row> {
    let mut parts: Vec<&str> = line.split('|').map(str::trim).collect();
    let first = bare(parts[0]);
    if first.starts_with("STEP") && parts.len() > 2 {
        return if whole || parts.len() > 4 { step(&parts) } else { None };
    }
    if first == "BAG" && parts.len() > 2 {
        // "BAG | item | SELL | why", or with the middle two swapped.
        let fate = |part: &str| FATES.iter().find(|(word, _)| *word == bare(part)).map(|(_, fate)| *fate);
        let (name, fate) = match (fate(parts[2]), fate(parts[1])) {
            (Some(fate), _) => (parts[1], fate),
            (None, Some(fate)) => (parts[2], fate),
            _ => return None,
        };
        return Some(Row { name: name.into(), kind: None, step: None, fate: Some(fate), words: parts[3..].join(" | ") });
    }
    if first == "PART" && parts.len() > 2 {
        return Some(Row { name: parts[1].into(), kind: None, step: None, fate: None, words: parts[2..].join(" | ") });
    }
    if first == "VERDICT" {
        parts.remove(0);
    }
    if parts.len() < 3 {
        return None;
    }
    let kind = |part: &str| KINDS.iter().find(|(word, _)| *word == bare(part)).map(|(_, kind)| *kind);
    let (name, kind) = match (kind(parts[1]), kind(parts[0])) {
        (Some(kind), _) => (parts[0], kind),
        (None, Some(kind)) => (parts[1], kind),
        _ => return None,
    };
    Some(Row { name: name.into(), kind: Some(kind), step: None, fate: None, words: parts[2..].join(" | ") })
}

/// A line like that which is still being written waits until it can be shown properly.
fn unfinished(line: &str) -> bool {
    let start = line.trim_start_matches(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).trim_end_matches(['*', ' ']);
    line.contains('|') || start.starts_with("STEP") || (!start.is_empty() && ["VERDICT", "PART", "STEP", "BAG"].into_iter().chain(KINDS.map(|k| k.0)).any(|word| word.starts_with(start)))
}

pub fn read(text: &str, done: bool) -> (Vec<Row>, String) {
    let (mut rows, mut rest, mut steps) = (Vec::new(), Vec::new(), 0);
    let mut lines = text.split('\n').peekable();
    while let Some(line) = lines.next() {
        match row(line, done || lines.peek().is_some()) {
            Some(mut row) => {
                if let Some(step) = &mut row.step {
                    steps += 1;
                    step.number = steps;
                }
                rows.push(row);
            }
            None if done || !unfinished(line) => rest.push(line),
            None => {}
        }
    }
    (rows, rest.join("\n").trim().to_string())
}

/// Whether the heading above an answer already says what was asked, as for the questions the key asks.
pub fn usual(asked: &str, quest: bool) -> bool {
    let words = without_link(asked);
    if quest {
        words.starts_with("What do I do next for this quest, and ") || words.starts_with("What is this quest, and ")
    } else {
        asked.to_ascii_lowercase().contains("upgrade")
    }
}

/// A question without the "[name]" in front.
pub fn without_link(asked: &str) -> &str {
    asked.strip_prefix('[').and_then(|a| a.split_once(']')).map_or(asked, |(_, rest)| rest.trim_start())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_every_shape_claude_has_used() {
        let (rows, rest) = read("KEEP | FishFry Normal, Ret | Already in both sets.\nSKIP | Prot | Gain 8 Sta | lose shield.\nProt 2 | sidegrade | Fine.\n**VERDICT** | Ret | **UPGRADE** | Better.\nPART | Next | Go there.\n\nKeep it.\nOdd | line", true);
        let seen: Vec<_> = rows.iter().map(|r| (r.name.as_str(), r.kind, r.words.as_str())).collect();
        assert_eq!(seen, [("FishFry Normal, Ret", Some(Kind::Keep), "Already in both sets."), ("Prot", Some(Kind::Skip), "Gain 8 Sta | lose shield."),
            ("Prot 2", Some(Kind::Sidegrade), "Fine."), ("Ret", Some(Kind::Upgrade), "Better."), ("Next", None, "Go there.")]);
        assert_eq!(rest, "Keep it.\nOdd | line");
    }

    #[test]
    fn reads_a_quest_chain() {
        let (rows, rest) = read("STEP | First | DONE | Stormwind | Talk to Shaw.\nSTEP 2 | Second | **NOW**, GROUP | - | Look for clues.\nSTEP | Third | TODO 58 RAID | Kill him.\nSTEP | Fourth | TODO LEVEL 60-62\n\nFrom Classic.", true);
        let seen: Vec<_> = rows.iter().map(|r| { let s = r.step.as_ref().unwrap(); (s.number, r.name.as_str(), s.state, s.level, s.needs, s.place.as_str(), r.words.as_str()) }).collect();
        assert_eq!(seen, [(1, "First", State::Done, None, None, "Stormwind", "Talk to Shaw."), (2, "Second", State::Now, None, Some("Group"), "", "Look for clues."),
            (3, "Third", State::Later, Some(58), Some("Raid"), "", "Kill him."), (4, "Fourth", State::Later, Some(60), None, "", "")]);
        assert_eq!(rest, "From Classic.");
        // While it is written, nothing moves from one place to another.
        let whole = "STEP | First | DONE | Stormwind | Talk.\nSTEP 2 | Second | TODO | Westfall | Go.\nThat is all.";
        for end in 0..whole.len() {
            let (rows, rest) = read(&whole[..end], false);
            assert!(!rest.contains('|') && !rest.contains("STE"), "{rest}");
            assert!(rows.iter().all(|r| ["Stormwind", "Westfall"].contains(&r.step.as_ref().unwrap().place.as_str())));
        }
    }

    #[test]
    fn reads_what_to_do_with_the_bags() {
        let whole = "BAG | Close Helm | KEEP | More Strength.\n**BAG** | sell | Odd Trinket | No use | to you.\nBAG | Rough Sack | **AUCTION** | Others buy them.\nBAG | Letter | DESTROY\n\nAsk me why.";
        let (rows, rest) = read(whole, true);
        let seen: Vec<_> = rows.iter().map(|r| (r.name.as_str(), r.fate.unwrap(), r.words.as_str())).collect();
        assert_eq!(seen, [("Close Helm", Fate::Keep, "More Strength."), ("Odd Trinket", Fate::Sell, "No use | to you."),
            ("Rough Sack", Fate::Auction, "Others buy them."), ("Letter", Fate::Destroy, "")]);
        assert_eq!(rest, "Ask me why.");
        for end in 0..whole.len() {
            let (_, rest) = read(&whole[..end], false);
            assert!(!rest.contains('|') && !rest.contains("BA"), "{rest}");
        }
        assert_eq!(read("BAG | Odd | MAYBE | Hm.", true).1, "BAG | Odd | MAYBE | Hm.");
    }

    #[test]
    fn never_shows_the_raw_form_while_it_is_written() {
        let whole = "VERDICT | Ret | UPGRADE | You gain 9 Strength.\nPART | Next | Go.\nKEEP | Prot | Same.\n\nKeep Flame Wrath.";
        for end in 0..whole.len() {
            let (rows, rest) = read(&whole[..end], false);
            assert!(!rest.contains('|') && !rest.contains("VER") && !rest.contains("PART") && !rest.contains("KEEP"), "{rest}");
            assert!(rows.iter().all(|r| !r.name.contains("VERDICT")));
        }
        assert_eq!(read(whole, false).1, "Keep Flame Wrath.");
    }

    #[test]
    fn leaves_out_what_the_heading_says() {
        assert!(usual("[x] Is this an upgrade for any of my equipment sets?", false) && !usual("Why?", false));
        assert!(usual("[The Love Potion] What do I do next for this quest, and which reward?", true) && usual("What is this quest, and where?", true));
        assert!(!usual("[The Love Potion] Is it far?", true));
        assert_eq!((without_link("[a] b"), without_link("b [a]")), ("b", "b [a]"));
    }
}
