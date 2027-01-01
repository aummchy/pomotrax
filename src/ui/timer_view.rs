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
                                    view.set_window_mode(WindowMode::Full, window);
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
                    view.set_window_mode(WindowMode::Full, window);
                    cx.notify();
                }),
            ))
    }

    pub(crate) fn timer_view(&self, cx: &mut Context<Self>, theme: Palette) -> impl IntoElement {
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

        let work_mins = config.work_secs / 60;
        let short_mins = config.short_break_secs / 60;

        div()
            .size_full()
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
                                    view.set_window_mode(WindowMode::Small, window);
                                    cx.notify();
                                }),
                            ))
                            .child(ghost_button(
                                "open-tiny",
                                "Tiny",
                                theme,
                                cx.listener(|view, _, window, cx| {
                                    view.set_window_mode(WindowMode::Tiny, window);
                                    cx.notify();
                                }),
                            ))
                            .child(icon_button("minimize-window", "–", theme, |_, window, _| {
                                topmost::minimize(window);
                            }))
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
                            view.history = storage::load_history();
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
            .child({
                let mut list = div()
                    .id("todo-scroll")
                    .max_h(px(60.0))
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
                                .rounded(style::RADIUS_SM)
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
                                        .rounded(style::RADIUS_SM)
                                        .bg(if done { accent } else { theme.surface_hover })
                                        .border_1()
                                        .border_color(if done { accent } else { theme.border })
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .cursor_pointer()
                                        .text_xs()
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(if done {
                                            theme.on_accent
                                        } else {
                                            theme.muted
                                        })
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
                                        .rounded(style::RADIUS_SM)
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
                                    .rounded(style::RADIUS_SM)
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
                    .when(!self.todos.is_empty(), |el| el.child(list))
            })
    }
}
