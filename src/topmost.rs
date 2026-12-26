//! Turns "always on top" on or off for the GPUI window.
//! GPUI has no API for this, so we call the Win32 function directly.

use gpui::Window;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

const SWP_NOSIZE: u32 = 0x0001;
const SWP_NOMOVE: u32 = 0x0002;
const SWP_NOACTIVATE: u32 = 0x0010;

// Win32 places the window above (-1) or below (-2) all other topmost windows.
const HWND_TOPMOST: *mut core::ffi::c_void = -1isize as *mut core::ffi::c_void;
const HWND_NOTOPMOST: *mut core::ffi::c_void = -2isize as *mut core::ffi::c_void;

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
}

pub fn set_always_on_top(window: &Window, on_top: bool) {
    // `Window` has its own `window_handle()` method, so name the trait
    // method we want here.
    let Ok(handle) = HasWindowHandle::window_handle(window) else {
        return;
    };
    let RawWindowHandle::Win32(win32) = handle.as_raw() else {
        return;
    };
    let hwnd = win32.hwnd.get() as *mut core::ffi::c_void;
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
