//! Windows adapter built on Win32. NOTE: compiled and tested only in Windows CI,
//! never in the Linux development sandbox (see docs/TESTING.md).

use crate::*;
use std::ffi::c_void;
use windows_sys::Win32::Foundation::{BOOL, HWND, LPARAM, POINT, RECT};
use windows_sys::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS};
use windows_sys::Win32::Graphics::Gdi::{EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO};
use windows_sys::Win32::System::Threading::GetCurrentProcessId;
use windows_sys::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const SHELL_CLASSES: [&str; 5] = ["Progman", "WorkerW", "Shell_TrayWnd", "Shell_SecondaryTrayWnd", "Windows.UI.Core.CoreWindow"];

pub struct WindowsAdapter {
    caps: Capabilities,
}

impl WindowsAdapter {
    pub fn new() -> Self {
        Self {
            caps: Capabilities {
                window_enumeration: Support::Yes,
                active_window: Support::Yes,
                pointer_position: Support::Yes,
                window_positioning: Support::Yes,
                always_on_top: Support::Partial("not above exclusive-fullscreen games"),
                click_through: Support::Yes,
                transparency: Support::Yes,
                monitors: Support::Yes,
            },
        }
    }
}

impl Default for WindowsAdapter {
    fn default() -> Self {
        Self::new()
    }
}

fn rect_of(r: RECT) -> Rect {
    Rect::new(r.left, r.top, r.right - r.left, r.bottom - r.top)
}

unsafe extern "system" fn collect_window(hwnd: HWND, lparam: LPARAM) -> BOOL {
    // SAFETY: lparam is the address of the Vec passed by `windows()` for the duration of EnumWindows.
    let list = unsafe { &mut *(lparam as *mut Vec<HWND>) };
    list.push(hwnd);
    1
}

unsafe extern "system" fn collect_monitor(h: HMONITOR, _: HDC, _: *mut RECT, lparam: LPARAM) -> BOOL {
    // SAFETY: lparam is the address of the Vec passed by `monitors()`.
    let list = unsafe { &mut *(lparam as *mut Vec<HMONITOR>) };
    list.push(h);
    1
}

fn class_name(hwnd: HWND) -> String {
    let mut buf = [0u16; 128];
    // SAFETY: buffer length matches the length passed.
    let n = unsafe { GetClassNameW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
}

fn title(hwnd: HWND) -> Option<String> {
    let mut buf = [0u16; 256];
    // SAFETY: buffer length matches the length passed.
    let n = unsafe { GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
    (n > 0).then(|| String::from_utf16_lossy(&buf[..n as usize]))
}

impl DesktopAdapter for WindowsAdapter {
    fn environment(&self) -> Environment {
        Environment::Windows
    }

    fn capabilities(&self) -> &Capabilities {
        &self.caps
    }

    fn monitors(&mut self) -> Result<Vec<Monitor>, DesktopError> {
        let mut handles: Vec<HMONITOR> = Vec::new();
        // SAFETY: callback only pushes into `handles`, which outlives the call.
        unsafe { EnumDisplayMonitors(std::ptr::null_mut(), std::ptr::null(), Some(collect_monitor), &mut handles as *mut _ as LPARAM) };
        let mut out = Vec::new();
        for (i, h) in handles.into_iter().enumerate() {
            // SAFETY: zeroed MONITORINFO with cbSize set is the documented input.
            let mut mi: MONITORINFO = unsafe { std::mem::zeroed() };
            mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
            if unsafe { GetMonitorInfoW(h, &mut mi) } == 0 {
                continue;
            }
            let (mut dx, mut dy) = (96u32, 96u32);
            // SAFETY: valid out-pointers; on failure the 96 dpi default stays.
            let ok = unsafe { GetDpiForMonitor(h, MDT_EFFECTIVE_DPI, &mut dx, &mut dy) };
            let scale = if ok >= 0 { dx as f32 / 96.0 } else { 1.0 };
            out.push(Monitor { id: i as u32, bounds: rect_of(mi.rcMonitor), work_area: rect_of(mi.rcWork), scale, primary: mi.dwFlags & 1 != 0 });
        }
        if out.is_empty() {
            Err(DesktopError::Platform("no monitors reported".into()))
        } else {
            Ok(out)
        }
    }

    fn windows(&mut self, access: WindowAccess) -> Result<Vec<WindowInfo>, DesktopError> {
        if !access.geometry {
            return Err(DesktopError::PermissionDenied("window metadata access is disabled"));
        }
        let monitors = self.monitors().unwrap_or_default();
        let mut handles: Vec<HWND> = Vec::new();
        // SAFETY: callback only pushes into `handles`, which outlives the call.
        unsafe { EnumWindows(Some(collect_window), &mut handles as *mut _ as LPARAM) };
        // SAFETY: plain getters.
        let fg = if access.active { unsafe { GetForegroundWindow() } } else { std::ptr::null_mut() };
        let own = unsafe { GetCurrentProcessId() };
        let mut out = Vec::new();
        for hwnd in handles {
            unsafe {
                if IsWindowVisible(hwnd) == 0 {
                    continue;
                }
                let mut pid = 0u32;
                GetWindowThreadProcessId(hwnd, &mut pid);
                if pid == own {
                    continue;
                }
                let ex = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
                if ex & WS_EX_TOOLWINDOW != 0 && ex & WS_EX_APPWINDOW == 0 {
                    continue;
                }
                let mut cloaked = 0u32;
                DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED as u32, &mut cloaked as *mut _ as *mut c_void, 4);
                if cloaked != 0 {
                    continue;
                }
            }
            if SHELL_CLASSES.contains(&class_name(hwnd).as_str()) {
                continue;
            }
            // Prefer the visible frame (without the invisible resize shadow).
            let mut r: RECT = unsafe { std::mem::zeroed() };
            let hr = unsafe { DwmGetWindowAttribute(hwnd, DWMWA_EXTENDED_FRAME_BOUNDS as u32, &mut r as *mut _ as *mut c_void, std::mem::size_of::<RECT>() as u32) };
            if hr < 0 && unsafe { GetWindowRect(hwnd, &mut r) } == 0 {
                continue;
            }
            let bounds = rect_of(r);
            if bounds.w < 40 || bounds.h < 30 {
                continue;
            }
            let style = unsafe { GetWindowLongW(hwnd, GWL_STYLE) } as u32;
            let state = if unsafe { IsIconic(hwnd) } != 0 {
                WindowState::Minimized
            } else if style & WS_CAPTION != WS_CAPTION && monitors.iter().any(|m| m.bounds == bounds) {
                WindowState::Fullscreen
            } else if unsafe { IsZoomed(hwnd) } != 0 {
                WindowState::Maximized
            } else {
                WindowState::Normal
            };
            out.push(WindowInfo {
                id: hwnd as usize as u64,
                bounds,
                state,
                is_active: !fg.is_null() && fg == hwnd,
                title: if access.titles { title(hwnd) } else { None },
            });
        }
        Ok(out)
    }

    fn pointer(&mut self) -> Result<(i32, i32), DesktopError> {
        let mut p = POINT { x: 0, y: 0 };
        // SAFETY: valid out-pointer.
        if unsafe { GetCursorPos(&mut p) } == 0 {
            return Err(DesktopError::Platform("GetCursorPos failed".into()));
        }
        Ok((p.x, p.y))
    }
}
