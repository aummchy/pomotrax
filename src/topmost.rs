//! Win32 window helpers that GPUI does not give us: always on top, hide, show.

use std::cell::Cell;
use std::ffi::c_void;

use gpui::Window;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

const SWP_NOSIZE: u32 = 0x0001;
const SWP_NOMOVE: u32 = 0x0002;
const SWP_NOZORDER: u32 = 0x0004;
const SWP_NOACTIVATE: u32 = 0x0010;
const SWP_FRAMECHANGED: u32 = 0x0020;
const SWP_NOCOPYBITS: u32 = 0x0100;

const GWL_STYLE: i32 = -16;
const WS_MAXIMIZEBOX: isize = 0x0001_0000;
const WS_THICKFRAME: isize = 0x0004_0000;

const WM_SYSCOMMAND: u32 = 0x0112;
const SC_MOVE: usize = 0xF010;
const HTCAPTION: usize = 2;

#[repr(C)]
#[derive(Clone, Copy)]
struct Rect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

#[repr(C)]
struct MonitorInfo {
    cb_size: u32,
    rc_monitor: Rect,
    rc_work: Rect,
    dw_flags: u32,
}

const MONITOR_DEFAULTTONEAREST: u32 = 2;

thread_local! {
    static SAVED_RECT: Cell<Option<Rect>> = const { Cell::new(None) };
}

#[repr(C)]
struct ScreenPoint {
    x: i32,
    y: i32,
}

// Win32 places the window above (-1) or below (-2) all other topmost windows.
const HWND_TOPMOST: *mut core::ffi::c_void = -1isize as *mut core::ffi::c_void;
const HWND_NOTOPMOST: *mut core::ffi::c_void = -2isize as *mut core::ffi::c_void;

const SW_HIDE: i32 = 0;
const SW_SHOW: i32 = 5;
const SW_MINIMIZE: i32 = 6;
const SW_RESTORE: i32 = 9;

#[link(name = "dwmapi")]
unsafe extern "system" {
    fn DwmSetWindowAttribute(
        hwnd: *mut c_void,
        attribute: u32,
        value: *const c_void,
        size: u32,
    ) -> i32;
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetCurrentProcess() -> *mut c_void;
}

#[link(name = "psapi")]
unsafe extern "system" {
    fn EmptyWorkingSet(process: *mut c_void) -> i32;
}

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
    fn GetWindowRect(hwnd: *mut core::ffi::c_void, rect: *mut Rect) -> i32;
    fn MonitorFromWindow(hwnd: *mut core::ffi::c_void, flags: u32) -> *mut core::ffi::c_void;
    fn GetMonitorInfoW(monitor: *mut core::ffi::c_void, info: *mut MonitorInfo) -> i32;
    fn SetForegroundWindow(hwnd: *mut core::ffi::c_void) -> i32;
    fn GetWindowLongPtrW(hwnd: *mut core::ffi::c_void, index: i32) -> isize;
    fn SetWindowLongPtrW(hwnd: *mut core::ffi::c_void, index: i32, new_long: isize) -> isize;
    fn ReleaseCapture() -> i32;
    fn GetCursorPos(point: *mut ScreenPoint) -> i32;
    fn PostMessageW(hwnd: *mut c_void, msg: u32, wparam: usize, lparam: isize) -> i32;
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

/// Request rounded compact windows on Windows versions that support it.
pub fn set_rounded_corners(window: &Window, rounded: bool) {
    let Some(hwnd) = hwnd(window) else {
        return;
    };
    const DWMWA_WINDOW_CORNER_PREFERENCE: u32 = 33;
    let preference: u32 = if rounded { 2 } else { 0 };
    // SAFETY: the handle is live and the attribute points to a u32 for this call.
    // Older Windows versions can reject the attribute.
    unsafe {
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &preference as *const u32 as *const c_void,
            size_of::<u32>() as u32,
        );
    }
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

/// Disable Windows edge-snapping, Snap Layouts, and manual resizing.
pub fn disable_snap_and_resize(window: &Window) {
    let Some(hwnd) = hwnd(window) else {
        return;
    };
    // SAFETY: `hwnd` is a live GPUI window; removing WS_THICKFRAME and WS_MAXIMIZEBOX
    // prevents Windows 11 Snap Layouts and half-screen edge snapping.
    unsafe {
        let style = GetWindowLongPtrW(hwnd, GWL_STYLE);
        let next = style & !(WS_THICKFRAME | WS_MAXIMIZEBOX);
        if next != style {
            SetWindowLongPtrW(hwnd, GWL_STYLE, next);
            SetWindowPos(
                hwnd,
                std::ptr::null_mut(),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
            );
        }
    }
}

