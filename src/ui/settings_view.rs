//! Settings screen view.

use gpui::{
    Context, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled,
    div, px,
};

use crate::storage::{OnTopMode, SoundKind};
use crate::theme::{Background, Palette, ThemeMode};
use crate::timer::Phase;
use crate::{Pomotrax, Screen, dialog};

use super::style;
use super::widgets::{card, choice_button, ghost_button, screen_header, section_label, toggle_row};

impl Pomotrax {
    pub(crate) fn settings_view(&self, cx: &mut Context<Self>, theme: Palette) -> impl IntoElement {
        let config = self.timer.config();

        div()
            .size_full()
            .flex()
            .flex_col()
            .p(px(style::PAGE_PADDING))
            .gap(px(style::GAP_MD))
            .child(screen_header(
                "settings-drag",
                "Settings",
                theme,
                ghost_button(
                    "close-settings",
                    "← Back",
                    theme,
                    cx.listener(|view, _, _, cx| {
                        view.editing = None;
                        view.screen = Screen::Timer;
                        cx.notify();
                    }),
                ),
                div(),
            ))
            .child(
                div()
                    .id("settings-scroll")
                    .flex_1()
                    .flex()
                    .flex_col()
                    .gap(px(style::GAP_MD))
                    .overflow_y_scroll()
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
                            .child(
                                div()
                                    .w_full()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(
                                        div().text_sm().text_color(theme.text).child("Stay on top"),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .gap_1()
                                            .child(choice_button(
                                                "on-top-all",
                                                "All",
                                                self.on_top == OnTopMode::All,
                                                theme,
                                                cx.listener(|view, _, window, cx| {
                                                    view.set_on_top(OnTopMode::All, window);
                                                    cx.notify();
                                                }),
                                            ))
                                            .child(choice_button(
                                                "on-top-compact",
                                                "Not main",
                                                self.on_top == OnTopMode::CompactOnly,
                                                theme,
                                                cx.listener(|view, _, window, cx| {
                                                    view.set_on_top(OnTopMode::CompactOnly, window);
                                                    cx.notify();
                                                }),
                                            )),
                                    ),
                            )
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
                                    .child(
                                        div().text_sm().text_color(theme.text).child("Alert tone"),
                                    )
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
                                                    if let Some(path) =
                                                        dialog::open_wav_dialog(window)
                                                    {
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
                    .child(section_label("Display", theme))
                    .child(
                        card(theme)
                            .child(toggle_row(
                                "presets-toggle",
                                "Show presets on timer",
                                self.show_presets,
                                theme,
                                cx.listener(|view, _, _, cx| {
                                    view.toggle_show_presets();
                                    cx.notify();
                                }),
                            ))
                            .child(toggle_row(
                                "nudges-toggle",
                                "Show time nudges on timer",
                                self.show_nudges,
                                theme,
                                cx.listener(|view, _, _, cx| {
                                    view.toggle_show_nudges();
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
                                .flex_col()
                                .gap_2()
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
                                            cx.listener(|view, _, window, cx| {
                                                view.set_theme_mode(ThemeMode::Dark, window);
                                                cx.notify();
                                            }),
                                        ))
                                        .child(choice_button(
                                            "theme-light",
                                            "Light",
                                            self.theme_mode == ThemeMode::Light,
                                            theme,
                                            cx.listener(|view, _, window, cx| {
                                                view.set_theme_mode(ThemeMode::Light, window);
                                                cx.notify();
                                            }),
                                        ))
                                        .child(choice_button(
                                            "theme-frost",
                                            "Frost",
                                            self.theme_mode == ThemeMode::Frost,
                                            theme,
                                            cx.listener(|view, _, window, cx| {
                                                view.set_theme_mode(ThemeMode::Frost, window);
                                                cx.notify();
                                            }),
                                        ))
                                        .child(choice_button(
                                            "theme-frost-light",
                                            "Frost Light",
                                            self.theme_mode == ThemeMode::FrostLight,
                                            theme,
                                            cx.listener(|view, _, window, cx| {
                                                view.set_theme_mode(ThemeMode::FrostLight, window);
                                                cx.notify();
                                            }),
                                        ))
                                        .child(choice_button(
                                            "theme-slate",
                                            "Slate",
                                            self.theme_mode == ThemeMode::Slate,
                                            theme,
                                            cx.listener(|view, _, window, cx| {
                                                view.set_theme_mode(ThemeMode::Slate, window);
                                                cx.notify();
                                            }),
                                        )),
                                )
                                .child(
                                    div()
                                        .text_sm()
                                        .text_color(theme.text)
                                        .child("Dark background"),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .gap_1()
                                        .child(choice_button(
                                            "background-midnight",
                                            "Midnight",
                                            self.background == Background::Midnight,
                                            theme,
                                            cx.listener(|view, _, _, cx| {
                                                view.set_background(Background::Midnight);
                                                cx.notify();
                                            }),
                                        ))
                                        .child(choice_button(
                                            "background-dots",
                                            "Dots",
                                            self.background == Background::Dots,
                                            theme,
                                            cx.listener(|view, _, _, cx| {
                                                view.set_background(Background::Dots);
                                                cx.notify();
                                            }),
                                        ))
                                        .child(choice_button(
                                            "background-aurora",
                                            "Aurora",
                                            self.background == Background::Aurora,
                                            theme,
                                            cx.listener(|view, _, _, cx| {
                                                view.set_background(Background::Aurora);
                                                cx.notify();
                                            }),
                                        ))
                                        .child(choice_button(
                                            "background-bokeh",
                                            "Bokeh",
                                            self.background == Background::Bokeh,
                                            theme,
                                            cx.listener(|view, _, _, cx| {
                                                view.set_background(Background::Bokeh);
                                                cx.notify();
                                            }),
                                        ))
                                        .child(choice_button(
                                            "background-topographic",
                                            "Contours",
                                            self.background == Background::Topographic,
                                            theme,
                                            cx.listener(|view, _, _, cx| {
                                                view.set_background(Background::Topographic);
                                                cx.notify();
                                            }),
                                        )),
                                ),
                        ),
                    ),
            )
    }
}
