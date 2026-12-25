//! Ask Claude: answers questions copied from the WoW addon in a popup over the game.
mod claude;
mod protocol;
mod win;

use serde::Serialize;
use serde_json::{json, Value};
use std::collections::HashSet;
use std::sync::Mutex;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, LogicalSize, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent};
use win::{Handle, Signal};

const WIDTH: f64 = 460.0; // the panel is 412 wide, the rest is its shadow
const MARGIN: f64 = 24.0;
const HISTORY: usize = 3; // earlier exchanges sent along, so follow-ups work

#[derive(Default)]
struct Chat {
    history: Vec<(String, String)>,
    answered: HashSet<String>,
    asking: Option<String>,
    next: Option<(String, String)>, // copied while Claude was busy: answered right after
    details: String, // the character, from the last question asked in the game
    round: u64,      // goes up with every new chat, so an old answer can't land in it
    game: Handle,
    back: Handle, // the window to return to when the popup closes
    shown: bool,
    used: bool, // clicked or summoned: stays until closed, and may be moved
    spot: Option<(i32, i32)>,
}
type Shared = Mutex<Chat>;

struct Settings {
    model: String,
    effort: String,
    keys: (u32, u32), // held keys (1 Alt, 2 Ctrl, 4 Shift) and the key itself
}

/// The settings saved by the regular app.
fn settings() -> Settings {
    let folder = std::env::var_os("LOCALAPPDATA").map(std::path::PathBuf::from).unwrap_or_default();
    let v: Value = std::fs::read(folder.join("AskClaude").join("settings.json")).ok()
        .and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    let pick = |key: &str, allowed: &[&str], usual: &str| {
        v[key].as_str().filter(|s| allowed.contains(s)).unwrap_or(usual).to_string()
    };
    let (held, key) = (v["keys"][0].as_u64().unwrap_or(0), v["keys"][1].as_u64().unwrap_or(0));
    Settings {
        model: pick("model", &protocol::MODELS, "sonnet"),
        effort: pick("effort", &protocol::EFFORTS, "medium"),
        keys: if (1..=7).contains(&held) && (8..=254).contains(&key) { (held as u32, key as u32) } else { (6, 0x20) },
    }
}

#[derive(Serialize, Clone)]
struct Item {
    name: String,
    note: String,
}

fn popup(app: &AppHandle) -> WebviewWindow {
    app.get_webview_window("overlay").expect("the popup is made at startup")
}

fn handle(window: &WebviewWindow) -> Handle {
    #[cfg(windows)]
    return window.hwnd().map_or(0, |h| h.0 as Handle);
    #[cfg(not(windows))]
    {
        let _ = window;
        0
    }
}

/// Runs on the window's thread.
fn show(app: &AppHandle, summoned: bool) {
    let (window, shared) = (popup(app), app.state::<Shared>());
    let mut chat = shared.lock().unwrap();
    if let Some(game) = win::game_in_front() {
        chat.game = game;
    }
    if !chat.shown {
        chat.used = false;
        let area = win::area(chat.game).or_else(|| {
            let m = window.primary_monitor().ok()??;
            Some(win::Area { x: m.position().x, y: m.position().y, width: m.size().width as i32,
                             height: m.size().height as i32, scale: m.scale_factor() })
        });
        if let Some(a) = area {
            let usual = (a.x + (a.width - (WIDTH * a.scale) as i32).max(0), a.y + (a.height as f64 * 0.11) as i32);
            let (x, y) = chat.spot.unwrap_or(usual);
            let room = ((a.y + a.height - y) as f64 / a.scale - 2.0 * MARGIN).clamp(260.0, 620.0);
            win::show_quietly(handle(&window), x, y);
            let _ = app.emit("room", room);
        } else {
            let _ = window.show();
        }
        chat.shown = true;
    }
    if summoned {
        chat.used = true;
    }
    let empty = chat.history.is_empty() && chat.asking.is_none();
    drop(chat); // taking the keyboard can call back into this window
    let _ = app.emit("show", json!({ "summoned": summoned, "empty": empty }));
    if summoned {
        win::take_keyboard(handle(&window));
    }
}

fn summon(app: &AppHandle) {
    let front = win::front();
    let shared = app.state::<Shared>();
    {
        let mut chat = shared.lock().unwrap();
        if chat.shown && front == handle(&popup(app)) {
            drop(chat);
            let _ = app.emit("hide", ());
            return;
        }
        chat.back = front;
    }
    show(app, true);
}

/// A question copied in the game.
fn from_game(app: &AppHandle, text: &str) {
    let Some((id, body)) = protocol::parse(text) else { return };
    let shared = app.state::<Shared>();
    {
        let mut chat = shared.lock().unwrap();
        if chat.asking.as_ref() == Some(&id) {
            return;
        }
        chat.back = win::front();
    }
    show(app, false);
    let mut chat = shared.lock().unwrap();
    if chat.answered.contains(&id) {
        return; // copied the same question again: showing the chat is enough
    }
    if chat.asking.is_some() {
        chat.next = Some((id, body));
        let _ = app.emit("notice", "I'll answer that one next");
        return;
    }
    drop(chat);
    begin(app, id, &body);
}

/// Starts on a question from the game.
fn begin(app: &AppHandle, id: String, body: &str) {
    let (model, effort, body) = protocol::split_options(body);
    let details = protocol::character(body);
    if !details.is_empty() {
        app.state::<Shared>().lock().unwrap().details = details.to_string();
    }
    let item = protocol::linked_item(body).map(|(name, note)| Item { name, note });
    start(app, id, true, protocol::shown_question(body), item, body.to_string(), model, effort);
}

