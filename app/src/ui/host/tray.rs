//! The icon by the clock, and its menu.
use super::{hub, post, Task, ICON, TICK, TRAY};
use windows::core::w;
use windows::Win32::Foundation::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Adds or changes the icon with `NIM_ADD`, and takes it away with `NIM_DELETE`.
pub fn icon(what: NOTIFY_ICON_MESSAGE, paused: bool) {
    unsafe {
        let this = GetModuleHandleW(None).unwrap_or_default();
        let (w, h) = (GetSystemMetrics(SM_CXSMICON), GetSystemMetrics(SM_CYSMICON));
        let icon = LoadImageW(Some(this.into()), ICON, IMAGE_ICON, w, h, LR_SHARED).map(|h| HICON(h.0)).unwrap_or_default();
        let mut data = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32, hWnd: hub(), uID: 1,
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

pub fn menu(x: i32, y: i32) {
    unsafe {
        let Ok(menu) = CreatePopupMenu() else { return };
        for (id, words) in [(1, w!("Show the popup")), (2, w!("Settings")), (3, w!("Quit"))] {
            let _ = AppendMenuW(menu, MF_STRING, id, words);
        }
        let hub = hub();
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