/// Begin dragging the borderless window from a mouse-down inside our custom header.
pub fn start_window_drag(window: &Window) {
    if let Some(hwnd) = hwnd(window) {
        // Queue the move so Windows can enter its move loop after GPUI returns
        // from the mouse callback and releases its app borrow.
        unsafe {
            let mut cursor = ScreenPoint { x: 0, y: 0 };
            if GetCursorPos(&mut cursor) == 0 {
                return;
            }
            let position = ((cursor.y as u32 & 0xffff) << 16) | (cursor.x as u32 & 0xffff);
            ReleaseCapture();
            PostMessageW(hwnd, WM_SYSCOMMAND, SC_MOVE | HTCAPTION, position as isize);
        }
    }
}

/// Ask Windows to reclaim unused working-set pages (used when hiding to tray).
pub fn trim_memory() {
    // SAFETY: GetCurrentProcess returns a pseudo-handle to the current process.
    unsafe {
        let _ = EmptyWorkingSet(GetCurrentProcess());
    }
}

/// Hide the window. The process and the timer keep running.
pub fn hide(window: &Window) {
    if let Some(hwnd) = hwnd(window) {
        // SAFETY: hwnd is a live window handle.
        unsafe {
            ShowWindow(hwnd, SW_HIDE);
        }
        trim_memory();
    }
}

/// Toggle after the GPUI update has released its app borrow.
pub fn toggle_visibility_for_handle(handle: usize) {
    let hwnd = handle as *mut c_void;
    // SAFETY: the caller holds the handle of the live application window.
    unsafe {
        if IsWindowVisible(hwnd) != 0 && IsIconic(hwnd) == 0 {
            ShowWindow(hwnd, SW_HIDE);
            trim_memory();
        } else {
            let command = if IsIconic(hwnd) != 0 {
                SW_RESTORE
            } else {
                SW_SHOW
            };
            ShowWindow(hwnd, command);
            SetForegroundWindow(hwnd);
        }
    }
}

/// Minimize the window to the taskbar. The timer keeps running.
pub fn minimize(window: &Window) {
    if let Some(hwnd) = hwnd(window) {
        // SAFETY: hwnd is a live window handle.
        unsafe {
            ShowWindow(hwnd, SW_MINIMIZE);
        }
    }
}

pub fn is_maximized(_window: &Window) -> bool {
    SAVED_RECT.with(|cell| cell.get().is_some())
}

