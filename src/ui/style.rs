//! Shared visual tokens: spacing, corner radii, and the clock type.

use gpui::{Pixels, px};

/// Outer padding of every full-screen view.
pub(crate) const PAGE_PADDING: f32 = 20.0;

/// Inner padding of a card. The config slider depends on this value.
pub(crate) const CARD_PADDING: f32 = 12.0;

/// Gap between groups of items and between sections.
pub(crate) const GAP_MD: f32 = 12.0;

/// Corner radii: small controls, buttons and cards.
pub(crate) const RADIUS_SM: Pixels = px(8.0);
pub(crate) const RADIUS_MD: Pixels = px(12.0);
pub(crate) const RADIUS_LG: Pixels = px(16.0);

/// One clock font for the timer. Consolas is a Windows system font with
/// fixed-width digits, so the clock does not shift as the seconds change.
pub(crate) const CLOCK_FONT: &str = "Consolas";

pub(crate) const CLOCK_SIZE: Pixels = px(50.0);
