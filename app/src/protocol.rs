//! The text the WoW addon copies, and the small pieces of it the app uses.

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
    let (head, rest) = text.strip_prefix("[[WOWASK:v1:")?.split_once("]]\n")?;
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

/// Takes the model and effort picked in the game off the top of a question.
pub fn split_options(body: &str) -> (Option<String>, Option<String>, &str) {
    let Some((line, rest)) = body.strip_prefix("Options: ").and_then(|b| b.split_once('\n')) else {
        return (None, None, body);
    };
    let pick = |key: &str, allowed: &[&str]| {
        line.split(' ').find_map(|p| p.strip_prefix(key)).filter(|v| allowed.contains(v)).map(str::to_string)
    };
    (pick("model=", &MODELS), pick("effort=", &EFFORTS), rest)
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

/// Name and a short note for the first linked item, if there is one.
pub fn linked_item(body: &str) -> Option<(String, String)> {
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
    Some((name, notes.join(", ")))
}

/// Name and a short note for the first linked quest, if there is one.
pub fn linked_quest(body: &str) -> Option<(String, String)> {
    let start = body.find("\nLinked quest (ID ")? + 1;
    let mut lines = body[start..].lines().skip(1).take_while(|l| !l.trim().is_empty());
    let name = lines.next()?.trim().to_string();
    let status = lines.find_map(|l| l.strip_prefix("My status: "))?.replace("in my log", "in your log").replace(" to me", " to you").replace("my race", "your race");
    let mut letters = status.chars();
    let note = letters.next().map(|c| c.to_uppercase().collect::<String>() + letters.as_str()).unwrap_or_default();
    Some((name, note))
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
        // Written by the addon's own Lua code: see the tests.
        for path in std::env::var("ASK_BLOCKS").unwrap_or_default().split(',').filter(|p| !p.is_empty()) {
            let text = std::fs::read_to_string(path).unwrap();
            let start = text.find("[[WOWASK").unwrap();
            assert!(parse(&text[start..]).is_some(), "{path}");
        }
    }

    #[test]
    fn options() {
        let (model, effort, rest) = split_options("Options: model=opus effort=high\nQuestion: x");
        assert_eq!((model.as_deref(), effort.as_deref(), rest), (Some("opus"), Some("high"), "Question: x"));
        assert_eq!(split_options("Options: model=evil\nQuestion: x"), (None, None, "Question: x"));
        assert_eq!(split_options("Question: x\nOptions: model=opus\n").0, None);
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
        assert_eq!(linked_item(body), Some(("Flameslash Crescent".into(), "50.6 DPS, needs level 54".into())));
        assert_eq!(shown_question(body), "[Flameslash Crescent] Is this an upgrade for any of my equipment sets?");
        let quest = "Question: [Rock Hunt] What next?\n\nLinked quest (ID 77):\nRock Hunt\nLevel 54 quest\nMy status: in my log, 1 of 2 parts done\nGoal: x";
        assert_eq!(linked_quest(quest), Some(("Rock Hunt".into(), "In your log, 1 of 2 parts done".into())));
        assert_eq!((linked_quest(body), linked_item(quest)), (None, None));
        assert_eq!(shown_question("Question: Where? And why?"), "Where? And why?");
        assert_eq!(clean("## Hi\n\n\n\n**Yes**, `x`\n"), "Hi\n\nYes, x");
    }
}
