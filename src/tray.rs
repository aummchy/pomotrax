//! Tray icon and menu.
//!
//! GPUI has no tray API, so we use a hidden Win32 window in its own thread.
//! GPUI objects are not Send, so this thread only sends small events over a
//! channel. The app picks them up on its 100 ms clock loop.

use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Mutex, OnceLock};
use std::thread::JoinHandle;

const WM_DESTROY: u32 = 0x0002;
const WM_CLOSE: u32 = 0x0010;
const WM_COMMAND: u32 = 0x0111;
const WM_APP: u32 = 0x8000;
const WM_NULL: u32 = 0x0000;
const WM_HOTKEY: u32 = 0x0312;
const TRAY_MESSAGE: u32 = WM_APP + 1;
const WM_SET_HOTKEY: u32 = WM_APP + 2;
const WM_LBUTTONUP: usize = 0x0202;
const WM_RBUTTONUP: usize = 0x0205;

const HOTKEY_ID: i32 = 1;
const MOD_ALT: u32 = 0x0001;
const MOD_CONTROL: u32 = 0x0002;
const MOD_NOREPEAT: u32 = 0x4000;
const VK_SPACE: u32 = 0x20;

const NIM_ADD: u32 = 0x0000;
const NIM_DELETE: u32 = 0x0002;
const NIF_MESSAGE: u32 = 0x0001;
const NIF_ICON: u32 = 0x0002;
const NIF_TIP: u32 = 0x0004;

const MF_STRING: u32 = 0x0000;
const MF_SEPARATOR: u32 = 0x0800;
const TPM_RIGHTBUTTON: u32 = 0x0002;

const SM_CXSMICON: i32 = 49;
const SM_CYSMICON: i32 = 50;
const ICON_RESOURCE_VERSION: u32 = 0x0003_0000;

const ID_START_PAUSE: usize = 1;
const ID_SKIP: usize = 2;
const ID_SHOW: usize = 3;
const ID_EXIT: usize = 4;

const ICON: &[u8] = include_bytes!("../assets/pomotrax.ico");

/// What the user did in the tray.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrayEvent {
    ToggleWindow,
    StartPause,
    Skip,
    Exit,
}

#[repr(C)]
struct WndClassExW {
    cb_size: u32,
    style: u32,
    wnd_proc: WndProc,
    cls_extra: i32,
    wnd_extra: i32,
    instance: *mut c_void,
    icon: *mut c_void,
    cursor: *mut c_void,
    background: *mut c_void,
    menu_name: *const u16,
    class_name: *const u16,
    icon_small: *mut c_void,
}

#[repr(C)]
struct Point {
    x: i32,
    y: i32,
}

#[repr(C)]
struct Msg {
    hwnd: *mut c_void,
    message: u32,
    wparam: usize,
    lparam: isize,
    time: u32,
    pt: Point,
    private: u32,
}

#[repr(C)]
struct Guid {
    data1: u32,
    data2: u16,
    data3: u16,
    data4: [u8; 8],
}

#[repr(C)]
struct NotifyIconDataW {
    cb_size: u32,
    hwnd: *mut c_void,
    u_id: u32,
    u_flags: u32,
    u_callback_message: u32,
    h_icon: *mut c_void,
    sz_tip: [u16; 128],
    dw_state: u32,
    dw_state_mask: u32,
    sz_info: [u16; 256],
    u_timeout_or_version: u32,
    sz_info_title: [u16; 64],
    dw_info_flags: u32,
    guid_item: Guid,
    h_balloon_icon: *mut c_void,
}

type WndProc = unsafe extern "system" fn(*mut c_void, u32, usize, isize) -> isize;

