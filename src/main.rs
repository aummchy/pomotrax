mod alert;
mod dialog;
mod storage;
mod theme;
mod timer;
mod topmost;
mod tray;

use std::f32::consts::{FRAC_PI_2, TAU};
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

use gpui::{
    App, AppContext, Bounds, ClickEvent, Context, FocusHandle, Focusable, FontWeight,
    InteractiveElement, IntoElement, KeyDownEvent, LineCap, MouseButton, ParentElement,
    PathBuilder, PathStyle, QuitMode, Render, Rgba, StatefulInteractiveElement, Styled,
    StrokeOptions, TaskExt, Window, WindowBounds, WindowOptions, canvas, div, point,
    prelude::FluentBuilder, px, size,
};
use gpui_platform::application;
use storage::{AppSettings, HistoryEntry, SoundKind};
use theme::{Palette, ThemeMode};
use timer::{Phase, Timer, TimerConfig};
use tray::TrayEvent;

const FULL_WIDTH: f32 = 460.0;
const FULL_HEIGHT: f32 = 580.0;
const COMPACT_WIDTH: f32 = 286.0;
const COMPACT_HEIGHT: f32 = 76.0;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Screen {
    Timer,
    Settings,
    History,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum EditTarget {
    Clock,
    FocusLabel,
    Field(Field),
}

/// A number field on the settings screen.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Field {
    Work,
    ShortBreak,
    LongBreak,
    LongBreakAfter,
}

impl Field {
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

    fn set_value(self, config: &mut TimerConfig, val: u64) {
        match self {
            Field::Work => config.work_secs = val.clamp(1, 180) * 60,
            Field::ShortBreak => config.short_break_secs = val.clamp(1, 60) * 60,
            Field::LongBreak => config.long_break_secs = val.clamp(1, 90) * 60,
            Field::LongBreakAfter => config.long_break_after = (val as u32).clamp(1, 12),
        }
    }
}

fn step_secs(secs: u64, delta: i64, min_mins: i64, max_mins: i64) -> u64 {
    let mins = (secs / 60) as i64;
    (mins + delta).clamp(min_mins, max_mins) as u64 * 60
}

struct Pomotrax {
    timer: Timer,
    screen: Screen,
    compact: bool,
    always_on_top: bool,
    sound_enabled: bool,
    sound_kind: SoundKind,
    custom_sound_path: String,
    global_hotkey: bool,
    theme_mode: ThemeMode,
    history: Vec<HistoryEntry>,
    focus_label: String,
    editing: Option<EditTarget>,
    edit_buffer: String,
    export_note: Option<String>,
    focus_handle: FocusHandle,
    tray: Receiver<TrayEvent>,
    quitting: bool,
}

