mod alert;
mod theme;
mod timer;
mod topmost;
mod tray;

use std::f32::consts::{FRAC_PI_2, TAU};
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

use gpui::{
    App, AppContext, Bounds, ClickEvent, Context, FontWeight, InteractiveElement, IntoElement,
    LineCap, ParentElement, PathBuilder, PathStyle, QuitMode, Render, Rgba,
    StatefulInteractiveElement, Styled, StrokeOptions, TaskExt, TitlebarOptions, Window,
    WindowBounds,
    WindowOptions, canvas, div, point, px, size,
};
use gpui_platform::application;
use theme::{Palette, ThemeMode};
use timer::{Phase, Timer, TimerConfig};
use tray::TrayEvent;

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
    theme_mode: ThemeMode,
    tray: Receiver<TrayEvent>,
    quitting: bool,
}

impl Pomotrax {
    fn new(cx: &mut Context<Self>, window: &Window, tray: Receiver<TrayEvent>) -> Self {
        // One clock runs every 100 ms: it picks up tray events at once and
        // ticks the timer once a second while it runs. It does not draw when
        // nothing changed, so a paused app stays still.
        cx.spawn_in(window, async move |this, cx| {
            let mut tenths = 0u32;
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(100))
                    .await;
                let updated = this.update_in(cx, |view, window, cx| {
                    let mut dirty = false;
                    while let Ok(event) = view.tray.try_recv() {
                        match event {
                            TrayEvent::ToggleWindow => {
                                if topmost::is_visible(window) {
                                    topmost::hide(window);
                                } else {
                                    topmost::show(window);
                                }
                            }
                            TrayEvent::StartPause => {
                                view.timer.toggle();
                                dirty = true;
                            }
                            TrayEvent::Skip => {
                                view.timer.skip();
                                dirty = true;
                            }
                            TrayEvent::Exit => {
                                view.quitting = true;
                            }
                        }
                    }
                    if view.quitting {
                        tray::stop();
                        cx.quit();
                        return false;
                    }
                    tenths += 1;
                    if tenths >= 10 {
                        tenths = 0;
                        if view.timer.is_running() {
                            if let Some(finished) = view.timer.tick(1) {
                                view.alert(finished);
                            }
                            dirty = true;
                        }
                    }
                    tray::set_running(view.timer.is_running());
                    if dirty {
                        cx.notify();
                    }
                    true
                });
                if !matches!(updated, Ok(true)) {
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
            theme_mode: ThemeMode::Dark,
            tray,
            quitting: false,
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

    fn timer_view(&self, cx: &mut Context<Self>, theme: Palette) -> impl IntoElement {
        let phase = self.timer.phase();
        let accent = theme.phase_accent(phase);
        let start_label = if self.timer.is_running() {
            "Pause"
        } else {
            "Start"
        };

        div()
            .size_full()
            .flex()
            .flex_col()
            .p_5()
            .gap_4()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(div().size(px(8.0)).rounded_full().bg(accent))
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(theme.text)
                                    .child(phase.label()),
                            ),
                    )
                    .child(ghost_button(
                        "open-settings",
                        "Settings",
                        theme,
                        cx.listener(|view, _, _, cx| {
                            view.show_settings = true;
                            cx.notify();
                        }),
                    )),
            )
            .child(
                div()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap_3()
                    .child(
                        div()
                            .relative()
                            .size(px(220.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(progress_ring(self.timer.progress(), accent, theme.track))
                            .child(
                                div()
                                    .absolute()
                                    .inset_0()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .child(
                                        div()
                                            .font_family("Consolas")
                                            .text_size(px(52.0))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(theme.text)
                                            .child(self.timer.formatted_remaining()),
                                    ),
                            ),
                    )
                    .child(cycle_dots(
                        self.timer.work_periods_done(),
                        self.timer.config().long_break_after,
                        accent,
                        theme,
                    )),
            )
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(
                        div().flex_1().child(primary_button(
                            "start-pause",
                            start_label,
                            accent,
                            theme.on_accent,
                            cx.listener(|view, _, _, cx| {
                                view.timer.toggle();
                                cx.notify();
                            }),
                        )),
                    )
                    .child(
                        div().w(px(110.0)).child(secondary_button(
                            "skip",
                            "Skip",
                            theme,
                            cx.listener(|view, _, _, cx| {
                                view.timer.skip();
                                cx.notify();
                            }),
                        )),
                    ),
            )
    }

    fn settings_view(&self, cx: &mut Context<Self>, theme: Palette) -> impl IntoElement {
        let config = self.timer.config();

        div()
            .size_full()
            .flex()
            .flex_col()
            .p_3()
            .gap_2()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(ghost_button(
                        "close-settings",
                        "← Back",
                        theme,
                        cx.listener(|view, _, _, cx| {
                            view.show_settings = false;
                            cx.notify();
                        }),
                    ))
                    .child(
                        div()
                            .text_base()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.text)
                            .child("Settings"),
                    ),
            )
            .child(section_label("Durations", theme))
            .child(
                card(theme)
                    .child(stepper_row(
                        "work-minus",
                        "work-plus",
                        "Work",
                        format!("{} min", config.work_secs / 60),
                        theme,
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
                        theme,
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
                        theme,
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
                        theme,
                        cx.listener(|view, _, _, cx| {
                            view.change_field(Field::LongBreakAfter, -1);
                            cx.notify();
                        }),
                        cx.listener(|view, _, _, cx| {
                            view.change_field(Field::LongBreakAfter, 1);
                            cx.notify();
                        }),
                    )),
            )
            .child(section_label("Behavior", theme))
            .child(
                card(theme)
                    .child(toggle_row(
                        "auto-start-toggle",
                        "Auto-start next period",
                        config.auto_start,
                        theme,
                        cx.listener(|view, _, _, cx| {
                            view.toggle_auto_start();
                            cx.notify();
                        }),
                    ))
                    .child(toggle_row(
                        "on-top-toggle",
                        "Always on top",
                        self.always_on_top,
                        theme,
                        cx.listener(|view, _, window, cx| {
                            view.toggle_always_on_top(window);
                            cx.notify();
                        }),
                    )),
            )
            .child(section_label("Appearance", theme))
            .child(
                card(theme).child(
                    div()
                        .w_full()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_sm()
                                .text_color(theme.text)
                                .child("Theme"),
                        )
                        .child(
                            div().flex().gap_1().child(
                                choice_button(
                                    "theme-dark",
                                    "Dark",
                                    self.theme_mode == ThemeMode::Dark,
                                    theme,
                                    cx.listener(|view, _, _, cx| {
                                        view.theme_mode = ThemeMode::Dark;
                                        cx.notify();
                                    }),
                                ),
                            ).child(
                                choice_button(
                                    "theme-light",
                                    "Light",
                                    self.theme_mode == ThemeMode::Light,
                                    theme,
                                    cx.listener(|view, _, _, cx| {
                                        view.theme_mode = ThemeMode::Light;
                                        cx.notify();
                                    }),
                                ),
                            ),
                        ),
                ),
            )
    }
}

