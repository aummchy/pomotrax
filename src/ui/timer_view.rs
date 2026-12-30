//! Full and compact timer views.

use gpui::{
    Context, FontWeight, InteractiveElement, IntoElement, MouseButton, ParentElement,
    StatefulInteractiveElement, Styled, div, prelude::FluentBuilder, px,
};

use crate::theme::{Palette, ThemeMode};
use crate::{COMPACT_WIDTH, EditTarget, Pomotrax, Screen, storage, topmost};

use super::widgets::{
    card, cycle_dots, ghost_button, icon_button, nudge_button, primary_button, progress_ring,
    secondary_button, segment_button,
};

impl Pomotrax {
    pub(crate) fn compact_view(&self, cx: &mut Context<Self>, theme: Palette) -> impl IntoElement {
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

    pub(crate) fn timer_view(&self, cx: &mut Context<Self>, theme: Palette) -> impl IntoElement {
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
            format!(
                "Paused · {} min · Click clock to edit",
                self.timer.total_secs() / 60
            )
        };

        let is_editing_todo = self.editing == Some(EditTarget::NewTodo);
        let todo_input_text = if is_editing_todo {
            if self.edit_buffer.is_empty() {
                "Type task… (Enter)".to_string()
            } else {
                format!("{}|", self.edit_buffer)
            }
        } else {
            "+ Add a task…".to_string()
        };
        let pending_todos = self.todos.iter().filter(|t| !t.done).count();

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
            .p_4()
            .gap_3()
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
                            .h(px(28.0))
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
                                "open-todo",
                                "Todo",
                                theme,
                                cx.listener(|view, _, _, cx| {
                                    view.open_todo_screen();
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
                                "open-config",
                                "Config",
                                theme,
                                cx.listener(|view, _, _, cx| {
                                    view.editing = None;
                                    view.screen = Screen::Config;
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
                                    .size(px(212.0))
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
                                                let mins =
                                                    (view.timer.remaining_secs() / 60).max(1);
                                                view.start_edit(EditTarget::Clock, mins);
                                                cx.notify();
                                            }))
                                            .child(
                                                div()
                                                    .font_family("Consolas")
                                                    .text_size(if is_editing_clock {
                                                        px(32.0)
                                                    } else {
                                                        px(50.0)
                                                    })
                                                    .font_weight(FontWeight::BOLD)
                                                    .text_color(if is_editing_clock {
                                                        accent
                                                    } else {
                                                        theme.text
                                                    })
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
                            .child(div().text_xs().text_color(theme.muted).child(forecast))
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
            .child({
                let mut list = div()
                    .id("todo-scroll")
                    .max_h(px(108.0))
                    .flex()
                    .flex_col()
                    .gap_1()
                    .overflow_y_scroll();

                if self.todos.is_empty() {
                    list = list.child(
                        div()
                            .py_1()
                            .text_xs()
                            .text_color(theme.muted)
                            .child("No tasks yet — add one above."),
                    );
                } else {
                    for (idx, item) in self.todos.iter().enumerate() {
                        let done = item.done;
                        let is_active = !done && self.focus_label == item.text;
                        list = list.child(
                            div()
                                .id(("todo-row", idx))
                                .w_full()
                                .px_2()
                                .py_1()
                                .rounded(px(8.0))
                                .bg(if is_active {
                                    theme.surface_hover
                                } else {
                                    theme.background
                                })
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(
                                    div()
                                        .id(("todo-toggle", idx))
                                        .w(px(20.0))
                                        .h(px(20.0))
                                        .rounded(px(6.0))
                                        .bg(if done { accent } else { theme.surface_hover })
                                        .border_1()
                                        .border_color(if done { accent } else { theme.border })
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .cursor_pointer()
                                        .text_xs()
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(if done { theme.on_accent } else { theme.muted })
                                        .on_click(cx.listener(move |view, _, _, cx| {
                                            view.toggle_todo(idx);
                                            cx.notify();
                                        }))
                                        .child(if done { "✓" } else { "" }),
                                )
                                .child(
                                    div()
                                        .id(("todo-text", idx))
                                        .flex_1()
                                        .cursor_pointer()
                                        .text_xs()
                                        .text_color(if done { theme.muted } else { theme.text })
                                        .when(done, |el| el.line_through())
                                        .on_click(cx.listener(move |view, _, _, cx| {
                                            view.select_todo_as_focus(idx);
                                            cx.notify();
                                        }))
                                        .child(item.text.clone()),
                                )
                                .child(
                                    div()
                                        .id(("todo-del", idx))
                                        .px_1()
                                        .rounded(px(6.0))
                                        .cursor_pointer()
                                        .text_xs()
                                        .text_color(theme.muted)
                                        .hover(move |style| style.bg(theme.surface_hover))
                                        .on_click(cx.listener(move |view, _, _, cx| {
                                            view.remove_todo(idx);
                                            cx.notify();
                                        }))
                                        .child("×"),
                                ),
                        );
                    }
                }

                card(theme)
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme.muted)
                                    .child(format!("To-Do ({pending_todos} left)")),
                            )
                            .child(
                                div()
                                    .id("todo-add-trigger")
                                    .flex_1()
                                    .px_2()
                                    .py_1()
                                    .rounded(px(8.0))
                                    .bg(theme.background)
                                    .border_1()
                                    .border_color(if is_editing_todo {
                                        accent
                                    } else {
                                        theme.border
                                    })
                                    .cursor_pointer()
                                    .text_xs()
                                    .text_color(if is_editing_todo {
                                        theme.text
                                    } else {
                                        theme.muted
                                    })
                                    .on_click(cx.listener(|view, _, _, cx| {
                                        view.editing = Some(EditTarget::NewTodo);
                                        view.edit_buffer.clear();
                                        cx.notify();
                                    }))
                                    .child(todo_input_text),
                            ),
                    )
                    .child(list)
            })
            .when(self.show_presets, |el| {
                el.child(
                    div()
                        .w_full()
                        .flex()
                        .gap_1()
                        .p_1()
                        .rounded(px(12.0))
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
                        div().flex_1().child(secondary_button(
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
                        div().flex_1().child(secondary_button(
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
}
