//! Daily todos and notes view (`daily/YYYY-MM-DD.md`).

use gpui::{
    Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, prelude::FluentBuilder, px,
};

use crate::storage::{self, DailyEntry};
use crate::theme::Palette;
use crate::{EditTarget, Pomotrax, Screen};

use super::style;
use super::widgets::{choice_button, ghost_button, screen_header};

impl Pomotrax {
    pub(crate) fn todo_view(&self, cx: &mut Context<Self>, theme: Palette) -> impl IntoElement {
        let accent = theme.phase_accent(self.timer.phase());
        let active_idx = match self.editing {
            Some(EditTarget::DailyLine(idx)) => Some(idx),
            _ => None,
        };
        let active_is_todo = active_idx
            .and_then(|idx| self.todo_entries.get(idx))
            .is_some_and(|e| matches!(e, DailyEntry::Todo { .. }));
        let pending_daily = self
            .todo_entries
            .iter()
            .filter(|e| matches!(e, DailyEntry::Todo { done: false, .. }))
            .count();
        let is_today = self.todo_date == self.daily_date;
        let tomorrow = storage::shift_date(&self.daily_date, 1);
        let date_label = if is_today {
            format!("Today · {}", self.todo_date)
        } else if self.todo_date == tomorrow {
            format!("Tomorrow · {}", self.todo_date)
        } else {
            self.todo_date.clone()
        };

        let mut list = div()
            .id("daily-scroll")
            .flex_1()
            .w_full()
            .p(px(style::CARD_PADDING))
            .rounded(style::RADIUS_LG)
            .bg(theme.surface)
            .border_1()
            .border_color(theme.border)
            .flex()
            .flex_col()
            .gap_1()
            .overflow_y_scroll();

        for (idx, entry) in self.todo_entries.iter().enumerate() {
            let is_editing_line = active_idx == Some(idx);
            let mut row = div()
                .id(("daily-row", idx))
                .w_full()
                .px_2()
                .py_1()
                .rounded(style::RADIUS_SM)
                .when(is_editing_line, |el| el.bg(theme.surface_hover))
                .flex()
                .items_center()
                .gap_2();

            let display_text = if is_editing_line {
                if self.edit_buffer.is_empty() {
                    "|".to_string()
                } else {
                    format!("{}|", self.edit_buffer)
                }
            } else if entry.text().is_empty() {
                "Type here…".to_string()
            } else {
                entry.text().to_string()
            };
            let is_placeholder = !is_editing_line && entry.text().is_empty();

            match entry {
                DailyEntry::Todo { id, done, done_at, .. } => {
                    let done = *done;
                    let focused: u64 = self.history.iter()
                        .filter(|s| s.task_id.as_ref() == Some(id) && s.phase == "Work")
                        .map(|s| s.elapsed).sum();
                    row = row
                        .child(
                            div()
                                .id(("daily-toggle", idx))
                                .w(px(18.0))
                                .h(px(18.0))
                                .rounded(style::RADIUS_SM)
                                .bg(if done { accent } else { theme.background })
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
                                    view.toggle_daily_todo(idx);
                                    cx.notify();
                                }))
                                .child(if done { "✓" } else { "" }),
                        )
                        .child(
                            div()
                                .id(("daily-text", idx))
                                .flex_1()
                                .cursor_text()
                                .text_sm()
                                .text_color(if done || is_placeholder {
                                    theme.muted
                                } else {
                                    theme.text
                                })
                                .when(done, |el| el.line_through())
                                .on_click(cx.listener(move |view, _, _, cx| {
                                    view.focus_daily_line(idx);
                                    cx.notify();
                                }))
                                .child(display_text),
                        )
                        .when_some(done_at.clone(), |el, t| {
                            el.child(
                                div()
                                    .text_xs()
                                    .text_color(theme.muted)
                                    .child(format!("@ {t}")),
                            )
                        })
                        .when(focused > 0, |el| {
                            el.child(div().text_xs().text_color(theme.muted)
                                .child(format!("{}m", focused / 60)))
                        });
                }
                DailyEntry::Note(_) => {
                    row = row.child(
                        div()
                            .id(("daily-text", idx))
                            .flex_1()
                            .cursor_text()
                            .text_sm()
                            .text_color(if is_placeholder {
                                theme.muted
                            } else {
                                theme.text
                            })
                            .on_click(cx.listener(move |view, _, _, cx| {
                                view.focus_daily_line(idx);
                                cx.notify();
                            }))
                            .child(display_text),
                    );
                }
            }

            row = row.child(
                div()
                    .id(("daily-del", idx))
                    .px_1()
                    .rounded(style::RADIUS_SM)
                    .cursor_pointer()
                    .text_sm()
                    .text_color(theme.muted)
                    .hover(move |style| style.bg(theme.background))
                    .on_click(cx.listener(move |view, _, _, cx| {
                        view.remove_daily_entry(idx);
                        cx.notify();
                    }))
                    .child("×"),
            );
            list = list.child(row);
        }

        div()
            .size_full()
            .flex()
            .flex_col()
            .p(px(style::PAGE_PADDING))
            .gap(px(style::GAP_MD))
            .child(screen_header(
                "todo-drag",
                "Todo",
                theme,
                ghost_button(
                    "close-todo",
                    "← Back",
                    theme,
                    cx.listener(|view, _, _, cx| {
                        view.sync_active_daily_line();
                        view.cancel_edit();
                        view.screen = Screen::Timer;
                        cx.notify();
                    }),
                ),
                div(),
            ))
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_1()
                                    .child(choice_button(
                                        "todo-prev-day",
                                        "<",
                                        false,
                                        theme,
                                        cx.listener(|view, _, _, cx| {
                                            let prev = storage::shift_date(&view.todo_date, -1);
                                            view.set_todo_date(prev);
                                            cx.notify();
                                        }),
                                    ))
                                    .child(
                                        div()
                                            .px_1()
                                            .text_sm()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(theme.text)
                                            .child(date_label),
                                    )
                                    .child(choice_button(
                                        "todo-next-day",
                                        ">",
                                        false,
                                        theme,
                                        cx.listener(|view, _, _, cx| {
                                            let next = storage::shift_date(&view.todo_date, 1);
                                            view.set_todo_date(next);
                                            cx.notify();
                                        }),
                                    )),
                            )
                            .when(!is_today, |el| {
                                el.child(choice_button(
                                    "todo-today-btn",
                                    "Today",
                                    false,
                                    theme,
                                    cx.listener(|view, _, _, cx| {
                                        let today = view.daily_date.clone();
                                        view.set_todo_date(today);
                                        cx.notify();
                                    }),
                                ))
                            }),
                    )
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme.muted)
                                    .child(format!("{pending_daily} left")),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_1()
                                    .child(choice_button(
                                        "daily-mode-toggle",
                                        if active_is_todo {
                                            "Switch to Text"
                                        } else {
                                            "Switch to Task"
                                        },
                                        false,
                                        theme,
                                        cx.listener(|view, _, _, cx| {
                                            view.toggle_active_daily_kind();
                                            cx.notify();
                                        }),
                                    ))
                                    .child(choice_button(
                                        "daily-add-btn",
                                        "+ Todo",
                                        true,
                                        theme,
                                        cx.listener(|view, _, _, cx| {
                                            view.insert_daily_todo();
                                            cx.notify();
                                        }),
                                    )),
                            ),
                    ),
            )
            .child(list)
    }
}