#[link(name = "user32")]
unsafe extern "system" {
    fn RegisterClassExW(class: *const WndClassExW) -> u16;
    fn CreateWindowExW(
        ex_style: u32,
        class_name: *const u16,
        window_name: *const u16,
        style: u32,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        parent: *mut c_void,
        menu: *mut c_void,
        instance: *mut c_void,
        param: *mut c_void,
    ) -> *mut c_void;
    fn DefWindowProcW(hwnd: *mut c_void, msg: u32, wparam: usize, lparam: isize) -> isize;
    fn GetMessageW(msg: *mut Msg, hwnd: *mut c_void, min: u32, max: u32) -> i32;
    fn TranslateMessage(msg: *const Msg) -> i32;
    fn DispatchMessageW(msg: *const Msg) -> isize;
    fn PostQuitMessage(exit_code: i32);
    fn PostMessageW(hwnd: *mut c_void, msg: u32, wparam: usize, lparam: isize) -> i32;
    fn DestroyWindow(hwnd: *mut c_void) -> i32;
    fn CreatePopupMenu() -> *mut c_void;
    fn AppendMenuW(menu: *mut c_void, flags: u32, id: usize, text: *const u16) -> i32;
    fn DestroyMenu(menu: *mut c_void) -> i32;
    fn TrackPopupMenu(
        menu: *mut c_void,
        flags: u32,
        x: i32,
        y: i32,
        reserved: i32,
        hwnd: *mut c_void,
        rect: *mut c_void,
    ) -> i32;
    fn SetForegroundWindow(hwnd: *mut c_void) -> i32;
    fn GetCursorPos(point: *mut Point) -> i32;
    fn CreateIconFromResourceEx(
        bits: *const u8,
        size: u32,
        is_icon: i32,
        version: u32,
        width: i32,
        height: i32,
        flags: u32,
    ) -> *mut c_void;
    fn DestroyIcon(icon: *mut c_void) -> i32;
    fn GetSystemMetrics(index: i32) -> i32;
    fn RegisterHotKey(hwnd: *mut c_void, id: i32, modifiers: u32, vk: u32) -> i32;
    fn UnregisterHotKey(hwnd: *mut c_void, id: i32) -> i32;
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetModuleHandleW(name: *const u16) -> *mut c_void;
    fn GetLastError() -> u32;
}

#[link(name = "shell32")]
unsafe extern "system" {
    fn Shell_NotifyIconW(message: u32, data: *mut NotifyIconDataW) -> i32;
}

static SENDER: OnceLock<Mutex<Sender<TrayEvent>>> = OnceLock::new();
static TRAY_HWND: AtomicIsize = AtomicIsize::new(0);
static RUNNING: AtomicBool = AtomicBool::new(false);
static HOTKEY_ENABLED: AtomicBool = AtomicBool::new(false);
static TIP_TEXT: Mutex<String> = Mutex::new(String::new());
static THREAD: Mutex<Option<JoinHandle<()>>> = Mutex::new(None);

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

fn send(event: TrayEvent) {
    if let Some(sender) = SENDER.get() {
        if let Ok(sender) = sender.lock() {
            let _ = sender.send(event);
        }
    }
}

/// Start the tray thread. `sender` receives tray events.
pub fn start(sender: Sender<TrayEvent>) {
    let _ = SENDER.set(Mutex::new(sender));
    if let Ok(mut handle) = THREAD.lock() {
        *handle = Some(std::thread::spawn(run));
    }
}

/// Ask the tray thread to remove the icon and stop. Wait for it to end.
pub fn stop() {
    let hwnd = TRAY_HWND.swap(0, Ordering::SeqCst);
    if hwnd != 0 {
        // SAFETY: the handle was created by our tray thread.
        unsafe {
            PostMessageW(hwnd as *mut c_void, WM_CLOSE, 0, 0);
        }
    }
    if let Ok(mut handle) = THREAD.lock() {
        if let Some(handle) = handle.take() {
            let _ = handle.join();
        }
    }
}

/// Tell the tray menu whether the timer runs, so it shows Start or Pause.
pub fn set_running(running: bool) {
    if RUNNING.swap(running, Ordering::Relaxed) != running {
        let hwnd = TRAY_HWND.load(Ordering::SeqCst);
        if hwnd != 0 {
            // SAFETY: the handle is valid while the tray thread runs.
            unsafe {
                PostMessageW(hwnd as *mut c_void, TRAY_MESSAGE, 0, 0);
            }
        }
    }
}

/// Update the tray hover tooltip (no-op if unchanged).
pub fn set_tooltip(text: &str) {
    let changed = if let Ok(mut tip) = TIP_TEXT.lock() {
        if tip.as_str() == text {
            false
        } else {
            *tip = text.to_string();
            true
        }
    } else {
        false
    };
    if changed {
        let hwnd = TRAY_HWND.load(Ordering::SeqCst);
        if hwnd != 0 {
            // SAFETY: the handle is valid while the tray thread runs.
            unsafe {
                PostMessageW(hwnd as *mut c_void, TRAY_MESSAGE, 0, 0);
            }
        }
    }
}