/// Toggle the window between its saved rect and the monitor work area.
///
/// Call this from a foreground task, not inside a GPUI event listener: a
/// synchronous `SetWindowPos` sends `WM_SIZE` while GPUI's `App` borrow is
/// still held, so GPUI would drop the resize callback and keep the old size.
pub fn toggle_maximize_for_handle(handle: usize) {
    let hwnd = handle as *mut core::ffi::c_void;
    if hwnd.is_null() {
        return;
    }
    if let Some(prev) = SAVED_RECT.with(|cell| cell.take()) {
        // SAFETY: hwnd is a live window handle and prev is a saved window rect.
        unsafe {
            SetWindowPos(
                hwnd,
                std::ptr::null_mut(),
                prev.left,
                prev.top,
                prev.right - prev.left,
                prev.bottom - prev.top,
                SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOCOPYBITS,
            );
        }
        return;
    }
    let mut current = Rect {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    let mut info = MonitorInfo {
        cb_size: size_of::<MonitorInfo>() as u32,
        rc_monitor: current,
        rc_work: current,
        dw_flags: 0,
    };
    // SAFETY: hwnd is live and info.cb_size matches MonitorInfo.
    unsafe {
        if GetWindowRect(hwnd, &mut current) == 0 {
            return;
        }
        let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        if monitor.is_null() || GetMonitorInfoW(monitor, &mut info) == 0 {
            return;
        }
        SAVED_RECT.with(|cell| cell.set(Some(current)));
        let work = info.rc_work;
        SetWindowPos(
            hwnd,
            std::ptr::null_mut(),
            work.left,
            work.top,
            work.right - work.left,
            work.bottom - work.top,
            SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOCOPYBITS,
        );
    }
}

/// Restore the saved rect if the window is currently maximized.
///
/// Uses the same deferred-call rule as `toggle_maximize_for_handle`.
pub fn restore_if_maximized_for_handle(handle: usize) {
    let Some(prev) = SAVED_RECT.with(|cell| cell.take()) else {
        return;
    };
    let hwnd = handle as *mut core::ffi::c_void;
    if hwnd.is_null() {
        return;
    }
    // SAFETY: hwnd is a live window handle and prev is a saved window rect.
    unsafe {
        SetWindowPos(
            hwnd,
            std::ptr::null_mut(),
            prev.left,
            prev.top,
            prev.right - prev.left,
            prev.bottom - prev.top,
            SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOCOPYBITS,
        );
    }
}

const CLSCTX_INPROC_SERVER: u32 = 1;
const COINIT_APARTMENTTHREADED: u32 = 0x2;
const TBPF_NOPROGRESS: i32 = 0;
const TBPF_NORMAL: i32 = 2;
const TBPF_PAUSED: i32 = 8;

#[repr(C)]
struct Guid {
    data1: u32,
    data2: u16,
    data3: u16,
    data4: [u8; 8],
}

const CLSID_TASKBAR_LIST: Guid = Guid {
    data1: 0x56FD_F344,
    data2: 0xFD6D,
    data3: 0x11D0,
    data4: [0x95, 0x8A, 0x00, 0x60, 0x97, 0xC9, 0xA0, 0x90],
};

const IID_ITASKBAR_LIST3: Guid = Guid {
    data1: 0xEA1A_FB91,
    data2: 0x9E28,
    data3: 0x4B86,
    data4: [0x90, 0xE9, 0x9E, 0x9F, 0x8A, 0x5E, 0xEF, 0xAF],
};

#[link(name = "ole32")]
unsafe extern "system" {
    fn CoInitializeEx(reserved: *mut c_void, coinit: u32) -> i32;
    fn CoCreateInstance(
        rclsid: *const Guid,
        outer: *mut c_void,
        cls_ctx: u32,
        riid: *const Guid,
        ppv: *mut *mut c_void,
    ) -> i32;
}

fn taskbar_list() -> Option<*mut c_void> {
    thread_local! {
        static TASKBAR: Cell<usize> = const { Cell::new(0) };
    }
    TASKBAR.with(|cell| {
        let cached = cell.get();
        if cached != 0 {
            return Some(cached as *mut c_void);
        }
        // SAFETY: COM is initialized on this STA thread and ITaskbarList3 is queried by IID.
        unsafe {
            let _ = CoInitializeEx(std::ptr::null_mut(), COINIT_APARTMENTTHREADED);
            let mut ptr: *mut c_void = std::ptr::null_mut();
            let hr = CoCreateInstance(
                &CLSID_TASKBAR_LIST,
                std::ptr::null_mut(),
                CLSCTX_INPROC_SERVER,
                &IID_ITASKBAR_LIST3,
                &mut ptr,
            );
            if hr < 0 || ptr.is_null() {
                return None;
            }
            // Vtable slot 3 = ITaskbarList::HrInit(this)
            let vtbl = *(ptr as *const *const usize);
            let hr_init: unsafe extern "system" fn(*mut c_void) -> i32 =
                std::mem::transmute(*vtbl.add(3));
            if hr_init(ptr) < 0 {
                return None;
            }
            cell.set(ptr as usize);
            Some(ptr)
        }
    })
}

/// Update the Windows taskbar button progress bar for `window`.
pub fn set_taskbar_progress(window: &Window, progress: f32, running: bool) {
    let Some(hwnd) = hwnd(window) else {
        return;
    };
    set_taskbar_progress_for_handle(hwnd as usize, progress, running);
}

pub fn set_taskbar_progress_for_handle(handle: usize, progress: f32, running: bool) {
    let hwnd = handle as *mut c_void;
    let Some(tb) = taskbar_list() else {
        return;
    };
    let completed = (progress.clamp(0.0, 1.0) * 1000.0) as u64;
    let state = if running {
        TBPF_NORMAL
    } else if progress > 0.0 {
        TBPF_PAUSED
    } else {
        TBPF_NOPROGRESS
    };
    // SAFETY: `tb` is an initialized ITaskbarList3 pointer on the UI thread;
    // slots 9 (SetProgressValue) and 10 (SetProgressState) match the Windows SDK vtable.
    unsafe {
        let vtbl = *(tb as *const *const usize);
        let set_val: unsafe extern "system" fn(*mut c_void, *mut c_void, u64, u64) -> i32 =
            std::mem::transmute(*vtbl.add(9));
        let set_state: unsafe extern "system" fn(*mut c_void, *mut c_void, i32) -> i32 =
            std::mem::transmute(*vtbl.add(10));
        let _ = set_val(tb, hwnd, completed, 1000);
        let _ = set_state(tb, hwnd, state);
    }
}
