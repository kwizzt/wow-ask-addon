//! The app's windows: hears from Windows, passes it to the popup and the settings, and puts what they paint on screen.
//!
//! Windows can call back in the middle of our own calls. So its messages are only noted down here, and dealt with
//! one after another in `step`.
mod clipboard;
mod hear;
mod popup;
mod settings;
mod surface;
mod tray;

use super::popup::Popup;
use super::reader::{self, Reader};
use super::settings::Settings;
use super::text::Fonts;
use super::view::{Id, Input, Next, Node};
use super::{Do, Feel, Say};
use crate::win::{Handle, Signal};
use hear::note;
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::Rc;
use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use surface::Surface;
use windows::core::{w, BOOL, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Shell::{NIM_ADD, NIM_DELETE};
use windows::Win32::UI::WindowsAndMessaging::*;

pub use popup::{hide as hide_popup, show as show_popup};

const WAKE: u32 = WM_APP + 1; // something is in the queue
const TRAY: u32 = WM_APP + 2;
const ICON: PCWSTR = PCWSTR(std::ptr::without_provenance(1)); // number 1 in the program, see build.rs
const LEAST: f64 = 5.0; // milliseconds between two pictures
const TICK: usize = 1; // keeps things moving while Windows runs a loop of its own, as for menus

/// Something to do on the windows' own thread.
pub enum Task {
    Say(Say),
    Signal(Signal),
    Claude { state: crate::setup::Claude, problem: String },
    KeysProblem(String),
    InstallFailed(String),
    /// All versions, unless they couldn't be read.
    Versions(Option<Vec<crate::update::Update>>),
    /// How moving to another folder goes, and whether that is bad.
    Moving(String, bool),
    Checked(bool),
    OpenSettings,
    Summon,
    /// Puts the tray icon in place, with the right words.
    Tray { paused: bool },
    /// Pressed by a screen reader.
    Press { popup: bool, id: u64, focus: bool },
    Quit,
}

static QUEUE: Mutex<VecDeque<Task>> = Mutex::new(VecDeque::new());
static HUB: AtomicIsize = AtomicIsize::new(0); // a window nobody sees, for the tray and for waking up
static POPUP: AtomicIsize = AtomicIsize::new(0);

/// From any thread.
pub fn post(task: Task) {
    QUEUE.lock().unwrap().push_back(task);
    let _ = unsafe { PostMessageW(Some(hub()), WAKE, WPARAM(0), LPARAM(0)) };
}

pub fn popup_handle() -> Handle {
    POPUP.load(Ordering::SeqCst)
}

fn popup_window() -> HWND {
    HWND(popup_handle() as *mut _)
}

fn hub() -> HWND {
    HWND(HUB.load(Ordering::SeqCst) as *mut _)
}

enum Heard {
    Input(Input),
    Resized,
    Scale(f64),
    Close,
}

/// What the app does with the tasks that aren't about windows.
type Tasks = Rc<dyn Fn(Task)>;

thread_local! {
    static UI: RefCell<Option<Ui>> = const { RefCell::new(None) };
    static HEARD: RefCell<Vec<(HWND, Heard)>> = const { RefCell::new(Vec::new()) };
    static READERS: RefCell<Vec<(HWND, Reader)>> = const { RefCell::new(Vec::new()) };
    static CURSOR: Cell<HCURSOR> = const { Cell::new(HCURSOR(std::ptr::null_mut())) };
    static BUSY: Cell<bool> = const { Cell::new(false) }; // in `step`, which must not run inside itself
    static TASKBAR: Cell<u32> = const { Cell::new(0) };
    static POPUP_SCALE: Cell<f64> = const { Cell::new(1.0) };
    static TASKS: RefCell<Option<Tasks>> = const { RefCell::new(None) };
}

struct Ui {
    began: Instant,
    popup: Popup,
    popup_on: Surface,
    shown: bool,
    wake: Next,
    painted: (f64, f64), // when each window was last painted
    settings: Option<(Settings, Surface)>,
    settings_wake: Next,
    drag: Option<(POINT, POINT)>, // where the mouse and the popup were
    act: Box<dyn Fn(Do)>,
}

fn with<T>(run: impl FnOnce(&mut Ui) -> T) -> Option<T> {
    UI.with(|ui| ui.try_borrow_mut().ok().and_then(|mut ui| ui.as_mut().map(run)))
}

fn feel() -> Feel {
    let mut moves = BOOL(1);
    let blink = unsafe {
        let _ = SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some((&raw mut moves).cast()), Default::default());
        GetCaretBlinkTime()
    };
    Feel { still: !moves.as_bool(), blink: if blink == u32::MAX { 0.0 } else { blink as f64 } }
}

