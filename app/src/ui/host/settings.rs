//! The settings window.
use super::super::reader::Reader;
use super::super::settings::{Settings, SIZE};
use super::super::text::Fonts;
use super::super::view::{Input, Next};
use super::{feel, grant_all, hear, in_settings, scale_of, step, with, Heard, Surface, READERS};
use windows::core::{w, BOOL};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::AdjustWindowRectExForDpi;
use windows::Win32::UI::WindowsAndMessaging::*;

const STYLE: WINDOW_STYLE = WINDOW_STYLE(WS_OVERLAPPEDWINDOW.0 & !WS_MAXIMIZEBOX.0);

/// How large the window is in real pixels with its frame, for a size of what is in it.
pub fn with_frame(size: (f64, f64), scale: f64) -> (i32, i32) {
    let mut r = RECT { left: 0, top: 0, right: (size.0 * scale) as i32, bottom: (size.1 * scale) as i32 };
    let _ = unsafe { AdjustWindowRectExForDpi(&mut r, STYLE, false, WINDOW_EX_STYLE(0), (scale * 96.0) as u32) };
    (r.right - r.left, r.bottom - r.top)
}

pub fn open() {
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
        // Made where the mouse is, then measured at that screen's scale.
        let mut mouse = POINT::default();
        let _ = GetCursorPos(&mut mouse);
        let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(MonitorFromPoint(mouse, MONITOR_DEFAULTTOPRIMARY), &mut info);
        let area = info.rcWork;
        let Ok(window) = CreateWindowExW(WINDOW_EX_STYLE(0), w!("Sagestone"), w!("Sagestone"), STYLE, area.left + 40, area.top + 40, 400, 400,
                                         None, None, Some(this.into()), None) else { return };
        let scale = scale_of(window);
        let (wide, tall) = with_frame(SIZE, scale);
        let tall = tall.min(area.bottom - area.top);
        let (x, y) = (area.left + (area.right - area.left - wide) / 2, area.top + (area.bottom - area.top - tall) / 2);
        let _ = SetWindowPos(window, None, x, y, wide, tall, SWP_NOZORDER | SWP_NOACTIVATE);
        dark_frame(window);
        let Ok(fonts) = Fonts::new(scale) else { return };
        with(|ui| {
            ui.settings = Some((Settings::new(fonts, feel()), Surface::new(window, scale)));
            ui.settings_wake = Next::Frame;
        });
        READERS.with(|r| r.borrow_mut().push((window, Reader::new(window, false))));
        hear::note(window, Heard::Resized);
        in_settings(|s, now| s.status(now, &crate::app::status()));
        crate::app::settings_opened();
        step(); // painted before it is seen
        let _ = ShowWindow(window, SW_SHOW);
        let _ = SetForegroundWindow(window);
    }
}

pub fn close(window: HWND) {
    in_settings(|s, now| s.input(now, Input::Focus(false))); // choosing keys ends here, so the old ones work again
    grant_all();
    READERS.with(|r| r.borrow_mut().retain(|(w, _)| *w != window));
    let gone = with(|ui| ui.settings.take());
    drop(gone);
    let _ = unsafe { DestroyWindow(window) };
}

pub fn dark_frame(window: HWND) {
    let light = crate::win::registry_number(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize", "AppsUseLightTheme").unwrap_or(1);
    let dark = BOOL::from(light == 0);
    let _ = unsafe { DwmSetWindowAttribute(window, DWMWA_USE_IMMERSIVE_DARK_MODE, (&raw const dark).cast(), 4) };
}
