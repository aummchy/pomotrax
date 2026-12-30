//! History list and Markdown export view.

use gpui::{
    Context, FontWeight, InteractiveElement, IntoElement, MouseButton, ParentElement,
    StatefulInteractiveElement, Styled, div, prelude::FluentBuilder, px,
};

use crate::theme::Palette;
use crate::{Pomotrax, Screen, dialog, storage, topmost};

use super::format_hours_mins;
use super::widgets::{card, choice_button, ghost_button};

impl Pomotrax {
    pub(crate) fn history_view(
        &self,
        cx: &mut Context<Self>,
        theme: Palette,
    ) -> impl IntoElement {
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
                            .id("history-drag")
                            .flex_1()
                            .text_center()
                            .text_base()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.text)
                            .cursor_grab()
                            .on_mouse_down(MouseButton::Left, |_, window, _| {
                                topmost::start_window_drag(window);
                            })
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
