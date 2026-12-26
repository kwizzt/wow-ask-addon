//! Reads Claude's answer line by line, into verdicts, parts and plain words.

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

/// A line with a heading at its left: a set and its verdict, or one part of a quest answer.
#[derive(Clone, PartialEq, Debug)]
pub struct Row {
    pub name: String,
    pub kind: Option<Kind>,
    pub words: String,
}

fn bare(part: &str) -> String {
    part.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '_').collect::<String>().to_ascii_uppercase()
}

/// "VERDICT | set | KIND | reason", but also without the first word or with the middle two swapped.
fn row(line: &str) -> Option<Row> {
    let mut parts: Vec<&str> = line.split('|').map(str::trim).collect();
    let first = bare(parts[0]);
    if first == "PART" && parts.len() > 2 {
        return Some(Row { name: parts[1].into(), kind: None, words: parts[2..].join(" | ") });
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
    Some(Row { name: name.into(), kind: Some(kind), words: parts[2..].join(" | ") })
}

/// A line like that which is still being written waits until it can be shown properly.
fn unfinished(line: &str) -> bool {
    let start = line.trim_start_matches(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).trim_end();
    line.contains('|') || (!start.is_empty() && ["VERDICT", "PART"].into_iter().chain(KINDS.map(|k| k.0)).any(|word| word.starts_with(start)))
}

pub fn read(text: &str, done: bool) -> (Vec<Row>, String) {
    let (mut rows, mut rest) = (Vec::new(), Vec::new());
    for line in text.split('\n') {
        match row(line) {
            Some(row) => rows.push(row),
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