/// Enable or disable the global `Ctrl+Alt+Space` start/pause hotkey.
pub fn set_global_hotkey(enabled: bool) {
    HOTKEY_ENABLED.store(enabled, Ordering::SeqCst);
    let hwnd = TRAY_HWND.load(Ordering::SeqCst);
    if hwnd != 0 {
        // SAFETY: the handle is valid while the tray thread runs.
        unsafe {
            PostMessageW(hwnd as *mut c_void, WM_SET_HOTKEY, enabled as usize, 0);
        }
    }
}

fn run() {
    // SAFETY: all pointers used here are valid for the call, or are static.
    unsafe {
        let instance = GetModuleHandleW(std::ptr::null());
        let class_name = wide("PomotraxTrayWindow");
        let window_name = wide("Pomotrax");
        let class = WndClassExW {
            cb_size: std::mem::size_of::<WndClassExW>() as u32,
            style: 0,
            wnd_proc: window_proc,
            cls_extra: 0,
            wnd_extra: 0,
            instance,
            icon: std::ptr::null_mut(),
            cursor: std::ptr::null_mut(),
            background: std::ptr::null_mut(),
            menu_name: std::ptr::null(),
            class_name: class_name.as_ptr(),
            icon_small: std::ptr::null_mut(),
        };
        if RegisterClassExW(&class) == 0 {
            eprintln!("tray: RegisterClassExW failed, err={}", GetLastError());
            return;
        }
        let hwnd = CreateWindowExW(
            0,
            class_name.as_ptr(),
            window_name.as_ptr(),
            0,
            0,
            0,
            0,
            0,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            instance,
            std::ptr::null_mut(),
        );
        if hwnd.is_null() {
            eprintln!("tray: CreateWindowExW failed, err={}", GetLastError());
            return;
        }
        eprintln!("tray: window created {hwnd:?}");
        TRAY_HWND.store(hwnd as isize, Ordering::SeqCst);

        let icon = load_icon();
        let mut data: NotifyIconDataW = std::mem::zeroed();
        data.cb_size = std::mem::size_of::<NotifyIconDataW>() as u32;
        data.hwnd = hwnd;
        data.u_id = 1;
        data.u_flags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        data.u_callback_message = TRAY_MESSAGE;
        data.h_icon = icon;
        write_tip(&mut data);
        let added = Shell_NotifyIconW(NIM_ADD, &mut data);
        eprintln!("tray: Shell_NotifyIconW add={added} icon_empty={}", icon.is_null());

        if HOTKEY_ENABLED.load(Ordering::SeqCst) {
            let _ = RegisterHotKey(
                hwnd,
                HOTKEY_ID,
                MOD_CONTROL | MOD_ALT | MOD_NOREPEAT,
                VK_SPACE,
            );
        }

        let mut msg: Msg = std::mem::zeroed();
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        let _ = UnregisterHotKey(hwnd, HOTKEY_ID);
        Shell_NotifyIconW(NIM_DELETE, &mut data);
        if !icon.is_null() {
            DestroyIcon(icon);
        }
        TRAY_HWND.store(0, Ordering::SeqCst);
    }
}

fn write_tip(data: &mut NotifyIconDataW) {
    let text = TIP_TEXT
        .lock()
        .ok()
        .filter(|s| !s.is_empty())
        .map(|s| s.clone())
        .unwrap_or_else(|| "Pomotrax".to_string());
    let tip = wide(&text);
    data.sz_tip = [0; 128];
    for (slot, unit) in data.sz_tip.iter_mut().zip(tip.iter()) {
        *slot = *unit;
    }
}

/// Build a tray icon from the 32x32 image in `assets/pomotrax.ico`.
fn load_icon() -> *mut c_void {
    if ICON.len() < 6 {
        return std::ptr::null_mut();
    }
    let count = u16::from_le_bytes([ICON[4], ICON[5]]) as usize;
    // Prefer the largest image up to 32x32.
    let mut best: Option<(u8, usize, usize)> = None;
    for i in 0..count {
        let base = 6 + i * 16;
        if base + 16 > ICON.len() {
            break;
        }
        let width = ICON[base];
        let size = u32::from_le_bytes([
            ICON[base + 8],
            ICON[base + 9],
            ICON[base + 10],
            ICON[base + 11],
        ]) as usize;
        let offset = u32::from_le_bytes([
            ICON[base + 12],
            ICON[base + 13],
            ICON[base + 14],
            ICON[base + 15],
        ]) as usize;
        if offset + size > ICON.len() {
            continue;
        }
        if best.is_none_or(|(w, _, _)| width >= w) {
            best = Some((width, offset, size));
        }
    }
    let Some((_, offset, size)) = best else {
        return std::ptr::null_mut();
    };
    // SAFETY: the icon bytes are a static slice; CreateIconFromResourceEx
    // copies what it needs.
    unsafe {
        let cx = GetSystemMetrics(SM_CXSMICON);
        let cy = GetSystemMetrics(SM_CYSMICON);
        CreateIconFromResourceEx(
            ICON[offset..].as_ptr(),
            size as u32,
            1,
            ICON_RESOURCE_VERSION,
            cx,
            cy,
            0,
        )
    }
}

