//! Getting a premultiplied-alpha pixmap onto a transparent window.
//!
//! * X11/Wayland/macOS: softbuffer (ARGB, premultiplied).
//! * Windows: softbuffer's GDI backend ignores alpha, so we use a layered window
//!   (`UpdateLayeredWindow`) which also gives per-pixel click-through for free.

use std::rc::Rc;
use tiny_skia::Pixmap;
use winit::window::Window;

pub trait Presenter {
    fn present(&mut self, pm: &Pixmap);
}

#[cfg(not(windows))]
pub struct SoftPresenter {
    surface: softbuffer::Surface<Rc<Window>, Rc<Window>>,
}

#[cfg(not(windows))]
impl SoftPresenter {
    pub fn new(window: Rc<Window>) -> Result<Self, String> {
        let ctx = softbuffer::Context::new(window.clone()).map_err(|e| e.to_string())?;
        let surface = softbuffer::Surface::new(&ctx, window).map_err(|e| e.to_string())?;
        Ok(Self { surface })
    }
}

#[cfg(not(windows))]
impl Presenter for SoftPresenter {
    fn present(&mut self, pm: &Pixmap) {
        use std::num::NonZeroU32;
        let (Some(w), Some(h)) = (NonZeroU32::new(pm.width()), NonZeroU32::new(pm.height())) else { return };
        if self.surface.resize(w, h).is_err() {
            return;
        }
        let Ok(mut buf) = self.surface.buffer_mut() else { return };
        for (dst, px) in buf.iter_mut().zip(pm.pixels()) {
            *dst = ((px.alpha() as u32) << 24) | ((px.red() as u32) << 16) | ((px.green() as u32) << 8) | px.blue() as u32;
        }
        if let Err(e) = buf.present() {
            log::debug!("present failed: {e}");
        }
    }
}

#[cfg(windows)]
pub use win::LayeredPresenter;

#[cfg(windows)]
mod win {
    use super::*;
    use windows_sys::Win32::Foundation::{HWND, POINT, SIZE};
    use windows_sys::Win32::Graphics::Gdi::*;
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};

    pub struct LayeredPresenter {
        hwnd: HWND,
        dc: HDC,
        bitmap: HBITMAP,
        bits: *mut u8,
        size: (i32, i32),
        _window: Rc<Window>,
    }

    impl LayeredPresenter {
        pub fn new(window: Rc<Window>) -> Result<Self, String> {
            let hwnd = match window.window_handle().map_err(|e| e.to_string())?.as_raw() {
                RawWindowHandle::Win32(h) => h.hwnd.get() as HWND,
                _ => return Err("not a Win32 window".into()),
            };
            // SAFETY: hwnd belongs to our live window; we only change its extended style.
            unsafe {
                let ex = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
                SetWindowLongW(hwnd, GWL_EXSTYLE, (ex | WS_EX_LAYERED) as i32);
                let dc = CreateCompatibleDC(std::ptr::null_mut());
                if dc.is_null() {
                    return Err("CreateCompatibleDC failed".into());
                }
                Ok(Self { hwnd, dc, bitmap: std::ptr::null_mut(), bits: std::ptr::null_mut(), size: (0, 0), _window: window })
            }
        }

        fn ensure_bitmap(&mut self, w: i32, h: i32) -> bool {
            if self.size == (w, h) && !self.bitmap.is_null() {
                return true;
            }
            // SAFETY: standard DIB-section creation; the old bitmap is deselected before deletion.
            unsafe {
                if !self.bitmap.is_null() {
                    DeleteObject(self.bitmap);
                    self.bitmap = std::ptr::null_mut();
                }
                let mut bi: BITMAPINFO = std::mem::zeroed();
                bi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
                bi.bmiHeader.biWidth = w;
                bi.bmiHeader.biHeight = -h; // top-down
                bi.bmiHeader.biPlanes = 1;
                bi.bmiHeader.biBitCount = 32;
                bi.bmiHeader.biCompression = BI_RGB;
                let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
                let bmp = CreateDIBSection(self.dc, &bi, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0);
                if bmp.is_null() || bits.is_null() {
                    return false;
                }
                SelectObject(self.dc, bmp);
                self.bitmap = bmp;
                self.bits = bits as *mut u8;
                self.size = (w, h);
                true
            }
        }
    }

    impl Presenter for LayeredPresenter {
        fn present(&mut self, pm: &Pixmap) {
            let (w, h) = (pm.width() as i32, pm.height() as i32);
            if !self.ensure_bitmap(w, h) {
                return;
            }
            // SAFETY: `bits` points to w*h*4 bytes owned by the DIB section just ensured above.
            unsafe {
                let dst = std::slice::from_raw_parts_mut(self.bits, (w * h * 4) as usize);
                // tiny-skia stores premultiplied RGBA; the DIB wants premultiplied BGRA.
                for (d, px) in dst.chunks_mut(4).zip(pm.pixels()) {
                    d[0] = px.blue();
                    d[1] = px.green();
                    d[2] = px.red();
                    d[3] = px.alpha();
                }
                let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
                let size = SIZE { cx: w, cy: h };
                let src = POINT { x: 0, y: 0 };
                UpdateLayeredWindow(self.hwnd, std::ptr::null_mut(), std::ptr::null(), &size, self.dc, &src, 0, &blend, ULW_ALPHA);
            }
        }
    }

    impl Drop for LayeredPresenter {
        fn drop(&mut self) {
            // SAFETY: handles were created by us and are released exactly once.
            unsafe {
                if !self.bitmap.is_null() {
                    DeleteObject(self.bitmap);
                }
                DeleteDC(self.dc);
            }
        }
    }
}

pub fn create(window: Rc<Window>) -> Result<Box<dyn Presenter>, String> {
    #[cfg(windows)]
    {
        Ok(Box::new(LayeredPresenter::new(window)?))
    }
    #[cfg(not(windows))]
    {
        Ok(Box::new(SoftPresenter::new(window)?))
    }
}
