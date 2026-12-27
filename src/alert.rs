//! The alert at the end of a period: a sound and a Windows notification.

use std::f32::consts::TAU;
use std::path::Path;
use std::sync::{Once, OnceLock};

use tauri_winrt_notification::{Duration, Toast};
use windows_registry::CURRENT_USER;

use crate::storage::SoundKind;

const APP_ID: &str = "Pomotrax";
const CHIME_WAV: &[u8] = include_bytes!("../assets/alert.wav");

const SND_ASYNC: u32 = 0x0001;
const SND_NODEFAULT: u32 = 0x0002;
const SND_MEMORY: u32 = 0x0004;
const SND_FILENAME: u32 = 0x0002_0000;

#[link(name = "winmm")]
unsafe extern "system" {
    fn PlaySoundW(sound: *const u16, module: *mut core::ffi::c_void, flags: u32) -> i32;
}

fn register_app_id() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let _ = CURRENT_USER
            .create(format!(r"Software\Classes\AppUserModelId\{APP_ID}"))
            .and_then(|key| key.set_string("DisplayName", APP_ID));
    });
}

fn bell_wav() -> &'static [u8] {
    static WAV: OnceLock<Vec<u8>> = OnceLock::new();
    WAV.get_or_init(|| synth_wav(22_050, 0.75, |t| (t * 880.0 * TAU).sin() * (-t * 5.0).exp()))
}

fn pulse_wav() -> &'static [u8] {
    static WAV: OnceLock<Vec<u8>> = OnceLock::new();
    WAV.get_or_init(|| {
        synth_wav(22_050, 0.45, |t| {
            let env = if t < 0.14 {
                1.0 - (t / 0.14)
            } else if t > 0.22 && t < 0.38 {
                1.0 - ((t - 0.22) / 0.16)
            } else {
                0.0
            };
            (t * 660.0 * TAU).sin() * env * 0.7
        })
    })
}

fn synth_wav(sample_rate: u32, duration_secs: f32, sample_fn: impl Fn(f32) -> f32) -> Vec<u8> {
    let count = (sample_rate as f32 * duration_secs) as usize;
    let data_bytes = (count * 2) as u32;
    let mut wav = Vec::with_capacity(44 + data_bytes as usize);
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + data_bytes).to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes()); // PCM
    wav.extend_from_slice(&1u16.to_le_bytes()); // mono
    wav.extend_from_slice(&sample_rate.to_le_bytes());
    wav.extend_from_slice(&(sample_rate * 2).to_le_bytes());
    wav.extend_from_slice(&2u16.to_le_bytes());
    wav.extend_from_slice(&16u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_bytes.to_le_bytes());
    for i in 0..count {
        let t = i as f32 / sample_rate as f32;
        let s = (sample_fn(t).clamp(-1.0, 1.0) * 26000.0) as i16;
        wav.extend_from_slice(&s.to_le_bytes());
    }
    wav
}

/// Play the selected alert sound. Falls back to the built-in chime if a custom file is missing.
pub fn play_sound(kind: SoundKind, custom_path: &str) -> bool {
    if kind == SoundKind::Custom && !custom_path.is_empty() && Path::new(custom_path).exists() {
        let wide: Vec<u16> = custom_path.encode_utf16().chain(std::iter::once(0)).collect();
        // SAFETY: `wide` is null-terminated and PlaySoundW copies the path.
        return unsafe {
            PlaySoundW(
                wide.as_ptr(),
                std::ptr::null_mut(),
                SND_FILENAME | SND_ASYNC | SND_NODEFAULT,
            ) != 0
        };
    }

    let bytes = match kind {
        SoundKind::Bell => bell_wav(),
        SoundKind::Pulse => pulse_wav(),
        SoundKind::Chime | SoundKind::Custom => CHIME_WAV,
    };
    // SAFETY: `bytes` points to a static `'static` WAV buffer.
    unsafe {
        PlaySoundW(
            bytes.as_ptr().cast(),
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
