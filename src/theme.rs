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
                background: rgb(0x1e1e2e),
                surface: rgb(0x313244),
                surface_hover: rgb(0x45475a),
                surface_pressed: rgb(0x4c4f69),
                border: rgb(0x45475a),
                text: rgb(0xcdd6f4),
                muted: rgb(0xa6adc8),
                on_accent: rgb(0x1e1e2e),
                accent: rgb(0x89b4fa),
                track: rgb(0x45475a),
                work: rgb(0xf38ba8),
                short_break: rgb(0xa6e3a1),
                long_break: rgb(0x89b4fa),
            },
            ThemeMode::Light => Self {
                background: rgb(0xeff1f5),
                surface: rgb(0xffffff),
                surface_hover: rgb(0xe6e9ef),
                surface_pressed: rgb(0xdce0e8),
                border: rgb(0xccd0da),
                text: rgb(0x4c4f69),
                // Darker than the Latte muted tone so it passes contrast on the background.
                muted: rgb(0x5c6078),
                on_accent: rgb(0xffffff),
                accent: rgb(0x1e66f5),
                track: rgb(0xdce0e8),
                work: rgb(0xd20f39),
                // Darker than the Latte green so white button text passes contrast.
                short_break: rgb(0x288020),
                long_break: rgb(0x1e66f5),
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
