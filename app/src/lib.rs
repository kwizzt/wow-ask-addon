//! Ask Claude: answers questions copied from the WoW addon in a popup over the game.
mod claude;
mod protocol;
mod setup;
mod store;
mod update;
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
    paused: bool,
    last: Option<Asked>, // for asking again with another model
}
type Shared = Mutex<Chat>;

#[derive(Clone)]
struct Asked {
    shown: String,
    item: Option<Item>,
    body: String,
    fresh: bool, // from the game: starts its own view in the popup
}

/// What the settings window shows besides the settings themselves.
#[derive(Default)]
struct Around {
    addon: setup::Addon,
    update: Option<update::Update>,
    shortcut_taken: bool,
    updating: bool,
}
type SharedAround = Mutex<Around>;

#[derive(Serialize, Clone, Default)]
struct Item {
    name: String,
    note: String,
    quest: bool,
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

/// Asks the web engine to give memory back while the popup is hidden.
#[allow(unused_variables)]
fn rest(window: &WebviewWindow, resting: bool) {
    #[cfg(windows)]
    let _ = window.with_webview(move |view| unsafe {
        use webview2_com::Microsoft::Web::WebView2::Win32::*;
        use windows_core::Interface;
        let level = if resting { COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW } else { COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL };
        if let Ok(core) = view.controller().CoreWebView2().and_then(|c| c.cast::<ICoreWebView2_19>()) {
            let _ = core.SetMemoryUsageTargetLevel(level);
        }
    });
}

/// Whether a remembered place still shows most of the popup, for when a monitor was unplugged.
fn on_screen(window: &WebviewWindow, (x, y): (i32, i32)) -> bool {
    window.available_monitors().unwrap_or_default().iter().any(|m| {
        let (left, top) = (m.position().x, m.position().y);
        x + 200 > left && x + 200 < left + m.size().width as i32 && y > top - 40 && y + 100 < top + m.size().height as i32
    })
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
            let (x, y) = chat.spot.filter(|spot| on_screen(&window, *spot)).unwrap_or(usual);
            let room = ((a.y + a.height - y) as f64 / a.scale - 2.0 * MARGIN).clamp(260.0, 620.0);
            rest(&window, false);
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
        if chat.paused || chat.asking.as_ref() == Some(&id) {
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
    let (model, effort, rest) = protocol::split_options(body);
    adopt(app, &body[..body.len() - rest.len()], model, effort);
    let body = rest;
    let details = protocol::character(body);
    if !details.is_empty() {
        app.state::<Shared>().lock().unwrap().details = details.to_string();
    }
    let item = protocol::linked_item(body).map(|(name, note)| Item { name, note, quest: false })
        .or_else(|| protocol::linked_quest(body).map(|(name, note)| Item { name, note, quest: true }));
    start(app, id, Asked { shown: protocol::shown_question(body), item, body: body.to_string(), fresh: true }, false);
}

/// The newest choice wins. The game sends its choice with every question, so it only counts when it is a new pick.
fn adopt(app: &AppHandle, line: &str, model: Option<String>, effort: Option<String>) {
    if line.is_empty() || store::game_choice() == line {
        return;
    }
    store::set("game", json!(line));
    for (key, value) in [("model", model), ("effort", effort)] {
        if let Some(value) = value {
            store::set(key, json!(value));
        }
    }
    let _ = app.emit("status", ());
}

fn start(app: &AppHandle, id: String, asked: Asked, again: bool) {
    let store::Settings { model, effort, .. } = store::load();
    let Asked { shown, item, body, fresh } = asked.clone();
    let shared = app.state::<Shared>();
    let (history, round) = {
        let mut chat = shared.lock().unwrap();
        chat.asking = Some(id.clone());
        chat.last = Some(asked);
        (chat.history.clone(), chat.round)
    };
    let _ = app.emit("question", json!({ "text": shown, "item": item, "fresh": fresh, "again": again, "model": model, "effort": effort }));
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
    start(&app, new_id(), Asked { shown: text.trim().to_string(), item: None, body, fresh: false }, false);
    true
}

fn new_id() -> String {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis());
    format!("typed{now}")
}

/// Asks the last question once more, as if its first answer had never been given.
#[tauri::command]
fn again(app: AppHandle) {
    let last = {
        let shared = app.state::<Shared>();
        let mut chat = shared.lock().unwrap();
        if chat.asking.is_some() {
            return;
        }
        let Some(last) = chat.last.clone() else { return };
        if chat.history.last().is_some_and(|(question, _)| *question == last.body) {
            chat.history.pop();
        }
        last
    };
    start(&app, new_id(), last, true);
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
    let (back, spot) = (chat.back, chat.spot);
    drop(chat);
    if let Some((x, y)) = spot.filter(|_| spot != store::load().spot) {
        store::set("spot", json!([x, y]));
    }
    if win::front() == handle(&popup(&app)) {
        win::give_keyboard(back);
    }
}

/// The popup has faded out.
#[tauri::command]
fn faded(app: AppHandle) {
    if !app.state::<Shared>().lock().unwrap().shown {
        win::hide(handle(&popup(&app)));
        rest(&popup(&app), true);
    }
}

#[tauri::command]
fn new_chat(app: AppHandle) {
    let shared = app.state::<Shared>();
    let mut chat = shared.lock().unwrap();
    chat.history.clear();
    chat.asking = None;
    chat.next = None;
    chat.last = None;
    chat.round += 1;
}

// ---- the settings window ----

fn around(app: &AppHandle) -> std::sync::MutexGuard<'_, Around> {
    app.state::<SharedAround>().inner().lock().unwrap()
}

