mod alert;
mod timer;
mod topmost;

use std::time::Duration;

use gpui::{
    App, AppContext, Bounds, ClickEvent, Context, InteractiveElement, IntoElement, ParentElement,
    QuitMode, Render, StatefulInteractiveElement, Styled, TaskExt, TitlebarOptions, Window,
    WindowBounds, WindowOptions, div, px, rgb, size,
};
use gpui_platform::application;
use timer::{Phase, Timer, TimerConfig};

const BACKGROUND: u32 = 0x1e1e2e;
const TEXT: u32 = 0xcdd6f4;
const BUTTON: u32 = 0x313244;
const BUTTON_HOVER: u32 = 0x45475a;

/// A number field on the settings screen.
#[derive(Clone, Copy)]
enum Field {
    Work,
    ShortBreak,
    LongBreak,
    LongBreakAfter,
}

impl Field {
    /// Add `delta` to the field, kept inside a sensible range.
    fn adjust(self, config: &mut TimerConfig, delta: i64) {
        match self {
            Field::Work => config.work_secs = step_secs(config.work_secs, delta, 1, 180),
            Field::ShortBreak => {
                config.short_break_secs = step_secs(config.short_break_secs, delta, 1, 60)
            }
            Field::LongBreak => {
                config.long_break_secs = step_secs(config.long_break_secs, delta, 1, 90)
            }
            Field::LongBreakAfter => {
                config.long_break_after =
                    (config.long_break_after as i64 + delta).clamp(1, 12) as u32
            }
        }
    }
}

fn step_secs(secs: u64, delta: i64, min_mins: i64, max_mins: i64) -> u64 {
    let mins = (secs / 60) as i64;
    (mins + delta).clamp(min_mins, max_mins) as u64 * 60
}

/// The root view: the timer screen or the settings screen.
struct Pomotrax {
    timer: Timer,
    show_settings: bool,
    always_on_top: bool,
}

impl Pomotrax {
    fn new(cx: &mut Context<Self>) -> Self {
        // One clock ticks once a second. It sleeps when the timer is paused,
        // so the app does not draw every frame.
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_secs(1)).await;
                let updated = this.update(cx, |view, cx| {
                    if view.timer.is_running() {
                        if let Some(finished) = view.timer.tick(1) {
                            view.alert(finished);
                        }
                        cx.notify();
                    }
                });
                if updated.is_err() {
                    // The view is gone, so the window is closed. Stop the clock.
                    return;
                }
            }
        })
        .detach();

        Self {
            timer: Timer::new(TimerConfig::default()),
            show_settings: false,
            always_on_top: true,
        }
    }

    fn change_field(&mut self, field: Field, delta: i64) {
        let mut config = self.timer.config();
        field.adjust(&mut config, delta);
        self.timer.set_config(config);
    }

    fn alert(&self, finished: Phase) {
        let (title, text) = alert_text(finished, self.timer.phase(), self.timer.is_running());
        alert::play_sound();
        let _ = alert::notify(title, text);
    }

    fn toggle_auto_start(&mut self) {
        let mut config = self.timer.config();
        config.auto_start = !config.auto_start;
        self.timer.set_config(config);
    }

    fn toggle_always_on_top(&mut self, window: &mut Window) {
        self.always_on_top = !self.always_on_top;
        topmost::set_always_on_top(window, self.always_on_top);
    }

    fn timer_view(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let start_label = if self.timer.is_running() {
            "Pause"
        } else {
            "Start"
        };

        div()
            .size_full()
            .flex()
            .flex_col()
            .justify_center()
            .items_center()
            .gap_4()
            .child(
                div()
                    .text_sm()
                    .text_color(rgb(TEXT))
                    .child(self.timer.phase().label()),
            )
            .child(
                div()
                    .text_3xl()
                    .text_color(rgb(TEXT))
                    .child(self.timer.formatted_remaining()),
            )
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(
                        button("start-pause", start_label, cx.listener(|view, _, _, cx| {
                            view.timer.toggle();
                            cx.notify();
                        }))
                    )
                    .child(
                        button("skip", "Skip", cx.listener(|view, _, _, cx| {
                            view.timer.skip();
                            cx.notify();
                        }))
                    ),
            )
            .child(
                button("open-settings", "Settings", cx.listener(|view, _, _, cx| {
                    view.show_settings = true;
                    cx.notify();
                }))
            )
    }

    fn settings_view(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let config = self.timer.config();

        div()
            .size_full()
            .flex()
            .flex_col()
            .gap_2()
            .p_4()
            .child(
                div()
                    .text_lg()
                    .text_color(rgb(TEXT))
                    .child("Settings"),
            )
            .child(stepper_row(
                "work-minus",
                "work-plus",
                "Work",
                format!("{} min", config.work_secs / 60),
                cx.listener(|view, _, _, cx| {
                    view.change_field(Field::Work, -1);
                    cx.notify();
                }),
                cx.listener(|view, _, _, cx| {
                    view.change_field(Field::Work, 1);
                    cx.notify();
                }),
            ))
            .child(stepper_row(
                "short-minus",
                "short-plus",
                "Short break",
                format!("{} min", config.short_break_secs / 60),
                cx.listener(|view, _, _, cx| {
                    view.change_field(Field::ShortBreak, -1);
                    cx.notify();
                }),
                cx.listener(|view, _, _, cx| {
                    view.change_field(Field::ShortBreak, 1);
                    cx.notify();
                }),
            ))
            .child(stepper_row(
                "long-minus",
                "long-plus",
                "Long break",
                format!("{} min", config.long_break_secs / 60),
                cx.listener(|view, _, _, cx| {
                    view.change_field(Field::LongBreak, -1);
                    cx.notify();
                }),
                cx.listener(|view, _, _, cx| {
                    view.change_field(Field::LongBreak, 1);
                    cx.notify();
                }),
            ))
            .child(stepper_row(
                "after-minus",
                "after-plus",
                "Long break after",
                format!("{} work periods", config.long_break_after),
                cx.listener(|view, _, _, cx| {
                    view.change_field(Field::LongBreakAfter, -1);
                    cx.notify();
                }),
                cx.listener(|view, _, _, cx| {
                    view.change_field(Field::LongBreakAfter, 1);
                    cx.notify();
                }),
            ))
            .child(toggle_row(
                "auto-start-toggle",
                "Auto-start next period",
                config.auto_start,
                cx.listener(|view, _, _, cx| {
                    view.toggle_auto_start();
                    cx.notify();
                }),
            ))
            .child(toggle_row(
                "on-top-toggle",
                "Always on top",
                self.always_on_top,
                cx.listener(|view, _, window, cx| {
                    view.toggle_always_on_top(window);
                    cx.notify();
                }),
            ))
            .child(
                button("close-settings", "Back", cx.listener(|view, _, _, cx| {
                    view.show_settings = false;
                    cx.notify();
                }))
            )
    }
}