/// Whether text may use the screen's colour stripes, as most Windows programs do.
fn stripes() -> bool {
    let (mut on, mut kind, mut order) = (BOOL(0), 0u32, 0u32);
    unsafe {
        let _ = SystemParametersInfoW(SPI_GETFONTSMOOTHING, 0, Some((&raw mut on).cast()), Default::default());
        let _ = SystemParametersInfoW(SPI_GETFONTSMOOTHINGTYPE, 0, Some((&raw mut kind).cast()), Default::default());
        let _ = SystemParametersInfoW(SPI_GETFONTSMOOTHINGORIENTATION, 0, Some((&raw mut order).cast()), Default::default());
    }
    on.as_bool() && kind == FE_FONTSMOOTHINGCLEARTYPE && order == FE_FONTSMOOTHINGORIENTATIONRGB
}

fn scale_of(window: HWND) -> f64 {
    if window == popup_window() {
        return POPUP_SCALE.get();
    }
    let dpi = unsafe { GetDpiForWindow(window) };
    if dpi == 0 { 1.0 } else { dpi as f64 / 96.0 }
}

// ---- starting and running ----

/// Makes the windows, runs the app until it quits, and tells `act` what the user wants.
pub fn run(start: impl FnOnce(), act: impl Fn(Do) + 'static, task: impl Fn(Task) + 'static) {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let this = GetModuleHandleW(None).unwrap_or_default();
        CURSOR.set(LoadCursorW(None, IDC_ARROW).unwrap_or_default());
        TASKBAR.set(RegisterWindowMessageW(w!("TaskbarCreated")));
        let icon = LoadIconW(Some(this.into()), ICON).unwrap_or_default();
        let class = WNDCLASSW { lpfnWndProc: Some(hear::hear), hInstance: this.into(), hIcon: icon, lpszClassName: w!("Sagestone"), ..Default::default() };
        RegisterClassW(&class);
        let make = |style: WINDOW_EX_STYLE, title: PCWSTR| {
            CreateWindowExW(style, w!("Sagestone"), title, WS_POPUP, 0, 0, 0, 0, None, None, Some(this.into()), None).expect("Windows makes a window")
        };
        let hub = make(WS_EX_TOOLWINDOW, w!("Sagestone hub"));
        HUB.store(hub.0 as isize, Ordering::SeqCst);
        let popup = make(WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, w!("Sagestone overlay"));
        POPUP.store(popup.0 as isize, Ordering::SeqCst);
        let scale = 1.0; // the real one is known when it is shown
        TASKS.with(|t| *t.borrow_mut() = Some(Rc::new(task)));
        let ui = Ui {
            began: Instant::now(), popup: Popup::new(Fonts::new(scale).expect("Windows has DirectWrite"), feel()), popup_on: Surface::new(popup, scale),
            shown: false, wake: Next::Never, painted: (0.0, 0.0), settings: None, settings_wake: Next::Never, drag: None, act: Box::new(act),
        };
        UI.with(|at| *at.borrow_mut() = Some(ui));
        READERS.with(|r| r.borrow_mut().push((popup, Reader::new(popup, true))));
        tray::icon(NIM_ADD, false);
        start();
        let mut message = MSG::default();
        loop {
            while PeekMessageW(&mut message, None, 0, 0, PM_REMOVE).as_bool() {
                if message.message == WM_QUIT {
                    tray::icon(NIM_DELETE, false);
                    return;
                }
                let _ = TranslateMessage(&message);
                DispatchMessageW(&message);
            }
            let next = pump();
            if HEARD.with(|h| !h.borrow().is_empty()) || !QUEUE.lock().unwrap().is_empty() {
                continue; // Windows called back at the very end
            }
            match next {
                Next::Frame => frame(),
                Next::At(wait) => { MsgWaitForMultipleObjectsEx(None, wait.clamp(1.0, 1e6) as u32, QS_ALLINPUT, MWMO_INPUTAVAILABLE); }
                Next::Never => { MsgWaitForMultipleObjectsEx(None, u32::MAX, QS_ALLINPUT, MWMO_INPUTAVAILABLE); }
            }
        }
    }
}

