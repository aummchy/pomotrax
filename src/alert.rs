//! The alert at the end of a period: a sound and a Windows notification.

use std::sync::Once;

use tauri_winrt_notification::{Duration, Toast};
use windows_registry::CURRENT_USER;

const APP_ID: &str = "Pomotrax";
const SOUND: &[u8] = include_bytes!("../assets/alert.wav");

const SND_ASYNC: u32 = 0x0001;
const SND_NODEFAULT: u32 = 0x0002;
const SND_MEMORY: u32 = 0x0004;

#[link(name = "winmm")]
unsafe extern "system" {
    fn PlaySoundW(sound: *const u16, module: *mut core::ffi::c_void, flags: u32) -> i32;
}

/// Windows drops toasts for an app that has no app id. A key under the
/// current user gives the app id a name, so no installer or Start menu
/// shortcut is needed. Source:
/// https://learn.microsoft.com/en-us/windows/win32/shell/enable-desktop-toast-with-appusermodelid
fn register_app_id() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let _ = CURRENT_USER
            .create(format!(r"Software\Classes\AppUserModelId\{APP_ID}"))
            .and_then(|key| key.set_string("DisplayName", APP_ID));
    });
}

/// Play the alert sound. Returns false if Windows did not start it.
pub fn play_sound() -> bool {
    // SAFETY: with SND_MEMORY the first argument points to a complete WAV
    // file in memory. The static bytes stay valid while it plays.
    unsafe {
        PlaySoundW(
            SOUND.as_ptr().cast(),
            std::ptr::null_mut(),
            SND_MEMORY | SND_ASYNC | SND_NODEFAULT,
        ) != 0
    }
}

/// Show a Windows notification. Its own sound is off: `play_sound` makes
/// the alert sound, so the two do not play on top of each other.
pub fn notify(title: &str, text: &str) -> tauri_winrt_notification::Result<()> {
    register_app_id();
    Toast::new(APP_ID)
        .title(title)
        .text1(text)
        .sound(None)
        .duration(Duration::Short)
        .show()
}