/// Windows may only be made away from the main thread, or the web engine can lock up.
fn open_settings(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        if let Some(window) = app.get_webview_window("settings") {
            let _ = window.unminimize();
            let _ = window.show();
            let _ = window.set_focus();
            return;
        }
        let _ = WebviewWindowBuilder::new(&app, "settings", WebviewUrl::App("settings.html".into()))
            .title("Ask Claude").inner_size(460.0, 700.0).min_inner_size(420.0, 420.0).maximizable(false)
            .background_color(tauri::window::Color(24, 22, 28, 255)).center().build();
    });
}

#[tauri::command(async)]
fn status(app: AppHandle) -> Value {
    let saved = store::load();
    let paused = app.state::<Shared>().lock().unwrap().paused;
    let around = around(&app);
    json!({
        "version": env!("CARGO_PKG_VERSION"), "model": saved.model, "effort": saved.effort, "keys": [saved.keys.0, saved.keys.1],
        "moved": saved.spot.is_some(), "paused": paused, "startup": win::starts_with_windows(),
        "addon": around.addon, "update": around.update, "shortcutTaken": around.shortcut_taken, "updating": around.updating,
    })
}

#[tauri::command(async)]
fn choose(app: AppHandle, what: String, value: Value) -> Result<(), String> {
    match (what.as_str(), &value) {
        ("model", Value::String(v)) if protocol::MODELS.contains(&v.as_str()) => {
            store::set("model", value);
            let _ = app.emit("status", ());
        }
        ("effort", Value::String(v)) if protocol::EFFORTS.contains(&v.as_str()) => {
            store::set("effort", value);
            let _ = app.emit("status", ());
        }
        ("paused", Value::Bool(on)) => {
            app.state::<Shared>().lock().unwrap().paused = *on;
            tray_words(&app);
        }
        ("startup", Value::Bool(true)) => {
            let exe = std::env::current_exe().map_err(|e| e.to_string())?;
            win::start_with_windows(Some(&format!("\"{}\" --hidden", exe.display())));
        }
        ("startup", Value::Bool(false)) => win::start_with_windows(None),
        ("spot", Value::Null) => {
            store::set("spot", Value::Null);
            app.state::<Shared>().lock().unwrap().spot = None;
        }
        // Off while you press new ones, so the old ones can be pressed too.
        ("keys", Value::Null) => win::set_keys((0, 0)),
        ("keys", v) => {
            let number = |i: usize| v[i].as_u64().and_then(|n| u32::try_from(n).ok()).unwrap_or(0);
            let keys = (number(0), number(1));
            if !store::usable(keys) {
                win::set_keys(store::load().keys);
                return Err("Use Ctrl or Alt with another key.".into());
            }
            store::set("keys", value);
            win::set_keys(keys);
        }
        _ => return Err("That setting doesn't exist.".into()),
    }
    Ok(())
}

#[tauri::command(async)]
fn claude_state() -> &'static str {
    setup::claude_state()
}

#[tauri::command(async)]
fn install_claude() -> Result<(), String> {
    setup::install_claude()
}

#[tauri::command(async)]
fn sign_in() -> Result<(), String> {
    setup::sign_in()
}

#[tauri::command(async)]
fn test_claude() -> Result<(), String> {
    let saved = store::load();
    claude::ask("Question: Reply with just the word: Ready", &[], &saved.model, &saved.effort, |_| {}).map(|_| ())
}

#[tauri::command(async)]
fn choose_wow(app: AppHandle) {
    if let Some(folder) = win::pick_folder("Pick your World of Warcraft folder") {
        around(&app).addon = setup::addon(Some(&folder));
        let _ = app.emit("status", ());
    }
}