/// Waits for the screen's next picture.
fn frame() {
    let before = Instant::now();
    let _ = unsafe { DwmFlush() };
    let gone = before.elapsed();
    if gone < Duration::from_millis(3) {
        std::thread::sleep(Duration::from_millis(12) - gone); // the screen is off or locked, or this is a virtual one
    }
}

/// One round of everything. Also called while Windows runs a loop of its own, as for menus.
fn pump() -> Next {
    if BUSY.get() {
        return Next::Never;
    }
    tasks();
    step()
}

/// Does what other threads asked for.
fn tasks() {
    let Some(run) = TASKS.with(|t| t.borrow().clone()) else { return };
    loop {
        let Some(task) = QUEUE.lock().unwrap().pop_front() else { return };
        match task {
            Task::Quit => {
                unsafe {
                    let _ = EndMenu();
                    PostQuitMessage(0);
                }
                return;
            }
            Task::Say(say) => tell(&say),
            Task::Press { popup, id, focus } => press(popup, id, focus),
            Task::Claude { state, problem } => in_settings(|s, now| s.claude(now, state, &problem)),
            Task::KeysProblem(problem) => in_settings(|s, now| s.keys_problem(now, &problem)),
            Task::InstallFailed(problem) => in_settings(|s, now| s.install_failed(now, &problem)),
            Task::Versions(all) => in_settings(|s, now| s.versions(now, all)),
            Task::Moving(words, bad) => in_settings(|s, now| s.moving(now, &words, bad)),
            Task::Checked(reached) => in_settings(|s, now| s.checked(now, reached)),
            Task::OpenSettings => settings::open(),
            Task::Tray { paused } => tray::icon(NIM_ADD, paused),
            other => run(other),
        }
    }
}

/// Presses something, or puts the keyboard on it, for a screen reader.
fn press(popup: bool, id: u64, focus: bool) {
    with(|ui| {
        let now = ui.now();
        if popup {
            match reader::find(&ui.popup.nodes, id) {
                Some(id) if focus => ui.popup.focus_on(id, true, now),
                Some(id) => ui.popup.activate(id, now),
                None => {}
            }
        } else if let Some((settings, _)) = &mut ui.settings {
            match reader::find(&settings.nodes, id) {
                Some(id) if focus => settings.focus_on(id, now),
                Some(id) => settings.activate(id, now),
                None => {}
            }
        }
        (ui.wake, ui.settings_wake) = (Next::Frame, Next::Frame);
    });
}

fn in_popup(run: impl FnOnce(&mut Popup, f64)) {
    with(|ui| {
        let now = ui.now();
        run(&mut ui.popup, now);
        ui.wake = Next::Frame;
    });
}

/// Nothing happens if the settings aren't open.
fn in_settings(run: impl FnOnce(&mut Settings, f64)) {
    with(|ui| {
        let now = ui.now();
        if let Some((settings, _)) = &mut ui.settings {
            run(settings, now);
        }
        ui.settings_wake = Next::Frame;
    });
}