impl Render for Pomotrax {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let content = if self.show_settings {
            self.settings_view(cx).into_any_element()
        } else {
            self.timer_view(cx).into_any_element()
        };
        div().size_full().bg(rgb(BACKGROUND)).child(content)
    }
}

/// Title and text for the notification when `finished` ends and `next` begins.
fn alert_text(finished: Phase, next: Phase, auto_started: bool) -> (&'static str, &'static str) {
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

fn button(
    id: &'static str,
    label: &'static str,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .px_4()
        .py_2()
        .rounded_md()
        .bg(rgb(BUTTON))
        .hover(|style| style.bg(rgb(BUTTON_HOVER)))
        .cursor_pointer()
        .text_color(rgb(TEXT))
        .text_sm()
        .on_click(on_click)
        .child(label)
}

fn stepper_row(
    minus_id: &'static str,
    plus_id: &'static str,
    label: &'static str,
    value: String,
    on_minus: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    on_plus: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .w_full()
        .flex()
        .items_center()
        .justify_between()
        .child(div().text_sm().text_color(rgb(TEXT)).child(label))
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(small_button(minus_id, "-", on_minus))
                .child(
                    div()
                        .min_w(px(96.0))
                        .text_sm()
                        .text_color(rgb(TEXT))
                        .child(value),
                )
                .child(small_button(plus_id, "+", on_plus)),
        )
}

fn toggle_row(
    id: &'static str,
    label: &'static str,
    on: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .w_full()
        .flex()
        .items_center()
        .justify_between()
        .child(div().text_sm().text_color(rgb(TEXT)).child(label))
        .child(small_button(id, if on { "On" } else { "Off" }, on_click))
}

fn small_button(
    id: &'static str,
    label: &'static str,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .px_2()
        .py_1()
        .rounded_md()
        .bg(rgb(BUTTON))
        .hover(|style| style.bg(rgb(BUTTON_HOVER)))
        .cursor_pointer()
        .text_sm()
        .text_color(rgb(TEXT))
        .on_click(on_click)
        .child(label)
}

fn main() {
    application()
        // Quit the app when its only window is closed.
        .with_quit_mode(QuitMode::LastWindowClosed)
        .run(|cx: &mut App| {
            let bounds = Bounds::centered(None, size(px(360.0), px(340.0)), cx);
            cx.open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    titlebar: Some(TitlebarOptions {
                        title: Some("Pomotrax".into()),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
                |window, cx| {
                    // The decisions file says: always on top by default.
                    topmost::set_always_on_top(window, true);
                    cx.new(Pomotrax::new)
                },
            )
            .detach_and_log_err(cx);
            cx.activate(true);
        });
}
