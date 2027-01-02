//! Date-grouped session history and note editing.

use gpui::{
    Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, prelude::FluentBuilder, px,
};

use crate::theme::Palette;
use crate::storage::DailyEntry;
use crate::{EditTarget, HistoryTab, Pomotrax, Screen, dialog};

use super::style;
use super::widgets::{card, choice_button, ghost_button, screen_header};

fn duration(seconds: u64) -> String {
    format!("{}m {:02}s", seconds / 60, seconds % 60)
}

fn history_tab_button(
    id: &'static str,
    label: String,
    selected: bool,
    theme: Palette,
    on_click: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .flex_1()
        .h(px(30.0))
        .flex()
        .items_center()
        .justify_center()
        .rounded(style::RADIUS_SM)
        .bg(if selected { theme.accent } else { theme.surface_hover })
        .hover(move |style| style.opacity(0.9))
        .cursor_pointer()
        .text_color(if selected { theme.on_accent } else { theme.text })
        .text_xs()
        .font_weight(FontWeight::SEMIBOLD)
        .on_click(on_click)
        .child(label)
}

impl Pomotrax {
    pub(crate) fn history_view(&self, cx: &mut Context<Self>, theme: Palette) -> impl IntoElement {
        let today = crate::storage::today_date();
        let selected_date = self.history_date.as_deref();
        let summary_date = selected_date.unwrap_or(&today);
        let focused: u64 = self
            .history
            .iter()
            .filter(|s| s.phase == "Work" && s.date() == summary_date)
            .map(|s| s.elapsed)
            .sum();
        let count = self
            .history
            .iter()
            .filter(|s| s.phase == "Work" && s.status == "Completed" && s.date() == summary_date)
            .count();
        let task_count: usize = self.history_days.iter()
            .filter(|(date, _)| selected_date.is_none_or(|d| d == date.as_str()))
            .map(|(_, entries)| entries.iter().filter(|e| matches!(e, DailyEntry::Todo { .. })).count())
            .sum();
        let session_count = self.history.iter()
            .filter(|s| selected_date.is_none_or(|d| d == s.date()))
            .count();
        let mut list = div()
            .id("history-scroll")
            .flex_1()
            .flex()
            .flex_col()
            .gap_2()
            .overflow_y_scroll();
        let mut task_index = 0usize;
        if self.history_tab == HistoryTab::Tasks {
            for (date, entries) in &self.history_days {
                if selected_date.is_some_and(|d| d != date.as_str())
                    || !entries.iter().any(|e| matches!(e, DailyEntry::Todo { .. }))
                {
                    continue;
                }
                list = list.child(div().pt_2().text_sm().font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.muted).child(if *date == today {
                        format!("Today · {date}")
                    } else {
                        date.clone()
                    }));
                for entry in entries {
                    let DailyEntry::Todo { id, text, done, done_at } = entry else { continue };
                    task_index += 1;
                    let linked: Vec<_> = self.history.iter()
                        .filter(|s| s.task_id.as_ref() == Some(id)).collect();
                    let focused: u64 = linked.iter().filter(|s| s.phase == "Work")
                        .map(|s| s.elapsed).sum();
                    let expanded = self.expanded_task.as_ref() == Some(id);
                    let task_id = id.clone();
                    let status = if *done {
                        format!("Completed {}", done_at.as_deref().unwrap_or("· time unknown"))
                    } else {
                        "Pending".to_string()
                    };
                    let mut task = card(theme).gap_1().child(
                        div().id(("history-task", task_index)).cursor_pointer()
                            .on_click(cx.listener(move |view, _, _, cx| {
                                view.expanded_task = if view.expanded_task.as_ref() == Some(&task_id) {
                                    None
                                } else { Some(task_id.clone()) };
                                cx.notify();
                            }))
                            .text_sm().text_color(theme.text)
                            .child(format!("{} {text}  {}", if *done { "☑" } else { "☐" },
                                if expanded { "▴" } else { "▾" }))
                    ).child(div().text_xs().text_color(theme.muted)
                        .child(format!("{status} · {} focused", duration(focused))));
                    if expanded {
                        for session in linked {
                            task = task.child(div().text_xs().text_color(theme.muted).child(format!(
                                "{} · {} · {} · {}{}",
                                session.ended_at.as_deref().unwrap_or("Unknown time"),
                                session.phase, duration(session.elapsed), session.status,
                                if session.note.is_empty() { String::new() } else { format!(" · {}", session.note) }
                            )));
                        }
                    }
                    list = list.child(task);
                }
            }
                if task_count == 0 {
                    list = list.child(card(theme).child("No tasks yet."));
                }
        } else {
            let mut last_date = String::new();
            for entry in &self.history {
                let stamp = entry
                    .ended_at
                    .as_deref()
                    .or(entry.started_at.as_deref())
                    .unwrap_or("");
                let date = entry.date();
                if selected_date.is_some_and(|d| d != date) {
                    continue;
                }
                if date != last_date {
                    last_date = date.to_string();
                    list = list.child(
                        div()
                            .pt_2()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.muted)
                            .child(if date == today {
                                format!("Today · {date}")
                            } else {
                                date.to_string()
                            }),
                    );
                }
                let id = entry.id;
                let expanded = self.expanded_session == Some(id);
                let editing = self.editing == Some(EditTarget::HistoryNote(id));
                let time = stamp.get(11..16).unwrap_or("—");
                let heading = format!("{time}  ·  {}  ·  {}", entry.phase, duration(entry.elapsed));
                list = list.child(
                    card(theme)
                        .gap_2()
                        .child(
                            div()
                                .id(("session-row", id as usize))
                                .cursor_pointer()
                                .flex()
                                .items_center()
                                .justify_between()
                                .on_click(cx.listener(move |view, _, _, cx| {
                                    if matches!(view.editing, Some(EditTarget::HistoryNote(_))) {
                                        view.cancel_edit();
                                    }
                                    view.expanded_session = if view.expanded_session == Some(id) {
                                        None
                                    } else {
                                        Some(id)
                                    };
                                    cx.notify();
                                }))
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(theme.text)
                                        .child(heading),
                                )
                                .child(div().text_xs().text_color(theme.accent).child(format!(
                                    "{} {}",
                                    entry.status,
                                    if expanded { "▴" } else { "▾" }
                                ))),
                        )
                        .when(!entry.note.is_empty() && !expanded, |el| {
                            el.child(
                                div()
                                    .text_xs()
                                    .text_color(theme.muted)
                                    .child(entry.note.clone()),
                            )
                        })
                        .when_some(entry.task_name.clone(), |el, name| {
                            el.child(div().text_xs().text_color(theme.muted).child(name))
                        })
                        .when(expanded, |el| {
                            el.child(div().text_xs().text_color(theme.muted).child(format!(
                                "Started {} · Ended {} · Planned {}",
                                entry.started_at.as_deref().unwrap_or("unknown"),
                                entry.ended_at.as_deref().unwrap_or("unknown"),
                                entry.planned.map(duration).unwrap_or_else(|| "unknown".into())
                            )))
                            .child(if editing {
                                format!("{}|", self.edit_buffer)
                            } else if entry.note.is_empty() {
                                "No note".into()
                            } else {
                                entry.note.clone()
                            })
                            .child(if editing {
                                div()
                                    .flex()
                                    .gap_2()
                                    .child(ghost_button(
                                        "save-note",
                                        "Save note",
                                        theme,
                                        cx.listener(|view, _, _, cx| {
                                            view.commit_edit();
                                            cx.notify();
                                        }),
                                    ))
                                    .child(ghost_button(
                                        "cancel-note",
                                        "Cancel",
                                        theme,
                                        cx.listener(|view, _, _, cx| {
                                            view.cancel_edit();
                                            cx.notify();
                                        }),
                                    ))
                            } else {
                                div().child(ghost_button(
                                    "edit-note",
                                    "Edit note",
                                    theme,
                                    cx.listener(move |view, _, _, cx| {
                                        view.edit_buffer = view
                                            .history
                                            .iter()
                                            .find(|s| s.id == id)
                                            .map(|s| s.note.clone())
                                            .unwrap_or_default();
                                        view.editing = Some(EditTarget::HistoryNote(id));
                                        cx.notify();
                                    }),
                                ))
                            })
                        }),
                );
            }
            if session_count == 0 {
                list = list.child(card(theme).child("No sessions saved yet."));
            }
        }
        div()
            .size_full()
            .flex()
            .flex_col()
            .p(px(style::PAGE_PADDING))
            .gap(px(style::GAP_MD))
            .child(screen_header(
                "history-drag",
                "History",
                theme,
                ghost_button(
                    "close-history",
                    "← Back",
                    theme,
                    cx.listener(|view, _, _, cx| {
                        view.cancel_edit();
                        view.screen = Screen::Timer;
                        cx.notify();
                    }),
                ),
                choice_button(
                    "export-history",
                    "Export .md",
                    false,
                    theme,
                    cx.listener(|view, _, window, cx| {
                        if let Some(dest) =
                            dialog::save_markdown_dialog(window, "pomotrax-history.md")
                        {
                            let mut md = String::from("# Pomotrax history\n\n");
                            md.push_str("## Tasks\n\n");
                            for (date, entries) in &view.history_days {
                                md.push_str(&format!("### {date}\n\n"));
                                for entry in entries {
                                    if let DailyEntry::Todo { id, text, done, done_at } = entry {
                                        let seconds: u64 = view.history.iter()
                                            .filter(|s| s.task_id.as_ref() == Some(id) && s.phase == "Work")
                                            .map(|s| s.elapsed).sum();
                                        md.push_str(&format!("- [{}] {} · {} · {} focused\n",
                                            if *done { "x" } else { " " }, text,
                                            if *done { format!("Completed {}", done_at.as_deref().unwrap_or("at unknown time")) } else { "Pending".into() },
                                            duration(seconds)));
                                    }
                                }
                                md.push('\n');
                            }
                            md.push_str("## Focus sessions\n\n");
                            for s in &view.history {
                                md.push_str(&format!(
                                    "- {} · {} · {} · {} · {}\n",
                                    s.ended_at.as_deref().unwrap_or("Unknown date"),
                                    s.phase,
                                    duration(s.elapsed),
                                    s.status,
                                    format!("{}{}", s.task_name.as_ref().map(|n| format!("{n} · ")).unwrap_or_default(), s.note.replace('\n', " "))
                                ));
                            }
                            view.export_note = Some(match std::fs::write(&dest, md) {
                                Ok(()) => format!("Exported to {}", dest.display()),
                                Err(err) => format!("Export failed: {err}"),
                            });
                            cx.notify();
                        }
                    }),
                ),
            ))
            .when_some(self.export_note.clone(), |el, note| {
                el.child(div().text_xs().text_color(theme.accent).child(note))
            })
            .when_some(self.session_error.clone(), |el, error| {
                el.child(div().text_xs().text_color(theme.text).child(error))
            })
            .child(card(theme).child(format!(
                "{} · {} focused · {count} completed",
                if summary_date == today { "Today" } else { summary_date },
                duration(focused)
            )))
            .child(
                div()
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
                                "history-prev-day",
                                "<",
                                false,
                                theme,
                                cx.listener(|view, _, _, cx| {
                                    let dates = view.history_dates();
                                    view.history_date = match view.history_date.as_deref() {
                                        None => dates.first().cloned(),
                                        Some(current) => dates
                                            .iter()
                                            .position(|d| d == current)
                                            .and_then(|i| dates.get(i + 1))
                                            .cloned(),
                                    };
                                    cx.notify();
                                }),
                            ))
                            .child(
                                div()
                                    .px_1()
                                    .text_sm()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme.text)
                                    .child(match selected_date {
                                        None => "All dates".to_string(),
                                        Some(d) if d == today => format!("Today · {d}"),
                                        Some(d) => d.to_string(),
                                    }),
                            )
                            .child(choice_button(
                                "history-next-day",
                                ">",
                                false,
                                theme,
                                cx.listener(|view, _, _, cx| {
                                    if let Some(current) = view.history_date.as_deref() {
                                        let dates = view.history_dates();
                                        let i = dates.iter().position(|d| d == current).unwrap_or(0);
                                        view.history_date = dates.get(i.saturating_sub(1)).cloned();
                                    }
                                    cx.notify();
                                }),
                            )),
                    )
                    .when(selected_date.is_some(), |el| {
                        el.child(
                            div()
                                .flex()
                                .items_center()
                                .gap_1()
                                .child(choice_button(
                                    "history-today-btn",
                                    "Today",
                                    false,
                                    theme,
                                    cx.listener(|view, _, _, cx| {
                                        view.history_date = Some(view.daily_date.clone());
                                        cx.notify();
                                    }),
                                ))
                                .child(choice_button(
                                    "history-all-btn",
                                    "All",
                                    false,
                                    theme,
                                    cx.listener(|view, _, _, cx| {
                                        view.history_date = None;
                                        cx.notify();
                                    }),
                                )),
                        )
                    }),
            )
            .child(
                div()
                    .flex()
                    .gap_1()
                    .p_1()
                    .rounded(style::RADIUS_MD)
                    .bg(theme.surface)
                    .border_1()
                    .border_color(theme.border)
                    .child(history_tab_button(
                        "history-tab-tasks",
                        format!("Tasks ({task_count})"),
                        self.history_tab == HistoryTab::Tasks,
                        theme,
                        cx.listener(|view, _, _, cx| {
                            view.cancel_edit();
                            view.history_tab = HistoryTab::Tasks;
                            cx.notify();
                        }),
                    ))
                    .child(history_tab_button(
                        "history-tab-sessions",
                        format!("Focus sessions ({session_count})"),
                        self.history_tab == HistoryTab::Sessions,
                        theme,
                        cx.listener(|view, _, _, cx| {
                            view.cancel_edit();
                            view.history_tab = HistoryTab::Sessions;
                            cx.notify();
                        }),
                    )),
            )
            .child(list)
    }
}
