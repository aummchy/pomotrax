//! Color tokens for the light, dark, and frosted glass themes.

use gpui::{Rgba, WindowBackgroundAppearance, rgb, rgba};

use crate::timer::Phase;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThemeMode {
    Dark,
    Light,
    Frost,
    FrostLight,
    Slate,
}

impl ThemeMode {
    /// Windows backdrop behind translucent Frost palettes; Mica samples the
    /// wallpaper once, so it costs far less GPU work than live acrylic blur.
    pub fn window_background(self) -> WindowBackgroundAppearance {
        match self {
            Self::Dark | Self::Light | Self::Slate => WindowBackgroundAppearance::Opaque,
            Self::Frost | Self::FrostLight => WindowBackgroundAppearance::MicaBackdrop,
        }
    }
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
                work: rgb(0x2dd4bf),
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
                work: rgb(0x0f766e),
                short_break: rgb(0x059669),
                long_break: rgb(0x2563eb),
            },
            ThemeMode::Frost => Self {
                // Semi-transparent layers let the Windows Mica backdrop show
                // through while keeping text readable when Mica goes neutral.
                background: rgba(0x0d1526b3),
                surface: rgba(0x1b2840d9),
                surface_hover: rgba(0x263856e6),
                surface_pressed: rgba(0x2f4563f2),
                border: rgba(0x9dc6f066),
                text: rgb(0xf4f9ff),
                muted: rgb(0xa8c2dc),
                on_accent: rgb(0x07111f),
                accent: rgb(0x7dd3fc),
                track: rgba(0x355075b3),
                work: rgb(0x5eead4),
                short_break: rgb(0x6ee7b7),
                long_break: rgb(0x93c5fd),
            },
            ThemeMode::FrostLight => Self {
                // Icy light glass: translucent layers over Mica with dark text.
                background: rgba(0xeaf3ffb3),
                surface: rgba(0xf7fbffe0),
                surface_hover: rgba(0xe8f1fbeb),
                surface_pressed: rgba(0xd9e8f7f2),
                border: rgba(0x6f96c266),
                text: rgb(0x102033),
                muted: rgb(0x4b647d),
                on_accent: rgb(0xffffff),
                accent: rgb(0x0284c7),
                track: rgba(0xb7d2ec99),
                work: rgb(0x0f766e),
                short_break: rgb(0x059669),
                long_break: rgb(0x2563eb),
            },
            ThemeMode::Slate => Self {
                // Opaque Nord-inspired slate: calm, low-glare dark theme.
                background: rgb(0x2e3440),
                surface: rgb(0x3b4252),
                surface_hover: rgb(0x434c5e),
                surface_pressed: rgb(0x4c566a),
                border: rgb(0x4c566a),
                text: rgb(0xeceff4),
                muted: rgb(0xaeb7c7),
                on_accent: rgb(0x2e3440),
                accent: rgb(0x88c0d0),
                track: rgb(0x4c566a),
                work: rgb(0xd08770),
                short_break: rgb(0xa3be8c),
                long_break: rgb(0x81a1c1),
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

/// Background picture for the Dark theme.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Background {
    Midnight,
    Dots,
    Aurora,
    Bokeh,
    Topographic,
}

impl Background {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Midnight => "midnight",
            Self::Dots => "dots",
            Self::Aurora => "aurora",
            Self::Bokeh => "bokeh",
            Self::Topographic => "topographic",
        }
    }

    pub fn from_str(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "midnight" => Some(Self::Midnight),
            "dots" => Some(Self::Dots),
            "aurora" => Some(Self::Aurora),
            "bokeh" => Some(Self::Bokeh),
            "topographic" => Some(Self::Topographic),
            _ => None,
        }
    }
}

/// Decode each background once and share it across renders.
pub fn background_image(background: Background) -> std::sync::Arc<gpui::Image> {
    static IMAGES: std::sync::OnceLock<[std::sync::Arc<gpui::Image>; 5]> =
        std::sync::OnceLock::new();
    let all = IMAGES.get_or_init(|| {
        let load = |bytes: &[u8]| {
            std::sync::Arc::new(gpui::Image::from_bytes(
                gpui::ImageFormat::Png,
                bytes.to_vec(),
            ))
        };
        [
            load(include_bytes!("../assets/midnight-navy.png")),
            load(include_bytes!("../assets/background-dots.png")),
            load(include_bytes!("../assets/background-aurora.png")),
            load(include_bytes!("../assets/background-bokeh.png")),
            load(include_bytes!("../assets/background-topographic.png")),
        ]
    });
    match background {
        Background::Midnight => all[0].clone(),
        Background::Dots => all[1].clone(),
        Background::Aurora => all[2].clone(),
        Background::Bokeh => all[3].clone(),
        Background::Topographic => all[4].clone(),
    }
}
