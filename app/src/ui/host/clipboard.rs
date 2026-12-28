//! Copying and pasting words.
use super::hub;
use std::time::Duration;
use windows::Win32::Foundation::{HANDLE, HGLOBAL};
use windows::Win32::System::DataExchange::{CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard, SetClipboardData};
use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock, GMEM_MOVEABLE};

const WORDS: u32 = 13; // CF_UNICODETEXT

/// Another program can have it open for a moment.
fn open() -> bool {
    let hub = hub();
    (0..20).any(|_| unsafe { OpenClipboard(Some(hub)) }.is_ok() || { std::thread::sleep(Duration::from_millis(10)); false })
}

pub fn copy(words: &str) {
    let units: Vec<u16> = words.replace('\n', "\r\n").encode_utf16().chain([0]).collect();
    if !open() {
        return;
    }
    unsafe {
        let _ = EmptyClipboard();
        if let Ok(memory) = GlobalAlloc(GMEM_MOVEABLE, units.len() * 2) {
            let to = GlobalLock(memory) as *mut u16;
            if !to.is_null() {
                std::ptr::copy_nonoverlapping(units.as_ptr(), to, units.len());
                let _ = GlobalUnlock(memory);
                let _ = SetClipboardData(WORDS, Some(HANDLE(memory.0)));
            }
        }
        let _ = CloseClipboard();
    }
}

pub fn paste() -> Option<String> {
    if !open() {
        return None;
    }
    unsafe {
        let words = GetClipboardData(WORDS).ok().and_then(|data| {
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
