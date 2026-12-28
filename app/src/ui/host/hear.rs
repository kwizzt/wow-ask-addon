//! Hears from Windows. What matters is noted down in the app's own terms, for `step` to deal with.
use super::super::draw::Rect;
use super::super::settings::LEAST;
use super::super::view::{Held, Input, Key};
use super::{feel, hub, popup_window, post, pump, scale_of, settings, step, tray, with, Heard, Task, CURSOR, HEARD, READERS, TASKBAR, TICK, TRAY};
use std::cell::Cell;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::Input::Ime::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::{NIM_DELETE, NIN_SELECT};
use windows::Win32::UI::WindowsAndMessaging::*;

const CHOSEN_BY_KEY: u32 = NIN_SELECT | 1;

thread_local! {
    static HALF: Cell<u16> = const { Cell::new(0) }; // the first half of a rarer letter
    static CLICKS: Cell<(u32, i32, i32, u32)> = const { Cell::new((0, 0, 0, 0)) };
    static SWALLOW: Cell<bool> = const { Cell::new(false) }; // the letter of a key that was just chosen as the shortcut
}

/// Keeps it for `step`.
pub fn note(window: HWND, what: Heard) {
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

/// What Windows calls for each message to one of our windows.
pub unsafe extern "system" fn hear(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let to_hub = window == hub();
    let popup = window == popup_window();
    let scale = || scale_of(window);
    let at = |l: LPARAM| { let (x, y) = words(l); (x as f64 / scale(), y as f64 / scale()) };
    match message {
        WM_ENDSESSION if w.0 != 0 => {
            tray::icon(NIM_DELETE, false);
            std::process::exit(0); // signing out, or an update that needs this file
        }
        _ if to_hub => match message {
            TRAY => {
                let (x, y) = words(LPARAM(w.0 as isize));
                match (l.0 & 0xFFFF) as u32 {
                    NIN_SELECT | CHOSEN_BY_KEY => post(Task::OpenSettings),
                    WM_CONTEXTMENU => tray::menu(x, y),
                    _ => {}
                }
                return LRESULT(0);
            }
            WM_TIMER => { pump(); }
            _ if message == TASKBAR.get() && message != 0 => { crate::app::tray_again(); }
            _ => {}
        },
        WM_GETOBJECT => {
            let answer = READERS.with(|r| r.try_borrow_mut().ok()?.iter_mut().find(|(at, _)| *at == window)?.1.asked(w, l));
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
            let change = READERS.with(|r| r.try_borrow_mut().ok()?.iter_mut().find(|(at, _)| *at == window)?.1.focused(on));
            if let Some(change) = change {
                change.raise();
            }
        }
        WM_SIZE if !popup => note(window, Heard::Resized),
        WM_GETMINMAXINFO if !popup => {
            let (x, y) = settings::with_frame(LEAST, scale());
            (*(l.0 as *mut MINMAXINFO)).ptMinTrackSize = POINT { x, y };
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
                settings::dark_frame(window);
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
            with(|ui| ui.settings.iter().for_each(|(_, on)| on.put(dc)));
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
    if message == WM_SIZE && !popup && !to_hub {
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