/// Passes on what the app says, right away.
pub fn tell(say: &Say) {
    let before = popup::beyond();
    with(|ui| {
        let now = ui.now();
        ui.popup.say(now, say);
        ui.wake = Next::Frame;
        if let (Say::Status(status), Some((settings, _))) = (say, &mut ui.settings) {
            settings.status(now, status);
            ui.settings_wake = Next::Frame;
        }
    });
    let after = popup::beyond();
    if before != after && with(|ui| ui.shown).unwrap_or(false) {
        // Another theme: its frame may need more room, but the popup stays in its place.
        let mut r = RECT::default();
        unsafe {
            let _ = GetWindowRect(popup_window(), &mut r);
            let (x, y) = (r.left + before.0 - after.0, r.top + before.1 - after.1);
            let _ = SetWindowPos(popup_window(), None, x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
        }
    }
}

/// Deals with everything noted down since, moves the windows on, and says how long nothing will happen.
fn step() -> Next {
    if BUSY.replace(true) {
        return Next::Never;
    }
    let mut next = Next::Never;
    for _ in 0..20 {
        let heard: Vec<(HWND, Heard)> = HEARD.with(|h| std::mem::take(&mut *h.borrow_mut()));
        for (window, what) in heard {
            hear_out(window, what);
            grant_all(); // before the next key: a paste has to land before Enter sends it
        }
        with(|ui| {
            let now = ui.now();
            // A fast mouse sends far more than a screen can show.
            if ui.due(ui.wake) && now - ui.painted.0 < LEAST {
                ui.wake = Next::At(ui.painted.0 + LEAST);
            } else if ui.due(ui.wake) {
                ui.wake = ui.popup.tick(now);
                ui.paint_popup(now);
                ui.painted.0 = now;
            }
            if ui.due(ui.settings_wake) && now - ui.painted.1 < LEAST {
                ui.settings_wake = Next::At(ui.painted.1 + LEAST);
            } else if ui.due(ui.settings_wake) {
                ui.settings_wake = Next::Never;
                if let Some((settings, _)) = ui.settings.as_mut().filter(|(_, on)| !unsafe { IsIconic(on.window) }.as_bool()) {
                    ui.settings_wake = settings.tick(now);
                    ui.paint_settings(now);
                    ui.painted.1 = now;
                }
            }
            next = ui.wake.sooner(ui.settings_wake);
        });
        if !grant_all() && HEARD.with(|h| h.borrow().is_empty()) {
            break;
        }
    }
    BUSY.set(false);
    read_out();
    with(|ui| match next {
        Next::At(at) => Next::At(at - ui.now()),
        other => other,
    }).unwrap_or(Next::Never)
}

impl Ui {
    fn now(&self) -> f64 {
        self.began.elapsed().as_secs_f64() * 1000.0
    }

    fn due(&self, next: Next) -> bool {
        match next { Next::Frame => true, Next::At(at) => self.now() >= at, Next::Never => false }
    }

    fn paint_popup(&mut self, now: f64) {
        if !self.shown {
            return;
        }
        let (width, height) = self.popup.size(now);
        let s = self.popup_on.scale;
        let size = SIZE { cx: (width * s).round() as i32, cy: (height * s).round() as i32 };
        let popup = &mut self.popup;
        if !self.popup_on.paint(size.cx, size.cy, |c| popup.paint(c, now)) {
            return;
        }
        let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, SourceConstantAlpha: (self.popup.opacity(now) * 255.0).round() as u8,
                                    AlphaFormat: AC_SRC_ALPHA as u8, ..Default::default() };
        let (window, dc) = (self.popup_on.window, self.popup_on.dc);
        let _ = unsafe { UpdateLayeredWindow(window, None, None, Some(&size), Some(dc), Some(&POINT::default()), COLORREF(0), Some(&blend), ULW_ALPHA) };
    }

    fn paint_settings(&mut self, now: f64) {
        let Some((settings, on)) = &mut self.settings else { return };
        let mut r = RECT::default();
        unsafe {
            let _ = GetClientRect(on.window, &mut r);
            if r.right <= 0 || r.bottom <= 0 {
                return; // minimised
            }
            let lcd = stripes();
            if on.paint(r.right, r.bottom, |c| { c.lcd = lcd; settings.paint(c, now) }) {
                let dc = GetDC(Some(on.window));
                on.put(dc);
                ReleaseDC(Some(on.window), dc);
            }
        }
    }
}

/// What changed, for screen readers.
fn read_out() {
    let Some(states) = with(|ui| {
        let mut states: Vec<(HWND, Vec<Node>, Option<Id>, f64)> = Vec::new();
        if ui.shown {
            let mut nodes = ui.popup.nodes.clone();
            let room = ui.popup.frame_room();
            nodes.iter_mut().for_each(|n| (n.area.x, n.area.y) = (n.area.x + room.side, n.area.y + room.top));
            states.push((ui.popup_on.window, nodes, ui.popup.focus(), ui.popup_on.scale));
        }
        if let Some((s, on)) = &ui.settings {
            states.push((on.window, s.nodes.clone(), s.focus(), on.scale));
        }
        states
    }) else { return };
    let changes: Vec<_> = READERS.with(|readers| {
        let Ok(mut readers) = readers.try_borrow_mut() else { return Vec::new() };
        states.into_iter().filter_map(|(window, nodes, focus, scale)| {
            let (_, reader) = readers.iter_mut().find(|(w, _)| *w == window)?;
            reader.update(nodes, focus, scale)
        }).collect()
    });
    changes.into_iter().for_each(|change| change.raise()); // Windows may call back during this
}

