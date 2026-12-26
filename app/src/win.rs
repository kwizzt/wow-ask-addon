//! Windows calls: noticing a copied question, the shortcut, and showing the popup without taking the keyboard.
//! Nothing here touches the game itself.

pub type Handle = isize;

pub enum Signal {
    /// Text on the clipboard that starts with the addon's marker.
    Copied(String),
    Shortcut,
    /// Whether Windows gave us the shortcut's keys.
    ShortcutSet(bool),
    /// The app was started again.
    Open,
    /// The app is being uninstalled.
    Quit,
}

/// Where a window's contents are on screen, in real pixels, and its display scale.
#[derive(Clone, Copy, Debug)]
pub struct Area {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub scale: f64,
}

#[cfg(windows)]
mod imp {
    use super::{Area, Handle, Signal};
    use std::ptr::{null, null_mut};
    use std::sync::atomic::{AtomicIsize, Ordering};
    use windows_sys::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS, HWND, LPARAM, POINT, RECT};
    use windows_sys::Win32::Graphics::Gdi::{ClientToScreen, MonitorFromPoint, MONITOR_DEFAULTTONEAREST, MONITOR_DEFAULTTONULL};
    use windows_sys::Win32::System::DataExchange::{
        AddClipboardFormatListener, CloseClipboard, GetClipboardData, IsClipboardFormatAvailable, OpenClipboard,
        RegisterClipboardFormatW,
    };
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};
    use windows_sys::Win32::System::Registry::*;
    use windows_sys::Win32::System::Threading::CreateMutexW;
    use windows_sys::Win32::UI::HiDpi::{GetDpiForMonitor, GetDpiForWindow, MDT_EFFECTIVE_DPI};
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{RegisterHotKey, UnregisterHotKey, MOD_NOREPEAT};
    use windows_sys::Win32::UI::WindowsAndMessaging::*;

    const TEXT: u32 = 13; // CF_UNICODETEXT
    const MARK: &str = "[[WOWASK:v1:";
    const MESSAGES: &str = "Ask Claude messages"; // the hidden window that hears from Windows
    const OPEN: u32 = WM_APP + 1;
    const NEW_KEYS: u32 = WM_APP + 2;
    const QUIT: u32 = WM_APP + 3;
    const READ: usize = 1; // a timer: time to look at the clipboard
    static LISTENER: AtomicIsize = AtomicIsize::new(0);

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain([0]).collect()
    }

    fn title(window: HWND) -> String {
        let mut name = [0u16; 128];
        let n = unsafe { GetWindowTextW(window, name.as_mut_ptr(), name.len() as i32) };
        String::from_utf16_lossy(&name[..n.max(0) as usize])
    }

    /// False if the app is already running.
    pub fn only_one() -> bool {
        unsafe {
            CreateMutexW(null(), 0, wide("AskClaudeOverlay").as_ptr());
            GetLastError() != ERROR_ALREADY_EXISTS
        }
    }

    /// Tells the copy that is already running to open its settings, or to quit.
    pub fn tell_running(quit: bool) {
        unsafe {
            let window = FindWindowExW(HWND_MESSAGE, null_mut(), null(), wide(MESSAGES).as_ptr());
            if !window.is_null() {
                AllowSetForegroundWindow(ASFW_ANY); // so its window may come to the front
                PostMessageW(window, if quit { QUIT } else { OPEN }, 0, 0);
            }
        }
    }

    /// The Python version answers the same questions, so only one of the two may run.
    pub fn old_app_running() -> bool {
        unsafe extern "system" fn look(window: HWND, found: LPARAM) -> i32 {
            let name = title(window);
            if IsWindowVisible(window) != 0 && name.strip_prefix("Ask Claude 0.").is_some() {
                *(found as *mut bool) = true;
                return 0;
            }
            1
        }
        let mut found = false;
        unsafe { EnumWindows(Some(look), &mut found as *mut bool as LPARAM) };
        found
    }

    pub fn retry(text: &str) -> bool {
        let kind = MB_RETRYCANCEL | MB_ICONINFORMATION | MB_SETFOREGROUND;
        unsafe { MessageBoxW(null_mut(), wide(text).as_ptr(), wide("Sagestone").as_ptr(), kind) == IDRETRY }
    }

    /// Reads the clipboard only as far as the marker, and the rest only if the marker is there.
    fn marked_text(window: HWND, private: &[u32]) -> Option<String> {
        unsafe {
            if IsClipboardFormatAvailable(TEXT) == 0 || private.iter().any(|f| IsClipboardFormatAvailable(*f) != 0) {
                return None;
            }
            let mut tries = 0;
            while OpenClipboard(window) == 0 {
                tries += 1;
                if tries > 25 {
                    return None;
                }
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            let mut text = None;
            let data = GetClipboardData(TEXT);
            if !data.is_null() {
                let start = GlobalLock(data) as *const u16;
                if !start.is_null() {
                    let all = std::slice::from_raw_parts(start, GlobalSize(data) / 2);
                    let mark: Vec<u16> = MARK.encode_utf16().collect();
                    if all.starts_with(&mark) {
                        let end = all.iter().position(|c| *c == 0).unwrap_or(all.len());
                        text = Some(String::from_utf16_lossy(&all[..end]));
                    }
                    GlobalUnlock(data);
                }
            }
            CloseClipboard();
            text
        }
    }

    /// Windows tells this thread about new clipboard contents and the shortcut, so nothing keeps checking.
    pub fn watch(keys: (u32, u32), tell: impl Fn(Signal) + Send + 'static) {
        std::thread::spawn(move || unsafe {
            let window = CreateWindowExW(
                0, wide("STATIC").as_ptr(), wide(MESSAGES).as_ptr(), 0, 0, 0, 0, 0,
                HWND_MESSAGE, null_mut(), GetModuleHandleW(null()), null(),
            );
            // Password managers set these to ask other programs not to look.
            let private = ["ExcludeClipboardContentFromMonitorProcessing", "Clipboard Viewer Ignore"]
                .map(|n| RegisterClipboardFormatW(wide(n).as_ptr()));
            AddClipboardFormatListener(window);
            LISTENER.store(window as isize, Ordering::SeqCst);
            tell(Signal::ShortcutSet(RegisterHotKey(window, 1, keys.0 | MOD_NOREPEAT, keys.1) != 0));
            let mut message: MSG = std::mem::zeroed();
            while GetMessageW(&mut message, null_mut(), 0, 0) > 0 {
                match message.message {
                    WM_HOTKEY => tell(Signal::Shortcut),
                    OPEN => tell(Signal::Open),
                    QUIT => tell(Signal::Quit),
                    NEW_KEYS => {
                        UnregisterHotKey(window, 1);
                        if message.lParam != 0 {
                            let (held, key) = (message.wParam as u32, message.lParam as u32);
                            tell(Signal::ShortcutSet(RegisterHotKey(window, 1, held | MOD_NOREPEAT, key) != 0));
                        }
                    }
                    // The program that copied may not be done with the clipboard yet, and it would fail if it found it in use.
                    WM_CLIPBOARDUPDATE => {
                        SetTimer(window, READ, 40, None);
                    }
                    WM_TIMER if message.wParam == READ => {
                        KillTimer(window, READ);
                        if let Some(text) = marked_text(window, &private) {
                            tell(Signal::Copied(text));
                        }
                    }
                    _ => {
                        DispatchMessageW(&message);
                    }
                }
            }
        });
    }

    /// Changes the shortcut, or turns it off with (0, 0).
    pub fn set_keys(keys: (u32, u32)) {
        unsafe { PostMessageW(LISTENER.load(Ordering::SeqCst) as HWND, NEW_KEYS, keys.0 as usize, keys.1 as isize) };
    }

    /// A text value from the registry.
    pub fn registry(machine: bool, key: &str, name: &str) -> Option<String> {
        let root = if machine { HKEY_LOCAL_MACHINE } else { HKEY_CURRENT_USER };
        let mut text = [0u16; 1024];
        let mut size = std::mem::size_of_val(&text) as u32;
        let failed = unsafe {
            RegGetValueW(root, wide(key).as_ptr(), wide(name).as_ptr(), RRF_RT_REG_SZ, null_mut(), text.as_mut_ptr().cast(), &mut size)
        };
        (failed == 0).then(|| String::from_utf16_lossy(&text[..(size as usize / 2).saturating_sub(1)]))
    }

    /// A number from your part of the registry.
    pub fn registry_number(key: &str, name: &str) -> Option<u32> {
        let (mut number, mut size) = (0u32, 4u32);
        let failed = unsafe {
            RegGetValueW(HKEY_CURRENT_USER, wide(key).as_ptr(), wide(name).as_ptr(), RRF_RT_REG_DWORD, null_mut(), (&raw mut number).cast(), &mut size)
        };
        (failed == 0).then_some(number)
    }

    const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

    pub fn starts_with_windows() -> bool {
        registry(false, RUN, "Ask Claude").is_some() // the name it had first, so it stays one entry
    }

    /// The command to run at sign-in, or None to stop.
    pub fn start_with_windows(command: Option<&str>) {
        let (key, name) = (wide(RUN), wide("Ask Claude"));
        unsafe {
            match command {
                Some(command) => {
                    let text = wide(command);
                    RegSetKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr(), REG_SZ, text.as_ptr().cast(), text.len() as u32 * 2);
                }
                None => {
                    RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr());
                }
            }
        }
    }

    pub fn pick_folder(title: &str) -> Option<std::path::PathBuf> {
        rfd::FileDialog::new().set_title(title).pick_folder()
    }

    pub fn front() -> Handle {
        unsafe { GetForegroundWindow() as Handle }
    }

    pub fn game_in_front() -> Option<Handle> {
        let window = unsafe { GetForegroundWindow() };
        (!window.is_null() && title(window) == "World of Warcraft").then_some(window as Handle)
    }

    /// The whole main screen, for when there is no game window to go by.
    pub fn main_screen() -> Area {
        unsafe {
            let (width, height) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
            let a = Area { x: 0, y: 0, width, height, scale: 1.0 };
            Area { scale: scale_at(a.x, a.y), ..a }
        }
    }

    /// The display scale of the screen at a place, or of the nearest one.
    pub fn scale_at(x: i32, y: i32) -> f64 {
        let (mut across, mut down) = (96, 96);
        unsafe { GetDpiForMonitor(MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST), MDT_EFFECTIVE_DPI, &mut across, &mut down) };
        across.max(48) as f64 / 96.0
    }

    /// Whether a remembered place still shows most of the popup, for when a monitor was unplugged.
    pub fn on_screen(x: i32, y: i32) -> bool {
        let there = |x: i32, y: i32| unsafe { !MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONULL).is_null() };
        there(x + 200, y + 40) && there(x + 200, y + 100)
    }

    pub fn area(window: Handle) -> Option<Area> {
        unsafe {
            let window = window as HWND;
            let (mut r, mut at): (RECT, POINT) = (std::mem::zeroed(), std::mem::zeroed());
            if IsWindow(window) == 0 || GetClientRect(window, &mut r) == 0 || ClientToScreen(window, &mut at) == 0 || r.right == 0 {
                return None;
            }
            Some(Area { x: at.x, y: at.y, width: r.right, height: r.bottom, scale: GetDpiForWindow(window) as f64 / 96.0 })
        }
    }

    /// Shows the popup on top while the game keeps the keyboard.
    pub fn show_quietly(window: Handle, x: i32, y: i32) {
        unsafe {
            let window = window as HWND;
            let style = GetWindowLongPtrW(window, GWL_EXSTYLE) | (WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW) as isize;
            SetWindowLongPtrW(window, GWL_EXSTYLE, style);
            SetWindowPos(window, HWND_TOPMOST, x, y, 0, 0, SWP_NOSIZE | SWP_NOACTIVATE);
            ShowWindow(window, SW_SHOWNOACTIVATE);
        }
    }

    /// Lets you type in the popup.
    pub fn take_keyboard(window: Handle) {
        unsafe {
            let window = window as HWND;
            let style = GetWindowLongPtrW(window, GWL_EXSTYLE) & !(WS_EX_NOACTIVATE as isize);
            SetWindowLongPtrW(window, GWL_EXSTYLE, style);
            SetForegroundWindow(window);
        }
    }

    pub fn give_keyboard(window: Handle) {
        if window != 0 {
            unsafe { SetForegroundWindow(window as HWND) };
        }
    }

    pub fn hide(window: Handle) {
        unsafe { ShowWindow(window as HWND, SW_HIDE) };
    }
}

#[cfg(not(windows))]
#[allow(dead_code)]
mod imp {
    //! Lets the rest be compiled and tested on other systems.
    use super::{Area, Handle, Signal};
    pub fn only_one() -> bool { true }
    pub fn old_app_running() -> bool { false }
    pub fn tell_running(_: bool) {}
    pub fn retry(_: &str) -> bool { false }
    pub fn set_keys(_: (u32, u32)) {}
    pub fn registry(_: bool, _: &str, _: &str) -> Option<String> { None }
    pub fn starts_with_windows() -> bool { false }
    pub fn start_with_windows(_: Option<&str>) {}
    pub fn pick_folder(_: &str) -> Option<std::path::PathBuf> { None }
    pub fn watch(_: (u32, u32), _: impl Fn(Signal) + Send + 'static) {}
    pub fn front() -> Handle { 0 }
    pub fn game_in_front() -> Option<Handle> { None }
    pub fn area(_: Handle) -> Option<Area> { None }
    pub fn show_quietly(_: Handle, _: i32, _: i32) {}
    pub fn take_keyboard(_: Handle) {}
    pub fn give_keyboard(_: Handle) {}
    pub fn hide(_: Handle) {}
}

pub use imp::*;
