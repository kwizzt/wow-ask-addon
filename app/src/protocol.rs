//! The text the WoW addon copies, and the small pieces of it the app uses.

/// What the addon puts in front of a question. The rest of its first line is an id, a length and a checksum.
pub const MARK: &str = "[[WOWASK:v1:";
/// The addon's bag and bank lists start with this and are always the last part.
const STORED: &str = "\nWhat I have stored (";
pub const MODELS: [&str; 3] = ["haiku", "sonnet", "opus"];
pub const EFFORTS: [&str; 5] = ["low", "medium", "high", "xhigh", "max"];

pub fn checksum(data: &[u8]) -> String {
    let h = data.iter().fold(7u32, |h, b| (h * 31 + *b as u32) % 65521);
    format!("{h:04x}")
}

/// (id, body) for an intact block from the addon, otherwise None.
pub fn parse(text: &str) -> Option<(String, String)> {
    let text = text.replace('\r', "");
    let (head, rest) = text.strip_prefix(MARK)?.split_once("]]\n")?;
    let mut parts = head.split(':');
    let (id, size, sum) = (parts.next()?, parts.next()?, parts.next()?);
    let digits = |s: &str, most: usize| !s.is_empty() && s.len() <= most && s.bytes().all(|b| b.is_ascii_digit());
    if parts.next().is_some() || !digits(id, 20) || !digits(size, 6) {
        return None;
    }
    let body = rest.trim_end().strip_suffix("\n[[/WOWASK]]")?;
    (body.len() == size.parse::<usize>().ok()? && checksum(body.as_bytes()) == sum)
        .then(|| (id.to_string(), body.to_string()))
}

/// Addons before 0.11.0 put their own choice of model on top of a question. It's made in the app now.
pub fn without_options(body: &str) -> &str {
    body.strip_prefix("Options: ").and_then(|b| b.split_once('\n')).map_or(body, |(_, rest)| rest)
}

/// The part of a question that describes the character.
pub fn character(body: &str) -> &str {
    body.rfind("\nCharacter: level ").map_or("", |at| &body[at + 1..])
}

/// Earlier questions with only the newest copy of the bag and bank lists, to save tokens.
pub fn lighten(history: &[(String, String)], body: &str) -> Vec<(String, String)> {
    let mut seen = body.contains(STORED);
    let mut out: Vec<_> = history
        .iter()
        .rev()
        .map(|(question, answer)| {
            let mut question = question.as_str();
            if let Some(at) = question.find(STORED) {
                if seen {
                    question = question[..at].trim_end();
                }
                seen = true;
            }
            (question.to_string(), answer.clone())
        })
        .collect();
    out.reverse();
    out
}

/// The item or quest a question is about, for the heading above its answer.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Item {
    pub name: String,
    pub note: String,
    pub quest: bool,
}

/// The first linked item, or else the first linked quest.
pub fn linked(body: &str) -> Option<Item> {
    linked_item(body).or_else(|| linked_quest(body))
}

fn linked_item(body: &str) -> Option<Item> {
    let start = body.find("Linked item (ID ")?;
    let mut lines = body[start..].lines().skip(1).take_while(|l| !l.trim().is_empty());
    let name = lines.next()?.trim().to_string();
    let mut notes = Vec::new();
    for line in lines {
        if let Some((_, dps)) = line.strip_suffix(" damage per second)").and_then(|l| l.rsplit_once('(')) {
            notes.push(format!("{dps} DPS"));
        } else if let Some(level) = line.trim().strip_prefix("Requires Level ") {
            notes.push(format!("needs level {level}"));
        }
    }
    Some(Item { name, note: notes.join(", "), quest: false })
}

fn linked_quest(body: &str) -> Option<Item> {
    let start = body.find("\nLinked quest (ID ")? + 1;
    let mut lines = body[start..].lines().skip(1).take_while(|l| !l.trim().is_empty());
    let name = lines.next()?.trim().to_string();
    let status = lines.find_map(|l| l.strip_prefix("My status: "))?.replace("in my log", "in your log").replace(" to me", " to you").replace("my race", "your race");
    let mut letters = status.chars();
    let note = letters.next().map(|c| c.to_uppercase().collect::<String>() + letters.as_str()).unwrap_or_default();
    Some(Item { name, note, quest: true })
}