unsafe extern "system" fn window_proc(
    hwnd: *mut c_void,
    msg: u32,
    wparam: usize,
    lparam: isize,
) -> isize {
    match msg {
        TRAY_MESSAGE => {
            let event = lparam as usize;
            // lparam 0 is the nudge from set_running: only refresh the tip.
            if event == 0 {
                refresh_tip(hwnd);
            } else if event == WM_LBUTTONUP {
                send(TrayEvent::ToggleWindow);
            } else if event == WM_RBUTTONUP {
                show_menu(hwnd);
            }
            0
        }
        WM_SET_HOTKEY => {
            // SAFETY: called on the tray window's owning thread.
            unsafe {
                if wparam != 0 {
                    let _ = RegisterHotKey(
                        hwnd,
                        HOTKEY_ID,
                        MOD_CONTROL | MOD_ALT | MOD_NOREPEAT,
                        VK_SPACE,
                    );
                } else {
                    let _ = UnregisterHotKey(hwnd, HOTKEY_ID);
                }
            }
            0
        }
        WM_HOTKEY => {
            if wparam as i32 == HOTKEY_ID {
                send(TrayEvent::StartPause);
            }
            0
        }
        WM_COMMAND => {
            match wparam & 0xFFFF {
                ID_START_PAUSE => send(TrayEvent::StartPause),
                ID_SKIP => send(TrayEvent::Skip),
                ID_SHOW => send(TrayEvent::ToggleWindow),
                ID_EXIT => send(TrayEvent::Exit),
                _ => {}
            }
            0
        }
        WM_CLOSE => {
            // SAFETY: hwnd is this thread's window.
            unsafe {
                DestroyWindow(hwnd);
            }
            0
        }
        WM_DESTROY => {
            // SAFETY: ends this thread's message loop.
            unsafe {
                PostQuitMessage(0);
            }
            0
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

fn refresh_tip(hwnd: *mut c_void) {
    let mut data: NotifyIconDataW = unsafe { std::mem::zeroed() };
    data.cb_size = std::mem::size_of::<NotifyIconDataW>() as u32;
    data.hwnd = hwnd;
    data.u_id = 1;
    data.u_flags = NIF_TIP;
    write_tip(&mut data);
    // SAFETY: hwnd and data are valid for the call.
    unsafe {
        let _ = Shell_NotifyIconW(0x0001, &mut data); // NIM_MODIFY
    }
}

fn show_menu(hwnd: *mut c_void) {
    let running = RUNNING.load(Ordering::Relaxed);
    // SAFETY: menus and wide strings are valid for the calls below.
    unsafe {
        let menu = CreatePopupMenu();
        if menu.is_null() {
            return;
        }
        let start = wide(if running { "Pause" } else { "Start" });
        let skip = wide("Skip");
        let show = wide("Show window");
        let exit = wide("Exit");
        AppendMenuW(menu, MF_STRING, ID_START_PAUSE, start.as_ptr());
        AppendMenuW(menu, MF_STRING, ID_SKIP, skip.as_ptr());
        AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
        AppendMenuW(menu, MF_STRING, ID_SHOW, show.as_ptr());
        AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
        AppendMenuW(menu, MF_STRING, ID_EXIT, exit.as_ptr());

        let mut point = Point { x: 0, y: 0 };
        GetCursorPos(&mut point);
        // The foreground call is needed so the menu closes when the user
        // clicks elsewhere. Source: Microsoft docs for TrackPopupMenu.
        SetForegroundWindow(hwnd);
        TrackPopupMenu(
            menu,
            TPM_RIGHTBUTTON,
            point.x,
            point.y,
            0,
            hwnd,
            std::ptr::null_mut(),
        );
        PostMessageW(hwnd, WM_NULL, 0, 0);
        DestroyMenu(menu);
    }
}
