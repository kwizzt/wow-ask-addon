//! The app's windows: hears from Windows, passes it to the popup and the settings, and puts what they paint on screen.
//!
//! Windows can call back in the middle of our own calls. So its messages are only noted down here, and dealt with
//! one after another in `step`.
use super::draw::{Canvas, Rect, Shadow};
use super::popup::Popup;
use super::reader::{self, Reader};
use super::settings::{self, Settings};
use super::text::Fonts;
use super::view::{Held, Id, Input, Key, Next, Node};
use super::{Do, Feel, Say};
use crate::win::{Handle, Signal};
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::Rc;
use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::core::{w, BOOL, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::{DwmFlush, DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
use windows::Win32::System::DataExchange::{CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard, SetClipboardData};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock, GMEM_MOVEABLE};
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::HiDpi::{AdjustWindowRectExForDpi, GetDpiForWindow};
use windows::Win32::UI::Input::Ime::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const WAKE: u32 = WM_APP + 1; // something is in the queue
const TRAY: u32 = WM_APP + 2;
const CHOSEN_BY_KEY: u32 = NIN_SELECT | 1;
const LEAST: f64 = 5.0; // milliseconds between two pictures
const TICK: usize = 1; // keeps things moving while Windows runs a loop of its own, as for menus

/// Something to do on the windows' own thread.
pub enum Task {
    Say(Say),
    Signal(Signal),
    Claude { state: String, problem: String },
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
    let _ = unsafe { PostMessageW(Some(hwnd(HUB.load(Ordering::SeqCst))), WAKE, WPARAM(0), LPARAM(0)) };
}

pub fn popup_handle() -> Handle {
    POPUP.load(Ordering::SeqCst)
}

fn hwnd(handle: Handle) -> HWND {
    HWND(handle as *mut _)
}

enum Heard {
    Input(Input),
    Resized,
    Scale(f64),
    Close,
}

thread_local! {
    static UI: RefCell<Option<Ui>> = const { RefCell::new(None) };
    static HEARD: RefCell<Vec<(HWND, Heard)>> = const { RefCell::new(Vec::new()) };
    static READERS: RefCell<Vec<(HWND, Reader)>> = const { RefCell::new(Vec::new()) };
    static CURSOR: Cell<HCURSOR> = const { Cell::new(HCURSOR(std::ptr::null_mut())) };
    static HALF: Cell<u16> = const { Cell::new(0) }; // the first half of a rarer letter
    static CLICKS: Cell<(u32, i32, i32, u32)> = const { Cell::new((0, 0, 0, 0)) };
    static DEPTH: Cell<bool> = const { Cell::new(false) };
    static TASKBAR: Cell<u32> = const { Cell::new(0) };
    static POPUP_SCALE: Cell<f64> = const { Cell::new(1.0) };
    static SWALLOW: Cell<bool> = const { Cell::new(false) }; // the letter of a key that was just chosen as the shortcut
    static TASKS: RefCell<Option<Rc<dyn Fn(Task)>>> = const { RefCell::new(None) };
}

/// Memory that Windows can put on screen.
struct Surface {
    window: HWND,
    dc: HDC,
    bitmap: Option<(HBITMAP, HGDIOBJ, *mut u32, i32, i32)>,
    shadows: Vec<Shadow>,
    scale: f64,
}

impl Surface {
    fn new(window: HWND, scale: f64) -> Surface {
        Surface { window, dc: unsafe { CreateCompatibleDC(None) }, bitmap: None, shadows: Vec::new(), scale }
    }

    fn free(&mut self) {
        if let Some((bitmap, before, ..)) = self.bitmap.take() {
            unsafe {
                SelectObject(self.dc, before);
                let _ = DeleteObject(bitmap.into());
            }
        }
        self.shadows = Vec::new();
    }

    /// Paints into memory that is at least this large.
    fn paint(&mut self, width: i32, height: i32, paint: impl FnOnce(&mut Canvas)) -> bool {
        if self.bitmap.is_none_or(|(.., w, h)| w != width || h < height || h > height + 512) {
            let shadows = std::mem::take(&mut self.shadows);
            self.free();
            self.shadows = shadows;
            let height = (height + 127) & !127; // so growing doesn't need new memory every time
            let info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: width, biHeight: -height, biPlanes: 1,
                                              biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() },
                ..Default::default()
            };
            let mut bits = std::ptr::null_mut();
            unsafe {
                let Ok(bitmap) = CreateDIBSection(Some(self.dc), &info, DIB_RGB_COLORS, &mut bits, None, 0) else { return false };
                self.bitmap = Some((bitmap, SelectObject(self.dc, bitmap.into()), bits.cast(), width, height));
            }
        }
        let Some((_, _, bits, w, h)) = self.bitmap else { return false };
        let _ = unsafe { GdiFlush() };
        let pixels = unsafe { std::slice::from_raw_parts_mut(bits, (w * h) as usize) };
        let used = &mut pixels[..(width * height) as usize];
        used.fill(0);
        paint(&mut Canvas::new(used, width, height, self.scale, &mut self.shadows));
        true
    }
}

