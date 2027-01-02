//! Full and compact timer views.

use gpui::{
    Context, FontWeight, InteractiveElement, IntoElement, MouseButton, ParentElement,
    StatefulInteractiveElement, Styled, div, prelude::FluentBuilder, px,
};

use crate::theme::Palette;
use crate::{
    EditTarget, Pomotrax, SMALL_WIDTH, Screen, TINY_HEIGHT, TINY_WIDTH, WindowMode, storage,
    topmost,
};

use super::style;
use super::widgets::{
    card, cycle_dots, expand_button, ghost_button, icon_button, nav_tab, nudge_button,
    primary_button, progress_outline, progress_ring, segment_button, timer_secondary_button,
};

impl Pomotrax {
    pub(crate) fn small_view(&self, cx: &mut Context<Self>, theme: Palette) -> impl IntoElement {
        let phase = self.timer.phase();
        let accent = theme.phase_accent(phase);
        let toggle_icon = if self.timer.is_running() {
            "⏸"
        } else {
            "▶"
        };

        div()
            .id("small-root")
            .size_full()
            .rounded(style::RADIUS_MD)
            .overflow_hidden()
            .flex()
            .flex_col()
            .justify_between()
            .child(
                div()
                    .flex_1()
                    .px_2()
                    .flex()
                    .items_center()
                    .child(
                        div()
                            .id("small-drag")
                            .flex_1()
                            .h_full()
                            .flex()
                            .items_center()
                            .gap_1()
                            .cursor_grab()
                            .on_mouse_down(MouseButton::Left, |_, window, _| {
                                topmost::start_window_drag(window);
                            })
                            .child(div().size(px(8.0)).rounded_full().bg(accent))
                            .child(div().text_xs().text_color(theme.text).child(phase.label()))
                            .child(
                                div()
                                    .font_family(style::CLOCK_FONT)
                                    .text_size(px(24.0))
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
                                "small-toggle",
                                toggle_icon,
                                theme,
                                cx.listener(|view, _, _, cx| {
                                    view.toggle_timer();
                                    cx.notify();
                                }),
                            ))
                            .child(icon_button(
                                "small-skip",
                                "⏭",
                                theme,
                                cx.listener(|view, _, _, cx| {
                                    view.skip_timer();
                                    cx.notify();
                                }),
                            ))
                            .child(expand_button(
                                "small-expand",
                                theme,
                                cx.listener(|view, _, window, cx| {
                                    view.set_window_mode(WindowMode::Full, window, cx);
                                    cx.notify();
                                }),
                            )),
                    ),
            )
            .child(
                div().w_full().h(px(3.0)).bg(theme.track).child(
                    div()
                        .h_full()
                        .w(px(SMALL_WIDTH * self.timer.progress()))
                        .bg(accent),
                ),
            )
    }

    pub(crate) fn tiny_view(&self, cx: &mut Context<Self>, theme: Palette) -> impl IntoElement {
        div()
            .id("tiny-root")
            .relative()
            .size_full()
            .rounded(style::RADIUS_LG)
            .overflow_hidden()
            .flex()
            .items_center()
            .px_2()
            .gap_1()
            .child(div().absolute().inset_0().child(progress_outline(
                TINY_WIDTH,
                TINY_HEIGHT,
                8.0,
                self.timer.progress(),
                theme.phase_accent(self.timer.phase()),
                theme.border,
            )))
            .child(
                div()
                    .id("tiny-drag")
                    .flex_1()
                    .h_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_grab()
                    .on_mouse_down(MouseButton::Left, |_, window, _| {
                        topmost::start_window_drag(window);
                    })
                    .child(
                        div()
                            .font_family(style::CLOCK_FONT)
                            .text_size(px(22.0))
                            .font_weight(FontWeight::BOLD)
                            .text_color(theme.text)
                            .child(self.timer.formatted_remaining()),
                    ),
            )
            .child(expand_button(
                "tiny-expand",
                theme,
                cx.listener(|view, _, window, cx| {
                    view.set_window_mode(WindowMode::Full, window, cx);
                    cx.notify();
                }),
            ))
    }

    pub(crate) fn timer_view(
        &self,
        cx: &mut Context<Self>,
        theme: Palette,
        maximized: bool,
    ) -> impl IntoElement {
        let phase = self.timer.phase();
        let accent = theme.phase_accent(phase);
        let config = self.timer.config();
        let running = self.timer.is_running();
        let start_label = if running { "Pause" } else { "Start" };
        let forecast = if running {
            format!(
                "Ends at {}",
                storage::finish_time_hhmm(self.timer.remaining_secs())
            )
        } else {
            format!("Paused · {} min", self.timer.total_secs() / 60)
        };

        let editing_note = self.editing == Some(EditTarget::FocusLabel);
        let note_text = if editing_note {
            &self.edit_buffer
        } else {
            &self.focus_label
        };

        let work_mins = config.work_secs / 60;
        let short_mins = config.short_break_secs / 60;

        div()
            .id("timer-screen-scroll")
            .size_full()
            .overflow_y_scroll()
            .child(
                div()
            .w_full()
            .flex()
            .flex_col()
            .p(px(style::PAGE_PADDING))
            .gap(px(style::GAP_MD))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .id("full-drag")
                            .flex_1()
                            .min_w_0()
                            .h(px(30.0))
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
                                            .child("Pomotrax"),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1()
                            .child(ghost_button(
                                "open-small",
                                "Small",
                                theme,
                                cx.listener(|view, _, window, cx| {
                                    view.set_window_mode(WindowMode::Small, window, cx);
                                    cx.notify();
                                }),
                            ))
                            .child(ghost_button(
                                "open-tiny",
                                "Tiny",
                                theme,
                                cx.listener(|view, _, window, cx| {
                                    view.set_window_mode(WindowMode::Tiny, window, cx);
                                    cx.notify();
                                }),
                            ))
                            .child(icon_button(
                                "minimize-window",
                                "–",
                                theme,
                                |_, window, _| {
                                    topmost::minimize(window);
                                },
                            ))
                            .child(icon_button(
                                "maximize-window",
                                if maximized { "❐" } else { "□" },
                                theme,
                                cx.listener(|view, _, window, cx| {
                                    view.toggle_maximize(window, cx);
                                }),
                            ))
                            .child(icon_button("hide-to-tray", "×", theme, |_, window, _| {
                                topmost::hide(window);
                            })),
                    ),
            )
            .child(
                div()
                    .w_full()
                    .flex()
                    .items_center()
                    .gap_1()
                    .p(px(4.0))
                    .rounded(style::RADIUS_MD)
                    .bg(theme.surface)
                    .border_1()
                    .border_color(theme.border)
                    .child(nav_tab(
                        "open-todo",
                        "Todo",
                        theme,
                        cx.listener(|view, _, _, cx| {
                            view.open_todo_screen();
                            cx.notify();
                        }),
                    ))
                    .child(nav_tab(
                        "open-history",
                        "History",
                        theme,
                        cx.listener(|view, _, _, cx| {
                            view.sync_focus_note();
                            view.refresh_history();
                            view.refresh_history_days();
                            view.export_note = None;
                            view.screen = Screen::History;
                            cx.notify();
                        }),
                    ))
                    .child(nav_tab(
                        "open-config",
                        "Config",
                        theme,
                        cx.listener(|view, _, _, cx| {
                            view.editing = None;
                            view.screen = Screen::Config;
                            cx.notify();
                        }),
                    ))
                    .child(nav_tab(
                        "open-settings",
                        "Settings",
                        theme,
                        cx.listener(|view, _, _, cx| {
                            view.editing = None;
                            view.screen = Screen::Settings;
                            cx.notify();
                        }),
                    )),
            )
            .child(
                div()
                    .id("duration-summary")
                    .flex()
                    .items_center()
                    .justify_between()
                    .cursor_pointer()
                    .on_click(cx.listener(|view, _, _, cx| {
                        view.editing = None;
                        view.screen = Screen::Config;
                        cx.notify();
                    }))
                    .child(
                        div()
                            .text_sm()
                            .text_color(theme.muted)
                            .child(format!("Work {work_mins}m  ·  Break {short_mins}m")),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(theme.muted)
                            .child("Edit durations →"),
                    ),
            )
            .when(self.show_presets, |el| {
                el.child(
                    div()
                        .w_full()
                        .flex()
                        .gap_1()
                        .p_1()
                        .rounded(style::RADIUS_MD)
                        .bg(theme.surface)
                        .border_1()
                        .border_color(theme.border)
                        .child(segment_button(
                            "preset-25-5",
                            "25 / 5",
                            work_mins == 25 && short_mins == 5,
                            theme,
                            cx.listener(|view, _, _, cx| {
                                view.apply_preset(25, 5);
                                cx.notify();
                            }),
                        ))
                        .child(segment_button(
                            "preset-30-1",
                            "30 / 1",
                            work_mins == 30 && short_mins == 1,
                            theme,
                            cx.listener(|view, _, _, cx| {
                                view.apply_preset(30, 1);
                                cx.notify();
                            }),
                        ))
                        .child(segment_button(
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
            })
            .child(
                div()
                    .flex_1()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_4()
                    .child(
                        div()
                            .flex_1()
                            .flex()
                            .flex_col()
                            .items_center()
                            .justify_center()
                            .gap_2()
                            .child(
                                div()
                                    .relative()
                                    .size(px(200.0))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .child(progress_ring(
                                        self.timer.progress(),
                                        accent,
                                        theme.track,
                                    ))
                                    .child(
                                        div()
                                            .absolute()
                                            .inset_0()
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .child(
                                                div()
                                                    .font_family(style::CLOCK_FONT)
                                                    .text_size(style::CLOCK_SIZE)
                                                    .font_weight(FontWeight::BOLD)
                                                    .text_color(theme.text)
                                                    .child(self.timer.formatted_remaining()),
                                            ),
                                    ),
                            )
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(accent)
                                    .child(phase.label()),
                            )
                            .child(div().text_sm().text_color(theme.muted).child(forecast))
                            .when(self.show_nudges, |el| {
                                el.child(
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
                            })
                            .child(cycle_dots(
                                self.timer.work_periods_done(),
                                config.long_break_after,
                                accent,
                                theme,
                            )),
                    ),
            )
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(primary_button(
                        "start-pause",
                        start_label,
                        accent,
                        theme.on_accent,
                        cx.listener(|view, _, _, cx| {
                            view.toggle_timer();
                            cx.notify();
                        }),
                    ))
                    .child(timer_secondary_button(
                        "reset",
                        "Reset",
                        theme,
                        cx.listener(|view, _, _, cx| {
                            view.reset_timer();
                            cx.notify();
                        }),
                    ))
                    .child(timer_secondary_button(
                        "skip",
                        "Skip",
                        theme,
                        cx.listener(|view, _, _, cx| {
                            view.skip_timer();
                            cx.notify();
                        }),
                    )),
            )
            .child(
                div().flex().flex_col().gap_1()
                    .child(div().text_xs().text_color(theme.muted).child("Task"))
                    .child(
                        div().id("task-selector").w_full().p_2().rounded(style::RADIUS_SM)
                            .bg(theme.surface).border_1().border_color(theme.border)
                            .cursor_pointer().text_sm().text_color(theme.text)
                            .on_click(cx.listener(|view, _, _, cx| {
                                if view.active_session.is_none() {
                                    view.task_selector_open = !view.task_selector_open;
                                }
                                cx.notify();
                            }))
                            .child(format!("{}  ▾", self.selected_task.as_ref()
                                .map(|(_, name)| name.as_str()).unwrap_or("No task")))
                    )
                    .when(self.task_selector_open && self.active_session.is_none(), |el| {
                        let mut options = div().id("task-options").max_h(px(150.0))
                            .overflow_y_scroll().flex().flex_col().gap_1()
                            .child(ghost_button("no-task", "No task", theme,
                                cx.listener(|view, _, _, cx| {
                                    view.select_task(None);
                                    cx.notify();
                                })));
                        for (index, entry) in self.daily_entries.iter().enumerate() {
                            if let storage::DailyEntry::Todo { id, text, done: false, .. } = entry {
                                if text.trim().is_empty() { continue; }
                                let task = (id.clone(), text.clone());
                                options = options.child(
                                    div().id(("task-option", index)).cursor_pointer()
                                        .p_2().text_sm().text_color(theme.text)
                                        .on_click(cx.listener(move |view, _, _, cx| {
                                            view.select_task(Some(task.clone()));
                                            cx.notify();
                                        }))
                                        .child(text.clone())
                                );
                            }
                        }
                        el.child(options)
                    })
            )
            .child(
                card(theme)
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme.muted)
                                    .child("Session Notes"),
                            )
                            .when(
                                !self.previous_note.is_empty() && note_text.is_empty(),
                                |el| {
                                    el.child(ghost_button(
                                        "reuse-note",
                                        "Use previous note",
                                        theme,
                                        cx.listener(|view, _, _, cx| {
                                            view.focus_label = view.previous_note.clone();
                                            view.editing = None;
                                            cx.notify();
                                        }),
                                    ))
                                },
                            ),
                    )
                    .child(
                        div()
                            .id("session-note")
                            .w_full()
                            .min_h(px(42.0))
                            .px_2()
                            .py_2()
                            .rounded(style::RADIUS_SM)
                            .bg(theme.background)
                            .border_1()
                            .border_color(if editing_note { accent } else { theme.border })
                            .cursor_pointer()
                            .text_sm()
                            .text_color(if note_text.is_empty() {
                                theme.muted
                            } else {
                                theme.text
                            })
                            .on_click(cx.listener(|view, _, _, cx| {
                                view.edit_buffer = view.focus_label.clone();
                                view.editing = Some(EditTarget::FocusLabel);
                                cx.notify();
                            }))
                            .child(if note_text.is_empty() {
                                if editing_note {
                                    "Type a note... |".to_string()
                                } else {
                                    "What are you working on?".to_string()
                                }
                            } else if editing_note {
                                format!("{note_text}|")
                            } else {
                                note_text.clone()
                            }),
                    )
                    .when(editing_note, |el| {
                        el.child(
                            div()
                                .text_xs()
                                .text_color(theme.muted)
                                .child("Enter to finish · Shift+Enter for a new line"),
                        )
                    })
                    .when_some(self.session_error.clone(), |el, error| {
                        el.child(div().text_xs().text_color(theme.text).child(error))
                    }),
            )
            )
    }
}
