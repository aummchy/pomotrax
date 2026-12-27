//! Win32 window helpers that GPUI does not give us: always on top, hide, show.

use gpui::Window;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

const SWP_NOSIZE: u32 = 0x0001;
const SWP_NOMOVE: u32 = 0x0002;
const SWP_NOACTIVATE: u32 = 0x0010;

// Win32 places the window above (-1) or below (-2) all other topmost windows.
const HWND_TOPMOST: *mut core::ffi::c_void = -1isize as *mut core::ffi::c_void;
const HWND_NOTOPMOST: *mut core::ffi::c_void = -2isize as *mut core::ffi::c_void;

const SW_HIDE: i32 = 0;
const SW_SHOW: i32 = 5;
const SW_RESTORE: i32 = 9;

#[link(name = "user32")]
unsafe extern "system" {
    fn SetWindowPos(
        hwnd: *mut core::ffi::c_void,
        insert_after: *mut core::ffi::c_void,
        x: i32,
        y: i32,
        cx: i32,
        cy: i32,
        flags: u32,
    ) -> i32;
    fn ShowWindow(hwnd: *mut core::ffi::c_void, command: i32) -> i32;
    fn IsWindowVisible(hwnd: *mut core::ffi::c_void) -> i32;
    fn IsIconic(hwnd: *mut core::ffi::c_void) -> i32;
    fn SetForegroundWindow(hwnd: *mut core::ffi::c_void) -> i32;
}

pub fn hwnd(window: &Window) -> Option<*mut core::ffi::c_void> {
    // `Window` has its own `window_handle()` method, so name the trait
    // method we want here.
    let handle = HasWindowHandle::window_handle(window).ok()?;
    let RawWindowHandle::Win32(win32) = handle.as_raw() else {
        return None;
    };
    Some(win32.hwnd.get() as *mut core::ffi::c_void)
}

pub fn set_always_on_top(window: &Window, on_top: bool) {
    let Some(hwnd) = hwnd(window) else {
        return;
    };
    let insert_after = if on_top { HWND_TOPMOST } else { HWND_NOTOPMOST };
    // SAFETY: the handle comes from a live GPUI window. The flags make this
    // call change only the z-order, not the size, position or focus.
    unsafe {
        SetWindowPos(
            hwnd,
            insert_after,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        );
    }
}

/// Hide the window. The process and the timer keep running.
pub fn hide(window: &Window) {
    if let Some(hwnd) = hwnd(window) {
        // SAFETY: hwnd is a live window handle.
        unsafe {
            ShowWindow(hwnd, SW_HIDE);
        }
    }
}

/// Show the window again (restore it if minimized) and bring it to the front.
pub fn show(window: &Window) {
    if let Some(hwnd) = hwnd(window) {
        // SAFETY: hwnd is a live window handle.
        unsafe {
            let command = if IsIconic(hwnd) != 0 { SW_RESTORE } else { SW_SHOW };
            ShowWindow(hwnd, command);
            SetForegroundWindow(hwnd);
        }
    }
}

pub fn is_visible(window: &Window) -> bool {
    hwnd(window).is_some_and(|hwnd| {
        // SAFETY: hwnd is a live window handle.
        unsafe { IsWindowVisible(hwnd) != 0 }
    })
}