impl Drop for Surface {
    fn drop(&mut self) {
        self.free();
        let _ = unsafe { DeleteDC(self.dc) };
    }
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

fn dark_frame(window: HWND) {
    let light = crate::win::registry_number(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize", "AppsUseLightTheme").unwrap_or(1);
    let dark = BOOL::from(light == 0);
    let _ = unsafe { DwmSetWindowAttribute(window, DWMWA_USE_IMMERSIVE_DARK_MODE, (&raw const dark).cast(), 4) };
}

fn scale_of(window: HWND) -> f64 {
    if window == hwnd(popup_handle()) {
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
        let icon = LoadIconW(Some(this.into()), PCWSTR(1 as *const u16)).unwrap_or_default();
        let class = WNDCLASSW { lpfnWndProc: Some(hear), hInstance: this.into(), hIcon: icon, lpszClassName: w!("Sagestone"), ..Default::default() };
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
        tray(NIM_ADD, false);
        start();
        let mut message = MSG::default();
        loop {
            while PeekMessageW(&mut message, None, 0, 0, PM_REMOVE).as_bool() {
                if message.message == WM_QUIT {
                    tray(NIM_DELETE, false);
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
    if DEPTH.get() {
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
            Task::Press { popup, id, focus } => {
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
            Task::Claude { state, problem } => in_settings(|s, now| s.claude(now, &state, &problem)),
            Task::KeysProblem(problem) => in_settings(|s, now| s.keys_problem(now, &problem)),
            Task::InstallFailed(problem) => in_settings(|s, now| s.install_failed(now, &problem)),
            Task::Versions(all) => in_settings(|s, now| s.versions(now, all)),
            Task::Moving(words, bad) => in_settings(|s, now| s.moving(now, &words, bad)),
            Task::Checked(reached) => in_settings(|s, now| s.checked(now, reached)),
            Task::OpenSettings => open_settings(),
            Task::Tray { paused } => tray(NIM_ADD, paused),
            other => run(other),
        }
    }
}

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
    let before = beyond();
    with(|ui| {
        let now = ui.now();
        ui.popup.say(now, say);
        ui.wake = Next::Frame;
        if let (Say::Status(status), Some((settings, _))) = (say, &mut ui.settings) {
            settings.status(now, status);
            ui.settings_wake = Next::Frame;
        }
    });
    let after = beyond();
    if before != after && with(|ui| ui.shown).unwrap_or(false) {
        // Another theme: its frame may need more room, but the popup stays in its place.
        let mut r = RECT::default();
        unsafe {
            let _ = GetWindowRect(hwnd(popup_handle()), &mut r);
            let (x, y) = (r.left + before.0 - after.0, r.top + before.1 - after.1);
            let _ = SetWindowPos(hwnd(popup_handle()), None, x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
        }
    }
}

/// Deals with everything noted down since, moves the windows on, and says how long nothing will happen.
fn step() -> Next {
    if DEPTH.replace(true) {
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
    DEPTH.set(false);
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
                let _ = BitBlt(dc, 0, 0, r.right, r.bottom, Some(on.dc), 0, 0, SRCCOPY);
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

// ---- the popup's window ----

/// How much further left and up the window starts because of the theme's frame, in real pixels. Places that are
/// remembered leave this out, so the popup stays where it is when you pick another theme.
fn beyond() -> (i32, i32) {
    with(|ui| {
        let (room, s) = (ui.popup.frame_room(), ui.popup_on.scale);
        ((room.side * s).round() as i32, (room.top * s).round() as i32)
    }).unwrap_or_default()
}

/// Shows the popup at a place, on top, while the game keeps the keyboard.
pub fn show_popup(x: i32, y: i32) {
    let window = hwnd(popup_handle());
    unsafe {
        let _ = SetWindowPos(window, Some(HWND_TOPMOST), x, y, 0, 0, SWP_NOSIZE | SWP_NOACTIVATE);
        with(|ui| ui.set_popup_scale(crate::win::scale_at(x + 200, y + 40)));
        let (dx, dy) = beyond();
        let (x, y) = (x - dx, y - dy);
        with(|ui| {
            ui.shown = true;
            ui.wake = Next::Frame;
            let now = ui.now();
            ui.paint_popup(now); // still see-through, so nothing old flashes up
        });
        crate::win::show_quietly(popup_handle(), x, y);
    }
}

pub fn hide_popup() {
    crate::win::hide(popup_handle());
    with(|ui| {
        ui.shown = false;
        ui.popup_on.free();
        ui.popup.rest();
    });
}

impl Ui {
    fn set_popup_scale(&mut self, scale: f64) {
        if scale != self.popup_on.scale {
            POPUP_SCALE.set(scale);
            self.popup_on.scale = scale;
            self.popup_on.free();
            let now = self.now();
            self.popup.rescale(scale, now);
            self.wake = Next::Frame;
        }
    }
}

// ---- the settings window ----

fn open_settings() {
    if let Some(window) = with(|ui| ui.settings.as_ref().map(|(_, on)| on.window)).flatten() {
        unsafe {
            if IsIconic(window).as_bool() {
                let _ = ShowWindow(window, SW_RESTORE);
            }
            let _ = SetForegroundWindow(window);
        }
        return;
    }
    unsafe {
        let this = GetModuleHandleW(None).unwrap_or_default();
        let style = WS_OVERLAPPEDWINDOW & !WS_MAXIMIZEBOX;
        // Made where the mouse is, then measured at that screen's scale.
        let mut mouse = POINT::default();
        let _ = GetCursorPos(&mut mouse);
        let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(MonitorFromPoint(mouse, MONITOR_DEFAULTTOPRIMARY), &mut info);
        let area = info.rcWork;
        let Ok(window) = CreateWindowExW(WINDOW_EX_STYLE(0), w!("Sagestone"), w!("Sagestone"), style, area.left + 40, area.top + 40, 400, 400,
                                         None, None, Some(this.into()), None) else { return };
        let scale = scale_of(window);
        let mut r = RECT { left: 0, top: 0, right: (settings::SIZE.0 * scale) as i32, bottom: (settings::SIZE.1 * scale) as i32 };
        let _ = AdjustWindowRectExForDpi(&mut r, style, false, WINDOW_EX_STYLE(0), (scale * 96.0) as u32);
        let (wide, tall) = (r.right - r.left, (r.bottom - r.top).min(area.bottom - area.top));
        let (x, y) = (area.left + (area.right - area.left - wide) / 2, area.top + (area.bottom - area.top - tall) / 2);
        let _ = SetWindowPos(window, None, x, y, wide, tall, SWP_NOZORDER | SWP_NOACTIVATE);
        dark_frame(window);
        let Ok(fonts) = Fonts::new(scale) else { return };
        with(|ui| {
            ui.settings = Some((Settings::new(fonts, feel()), Surface::new(window, scale)));
            ui.settings_wake = Next::Frame;
        });
        READERS.with(|r| r.borrow_mut().push((window, Reader::new(window, false))));
        note(window, Heard::Resized);
        in_settings(|s, now| s.status(now, &crate::app::status()));
        crate::app::settings_opened();
        step(); // painted before it is seen
        let _ = ShowWindow(window, SW_SHOW);
        let _ = SetForegroundWindow(window);
    }
}

fn close_settings(window: HWND) {
    in_settings(|s, now| s.input(now, Input::Focus(false))); // choosing keys ends here, so the old ones work again
    grant_all();
    READERS.with(|r| r.borrow_mut().retain(|(w, _)| *w != window));
    let gone = with(|ui| ui.settings.take());
    drop(gone);
    let _ = unsafe { DestroyWindow(window) };
}

// ---- the tray ----

fn tray(what: NOTIFY_ICON_MESSAGE, paused: bool) {
    unsafe {
        let this = GetModuleHandleW(None).unwrap_or_default();
        let (w, h) = (GetSystemMetrics(SM_CXSMICON), GetSystemMetrics(SM_CYSMICON));
        let icon = LoadImageW(Some(this.into()), PCWSTR(1 as *const u16), IMAGE_ICON, w, h, LR_SHARED).map(|h| HICON(h.0)).unwrap_or_default();
        let mut data = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32, hWnd: hwnd(HUB.load(Ordering::SeqCst)), uID: 1,
            uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP, uCallbackMessage: TRAY, hIcon: icon, ..Default::default()
        };
        for (to, from) in data.szTip.iter_mut().zip(if paused { "Sagestone (paused)" } else { "Sagestone" }.encode_utf16()) {
            *to = from;
        }
        // Changed if it is there, added if it isn't: the taskbar can restart, or not be ready yet at sign-in.
        let there = what == NIM_ADD && Shell_NotifyIconW(NIM_MODIFY, &data).as_bool();
        if !there && Shell_NotifyIconW(what, &data).as_bool() && what == NIM_ADD {
            data.Anonymous.uVersion = NOTIFYICON_VERSION_4;
            let _ = Shell_NotifyIconW(NIM_SETVERSION, &data);
        }
    }
}

fn tray_menu(x: i32, y: i32) {
    unsafe {
        let Ok(menu) = CreatePopupMenu() else { return };
        for (id, words) in [(1, w!("Show the popup")), (2, w!("Settings")), (3, w!("Quit"))] {
            let _ = AppendMenuW(menu, MF_STRING, id, words);
        }
        let hub = hwnd(HUB.load(Ordering::SeqCst));
        let _ = SetForegroundWindow(hub); // or the menu wouldn't close when you click elsewhere
        SetTimer(Some(hub), TICK, 15, None); // questions and answers don't wait for the menu
        let picked = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON, x, y, None, hub, None);
        let _ = KillTimer(Some(hub), TICK);
        let _ = PostMessageW(Some(hub), WM_NULL, WPARAM(0), LPARAM(0));
        let _ = DestroyMenu(menu);
        match picked.0 {
            1 => post(Task::Summon),
            2 => post(Task::OpenSettings),
            3 => post(Task::Quit),
            _ => {}
        }
    }
}

// ---- hearing from Windows ----

fn note(window: HWND, what: Heard) {
    HEARD.with(|h| h.borrow_mut().push((window, what)));
}

fn held() -> Held {
    let down = |key: VIRTUAL_KEY| unsafe { GetKeyState(key.0 as i32) } < 0;
    Held { ctrl: down(VK_CONTROL), shift: down(VK_SHIFT), alt: down(VK_MENU) }
}

fn key_of(key: u16, held: Held) -> Option<Key> {
    Some(match VIRTUAL_KEY(key) {
        VK_LEFT => Key::Left, VK_RIGHT => Key::Right, VK_UP => Key::Up, VK_DOWN => Key::Down, VK_HOME => Key::Home, VK_END => Key::End,
        VK_PRIOR => Key::PageUp, VK_NEXT => Key::PageDown, VK_BACK => Key::Back, VK_DELETE => Key::Delete, VK_RETURN => Key::Enter,
        VK_SPACE => Key::Space, VK_TAB => Key::Tab, VK_ESCAPE => Key::Escape,
        VK_INSERT if held.shift => Key::Letter('V'),
        VK_INSERT if held.ctrl => Key::Letter('C'),
        VIRTUAL_KEY(0x41..=0x5A) if held.ctrl && !held.alt => Key::Letter(key as u8 as char),
        _ => return None,
    })
}

fn words(l: LPARAM) -> (i32, i32) {
    ((l.0 & 0xFFFF) as i16 as i32, (l.0 >> 16 & 0xFFFF) as i16 as i32)
}

unsafe extern "system" fn hear(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let hub = window == hwnd(HUB.load(Ordering::SeqCst));
    let popup = window == hwnd(popup_handle());
    let scale = || scale_of(window);
    let at = |l: LPARAM| { let (x, y) = words(l); (x as f64 / scale(), y as f64 / scale()) };
    match message {
        WM_ENDSESSION if w.0 != 0 => {
            tray(NIM_DELETE, false);
            std::process::exit(0); // signing out, or an update that needs this file
        }
        _ if hub => match message {
            TRAY => {
                let (x, y) = words(LPARAM(w.0 as isize));
                match (l.0 & 0xFFFF) as u32 {
                    NIN_SELECT | CHOSEN_BY_KEY => post(Task::OpenSettings),
                    WM_CONTEXTMENU => tray_menu(x, y),
                    _ => {}
                }
                return LRESULT(0);
            }
            WM_TIMER => { pump(); }
            _ if message == TASKBAR.get() && message != 0 => { crate::app::tray_again(); }
            _ => {}
        },
        WM_GETOBJECT => {
            let answer = READERS.with(|r| r.try_borrow_mut().ok().and_then(|mut r| r.iter_mut().find(|(at, _)| *at == window).and_then(|(_, r)| r.asked(w, l))));
            if let Some(answer) = answer {
                return answer();
            }
        }
        WM_MOUSEMOVE => {
            let mut track = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: window, dwHoverTime: 0 };
            let _ = TrackMouseEvent(&mut track);
            let (x, y) = at(l);
            note(window, Heard::Input(Input::Move { x, y }));
        }
        WM_MOUSELEAVE => note(window, Heard::Input(Input::Leave)),
        WM_LBUTTONDOWN => {
            let (px, py) = words(l);
            let (last, lx, ly, times) = CLICKS.get();
            let now = GetMessageTime() as u32;
            let near = (px - lx).abs() <= GetSystemMetrics(SM_CXDOUBLECLK) && (py - ly).abs() <= GetSystemMetrics(SM_CYDOUBLECLK);
            let times = if times > 0 && near && now.wrapping_sub(last) <= GetDoubleClickTime() { times + 1 } else { 1 };
            CLICKS.set((now, px, py, times));
            SetCapture(window);
            let (x, y) = at(l);
            note(window, Heard::Input(Input::Down { x, y, times, shift: w.0 & 4 != 0 }));
        }
        WM_LBUTTONUP => {
            let (x, y) = at(l);
            note(window, Heard::Input(Input::Up { x, y }));
            let _ = ReleaseCapture();
        }
        WM_CAPTURECHANGED => note(window, Heard::Input(Input::Cancel)),
        WM_MOUSEWHEEL => {
            let mut lines = 3u32;
            let _ = SystemParametersInfoW(SPI_GETWHEELSCROLLLINES, 0, Some((&raw mut lines).cast()), Default::default());
            let turned = (w.0 >> 16) as i16 as f64 / WHEEL_DELTA as f64;
            note(window, Heard::Input(Input::Wheel { notches: turned * if lines == u32::MAX { 3.0 } else { lines as f64 / 3.0 } }));
            return LRESULT(0);
        }
        WM_MOUSEACTIVATE if popup => return LRESULT(MA_NOACTIVATE as isize), // it takes the keyboard by itself, when you mean to use it
        WM_SETCURSOR if (l.0 & 0xFFFF) as u32 == HTCLIENT => {
            SetCursor(Some(CURSOR.get()));
            return LRESULT(1);
        }
        WM_KEYDOWN | WM_SYSKEYDOWN if w.0 as u16 != VK_PROCESSKEY.0 => {
            let held = held();
            if with(|ui| ui.settings.as_ref().is_some_and(|(s, on)| on.window == window && s.capturing())).unwrap_or(false) {
                note(window, Heard::Input(Input::Raw(w.0 as u32, held)));
                SWALLOW.set(true);
                return LRESULT(0);
            }
            SWALLOW.set(false);
            if message == WM_KEYDOWN || w.0 as u16 == VK_BACK.0 {
                if let Some(key) = key_of(w.0 as u16, held) {
                    note(window, Heard::Input(Input::Key(key, held)));
                }
            }
        }
        WM_SYSCHAR if SWALLOW.take() => return LRESULT(0), // or Alt+Space would open the window's menu
        WM_CHAR => {
            let unit = w.0 as u16;
            if (0xD800..0xDC00).contains(&unit) {
                HALF.set(unit);
            } else {
                let units = if (0xDC00..0xE000).contains(&unit) { vec![HALF.take(), unit] } else { vec![unit] };
                let words: String = String::from_utf16_lossy(&units).chars().filter(|c| !c.is_control()).collect();
                if !words.is_empty() {
                    note(window, Heard::Input(Input::Typed(words)));
                }
            }
            return LRESULT(0);
        }
        WM_IME_STARTCOMPOSITION | WM_IME_COMPOSITION => place_typing_help(window),
        WM_SETFOCUS | WM_KILLFOCUS => {
            let on = message == WM_SETFOCUS;
            note(window, Heard::Input(Input::Focus(on)));
            let change = READERS.with(|r| r.try_borrow_mut().ok().and_then(|mut r| r.iter_mut().find(|(at, _)| *at == window)?.1.focused(on)));
            if let Some(change) = change {
                change.raise();
            }
        }
        WM_SIZE if !popup => note(window, Heard::Resized),
        WM_GETMINMAXINFO if !popup => {
            let s = scale();
            let mut r = RECT { left: 0, top: 0, right: (settings::LEAST.0 * s) as i32, bottom: (settings::LEAST.1 * s) as i32 };
            let _ = AdjustWindowRectExForDpi(&mut r, WS_OVERLAPPEDWINDOW & !WS_MAXIMIZEBOX, false, WINDOW_EX_STYLE(0), (s * 96.0) as u32);
            (*(l.0 as *mut MINMAXINFO)).ptMinTrackSize = POINT { x: r.right - r.left, y: r.bottom - r.top };
            return LRESULT(0);
        }
        WM_DPICHANGED => {
            note(window, Heard::Scale((w.0 & 0xFFFF) as f64 / 96.0));
            if !popup {
                let r = *(l.0 as *const RECT);
                let _ = SetWindowPos(window, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
            }
            return LRESULT(0);
        }
        WM_SETTINGCHANGE | WM_THEMECHANGED => {
            if !popup {
                dark_frame(window);
            }
            let feel = feel();
            with(|ui| {
                ui.popup.feel(feel);
                if let Some((s, _)) = &mut ui.settings {
                    s.feel(feel);
                }
            });
        }
        WM_ERASEBKGND => return LRESULT(1),
        WM_PAINT if !popup => {
            let mut about = PAINTSTRUCT::default();
            let dc = BeginPaint(window, &mut about);
            with(|ui| if let Some((dc_of, (.., wide, tall))) = ui.settings.as_ref().and_then(|(_, on)| Some((on.dc, on.bitmap?))) {
                let _ = BitBlt(dc, 0, 0, wide, tall, Some(dc_of), 0, 0, SRCCOPY);
            });
            let _ = EndPaint(window, &about);
            return LRESULT(0);
        }
        // Windows runs its own loop while a window is dragged or a menu is open.
        WM_ENTERSIZEMOVE | WM_ENTERMENULOOP => { SetTimer(Some(window), TICK, 15, None); }
        WM_EXITSIZEMOVE | WM_EXITMENULOOP => { let _ = KillTimer(Some(window), TICK); }
        WM_TIMER => { pump(); }
        WM_CLOSE => {
            note(window, Heard::Close);
            return LRESULT(0);
        }
        _ => {}
    }
    if message == WM_SIZE && !popup && !hub {
        step(); // keeps up while the edge is dragged
    }
    DefWindowProcW(window, message, w, l)
}

/// Puts the small window of a typing helper, as for Chinese or Japanese, where the caret is.
fn place_typing_help(window: HWND) {
    let Some(Some((caret, scale))) = with(|ui| ui.popup.caret().map(|c| {
        let room = ui.popup.frame_room();
        (Rect { x: c.x + room.side, y: c.y + room.top, ..c }, ui.popup_on.scale)
    })) else { return };
    unsafe {
        let context = ImmGetContext(window);
        if context.is_invalid() {
            return;
        }
        let at = POINT { x: (caret.x * scale) as i32, y: (caret.y * scale) as i32 };
        let form = COMPOSITIONFORM { dwStyle: CFS_POINT, ptCurrentPos: at, ..Default::default() };
        let _ = ImmSetCompositionWindow(context, &form);
        let mut font = LOGFONTW { lfHeight: -(14.0 * scale) as i32, ..Default::default() };
        for (to, from) in font.lfFaceName.iter_mut().zip("Segoe UI".encode_utf16()) {
            *to = from;
        }
        let _ = ImmSetCompositionFontW(context, &font);
        let _ = ImmReleaseContext(window, context);
    }
}

/// Deals with one thing that was noted down.
fn hear_out(window: HWND, what: Heard) {
    let popup = window == hwnd(popup_handle());
    match what {
        Heard::Close if popup => { with(|ui| { let now = ui.now(); ui.popup.hide(now); ui.wake = Next::Frame }); }
        Heard::Close => close_settings(window),
        Heard::Scale(scale) => {
            if popup {
                return settle_scale();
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
            if popup && drag(&input) {
                return;
            }
            let input = if popup { inner(input) } else { input };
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

/// From a place in the popup's window to one in the popup itself, whose frame can need room before it.
fn inner(input: Input) -> Input {
    let room = with(|ui| ui.popup.frame_room()).unwrap_or_default();
    let at = |x: f64, y: f64| (x - room.side, y - room.top);
    match input {
        Input::Down { x, y, times, shift } => { let (x, y) = at(x, y); Input::Down { x, y, times, shift } }
        Input::Move { x, y } => { let (x, y) = at(x, y); Input::Move { x, y } }
        Input::Up { x, y } => { let (x, y) = at(x, y); Input::Up { x, y } }
        other => other,
    }
}

/// The popup takes the scale of the screen that shows its top left part. That doesn't depend on the popup's own size,
/// so it can't flip back and forth between two screens. While it is dragged it keeps the scale it had.
fn settle_scale() {
    let mut r = RECT::default();
    let _ = unsafe { GetWindowRect(hwnd(popup_handle()), &mut r) };
    let (dx, dy) = beyond();
    let scale = crate::win::scale_at(r.left + dx + 200, r.top + dy + 40);
    with(|ui| if ui.shown && ui.drag.is_none() { ui.set_popup_scale(scale) });
}

/// Moves the popup while its top edge is held. True if that is what the mouse is doing.
fn drag(input: &Input) -> bool {
    let Some(Some((from, start))) = with(|ui| ui.drag) else { return false };
    let follow = || unsafe {
        let mut mouse = POINT::default();
        let _ = GetCursorPos(&mut mouse);
        let (x, y) = (start.x + mouse.x - from.x, start.y + mouse.y - from.y);
        let _ = SetWindowPos(hwnd(popup_handle()), None, x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
        (x, y)
    };
    match input {
        Input::Move { .. } => {
            follow();
            true
        }
        Input::Up { .. } | Input::Cancel => {
            let (x, y) = follow();
            with(|ui| ui.drag = None);
            let (dx, dy) = beyond(); // at the scale the popup had while it moved
            settle_scale();
            if (x, y) != (start.x, start.y) {
                crate::app::moved(x + dx, y + dy);
            }
            false
        }
        _ => false,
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
            let _ = GetWindowRect(hwnd(popup_handle()), &mut r);
            with(|ui| {
                let (s, room) = (ui.popup_on.scale, ui.popup.frame_room());
                let mouse = POINT { x: r.left + ((x + room.side) * s).round() as i32, y: r.top + ((y + room.top) * s).round() as i32 };
                ui.drag = Some((mouse, POINT { x: r.left, y: r.top }));
            });
        },
        Do::Copy(words) => copy(&words),
        Do::Paste => {
            if let (Some(words), true) = (clipboard(), popup) {
                with(|ui| { let now = ui.now(); ui.popup.input(now, Input::Pasted(words)); ui.wake = Next::Frame });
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

fn open_clipboard() -> bool {
    let hub = hwnd(HUB.load(Ordering::SeqCst));
    (0..20).any(|_| unsafe { OpenClipboard(Some(hub)) }.is_ok() || { std::thread::sleep(Duration::from_millis(10)); false })
}

fn copy(words: &str) {
    let units: Vec<u16> = words.replace('\n', "\r\n").encode_utf16().chain([0]).collect();
    if !open_clipboard() {
        return;
    }
    unsafe {
        let _ = EmptyClipboard();
        if let Ok(memory) = GlobalAlloc(GMEM_MOVEABLE, units.len() * 2) {
            let to = GlobalLock(memory) as *mut u16;
            if !to.is_null() {
                std::ptr::copy_nonoverlapping(units.as_ptr(), to, units.len());
                let _ = GlobalUnlock(memory);
                let _ = SetClipboardData(13, Some(HANDLE(memory.0)));
            }
        }
        let _ = CloseClipboard();
    }
}

fn clipboard() -> Option<String> {
    if !open_clipboard() {
        return None;
    }
    unsafe {
        let words = GetClipboardData(13).ok().and_then(|data| {
            let memory = HGLOBAL(data.0);
            let from = GlobalLock(memory) as *const u16;
            if from.is_null() {
                return None;
            }
            let units = std::slice::from_raw_parts(from, GlobalSize(memory) / 2);
            let end = units.iter().position(|u| *u == 0).unwrap_or(units.len()).min(20000);
            let words = String::from_utf16_lossy(&units[..end]);
            let _ = GlobalUnlock(memory);
            Some(words)
        });
        let _ = CloseClipboard();
        words
    }
}
