//! Settings screen view.

use gpui::{
    Context, FontWeight, InteractiveElement, IntoElement, MouseButton, ParentElement, Styled, div,
};

use crate::storage::SoundKind;
use crate::theme::{Palette, ThemeMode};
use crate::timer::Phase;
use crate::{EditTarget, Field, Pomotrax, Screen, dialog, topmost};

use super::widgets::{card, choice_button, ghost_button, section_label, stepper_row, toggle_row};

impl Pomotrax {
    pub(crate) fn field_value_text(&self, field: Field, current_val: u64, unit: &str) -> String {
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

    pub(crate) fn settings_view(
        &self,
        cx: &mut Context<Self>,
        theme: Palette,
    ) -> impl IntoElement {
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
                            .id("settings-drag")
                            .flex_1()
                            .text_center()
                            .text_base()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.text)
                            .cursor_grab()
                            .on_mouse_down(MouseButton::Left, |_, window, _| {
                                topmost::start_window_drag(window);
                            })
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
}