impl Render for Pomotrax {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Palette::for_mode(self.theme_mode);
        let content = if self.show_settings {
            self.settings_view(cx, theme).into_any_element()
        } else {
            self.timer_view(cx, theme).into_any_element()
        };
        div().size_full().bg(theme.background).child(content)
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

/// Draw a full track and an accent arc from 12 o'clock, clockwise.
fn progress_ring(progress: f32, accent: Rgba, track: Rgba) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            let center = bounds.center();
            let radius = (bounds.size.width.min(bounds.size.height) - px(12.0)) / 2.0;
            let line_width = 10.0;

            let mut draw_arc = |fraction: f32, color: Rgba| {
                if fraction <= 0.0 {
                    return;
                }
                let steps = ((fraction * 96.0).ceil() as usize).max(2);
                let mut builder = PathBuilder::stroke(px(line_width)).with_style(
                    PathStyle::Stroke(StrokeOptions {
                        line_width,
                        line_cap: LineCap::Round,
                        ..Default::default()
                    }),
                );
                for i in 0..=steps {
                    let angle = -FRAC_PI_2
                        + fraction * TAU * (i as f32 / steps as f32);
                    let pos = point(
                        center.x + radius * angle.cos(),
                        center.y + radius * angle.sin(),
                    );
                    if i == 0 {
                        builder.move_to(pos);
                    } else {
                        builder.line_to(pos);
                    }
                }
                if let Ok(path) = builder.build() {
                    window.paint_path(path, color);
                }
            };

            draw_arc(1.0, track);
            draw_arc(progress, accent);
        },
    )
    .size_full()
}

fn cycle_dots(done: u32, every: u32, accent: Rgba, theme: Palette) -> impl IntoElement {
    let every = every.max(1) as usize;
    let filled = if done == 0 {
        0
    } else {
        ((done as usize - 1) % every) + 1
    };
    let mut row = div().flex().items_center().gap_2();
    for i in 0..every {
        row = row.child(
            div()
                .size(px(8.0))
                .rounded_full()
                .bg(if i < filled { accent } else { theme.track }),
        );
    }
    row.child(
        div()
            .ml_2()
            .text_xs()
            .text_color(theme.muted)
            .child(format!("{done} / {every}")),
    )
}

fn card(theme: Palette) -> gpui::Div {
    div()
        .w_full()
        .flex()
        .flex_col()
        .gap_1()
        .p_2()
        .rounded(px(12.0))
        .bg(theme.surface)
        .border_1()
        .border_color(theme.border)
}

fn section_label(label: &'static str, theme: Palette) -> impl IntoElement {
    div()
        .text_xs()
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(theme.muted)
        .child(label)
}

