//! Reusable GPUI widget helpers for Pomotrax.

use std::f32::consts::{FRAC_PI_2, TAU};

use gpui::{
    App, ClickEvent, FontWeight, InteractiveElement, IntoElement, LineCap, ParentElement,
    PathBuilder, PathStyle, Rgba, StatefulInteractiveElement, StrokeOptions, Styled, Window,
    canvas, div, point, px,
};

use crate::theme::Palette;

/// Draw a full track and an accent arc from 12 o'clock, clockwise.
pub(crate) fn progress_ring(progress: f32, accent: Rgba, track: Rgba) -> impl IntoElement {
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

pub(crate) fn cycle_dots(done: u32, every: u32, accent: Rgba, theme: Palette) -> impl IntoElement {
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

pub(crate) fn card(theme: Palette) -> gpui::Div {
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

pub(crate) fn section_label(label: &'static str, theme: Palette) -> impl IntoElement {
    div()
        .text_xs()
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(theme.muted)
        .child(label)
}

pub(crate) fn primary_button(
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

pub(crate) fn secondary_button(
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

pub(crate) fn ghost_button(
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

pub(crate) fn nudge_button(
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

pub(crate) fn stepper_row(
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

pub(crate) fn toggle_row(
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

pub(crate) fn toggle_switch(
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

pub(crate) fn choice_button(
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

pub(crate) fn icon_button(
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