#[allow(clippy::too_many_arguments)]
fn start(app: &AppHandle, id: String, fresh: bool, shown: String, item: Option<Item>, body: String, model: Option<String>, effort: Option<String>) {
    let saved = settings();
    let (model, effort) = (model.unwrap_or(saved.model), effort.unwrap_or(saved.effort));
    let shared = app.state::<Shared>();
    let (history, round) = {
        let mut chat = shared.lock().unwrap();
        chat.asking = Some(id.clone());
        (chat.history.clone(), chat.round)
    };
    let _ = app.emit("question", json!({ "text": shown, "item": item, "fresh": fresh }));
    let app = app.clone();
    std::thread::spawn(move || {
        let current = |app: &AppHandle| app.state::<Shared>().lock().unwrap().round == round;
        let answer = claude::ask(&body, &history, &model, &effort, |progress| {
            if current(&app) {
                let _ = match progress {
                    claude::Progress::Text(text) => app.emit("partial", text),
                    claude::Progress::Searching => app.emit("searching", ()),
                };
            }
        });
        let shared = app.state::<Shared>();
        let mut chat = shared.lock().unwrap();
        if chat.round != round {
            return; // a new chat was started meanwhile
        }
        chat.asking = None;
        let told = match &answer {
            Ok(text) => {
                chat.history.push((body, text.clone()));
                let extra = chat.history.len().saturating_sub(HISTORY);
                chat.history.drain(..extra);
                chat.answered.insert(id);
                json!({ "text": text, "failed": false })
            }
            Err(problem) => json!({ "text": problem, "failed": true }),
        };
        let next = chat.next.take();
        drop(chat);
        let _ = app.emit("answer", told);
        if let Some((id, body)) = next {
            begin(&app, id, &body);
        }
    });
}

/// A question typed in the popup. Returns false if the last one isn't answered yet.
#[tauri::command]
fn typed(app: AppHandle, text: String) -> bool {
    let shared = app.state::<Shared>();
    let mut body = format!("Question: {}", text.trim());
    {
        let chat = shared.lock().unwrap();
        if chat.asking.is_some() || text.trim().is_empty() {
            return false;
        }
        if !chat.details.is_empty() && !chat.history.iter().any(|(q, _)| q.contains(&chat.details)) {
            body += &format!("\n\nMy character, as of my last question from the game:\n{}", chat.details);
        }
    }
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis());
    start(&app, format!("typed{now}"), false, text.trim().to_string(), None, body, None, None);
    true
}

#[tauri::command]
fn resize(app: AppHandle, height: f64) {
    let _ = popup(&app).set_size(LogicalSize::new(WIDTH, height.clamp(60.0, 700.0)));
}

/// The popup was clicked: it stays open now, and you can type.
#[tauri::command]
fn engage(app: AppHandle) {
    let shared = app.state::<Shared>();
    let mut chat = shared.lock().unwrap();
    if !chat.shown {
        return;
    }
    chat.used = true;
    drop(chat);
    win::take_keyboard(handle(&popup(&app)));
}

/// The popup starts to fade: give the keyboard back right away.
#[tauri::command]
fn closing(app: AppHandle) {
    let shared = app.state::<Shared>();
    let mut chat = shared.lock().unwrap();
    chat.shown = false;
    let back = chat.back;
    drop(chat);
    if win::front() == handle(&popup(&app)) {
        win::give_keyboard(back);
    }
}

/// The popup has faded out.
#[tauri::command]
fn faded(app: AppHandle) {
    if !app.state::<Shared>().lock().unwrap().shown {
        win::hide(handle(&popup(&app)));
    }
}

#[tauri::command]
fn new_chat(app: AppHandle) {
    let shared = app.state::<Shared>();
    let mut chat = shared.lock().unwrap();
    chat.history.clear();
    chat.asking = None;
    chat.next = None;
    chat.round += 1;
}

pub fn run() {
    if !win::only_one() {
        return;
    }
    while win::old_app_running() {
        if !win::retry("The regular Ask Claude app is open, and both would answer the same questions.\n\nClose it, then press Retry.") {
            return;
        }
    }
    tauri::Builder::default()
        .manage(Shared::default())
        .invoke_handler(tauri::generate_handler![typed, resize, engage, closing, faded, new_chat])
        .setup(|app| {
            let window = WebviewWindowBuilder::new(app, "overlay", WebviewUrl::App("index.html".into()))
                .title("Ask Claude overlay").inner_size(WIDTH, 140.0).decorations(false).transparent(true)
                .always_on_top(true).skip_taskbar(true).resizable(false).shadow(false).visible(false).focused(false)
                .build()?;
            let mover = app.handle().clone();
            window.on_window_event(move |event| {
                if let WindowEvent::Moved(at) = event {
                    if let Ok(mut chat) = mover.state::<Shared>().try_lock() {
                        if chat.shown && chat.used {
                            chat.spot = Some((at.x, at.y));
                        }
                    }
                }
            });

            let open = MenuItem::with_id(app, "open", "Show the popup", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
            let mut tray = TrayIconBuilder::new().tooltip("Ask Claude").menu(&Menu::with_items(app, &[&open, &quit])?)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id().as_ref() {
                    "open" => summon(app),
                    "quit" => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                        summon(tray.app_handle());
                    }
                });
            if let Some(icon) = app.default_window_icon() {
                tray = tray.icon(icon.clone());
            }
            tray.build(app)?;

            let app = app.handle().clone();
            win::watch(settings().keys, move |signal| {
                let on = app.clone();
                let _ = app.run_on_main_thread(move || match signal {
                    Signal::Copied(text) => from_game(&on, &text),
                    Signal::Shortcut => summon(&on),
                    Signal::ShortcutTaken => {
                        let _ = on.emit("notice", "Another program uses the popup's shortcut. Change it in the regular app's Settings.");
                    }
                });
            });
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("Ask Claude couldn't start");
}