impl Focusable for Pomotrax {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Pomotrax {
    fn new(
        cx: &mut Context<Self>,
        window: &Window,
        tray: Receiver<TrayEvent>,
        settings: AppSettings,
    ) -> Self {
        // One 100 ms loop handles tray events promptly and ticks the timer once per second.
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
                            let finished_secs = view.timer.total_secs();
                            if let Some(finished) = view.timer.tick(1) {
                                storage::append_history(finished, finished_secs, &view.focus_label);
                                view.history = storage::load_history();
                                view.alert(finished);
                            }
                            dirty = true;
                        }
                    }
                    tray::set_running(view.timer.is_running());
                    tray::set_tooltip(&format!(
                        "Pomotrax — {} · {}",
                        view.timer.phase().label(),
                        view.timer.formatted_remaining()
                    ));
                    if dirty {
                        topmost::set_taskbar_progress(
                            window,
                            view.timer.progress(),
                            view.timer.is_running(),
                        );
                        cx.notify();
                    }
                    true
                });
                if !matches!(updated, Ok(true)) {
                    return;
                }
            }
        })
        .detach();

        topmost::set_taskbar_progress(window, 0.0, false);
        tray::set_global_hotkey(settings.global_hotkey);

        Self {
            timer: Timer::new(settings.config),
            screen: Screen::Timer,
            compact: false,
            always_on_top: settings.always_on_top,
            sound_enabled: settings.sound_enabled,
            sound_kind: settings.sound_kind,
            custom_sound_path: settings.custom_sound_path,
            global_hotkey: settings.global_hotkey,
            theme_mode: settings.theme,
            history: storage::load_history(),
            focus_label: String::new(),
            editing: None,
            edit_buffer: String::new(),
            export_note: None,
            focus_handle: cx.focus_handle(),
            tray,
            quitting: false,
        }
    }

    fn save_settings(&self) {
        storage::save_settings(&AppSettings {
            config: self.timer.config(),
            always_on_top: self.always_on_top,
            sound_enabled: self.sound_enabled,
            sound_kind: self.sound_kind,
            custom_sound_path: self.custom_sound_path.clone(),
            global_hotkey: self.global_hotkey,
            theme: self.theme_mode,
        });
    }

    fn change_field(&mut self, field: Field, delta: i64) {
        let mut config = self.timer.config();
        field.adjust(&mut config, delta);
        self.timer.set_config(config);
        self.save_settings();
    }

    fn apply_preset(&mut self, work_min: u64, short_min: u64) {
        let mut config = self.timer.config();
        config.work_secs = work_min * 60;
        config.short_break_secs = short_min * 60;
        self.timer.set_config(config);
        self.editing = None;
        self.save_settings();
    }

    fn toggle_auto_start(&mut self) {
        let mut config = self.timer.config();
        config.auto_start = !config.auto_start;
        self.timer.set_config(config);
        self.save_settings();
    }

    fn toggle_always_on_top(&mut self, window: &mut Window) {
        self.always_on_top = !self.always_on_top;
        topmost::set_always_on_top(window, self.always_on_top);
        self.save_settings();
    }

    fn toggle_sound(&mut self) {
        self.sound_enabled = !self.sound_enabled;
        self.save_settings();
    }

    fn toggle_global_hotkey(&mut self) {
        self.global_hotkey = !self.global_hotkey;
        tray::set_global_hotkey(self.global_hotkey);
        self.save_settings();
    }

    fn set_sound_kind(&mut self, kind: SoundKind) {
        self.sound_kind = kind;
        self.save_settings();
    }

    fn toggle_theme(&mut self) {
        self.theme_mode = match self.theme_mode {
            ThemeMode::Dark => ThemeMode::Light,
            ThemeMode::Light => ThemeMode::Dark,
        };
        self.save_settings();
    }

    fn toggle_compact(&mut self, window: &mut Window) {
        self.compact = !self.compact;
        self.editing = None;
        if self.compact {
            self.screen = Screen::Timer;
            window.resize(size(px(COMPACT_WIDTH), px(COMPACT_HEIGHT)));
        } else {
            window.resize(size(px(FULL_WIDTH), px(FULL_HEIGHT)));
        }
    }

    fn reset_defaults(&mut self, window: &mut Window) {
        let defaults = AppSettings::default();
        self.timer.set_config(defaults.config);
        self.always_on_top = defaults.always_on_top;
        self.sound_enabled = defaults.sound_enabled;
        self.sound_kind = defaults.sound_kind;
        self.custom_sound_path = defaults.custom_sound_path;
        self.global_hotkey = defaults.global_hotkey;
        self.theme_mode = defaults.theme;
        topmost::set_always_on_top(window, self.always_on_top);
        tray::set_global_hotkey(self.global_hotkey);
        self.editing = None;
        self.save_settings();
    }

    fn start_edit(&mut self, target: EditTarget, initial: u64) {
        self.editing = Some(target);
        self.edit_buffer = initial.to_string();
    }

    fn commit_edit(&mut self) {
        let Some(target) = self.editing.take() else {
            return;
        };
        if target == EditTarget::FocusLabel {
            self.focus_label = self.edit_buffer.trim().to_string();
            self.edit_buffer.clear();
            return;
        }
        if let Ok(val) = self.edit_buffer.parse::<u64>() {
            match target {
                EditTarget::Clock => {
                    self.timer.set_current_minutes(val);
                    self.save_settings();
                }
                EditTarget::Field(field) => {
                    let mut config = self.timer.config();
                    field.set_value(&mut config, val);
                    self.timer.set_config(config);
                    self.save_settings();
                }
                EditTarget::FocusLabel => {}
            }
        }
        self.edit_buffer.clear();
    }

    fn cancel_edit(&mut self) {
        self.editing = None;
        self.edit_buffer.clear();
    }

    fn handle_key_down(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = event.keystroke.key.as_str();
        let ctrl = event.keystroke.modifiers.control;

        if let Some(target) = self.editing {
            match key {
                "enter" => self.commit_edit(),
                "escape" => self.cancel_edit(),
                "backspace" => {
                    self.edit_buffer.pop();
                }
                _ if target == EditTarget::FocusLabel => {
                    if let Some(ch) = event.keystroke.key_char.as_deref() {
                        if self.edit_buffer.len() < 40 && !ch.chars().any(|c| c.is_control()) {
                            self.edit_buffer.push_str(ch);
                        }
                    } else if key == "space" && self.edit_buffer.len() < 40 {
                        self.edit_buffer.push(' ');
                    }
                }
                k if k.len() == 1 && k.chars().all(|c| c.is_ascii_digit()) => {
                    if self.edit_buffer.len() < 3 {
                        self.edit_buffer.push_str(k);
                    }
                }
                _ => {}
            }
            cx.notify();
            return;
        }

        if ctrl && key == "m" {
            self.toggle_compact(window);
            cx.notify();
            return;
        }
        if ctrl && key == "t" {
            self.toggle_theme();
            cx.notify();
            return;
        }

        match key {
            "space" if self.screen == Screen::Timer => {
                self.timer.toggle();
                cx.notify();
            }
            "s" if self.screen == Screen::Timer => {
                self.timer.skip();
                cx.notify();
            }
            "r" if self.screen == Screen::Timer => {
                self.timer.reset();
                cx.notify();
            }
            "escape" => {
                if self.compact {
                    self.toggle_compact(window);
                } else if self.screen != Screen::Timer {
                    self.screen = Screen::Timer;
                }
                cx.notify();
            }
            _ => {}
        }
    }

    fn alert(&self, finished: Phase) {
        let (title, text) = alert_text(finished, self.timer.phase(), self.timer.is_running());
        if self.sound_enabled {
            alert::play_sound(self.sound_kind, &self.custom_sound_path);
        }
        let _ = alert::notify(title, text);
    }

    fn compact_view(&self, cx: &mut Context<Self>, theme: Palette) -> impl IntoElement {
        let phase = self.timer.phase();
        let accent = theme.phase_accent(phase);
        let progress = self.timer.progress();
        let toggle_icon = if self.timer.is_running() { "⏸" } else { "▶" };

        div()
            .id("compact-root")
            .size_full()
            .flex()
            .flex_col()
            .justify_between()
            .bg(theme.background)
            .child(
                div()
                    .flex_1()
                    .px_3()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .id("mini-drag")
                            .flex_1()
                            .h_full()
                            .flex()
                            .items_center()
                            .gap_2()
                            .cursor_grab()
                            .on_mouse_down(MouseButton::Left, |_, window, _| {
                                topmost::start_window_drag(window);
                            })
                            .child(div().size(px(10.0)).rounded_full().bg(accent))
                            .child(
                                div()
                                    .font_family("Consolas")
                                    .text_size(px(26.0))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(theme.text)
                                    .child(self.timer.formatted_remaining()),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1()
                            .child(icon_button(
                                "mini-toggle",
                                toggle_icon,
                                theme,
                                cx.listener(|view, _, _, cx| {
                                    view.timer.toggle();
                                    cx.notify();
                                }),
                            ))
                            .child(icon_button(
                                "mini-skip",
                                "⏭",
                                theme,
                                cx.listener(|view, _, _, cx| {
                                    view.timer.skip();
                                    cx.notify();
                                }),
                            ))
                            .child(icon_button(
                                "mini-expand",
                                "↗",
                                theme,
                                cx.listener(|view, _, window, cx| {
                                    view.toggle_compact(window);
                                    cx.notify();
                                }),
                            ))
                            .child(icon_button(
                                "mini-hide",
                                "×",
                                theme,
                                |_, window, _| {
                                    topmost::hide(window);
                                },
                            )),
                    ),
            )
            .child(
                div().w_full().h(px(4.0)).bg(theme.track).child(
                    div()
                        .h_full()
                        .w(px(COMPACT_WIDTH * progress))
                        .bg(accent),
                ),
            )
    }

    fn timer_view(&self, cx: &mut Context<Self>, theme: Palette) -> impl IntoElement {
        let phase = self.timer.phase();
        let accent = theme.phase_accent(phase);
        let config = self.timer.config();
        let running = self.timer.is_running();
        let start_label = if running { "Pause" } else { "Start" };
        let theme_label = match self.theme_mode {
            ThemeMode::Dark => "Light",
            ThemeMode::Light => "Dark",
        };
        let forecast = if running {
            format!("Ends at {}", storage::finish_time_hhmm(self.timer.remaining_secs()))
        } else {
            format!("Paused · {} min · Click clock to edit", self.timer.total_secs() / 60)
        };

        let is_editing_focus = self.editing == Some(EditTarget::FocusLabel);
        let focus_text = if is_editing_focus {
            if self.edit_buffer.is_empty() {
                "Type focus label… (Enter)".to_string()
            } else {
                format!("{}|", self.edit_buffer)
            }
        } else if self.focus_label.is_empty() {
            "Working on… (optional)".to_string()
        } else {
            self.focus_label.clone()
        };

        let is_editing_clock = self.editing == Some(EditTarget::Clock);
        let clock_display = if is_editing_clock {
            if self.edit_buffer.is_empty() {
                "__ min".to_string()
            } else {
                format!("{} min", self.edit_buffer)
            }
        } else {
            self.timer.formatted_remaining()
        };

        let work_mins = config.work_secs / 60;
        let short_mins = config.short_break_secs / 60;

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
                            .id("full-drag")
                            .flex_1()
                            .flex()
                            .items_center()
                            .cursor_grab()
                            .on_mouse_down(MouseButton::Left, |_, window, _| {
                                topmost::start_window_drag(window);
                            })
                            .child(
                                div()
                                    .px_3()
                                    .py_1()
                                    .rounded_full()
                                    .bg(theme.surface)
                                    .border_1()
                                    .border_color(theme.border)
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(div().size(px(8.0)).rounded_full().bg(accent))
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(theme.text)
                                            .child(phase.label()),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1()
                            .child(ghost_button(
                                "open-compact",
                                "Mini",
                                theme,
                                cx.listener(|view, _, window, cx| {
                                    view.toggle_compact(window);
                                    cx.notify();
                                }),
                            ))
                            .child(ghost_button(
                                "open-history",
                                "History",
                                theme,
                                cx.listener(|view, _, _, cx| {
                                    view.history = storage::load_history();
                                    view.export_note = None;
                                    view.screen = Screen::History;
                                    cx.notify();
                                }),
                            ))
                            .child(ghost_button(
                                "quick-theme",
                                theme_label,
                                theme,
                                cx.listener(|view, _, _, cx| {
                                    view.toggle_theme();
                                    cx.notify();
                                }),
                            ))
                            .child(ghost_button(
                                "open-settings",
                                "Settings",
                                theme,
                                cx.listener(|view, _, _, cx| {
                                    view.editing = None;
                                    view.screen = Screen::Settings;
                                    cx.notify();
                                }),
                            ))
                            .child(ghost_button(
                                "hide-to-tray",
                                "×",
                                theme,
                                |_, window, _| {
                                    topmost::hide(window);
                                },
                            )),
                    ),
            )
            .child(
                div()
                    .id("focus-label-pill")
                    .w_full()
                    .px_3()
                    .py_1()
                    .rounded(px(10.0))
                    .bg(theme.surface)
                    .border_1()
                    .border_color(if is_editing_focus { accent } else { theme.border })
                    .cursor_pointer()
                    .text_center()
                    .text_xs()
                    .text_color(if is_editing_focus || !self.focus_label.is_empty() {
                        theme.text
                    } else {
                        theme.muted
                    })
                    .on_click(cx.listener(|view, _, _, cx| {
                        view.editing = Some(EditTarget::FocusLabel);
                        view.edit_buffer = view.focus_label.clone();
                        cx.notify();
                    }))
                    .child(focus_text),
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
                            .size(px(244.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(progress_ring(self.timer.progress(), accent, theme.track))
                            .child(
                                div()
                                    .id("clock-edit-trigger")
                                    .absolute()
                                    .inset_0()
                                    .flex()
                                    .flex_col()
                                    .items_center()
                                    .justify_center()
                                    .cursor_pointer()
                                    .on_click(cx.listener(|view, _, _, cx| {
                                        let mins = (view.timer.remaining_secs() / 60).max(1);
                                        view.start_edit(EditTarget::Clock, mins);
                                        cx.notify();
                                    }))
                                    .child(
                                        div()
                                            .font_family("Consolas")
                                            .text_size(if is_editing_clock { px(34.0) } else { px(56.0) })
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(if is_editing_clock { accent } else { theme.text })
                                            .child(clock_display),
                                    )
                                    .when(is_editing_clock, |el| {
                                        el.child(
                                            div()
                                                .text_xs()
                                                .text_color(theme.muted)
                                                .child("Enter to apply · Esc to cancel"),
                                        )
                                    }),
                            ),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.muted)
                            .child(forecast),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(nudge_button(
                                "nudge-m5",
                                "−5m",
                                theme,
                                cx.listener(|view, _, _, cx| {
                                    view.timer.adjust_remaining_mins(-5);
                                    cx.notify();
                                }),
                            ))
                            .child(nudge_button(
                                "nudge-m1",
                                "−1m",
                                theme,
                                cx.listener(|view, _, _, cx| {
                                    view.timer.adjust_remaining_mins(-1);
                                    cx.notify();
                                }),
                            ))
                            .child(nudge_button(
                                "nudge-p1",
                                "+1m",
                                theme,
                                cx.listener(|view, _, _, cx| {
                                    view.timer.adjust_remaining_mins(1);
                                    cx.notify();
                                }),
                            ))
                            .child(nudge_button(
                                "nudge-p5",
                                "+5m",
                                theme,
                                cx.listener(|view, _, _, cx| {
                                    view.timer.adjust_remaining_mins(5);
                                    cx.notify();
                                }),
                            )),
                    )
                    .child(cycle_dots(
                        self.timer.work_periods_done(),
                        config.long_break_after,
                        accent,
                        theme,
                    )),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap_2()
                    .child(choice_button(
                        "preset-25-5",
                        "25 / 5",
                        work_mins == 25 && short_mins == 5,
                        theme,
                        cx.listener(|view, _, _, cx| {
                            view.apply_preset(25, 5);
                            cx.notify();
                        }),
                    ))
                    .child(choice_button(
                        "preset-30-1",
                        "30 / 1",
                        work_mins == 30 && short_mins == 1,
                        theme,
                        cx.listener(|view, _, _, cx| {
                            view.apply_preset(30, 1);
                            cx.notify();
                        }),
                    ))
                    .child(choice_button(
                        "preset-50-10",
                        "50 / 10",
                        work_mins == 50 && short_mins == 10,
                        theme,
                        cx.listener(|view, _, _, cx| {
                            view.apply_preset(50, 10);
                            cx.notify();
                        }),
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
                        div().w(px(88.0)).child(secondary_button(
                            "reset",
                            "Reset",
                            theme,
                            cx.listener(|view, _, _, cx| {
                                view.timer.reset();
                                cx.notify();
                            }),
                        )),
                    )
                    .child(
                        div().w(px(88.0)).child(secondary_button(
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

    fn field_value_text(&self, field: Field, current_val: u64, unit: &str) -> String {
        if self.editing == Some(EditTarget::Field(field)) {
            if self.edit_buffer.is_empty() {
                format!("_ {unit}")
            } else {
                format!("{} {unit}", self.edit_buffer)
            }
        } else {
            format!("{current_val} {unit}")
        }
    }

    fn settings_view(&self, cx: &mut Context<Self>, theme: Palette) -> impl IntoElement {
        let config = self.timer.config();

        div()
            .size_full()
            .flex()
            .flex_col()
            .p_5()
            .gap_3()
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
                            view.editing = None;
                            view.screen = Screen::Timer;
                            cx.notify();
                        }),
                    ))
                    .child(
                        div()
                            .text_base()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.text)
                            .child("Settings"),
                    )
                    .child(ghost_button(
                        "reset-defaults",
                        "Defaults",
                        theme,
                        cx.listener(|view, _, window, cx| {
                            view.reset_defaults(window);
                            cx.notify();
                        }),
                    )),
            )
            .child(section_label("Durations (click value to type)", theme))
            .child(
                card(theme)
                    .child(stepper_row(
                        "work-minus",
                        "work-val",
                        "work-plus",
                        "Work",
                        self.field_value_text(Field::Work, config.work_secs / 60, "min"),
                        self.editing == Some(EditTarget::Field(Field::Work)),
                        theme,
                        cx.listener(|view, _, _, cx| {
                            view.change_field(Field::Work, -1);
                            cx.notify();
                        }),
                        cx.listener(|view, _, _, cx| {
                            let val = view.timer.config().work_secs / 60;
                            view.start_edit(EditTarget::Field(Field::Work), val);
                            cx.notify();
                        }),
                        cx.listener(|view, _, _, cx| {
                            view.change_field(Field::Work, 1);
                            cx.notify();
                        }),
                    ))
                    .child(stepper_row(
                        "short-minus",
                        "short-val",
                        "short-plus",
                        "Short break",
                        self.field_value_text(
                            Field::ShortBreak,
                            config.short_break_secs / 60,
                            "min",
                        ),
                        self.editing == Some(EditTarget::Field(Field::ShortBreak)),
                        theme,
                        cx.listener(|view, _, _, cx| {
                            view.change_field(Field::ShortBreak, -1);
                            cx.notify();
                        }),
                        cx.listener(|view, _, _, cx| {
                            let val = view.timer.config().short_break_secs / 60;
                            view.start_edit(EditTarget::Field(Field::ShortBreak), val);
                            cx.notify();
                        }),
                        cx.listener(|view, _, _, cx| {
                            view.change_field(Field::ShortBreak, 1);
                            cx.notify();
                        }),
                    ))
                    .child(stepper_row(
                        "long-minus",
                        "long-val",
                        "long-plus",
                        "Long break",
                        self.field_value_text(
                            Field::LongBreak,
                            config.long_break_secs / 60,
                            "min",
                        ),
                        self.editing == Some(EditTarget::Field(Field::LongBreak)),
                        theme,
                        cx.listener(|view, _, _, cx| {
                            view.change_field(Field::LongBreak, -1);
                            cx.notify();
                        }),
                        cx.listener(|view, _, _, cx| {
                            let val = view.timer.config().long_break_secs / 60;
                            view.start_edit(EditTarget::Field(Field::LongBreak), val);
                            cx.notify();
                        }),
                        cx.listener(|view, _, _, cx| {
                            view.change_field(Field::LongBreak, 1);
                            cx.notify();
                        }),
                    ))
                    .child(stepper_row(
                        "after-minus",
                        "after-val",
                        "after-plus",
                        "Long break after",
                        self.field_value_text(
                            Field::LongBreakAfter,
                            config.long_break_after as u64,
                            "cycles",
                        ),
                        self.editing == Some(EditTarget::Field(Field::LongBreakAfter)),
                        theme,
                        cx.listener(|view, _, _, cx| {
                            view.change_field(Field::LongBreakAfter, -1);
                            cx.notify();
                        }),
                        cx.listener(|view, _, _, cx| {
                            let val = view.timer.config().long_break_after as u64;
                            view.start_edit(EditTarget::Field(Field::LongBreakAfter), val);
                            cx.notify();
                        }),
                        cx.listener(|view, _, _, cx| {
                            view.change_field(Field::LongBreakAfter, 1);
                            cx.notify();
                        }),
                    )),
            )
            .child(section_label("Behavior & Alerts", theme))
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
                    ))
                    .child(toggle_row(
                        "hotkey-toggle",
                        "Global hotkey (Ctrl+Alt+Space)",
                        self.global_hotkey,
                        theme,
                        cx.listener(|view, _, _, cx| {
                            view.toggle_global_hotkey();
                            cx.notify();
                        }),
                    ))
                    .child(toggle_row(
                        "sound-toggle",
                        "End-of-period sound",
                        self.sound_enabled,
                        theme,
                        cx.listener(|view, _, _, cx| {
                            view.toggle_sound();
                            cx.notify();
                        }),
                    ))
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(div().text_sm().text_color(theme.text).child("Alert tone"))
                            .child(
                                div()
                                    .flex()
                                    .gap_1()
                                    .child(choice_button(
                                        "tone-chime",
                                        "Chime",
                                        self.sound_kind == SoundKind::Chime,
                                        theme,
                                        cx.listener(|view, _, _, cx| {
                                            view.set_sound_kind(SoundKind::Chime);
                                            cx.notify();
                                        }),
                                    ))
                                    .child(choice_button(
                                        "tone-bell",
                                        "Bell",
                                        self.sound_kind == SoundKind::Bell,
                                        theme,
                                        cx.listener(|view, _, _, cx| {
                                            view.set_sound_kind(SoundKind::Bell);
                                            cx.notify();
                                        }),
                                    ))
                                    .child(choice_button(
                                        "tone-pulse",
                                        "Pulse",
                                        self.sound_kind == SoundKind::Pulse,
                                        theme,
                                        cx.listener(|view, _, _, cx| {
                                            view.set_sound_kind(SoundKind::Pulse);
                                            cx.notify();
                                        }),
                                    ))
                                    .child(choice_button(
                                        "tone-custom",
                                        "WAV…",
                                        self.sound_kind == SoundKind::Custom,
                                        theme,
                                        cx.listener(|view, _, window, cx| {
                                            if let Some(path) = dialog::open_wav_dialog(window) {
                                                view.custom_sound_path =
                                                    path.to_string_lossy().to_string();
                                                view.set_sound_kind(SoundKind::Custom);
                                                cx.notify();
                                            }
                                        }),
                                    )),
                            ),
                    )
                    .child(
                        div()
                            .w_full()
                            .pt_1()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(theme.muted)
                                    .child("Preview chime & notification"),
                            )
                            .child(choice_button(
                                "test-alert",
                                "Test alert",
                                false,
                                theme,
                                cx.listener(|view, _, _, _| {
                                    view.alert(Phase::Work);
                                }),
                            )),
                    ),
            )
            .child(section_label("Appearance", theme))
            .child(
                card(theme).child(
                    div()
                        .w_full()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(div().text_sm().text_color(theme.text).child("Theme"))
                        .child(
                            div()
                                .flex()
                                .gap_1()
                                .child(choice_button(
                                    "theme-dark",
                                    "Dark",
                                    self.theme_mode == ThemeMode::Dark,
                                    theme,
                                    cx.listener(|view, _, _, cx| {
                                        view.theme_mode = ThemeMode::Dark;
                                        view.save_settings();
                                        cx.notify();
                                    }),
                                ))
                                .child(choice_button(
                                    "theme-light",
                                    "Light",
                                    self.theme_mode == ThemeMode::Light,
                                    theme,
                                    cx.listener(|view, _, _, cx| {
                                        view.theme_mode = ThemeMode::Light;
                                        view.save_settings();
                                        cx.notify();
                                    }),
                                )),
                        ),
                ),
            )
    }

    fn history_view(&self, cx: &mut Context<Self>, theme: Palette) -> impl IntoElement {
        let (today_mins, today_count) = storage::today_summary(&self.history);
        let summary_text = format!(
            "Today: {} · {} work {}",
            format_hours_mins(today_mins),
            today_count,
            if today_count == 1 { "session" } else { "sessions" }
        );

        let mut list = div()
            .id("history-scroll")
            .flex_1()
            .flex()
            .flex_col()
            .gap_2()
            .overflow_y_scroll();

        if self.history.is_empty() {
            list = list.child(
                card(theme).child(
                    div()
                        .py_6()
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_sm()
                        .text_color(theme.muted)
                        .child("No completed periods yet."),
                ),
            );
        } else {
            for entry in &self.history {
                let phase_color = match entry.phase.as_str() {
                    "Work" => theme.work,
                    "Short break" => theme.short_break,
                    "Long break" => theme.long_break,
                    _ => theme.accent,
                };
                list = list.child(
                    div()
                        .w_full()
                        .px_3()
                        .py_2()
                        .rounded(px(10.0))
                        .bg(theme.surface)
                        .border_1()
                        .border_color(theme.border)
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(div().size(px(8.0)).rounded_full().bg(phase_color))
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(theme.text)
                                        .child(match &entry.label {
                                            Some(lbl) => format!("{} — {lbl}", entry.phase),
                                            None => entry.phase.clone(),
                                        }),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_3()
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(theme.muted)
                                        .child(format!("{} {}", entry.date, entry.time)),
                                )
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(theme.text)
                                        .child(format!("{} min", entry.minutes)),
                                ),
                        ),
                );
            }
        }

        div()
            .size_full()
            .flex()
            .flex_col()
            .p_5()
            .gap_3()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(ghost_button(
                        "close-history",
                        "← Back",
                        theme,
                        cx.listener(|view, _, _, cx| {
                            view.screen = Screen::Timer;
                            cx.notify();
                        }),
                    ))
                    .child(
                        div()
                            .text_base()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.text)
                            .child("History"),
                    )
                    .child(choice_button(
                        "export-history",
                        "Export .md",
                        true,
                        theme,
                        cx.listener(|view, _, window, cx| {
                            if let Some(dest) =
                                dialog::save_markdown_dialog(window, "pomotrax-history.md")
                            {
                                view.export_note = match storage::export_history(&dest) {
                                    Ok(()) => Some(format!("Exported to {}", dest.display())),
                                    Err(err) => Some(format!("Export failed: {err}")),
                                };
                                cx.notify();
                            }
                        }),
                    )),
            )
            .when_some(self.export_note.clone(), |el, note| {
                el.child(div().text_xs().text_color(theme.accent).child(note))
            })
            .child(
                div()
                    .w_full()
                    .px_3()
                    .py_2()
                    .rounded(px(10.0))
                    .bg(theme.surface)
                    .border_1()
                    .border_color(theme.border)
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.accent)
                    .child(summary_text),
            )
            .child(list)
    }
}

