//! The popup's window: its place, its scale, and dragging it.
use super::super::view::{Input, Next};
use super::{popup_handle, popup_window, with, Ui, POPUP_SCALE};
use windows::Win32::Foundation::{POINT, RECT};
use windows::Win32::UI::WindowsAndMessaging::*;

/// How much further left and up the window starts because of the theme's frame, in real pixels. Places that are
/// remembered leave this out, so the popup stays where it is when you pick another theme.
pub fn beyond() -> (i32, i32) {
    with(|ui| {
        let (room, s) = (ui.popup.frame_room(), ui.popup_on.scale);
        ((room.side * s).round() as i32, (room.top * s).round() as i32)
    }).unwrap_or_default()
}

/// Shows the popup at a place, on top, while the game keeps the keyboard.
pub fn show(x: i32, y: i32) {
    let window = popup_window();
    unsafe {
        let _ = SetWindowPos(window, Some(HWND_TOPMOST), x, y, 0, 0, SWP_NOSIZE | SWP_NOACTIVATE);
        with(|ui| ui.set_popup_scale(crate::win::popup_scale(x, y)));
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

pub fn hide() {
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

/// From a place in the popup's window to one in the popup itself, whose frame can need room before it.
pub fn inner(input: Input) -> Input {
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
pub fn settle_scale() {
    let mut r = RECT::default();
    let _ = unsafe { GetWindowRect(popup_window(), &mut r) };
    let (dx, dy) = beyond();
    let scale = crate::win::popup_scale(r.left + dx, r.top + dy);
    with(|ui| if ui.shown && ui.drag.is_none() { ui.set_popup_scale(scale) });
}

/// Moves the popup while its top edge is held. True if that is what the mouse is doing.
pub fn drag(input: &Input) -> bool {
    let Some(Some((from, start))) = with(|ui| ui.drag) else { return false };
    let follow = || unsafe {
        let mut mouse = POINT::default();
        let _ = GetCursorPos(&mut mouse);
        let (x, y) = (start.x + mouse.x - from.x, start.y + mouse.y - from.y);
        let _ = SetWindowPos(popup_window(), None, x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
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
