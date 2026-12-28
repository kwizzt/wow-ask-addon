//! What a window looks like, in memory that Windows can put on screen.
use super::super::draw::{Canvas, Shadow};
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Gdi::*;

/// Its memory, what was in its place before, its pixels, and its width and height.
type Bitmap = (HBITMAP, HGDIOBJ, *mut u32, i32, i32);

pub struct Surface {
    pub window: HWND,
    pub dc: HDC,
    bitmap: Option<Bitmap>,
    shadows: Vec<Shadow>,
    pub scale: f64,
}

impl Surface {
    pub fn new(window: HWND, scale: f64) -> Surface {
        Surface { window, dc: unsafe { CreateCompatibleDC(None) }, bitmap: None, shadows: Vec::new(), scale }
    }

    pub fn free(&mut self) {
        if let Some((bitmap, before, ..)) = self.bitmap.take() {
            unsafe {
                SelectObject(self.dc, before);
                let _ = DeleteObject(bitmap.into());
            }
        }
        self.shadows = Vec::new();
    }

    /// Paints into memory that is at least this large.
    pub fn paint(&mut self, width: i32, height: i32, paint: impl FnOnce(&mut Canvas)) -> bool {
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

    /// Puts what was painted last in the window. What reaches past its edge is left out.
    pub fn put(&self, to: HDC) {
        if let Some((_, _, _, wide, tall)) = self.bitmap {
            let _ = unsafe { BitBlt(to, 0, 0, wide, tall, Some(self.dc), 0, 0, SRCCOPY) };
        }
    }
}

impl Drop for Surface {
    fn drop(&mut self) {
        self.free();
        let _ = unsafe { DeleteDC(self.dc) };
    }
}