impl Render for Pomotrax {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.focus_handle.is_focused(window) {
            window.focus(&self.focus_handle, cx);
        }
        let theme = Palette::for_mode(self.theme_mode);
        let content = if self.compact {
            self.compact_view(cx, theme).into_any_element()
        } else {
            match self.screen {
                Screen::Timer => self.timer_view(cx, theme).into_any_element(),
                Screen::Settings => self.settings_view(cx, theme).into_any_element(),
                Screen::History => self.history_view(cx, theme).into_any_element(),
            }
        };
        div()
            .size_full()
            .bg(theme.background)
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(Self::handle_key_down))
            .child(content)
    }
}

fn format_hours_mins(mins: u64) -> String {
    if mins >= 60 {
        format!("{}h {}m", mins / 60, mins % 60)
    } else {
        format!("{mins}m")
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
            let radius = (bounds.size.width.min(bounds.size.height) - px(14.0)) / 2.0;
            let line_width = 11.0;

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
                    let angle = -FRAC_PI_2 + fraction * TAU * (i as f32 / steps as f32);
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
        .gap_2()
        .p_3()
        .rounded(px(14.0))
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
        .h(px(46.0))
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
        .h(px(46.0))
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

fn nudge_button(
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
        .bg(theme.surface)
        .border_1()
        .border_color(theme.border)
        .hover(move |style| style.bg(theme.surface_hover))
        .active(move |style| style.bg(theme.surface_pressed))
        .cursor_pointer()
        .text_color(theme.muted)
        .text_xs()
        .font_weight(FontWeight::MEDIUM)
        .on_click(on_click)
        .child(label)
}

fn stepper_row(
    minus_id: &'static str,
    val_id: &'static str,
    plus_id: &'static str,
    label: &'static str,
    value: String,
    is_editing: bool,
    theme: Palette,
    on_minus: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    on_edit: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    on_plus: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .w_full()
        .h(px(34.0))
        .flex()
        .items_center()
        .justify_between()
        .child(div().text_sm().text_color(theme.text).child(label))
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(icon_button(minus_id, "−", theme, on_minus))
                .child(
                    div()
                        .id(val_id)
                        .min_w(px(92.0))
                        .px_2()
                        .py_1()
                        .rounded(px(8.0))
                        .bg(if is_editing {
                            theme.surface_hover
                        } else {
                            theme.surface
                        })
                        .border_1()
                        .border_color(if is_editing {
                            theme.accent
                        } else {
                            theme.border
                        })
                        .cursor_pointer()
                        .text_center()
                        .text_sm()
                        .text_color(if is_editing { theme.accent } else { theme.text })
                        .on_click(on_edit)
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
        .h(px(32.0))
        .flex()
        .items_center()
        .justify_between()
        .child(div().text_sm().text_color(theme.text).child(label))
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
        .w(px(42.0))
        .h(px(24.0))
        .rounded_full()
        .bg(track)
        .cursor_pointer()
        .on_click(on_click)
        .child(
            div()
                .absolute()
                .top(px(3.0))
                .left(if on { px(21.0) } else { px(3.0) })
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
        .px_3()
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
        .font_weight(FontWeight::SEMIBOLD)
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
        .w(px(30.0))
        .h(px(30.0))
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
        .font_weight(FontWeight::SEMIBOLD)
        .on_click(on_click)
        .child(label)
}

fn main() {
    let settings = storage::load_settings();
    let (tray_sender, tray_receiver) = mpsc::channel();
    tray::start(tray_sender);

    application()
        .with_quit_mode(QuitMode::Explicit)
        .run(move |cx: &mut App| {
            let bounds = Bounds::centered(None, size(px(FULL_WIDTH), px(FULL_HEIGHT)), cx);
            let initial_settings = settings.clone();
            cx.open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    titlebar: None,
                    ..Default::default()
                },
                move |window, cx| {
                    topmost::disable_snap_and_resize(window);
                    topmost::set_always_on_top(window, initial_settings.always_on_top);
                    window.on_window_should_close(cx, |window, _cx| {
                        topmost::hide(window);
                        false
                    });
                    cx.new(|cx| Pomotrax::new(cx, window, tray_receiver, initial_settings))
                },
            )
            .detach_and_log_err(cx);
            cx.activate(true);
        });
}
