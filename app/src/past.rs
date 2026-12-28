//! Past chats, kept on this computer. They are also what answers a question that was asked before.
use crate::protocol;
use crate::store;
use serde_json::{json, Value};
use std::sync::{Mutex, MutexGuard};

const MOST: usize = 100; // chats kept
const HOUR: u64 = 3_600_000;
/// How long an answer is good for: what Claude finds on the web about a new game changes.
const FRESH: u64 = 3 * 24 * HOUR;
const FILE: &str = "past.json";
static FILE_LOCK: Mutex<()> = Mutex::new(());

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Turn {
    pub at: u64, // when Claude gave the answer
    pub key: String,
    pub shown: String,
    pub item: Option<(String, String, bool)>, // name, note, and whether it is a quest
    pub body: String,
    pub answer: String,
    pub model: String,
    pub effort: String,
}

#[derive(Clone, PartialEq, Debug, Default)]
struct Chat {
    id: u64,
    used: u64,
    turns: Vec<Turn>,
}

/// A chat as the list shows it.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Brief {
    pub id: u64,
    pub title: String,
    pub about: String,
}

pub fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

pub fn ago(at: u64, now: u64) -> String {
    let minutes = now.saturating_sub(at) / 60_000;
    let (count, what) = match minutes {
        0 => return "just now".into(),
        1..=59 => (minutes, "minute"),
        60..=1439 => (minutes / 60, "hour"),
        _ => (minutes / 1440, "day"),
    };
    format!("{count} {what}{} ago", if count == 1 { "" } else { "s" })
}