/// Deals with one thing that was noted down.
fn hear_out(window: HWND, what: Heard) {
    let popup = window == popup_window();
    match what {
        Heard::Close if popup => in_popup(|p, now| p.hide(now)),
        Heard::Close => settings::close(window),
        Heard::Scale(scale) => {
            if popup {
                return popup::settle_scale();
            }
            with(|ui| if let Some((s, on)) = &mut ui.settings {
                on.scale = scale;
                on.free();
                s.fonts.forget(scale);
            });
            note(window, Heard::Resized);
        }
        Heard::Resized => {
            let mut r = RECT::default();
            let _ = unsafe { GetClientRect(window, &mut r) };
            with(|ui| {
                let now = ui.now();
                if let Some((s, on)) = ui.settings.as_mut().filter(|(_, on)| on.window == window && r.right > 0) {
                    s.resize(now, (r.right as f64 / on.scale, r.bottom as f64 / on.scale));
                    (ui.settings_wake, ui.painted.1) = (Next::Frame, 0.0);
                }
            });
        }
        Heard::Input(input) => {
            if popup && popup::drag(&input) {
                return;
            }
            let input = if popup { popup::inner(input) } else { input };
            let text = with(|ui| {
                let now = ui.now();
                if popup { ui.wake = Next::Frame } else { ui.settings_wake = Next::Frame }
                let spot = match input { Input::Move { x, y } | Input::Down { x, y, .. } => Some((x, y)), _ => None };
                if popup {
                    ui.popup.input(now, input);
                    spot.map(|(x, y)| ui.popup.over_text(x, y))
                } else {
                    if let Some((s, _)) = &mut ui.settings {
                        s.input(now, input);
                    }
                    spot.map(|_| false)
                }
            }).flatten();
            if let Some(text) = text {
                let cursor = unsafe { LoadCursorW(None, if text { IDC_IBEAM } else { IDC_ARROW }) }.unwrap_or_default();
                if cursor != CURSOR.replace(cursor) {
                    unsafe { SetCursor(Some(cursor)) };
                }
            }
        }
    }
}

/// Does everything the windows asked for so far. True if there was anything.
fn grant_all() -> bool {
    let wishes = with(|ui| {
        let mut wishes: Vec<(bool, Do)> = ui.popup.out.drain(..).map(|w| (true, w)).collect();
        wishes.extend(ui.settings.iter_mut().flat_map(|(s, _)| s.out.drain(..)).map(|w| (false, w)));
        wishes
    }).unwrap_or_default();
    let any = !wishes.is_empty();
    wishes.into_iter().for_each(|(popup, wish)| grant(popup, wish));
    any
}

/// Does what the popup or the settings asked for, as far as it is about windows. The rest is for the app.
fn grant(popup: bool, wish: Do) {
    match wish {
        Do::Drag(x, y) => unsafe {
            let mut r = RECT::default();
            let _ = GetWindowRect(popup_window(), &mut r);
            with(|ui| {
                let (s, room) = (ui.popup_on.scale, ui.popup.frame_room());
                let mouse = POINT { x: r.left + ((x + room.side) * s).round() as i32, y: r.top + ((y + room.top) * s).round() as i32 };
                ui.drag = Some((mouse, POINT { x: r.left, y: r.top }));
            });
        },
        Do::Copy(words) => clipboard::copy(&words),
        Do::Paste => {
            if let (Some(words), true) = (clipboard::paste(), popup) {
                in_popup(|p, now| p.input(now, Input::Pasted(words)));
            }
        }
        other => {
            // Taken out while it runs: it can come back here.
            let act = with(|ui| std::mem::replace(&mut ui.act, Box::new(|_| {})));
            if let Some(act) = act {
                act(other);
                with(|ui| ui.act = act);
            }
        }
    }
}
