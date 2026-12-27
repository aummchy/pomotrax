//! Color tokens for the light and dark themes.

use gpui::{Rgba, rgb};

use crate::timer::Phase;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThemeMode {
    Dark,
    Light,
}

#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub background: Rgba,
    pub surface: Rgba,
    pub surface_hover: Rgba,
    pub surface_pressed: Rgba,
    pub border: Rgba,
    pub text: Rgba,
    pub muted: Rgba,
    pub on_accent: Rgba,
    pub accent: Rgba,
    pub track: Rgba,
    pub work: Rgba,
    pub short_break: Rgba,
    pub long_break: Rgba,
}

impl Palette {
    pub fn for_mode(mode: ThemeMode) -> Self {
        match mode {
            ThemeMode::Dark => Self {
                background: rgb(0x0f111a),
                surface: rgb(0x181b28),
                surface_hover: rgb(0x222638),
                surface_pressed: rgb(0x2b3045),
                border: rgb(0x2a2f45),
                text: rgb(0xf1f5f9),
                muted: rgb(0x94a3b8),
                on_accent: rgb(0x0b0e14),
                accent: rgb(0x38bdf8),
                track: rgb(0x252a3d),
                work: rgb(0xfb7185),
                short_break: rgb(0x34d399),
                long_break: rgb(0x60a5fa),
            },
            ThemeMode::Light => Self {
                background: rgb(0xf8fafc),
                surface: rgb(0xffffff),
                surface_hover: rgb(0xf1f5f9),
                surface_pressed: rgb(0xe2e8f0),
                border: rgb(0xcbd5e1),
                text: rgb(0x0f172a),
                muted: rgb(0x475569),
                on_accent: rgb(0xffffff),
                accent: rgb(0x0284c7),
                track: rgb(0xe2e8f0),
                work: rgb(0xe11d48),
                short_break: rgb(0x059669),
                long_break: rgb(0x2563eb),
            },
        }
    }

    pub fn phase_accent(self, phase: Phase) -> Rgba {
        match phase {
            Phase::Work => self.work,
            Phase::ShortBreak => self.short_break,
            Phase::LongBreak => self.long_break,
        }
    }
}