/// What has to be the same for an earlier answer to be right: the question with everything the addon said about the item
/// and the character, such as level, gear, equipment sets and quest progress. So new gear needs a new answer.
pub fn key(body: &str, history: &[(String, String)], model: &str, effort: &str, instructions: &str) -> String {
    let linked = body.contains("\nLinked ");
    let mut all = vec![model.to_string(), effort.to_string(), instructions.to_string()];
    if linked {
        // It is about one thing, wherever you are and whatever you asked before.
        all.push(body.lines().filter(|l| !l.starts_with("Zone: ")).collect::<Vec<_>>().join("\n"));
    } else {
        all.extend(protocol::lighten(history, body).into_iter().flat_map(|(question, answer)| [question, answer]));
        all.push(body.to_string());
    }
    use sha2::{Digest, Sha256};
    let mut sum = Sha256::new();
    for part in all {
        sum.update((part.len() as u64).to_le_bytes());
        sum.update(part.as_bytes());
    }
    sum.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

// ---- the file ----

fn read(v: &Value) -> Vec<Chat> {
    let words = |v: &Value| v.as_str().unwrap_or_default().to_string();
    let turn = |v: &Value| Turn {
        at: v["at"].as_u64().unwrap_or(0), key: words(&v["key"]), shown: words(&v["shown"]),
        item: v["item"].is_object().then(|| (words(&v["item"]["name"]), words(&v["item"]["note"]), v["item"]["quest"] == true)),
        body: words(&v["body"]), answer: words(&v["answer"]), model: words(&v["model"]), effort: words(&v["effort"]),
    };
    v["chats"].as_array().into_iter().flatten().map(|v| Chat {
        id: v["id"].as_u64().unwrap_or(0), used: v["used"].as_u64().unwrap_or(0),
        turns: v["turns"].as_array().into_iter().flatten().map(turn).collect(),
    }).filter(|c| !c.turns.is_empty()).collect()
}

fn written(chats: &[Chat]) -> Value {
    let turn = |t: &Turn| json!({
        "at": t.at, "key": t.key, "shown": t.shown, "item": t.item.as_ref().map(|(name, note, quest)| json!({"name": name, "note": note, "quest": quest})),
        "body": t.body, "answer": t.answer, "model": t.model, "effort": t.effort,
    });
    json!({"chats": chats.iter().map(|c| json!({"id": c.id, "used": c.used, "turns": c.turns.iter().map(turn).collect::<Vec<_>>()})).collect::<Vec<_>>()})
}

/// The file is only read when it is needed, so nothing is kept in memory while you play.
fn load() -> (MutexGuard<'static, ()>, Vec<Chat>) {
    let lock = FILE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let v = std::fs::read(store::folder().join(FILE)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    (lock, read(&v))
}

fn save(chats: &[Chat]) {
    store::write(FILE, &written(chats));
}

// ---- what the app does with it ----

/// An answer to the very same question that is still good.
pub fn find(key: &str) -> Option<Turn> {
    find_in(&load().1, key, now())
}

fn find_in(chats: &[Chat], key: &str, now: u64) -> Option<Turn> {
    let good = |t: &&Turn| t.key == key && t.at <= now && now - t.at < FRESH;
    chats.iter().flat_map(|c| &c.turns).filter(good).max_by_key(|t| t.at).cloned()
}

/// Adds an answer to a chat, or starts a new one with it. Gives the chat's number.
pub fn add(chat: Option<u64>, turn: Turn, again: bool) -> u64 {
    let (_lock, mut chats) = load();
    let id = add_to(&mut chats, chat, turn, again, now());
    save(&chats);
    id
}

fn add_to(chats: &mut Vec<Chat>, chat: Option<u64>, turn: Turn, again: bool, now: u64) -> u64 {
    let mut chat = match chats.iter().position(|c| Some(c.id) == chat) {
        Some(at) => chats.remove(at),
        None => {
            // The same question on its own, asked before, would only be there twice.
            chats.retain(|c| c.turns.len() > 1 || c.turns[0].key != turn.key);
            Chat { id: chats.iter().map(|c| c.id + 1).max().unwrap_or(1).max(now), ..Default::default() }
        }
    };
    if again && chat.turns.last().is_some_and(|t| t.body == turn.body) {
        chat.turns.pop();
    }
    chat.turns.push(turn);
    chat.used = now;
    let id = chat.id;
    chats.push(chat);
    let extra = chats.len().saturating_sub(MOST);
    chats.drain(..extra);
    id
}

/// All chats, the newest first.
pub fn list() -> Vec<Brief> {
    let now = now();
    load().1.iter().rev().map(|c| brief(c, now)).collect()
}

fn brief(chat: &Chat, now: u64) -> Brief {
    let first = &chat.turns[0];
    // A question can have several lines, and the list shows one.
    let asked = first.shown.strip_prefix('[').and_then(|a| a.split_once("] ")).filter(|_| first.item.is_some()).map_or(first.shown.as_str(), |(_, rest)| rest);
    let asked = asked.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut about = vec![ago(chat.used, now)];
    if chat.turns.len() > 1 {
        about.push(format!("{} questions", chat.turns.len()));
    }
    let title = match &first.item {
        Some((name, ..)) => {
            about.push(asked);
            name.clone()
        }
        None => asked,
    };
    Brief { id: chat.id, title, about: about.join(" \u{B7} ") }
}

pub fn open(id: u64) -> Option<Vec<Turn>> {
    load().1.into_iter().find(|c| c.id == id).map(|c| c.turns)
}

/// Deletes one chat, or all of them. Their answers aren't used again either.
pub fn forget(id: Option<u64>) {
    let (_lock, mut chats) = load();
    chats.retain(|c| id.is_some_and(|id| c.id != id));
    save(&chats);
}

#[cfg(test)]
mod tests {
    use super::*;

    const BODY: &str = "Question: [Ring] What is it?\n\nLinked item (ID 1):\nRing\n\nCharacter: level 54 Human Paladin\nZone: Westfall\nEquipped gear: Old Helm";

    fn turn(key: &str, at: u64) -> Turn {
        Turn { at, key: key.into(), shown: format!("[Ring] {key}?"), item: Some(("Ring".into(), "".into(), false)), body: key.into(), answer: "Yes.".into(), ..Default::default() }
    }

    #[test]
    fn new_gear_needs_a_new_answer() {
        let of = |body: &str| key(body, &[], "opus", "low", "x");
        assert_eq!(of(BODY), of(&BODY.replace("Westfall", "Duskwood")));
        assert_ne!(of(BODY), of(&BODY.replace("Old Helm", "New Helm")));
        assert_ne!(of(BODY), of(&BODY.replace("level 54", "level 55")));
        assert_ne!(of(BODY), key(BODY, &[], "haiku", "low", "x"));
        assert_ne!(of(BODY), key(BODY, &[], "opus", "low", "newer instructions"));
        let before = [("Question: a".to_string(), "b".to_string())];
        assert_eq!(of(BODY), key(BODY, &before, "opus", "low", "x"));
        // Without a link it can mean something else after another question, or in another place.
        assert_ne!(of("Question: why?"), key("Question: why?", &before, "opus", "low", "x"));
        assert_ne!(of("Question: q\nZone: Westfall"), of("Question: q\nZone: Duskwood"));
    }

    #[test]
    fn answers_are_good_for_a_while() {
        let mut chats = Vec::new();
        add_to(&mut chats, None, turn("a", 1000), false, 1000);
        assert_eq!(find_in(&chats, "a", 1000 + FRESH - 1).map(|t| t.at), Some(1000));
        assert!(find_in(&chats, "a", 1000 + FRESH).is_none() && find_in(&chats, "b", 1000).is_none());
        // Shown again it moves up, but doesn't get younger.
        add_to(&mut chats, None, turn("a", 1000), false, 5000);
        assert_eq!((chats.len(), chats[0].used, chats[0].turns[0].at), (1, 5000, 1000));
    }

    #[test]
    fn chats_grow_and_the_oldest_go() {
        let mut chats = Vec::new();
        let first = add_to(&mut chats, None, turn("a", 1), false, 1);
        let second = add_to(&mut chats, None, turn("b", 1), false, 1); // in the same moment
        assert_ne!(first, second);
        assert_eq!(add_to(&mut chats, Some(first), turn("c", 2), false, 2), first);
        assert_eq!(chats.last().map(|c| (c.id, c.turns.len())), Some((first, 2)));
        add_to(&mut chats, Some(first), Turn { answer: "No.".into(), ..turn("c", 3) }, true, 3);
        assert_eq!((chats[1].turns.len(), chats[1].turns[1].answer.as_str()), (2, "No."));
        add_to(&mut chats, Some(first), turn("d", 4), true, 4); // the one before had failed, so there is nothing to replace
        assert_eq!(chats[1].turns.len(), 3);
        assert_eq!(read(&written(&chats)), chats);
        assert_eq!(brief(&chats[1], 4 + 2 * HOUR), Brief { id: first, title: "Ring".into(), about: "2 hours ago \u{B7} 3 questions \u{B7} a?".into() });
        for n in 0..MOST as u64 {
            add_to(&mut chats, None, turn(&n.to_string(), n), false, 100 + n);
        }
        assert!(chats.len() == MOST && chats.iter().all(|c| c.id != second && c.id != first));
        assert!(read(&json!({"chats": [3, {"id": 1, "turns": []}]})).is_empty() && read(&json!("x")).is_empty());
    }

    #[test]
    fn says_how_long_ago() {
        assert_eq!([0, 60_000, 59 * 60_000, HOUR, 47 * HOUR, 48 * HOUR].map(|t| ago(0, t)), ["just now", "1 minute ago", "59 minutes ago", "1 hour ago", "1 day ago", "2 days ago"]);
    }
}