fn primary_button(
    id: &'static str,
    label: &'static str,
    accent: Rgba,
    on_accent: Rgba,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .h(px(44.0))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(12.0))
        .bg(accent)
        .hover(|style| style.opacity(0.9))
        .active(|style| style.opacity(0.8))
        .cursor_pointer()
        .text_color(on_accent)
        .text_base()
        .font_weight(FontWeight::SEMIBOLD)
        .on_click(on_click)
        .child(label)
}

fn secondary_button(
    id: &'static str,
    label: &'static str,
    theme: Palette,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .h(px(44.0))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(12.0))
        .bg(theme.surface)
        .border_1()
        .border_color(theme.border)
        .hover(move |style| style.bg(theme.surface_hover))
        .active(move |style| style.bg(theme.surface_pressed))
        .cursor_pointer()
        .text_color(theme.text)
        .text_base()
        .font_weight(FontWeight::MEDIUM)
        .on_click(on_click)
        .child(label)
}

fn ghost_button(
    id: &'static str,
    label: &'static str,
    theme: Palette,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .px_2()
        .py_1()
        .rounded(px(8.0))
        .hover(move |style| style.bg(theme.surface))
        .active(move |style| style.bg(theme.surface_hover))
        .cursor_pointer()
        .text_color(theme.muted)
        .text_sm()
        .on_click(on_click)
        .child(label)
}

fn stepper_row(
    minus_id: &'static str,
    plus_id: &'static str,
    label: &'static str,
    value: String,
    theme: Palette,
    on_minus: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    on_plus: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .w_full()
        .h(px(28.0))
        .flex()
        .items_center()
        .justify_between()
        .child(
            div()
                .text_sm()
                .text_color(theme.text)
                .child(label),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(icon_button(minus_id, "−", theme, on_minus))
                .child(
                    div()
                        .min_w(px(92.0))
                        .text_right()
                        .text_sm()
                        .text_color(theme.text)
                        .child(value),
                )
                .child(icon_button(plus_id, "+", theme, on_plus)),
        )
}

fn toggle_row(
    id: &'static str,
    label: &'static str,
    on: bool,
    theme: Palette,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .w_full()
        .h(px(28.0))
        .flex()
        .items_center()
        .justify_between()
        .child(
            div()
                .text_sm()
                .text_color(theme.text)
                .child(label),
        )
        .child(toggle_switch(id, on, theme, on_click))
}

fn toggle_switch(
    id: &'static str,
    on: bool,
    theme: Palette,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let track = if on { theme.accent } else { theme.surface_hover };
    div()
        .id(id)
        .relative()
        .w(px(40.0))
        .h(px(22.0))
        .rounded_full()
        .bg(track)
        .cursor_pointer()
        .on_click(on_click)
        .child(
            div()
                .absolute()
                .top(px(2.0))
                .left(if on { px(20.0) } else { px(2.0) })
                .size(px(18.0))
                .rounded_full()
                .bg(if on { theme.on_accent } else { theme.text }),
        )
}

fn choice_button(
    id: &'static str,
    label: &'static str,
    selected: bool,
    theme: Palette,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .px_2()
        .py_1()
        .rounded(px(8.0))
        .bg(if selected {
            theme.accent
        } else {
            theme.surface_hover
        })
        .hover(move |style| style.opacity(0.9))
        .cursor_pointer()
        .text_color(if selected {
            theme.on_accent
        } else {
            theme.text
        })
        .text_xs()
        .font_weight(FontWeight::MEDIUM)
        .on_click(on_click)
        .child(label)
}

fn icon_button(
    id: &'static str,
    label: &'static str,
    theme: Palette,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .w(px(24.0))
        .h(px(24.0))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(8.0))
        .bg(theme.surface_hover)
        .hover(move |style| style.opacity(0.85))
        .active(move |style| style.opacity(0.7))
        .cursor_pointer()
        .text_color(theme.text)
        .text_sm()
        .on_click(on_click)
        .child(label)
}

fn main() {
    // The tray thread sends events here; the UI thread picks them up.
    let (tray_sender, tray_receiver) = mpsc::channel();
    tray::start(tray_sender);

    application()
        // The close button hides the window to the tray. Only the tray menu
        // exits the app, with an explicit quit.
        .with_quit_mode(QuitMode::Explicit)
        .run(move |cx: &mut App| {
            let bounds = Bounds::centered(None, size(px(380.0), px(440.0)), cx);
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
                    // Close hides the window; the process and timer stay alive.
                    window.on_window_should_close(cx, |window, _cx| {
                        eprintln!("should_close called");
                        topmost::hide(window);
                        false
                    });
                    cx.new(|cx| Pomotrax::new(cx, window, tray_receiver))
                },
            )
            .detach_and_log_err(cx);
            cx.activate(true);
        });
}
