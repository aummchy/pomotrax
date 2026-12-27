//! Native Windows Save dialog for exporting history.md.

use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use std::path::PathBuf;

use gpui::Window;

use crate::topmost;

const OFN_OVERWRITEPROMPT: u32 = 0x0000_0002;
const OFN_NOCHANGEDIR: u32 = 0x0000_0008;
const OFN_PATHMUSTEXIST: u32 = 0x0000_0800;
const OFN_FILEMUSTEXIST: u32 = 0x0000_1000;

#[repr(C)]
struct OpenFileNameW {
    struct_size: u32,
    hwnd_owner: *mut core::ffi::c_void,
    instance: *mut core::ffi::c_void,
    filter: *const u16,
    custom_filter: *mut u16,
    max_custom_filter: u32,
    filter_index: u32,
    file: *mut u16,
    max_file: u32,
    file_title: *mut u16,
    max_file_title: u32,
    initial_dir: *const u16,
    title: *const u16,
    flags: u32,
    file_offset: u16,
    file_extension: u16,
    def_ext: *const u16,
    cust_data: isize,
    hook: *mut core::ffi::c_void,
    template_name: *const u16,
    reserved_ptr: *mut core::ffi::c_void,
    reserved_dw: u32,
    flags_ex: u32,
}

#[link(name = "comdlg32")]
unsafe extern "system" {
    fn GetSaveFileNameW(ofn: *mut OpenFileNameW) -> i32;
    fn GetOpenFileNameW(ofn: *mut OpenFileNameW) -> i32;
}

fn to_wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Open a Windows Save dialog and return the chosen path, if any.
pub fn save_markdown_dialog(window: &Window, default_name: &str) -> Option<PathBuf> {
    let mut buffer = [0u16; 1024];
    for (dst, src) in buffer.iter_mut().zip(default_name.encode_utf16()) {
        *dst = src;
    }

    let filter: Vec<u16> = "Markdown (*.md)\0*.md\0All files (*.*)\0*.*\0\0"
        .encode_utf16()
        .collect();
    let title = to_wide_null("Export Pomotrax history");
    let def_ext = to_wide_null("md");

    let mut ofn = OpenFileNameW {
        struct_size: std::mem::size_of::<OpenFileNameW>() as u32,
        hwnd_owner: topmost::hwnd(window).unwrap_or(std::ptr::null_mut()),
        instance: std::ptr::null_mut(),
        filter: filter.as_ptr(),
        custom_filter: std::ptr::null_mut(),
        max_custom_filter: 0,
        filter_index: 1,
        file: buffer.as_mut_ptr(),
        max_file: buffer.len() as u32,
        file_title: std::ptr::null_mut(),
        max_file_title: 0,
        initial_dir: std::ptr::null(),
        title: title.as_ptr(),
        flags: OFN_OVERWRITEPROMPT | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR,
        file_offset: 0,
        file_extension: 0,
        def_ext: def_ext.as_ptr(),
        cust_data: 0,
        hook: std::ptr::null_mut(),
        template_name: std::ptr::null(),
        reserved_ptr: std::ptr::null_mut(),
        reserved_dw: 0,
        flags_ex: 0,
    };

    // SAFETY: `ofn` and all pointers in it remain valid for the duration of the modal call.
    let ok = unsafe { GetSaveFileNameW(&mut ofn) };
    if ok == 0 {
        return None;
    }
    let len = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
    Some(PathBuf::from(OsString::from_wide(&buffer[..len])))
}

/// Open a Windows File Open dialog for selecting a `.wav` alert sound.
pub fn open_wav_dialog(window: &Window) -> Option<PathBuf> {
    let mut buffer = [0u16; 1024];
    let filter: Vec<u16> = "WAV audio (*.wav)\0*.wav\0\0".encode_utf16().collect();
    let title = to_wide_null("Choose alert sound (.wav)");
    let def_ext = to_wide_null("wav");

    let mut ofn = OpenFileNameW {
        struct_size: std::mem::size_of::<OpenFileNameW>() as u32,
        hwnd_owner: topmost::hwnd(window).unwrap_or(std::ptr::null_mut()),
        instance: std::ptr::null_mut(),
        filter: filter.as_ptr(),
        custom_filter: std::ptr::null_mut(),
        max_custom_filter: 0,
        filter_index: 1,
        file: buffer.as_mut_ptr(),
        max_file: buffer.len() as u32,
        file_title: std::ptr::null_mut(),
        max_file_title: 0,
        initial_dir: std::ptr::null(),
        title: title.as_ptr(),
        flags: OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR,
        file_offset: 0,
        file_extension: 0,
        def_ext: def_ext.as_ptr(),
        cust_data: 0,
        hook: std::ptr::null_mut(),
        template_name: std::ptr::null(),
        reserved_ptr: std::ptr::null_mut(),
        reserved_dw: 0,
        flags_ex: 0,
    };

    // SAFETY: `ofn` and all pointers in it remain valid for the duration of the modal call.
    let ok = unsafe { GetOpenFileNameW(&mut ofn) };
    if ok == 0 {
        return None;
    }
    let len = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
    Some(PathBuf::from(OsString::from_wide(&buffer[..len])))
}