#[tauri::command(async)]
fn try_popup(app: AppHandle) {
    let on = app.clone();
    let _ = app.run_on_main_thread(move || summon(&on));
}

#[tauri::command(async)]
fn settings(app: AppHandle) {
    open_settings(&app);
}

fn look_for_update(app: &AppHandle) -> Result<(), String> {
    let found = update::find()?;
    around(app).update = found.clone();
    let _ = app.emit("status", ());
    let _ = app.emit("newer", found.map(|u| u.version));
    Ok(())
}

#[tauri::command(async)]
fn check_update(app: AppHandle) -> Result<(), String> {
    look_for_update(&app)
}

#[tauri::command(async)]
fn install_update(app: AppHandle) -> Result<(), String> {
    let found = {
        let mut around = around(&app);
        if around.updating {
            return Ok(());
        }
        around.updating = true;
        around.update.clone()
    };
    let done = found.ok_or("There is no update.".to_string()).and_then(|u| update::install(&u));
    around(&app).updating = false;
    done?;
    app.exit(0); // the installer opens the new version
    Ok(())
}

fn tray_words(app: &AppHandle) {
    let paused = app.state::<Shared>().lock().unwrap().paused;
    if let Some(tray) = app.tray_by_id("main") {
        let _ = tray.set_tooltip(Some(if paused { "Ask Claude (paused)" } else { "Ask Claude" }));
    }
}

pub fn run() {
    let asked = |word: &str| std::env::args().any(|a| a == word);
    if asked("--remove") {
        win::tell_running(true);
        setup::remove();
        std::thread::sleep(std::time::Duration::from_secs(2)); // for the running copy to close
        return;
    }
    if !win::only_one() {
        if !asked("--hidden") {
            win::tell_running(false);
        }
        return;
    }
    // An update starts this while the older app is still closing.
    for _ in 0..20 {
        if !win::old_app_running() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(300));
    }
    while win::old_app_running() {
        if !win::retry("The older Ask Claude app is open, and both would answer the same questions.\n\nClose it, then press Retry.") {
            return;
        }
    }
    if tauri::webview_version().is_err() {
        win::message("Ask Claude needs Microsoft Edge WebView2, which usually comes with Windows.\n\nInstall it from Microsoft's website, then open Ask Claude again.");
        return;
    }
    let hidden = asked("--hidden");
    tauri::Builder::default()
        .manage(Shared::new(Chat { spot: store::load().spot, ..Default::default() }))
        .manage(SharedAround::default())
        .invoke_handler(tauri::generate_handler![
            typed, again, resize, engage, closing, faded, new_chat, status, choose, claude_state, install_claude, sign_in,
            test_claude, choose_wow, try_popup, settings, check_update, install_update
        ])
        .setup(move |app| {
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

            let item = |id: &str, words: &str| MenuItem::with_id(app, id, words, true, None::<&str>);
            let (open, options, quit) = (item("open", "Show the popup")?, item("settings", "Settings")?, item("quit", "Quit")?);
            let mut tray = TrayIconBuilder::with_id("main").tooltip("Ask Claude")
                .menu(&Menu::with_items(app, &[&open, &options, &quit])?).show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id().as_ref() {
                    "open" => summon(app),
                    "settings" => open_settings(app),
                    "quit" => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                        open_settings(tray.app_handle());
                    }
                });
            if let Some(icon) = app.default_window_icon() {
                tray = tray.icon(icon.clone());
            }
            tray.build(app)?;

            let app = app.handle().clone();
            setup::tidy(store::folder());
            {
                // Keeps the addon in WoW at this app's version, and shows the settings when something is missing.
                let app = app.clone();
                std::thread::spawn(move || {
                    let addon = setup::addon(None);
                    let ready = addon.installed && setup::claude_state() == "ready";
                    let tell = addon.then == "reload";
                    around(&app).addon = addon;
                    let _ = app.emit("status", ());
                    if !hidden || !ready || tell {
                        open_settings(&app);
                    }
                    loop {
                        let _ = look_for_update(&app);
                        std::thread::sleep(std::time::Duration::from_secs(6 * 3600));
                    }
                });
            }
            win::watch(store::load().keys, move |signal| {
                let on = app.clone();
                let _ = app.run_on_main_thread(move || match signal {
                    Signal::Copied(text) => from_game(&on, &text),
                    Signal::Shortcut => summon(&on),
                    Signal::ShortcutSet(ok) => {
                        around(&on).shortcut_taken = !ok;
                        let _ = on.emit("status", ());
                        if !ok {
                            let _ = on.emit("notice", "Another program uses the shortcut");
                        }
                    }
                    Signal::Open => open_settings(&on),
                    Signal::Quit => on.exit(0),
                });
            });
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("Ask Claude couldn't start");
}
