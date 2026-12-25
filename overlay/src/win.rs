//! Windows calls: noticing a copied question, the shortcut, and showing the popup without taking the keyboard.
//! Nothing here touches the game itself.

pub type Handle = isize;

pub enum Signal {
    /// Text on the clipboard that starts with the addon's marker.
    Copied(String),
    Shortcut,
    ShortcutTaken,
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
    use windows_sys::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS, HWND, LPARAM, POINT, RECT};
    use windows_sys::Win32::Graphics::Gdi::ClientToScreen;
    use windows_sys::Win32::System::DataExchange::{
        AddClipboardFormatListener, CloseClipboard, GetClipboardData, IsClipboardFormatAvailable, OpenClipboard,
        RegisterClipboardFormatW,
    };
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};
    use windows_sys::Win32::System::Threading::CreateMutexW;
    use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{RegisterHotKey, MOD_NOREPEAT};
    use windows_sys::Win32::UI::WindowsAndMessaging::*;

    const TEXT: u32 = 13; // CF_UNICODETEXT
    const MARK: &str = "[[WOWASK:v1:";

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
        unsafe { MessageBoxW(null_mut(), wide(text).as_ptr(), wide("Ask Claude").as_ptr(), kind) == IDRETRY }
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
                0, wide("STATIC").as_ptr(), wide("Ask Claude messages").as_ptr(), 0, 0, 0, 0, 0,
                HWND_MESSAGE, null_mut(), GetModuleHandleW(null()), null(),
            );
            // Password managers set these to ask other programs not to look.
            let private = ["ExcludeClipboardContentFromMonitorProcessing", "Clipboard Viewer Ignore"]
                .map(|n| RegisterClipboardFormatW(wide(n).as_ptr()));
            AddClipboardFormatListener(window);
            if RegisterHotKey(window, 1, keys.0 | MOD_NOREPEAT, keys.1) == 0 {
                tell(Signal::ShortcutTaken);
            }
            let mut message: MSG = std::mem::zeroed();
            while GetMessageW(&mut message, null_mut(), 0, 0) > 0 {
                match message.message {
                    WM_HOTKEY => tell(Signal::Shortcut),
                    WM_CLIPBOARDUPDATE => {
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

    pub fn front() -> Handle {
        unsafe { GetForegroundWindow() as Handle }
    }

    pub fn game_in_front() -> Option<Handle> {
        let window = unsafe { GetForegroundWindow() };
        (!window.is_null() && title(window) == "World of Warcraft").then_some(window as Handle)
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
mod imp {
    //! Lets the rest be compiled and tested on other systems.
    use super::{Area, Handle, Signal};
    pub fn only_one() -> bool { true }
    pub fn old_app_running() -> bool { false }
    pub fn retry(_: &str) -> bool { false }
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
