//! UI views and reusable widgets for Pomotrax.

mod config_view;
mod history_view;
mod settings_view;
pub mod style;
mod timer_view;
mod todo_view;
pub mod widgets;

use crate::timer::Phase;

pub(crate) fn format_hours_mins(mins: u64) -> String {
    if mins >= 60 {
        format!("{}h {}m", mins / 60, mins % 60)
    } else {
        format!("{mins}m")
    }
}

/// Title and text for the notification when `finished` ends and `next` begins.
pub(crate) fn alert_text(
    finished: Phase,
    next: Phase,
    auto_started: bool,
) -> (&'static str, &'static str) {
    let title = match finished {
        Phase::Work => "Work finished",
        Phase::ShortBreak | Phase::LongBreak => "Break finished",
    };
    let text = match (next, auto_started) {
        (Phase::Work, true) => "Time to work.",
        (Phase::Work, false) => "Work is ready. Press Start.",
        (Phase::ShortBreak, true) => "Take a short break.",
        (Phase::ShortBreak, false) => "Short break is ready. Press Start.",
        (Phase::LongBreak, true) => "Take a long break.",
        (Phase::LongBreak, false) => "Long break is ready. Press Start.",
    };
    (title, text)
}