/// The question as shown in the chat, without the addon's extra wording.
pub fn shown_question(body: &str) -> String {
    let line = body.lines().next().unwrap_or("").trim_start_matches("Question: ").trim();
    if let Some((first, _)) = line.split_once("? ") {
        if line.contains("equipment sets") || line.contains("what I'm wearing") || line.contains("quest check below") {
            return format!("{first}?");
        }
    }
    line.to_string()
}

/// Plain text: Claude is asked for it, but sometimes adds markdown anyway.
pub fn clean(answer: &str) -> String {
    let mut out = String::new();
    for line in answer.replace('\r', "").replace("**", "").replace('`', "").lines() {
        let line = line.trim_start_matches('#').trim_start_matches(' ').trim_end();
        if line.is_empty() && (out.is_empty() || out.ends_with("\n\n")) {
            continue;
        }
        out.push_str(line);
        out.push('\n');
    }
    out.trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block(body: &str) -> String {
        format!("[[WOWASK:v1:42:{}:{}]]\n{}\n[[/WOWASK]]", body.len(), checksum(body.as_bytes()), body)
    }

    #[test]
    fn reads_only_intact_blocks() {
        let body = "Question: Déjà vu?\n\nCharacter: level 54 Human Paladin";
        let text = block(body);
        assert_eq!(parse(&text), Some(("42".into(), body.into())));
        assert_eq!(parse(&(text.replace('\n', "\r\n") + "\r\n")), Some(("42".into(), body.into())));
        for bad in [text.replace("54", "55"), format!("see {text}"), text[..text.len() - 5].into(), "password123".into()] {
            assert_eq!(parse(&bad), None);
        }
        assert_eq!(character(body), "Character: level 54 Human Paladin");
    }

    #[test]
    fn reads_what_the_addon_really_copies() {
        // test/bags.lua checks that the addon still copies exactly this.
        let (_, body) = parse(include_str!("../test/question.txt")).unwrap();
        assert_eq!(shown_question(&body), "Where do I find Purple Lotus?");
        assert!(character(&body).starts_with("Character: level 60 Human Paladin\n"));
    }

    #[test]
    fn options() {
        assert_eq!(without_options("Options: model=opus effort=high\nQuestion: x"), "Question: x");
        assert_eq!(without_options("Question: x\nOptions: y\n"), "Question: x\nOptions: y\n");
    }

    #[test]
    fn keeps_one_copy_of_the_lists() {
        let with = |n: &str| (format!("Question: {n}\n\nZone: x\n{}banks): {n}", STORED), "ok".to_string());
        let out = lighten(&[with("a"), ("Question: b".into(), "ok".into()), with("c")], "Question: d");
        assert_eq!(out.iter().map(|q| q.0.contains(STORED)).collect::<Vec<_>>(), [false, false, true]);
        assert!(out[0].0.ends_with("Zone: x"));
        assert!(!lighten(&[with("a")], &with("z").0)[0].0.contains(STORED));
    }

    #[test]
    fn item_and_wording() {
        let body = "Question: [Flameslash Crescent] Is this an upgrade for any of my equipment sets? Give a verdict.\n\n\
                    Linked item (ID 9):\nFlameslash Crescent\nTwo-Hand  Axe\n(50.6 damage per second)\nRequires Level 54\n\nCharacter: level 54";
        assert_eq!(linked(body), Some(Item { name: "Flameslash Crescent".into(), note: "50.6 DPS, needs level 54".into(), quest: false }));
        assert_eq!(shown_question(body), "[Flameslash Crescent] Is this an upgrade for any of my equipment sets?");
        let quest = "Question: [Rock Hunt] What next?\n\nLinked quest (ID 77):\nRock Hunt\nLevel 54 quest\nMy status: in my log, 1 of 2 parts done\nGoal: x";
        assert_eq!(linked(quest), Some(Item { name: "Rock Hunt".into(), note: "In your log, 1 of 2 parts done".into(), quest: true }));
        assert_eq!(linked("Question: Where?"), None);
        assert_eq!(shown_question("Question: Where? And why?"), "Where? And why?");
        assert_eq!(clean("## Hi\n\n\n\n**Yes**, `x`\n"), "Hi\n\nYes, x");
    }
}
