//! Reusable GPUI widget helpers for Pomotrax.

use std::f32::consts::{FRAC_PI_2, TAU};

use gpui::{
    App, ClickEvent, FontWeight, InteractiveElement, IntoElement, LineCap, MouseButton,
    ParentElement, PathBuilder, PathStyle, Rgba, StatefulInteractiveElement, StrokeOptions, Styled,
    Window, canvas, div, point, px,
};

use crate::theme::Palette;
use crate::topmost;

use super::style;
/// Draw a full track and an accent arc from 12 o'clock, clockwise.
pub(crate) fn progress_ring(progress: f32, accent: Rgba, track: Rgba) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            let center = bounds.center();
            let radius = (bounds.size.width.min(bounds.size.height) - px(14.0)) / 2.0;
            let line_width = 8.0;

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

/// Draw progress clockwise around a rounded rectangle.
pub(crate) fn progress_outline(
    width: f32,
    height: f32,
    radius: f32,
    progress: f32,
    accent: Rgba,
    track: Rgba,
) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            let line_width = 3.0;
            // Keep the outer edge of the stroke on the window edge and match
            // the window corner radius.
            let inset = line_width / 2.0;
            let r = (radius - inset).max(0.0).min((height - 2.0 * inset) / 2.0);
            let corners = [
                (width - inset - r, inset + r, -FRAC_PI_2),
                (width - inset - r, height - inset - r, 0.0),
                (inset + r, height - inset - r, FRAC_PI_2),
                (inset + r, inset + r, 2.0 * FRAC_PI_2),
            ];
            let mut points = Vec::with_capacity(37);
            for (x, y, start) in corners {
                for step in 0..=8 {
                    let angle = start + FRAC_PI_2 * step as f32 / 8.0;
                    points.push((x + r * angle.cos(), y + r * angle.sin()));
                }
            }
            points.push(points[0]);
            let lengths: Vec<f32> = points
                .windows(2)
                .map(|pair| (pair[1].0 - pair[0].0).hypot(pair[1].1 - pair[0].1))
                .collect();
            let total: f32 = lengths.iter().sum();
            let position = |x, y| point(bounds.origin.x + px(x), bounds.origin.y + px(y));
            let mut draw = |fraction: f32, color: Rgba| {
                if fraction <= 0.0 {
                    return;
                }
                let mut path =
                    PathBuilder::stroke(px(line_width)).with_style(PathStyle::Stroke(StrokeOptions {
                        line_width,
                        line_cap: LineCap::Round,
                        ..Default::default()
                    }));
                path.move_to(position(points[0].0, points[0].1));
                let mut remaining = total * fraction.clamp(0.0, 1.0);
                for (pair, length) in points.windows(2).zip(&lengths) {
                    if *length <= f32::EPSILON {
                        continue;
                    }
                    let part = (remaining / length).min(1.0);
                    path.line_to(position(
                        pair[0].0 + (pair[1].0 - pair[0].0) * part,
                        pair[0].1 + (pair[1].1 - pair[0].1) * part,
                    ));
                    remaining -= length;
                    if remaining <= 0.0 {
                        break;
                    }
                }
                if let Ok(path) = path.build() {
                    window.paint_path(path, color);
                }
            };
            draw(1.0, track);
            draw(progress, accent);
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
        row = row.child(div().size(px(8.0)).rounded_full().bg(if i < filled {
            accent
        } else {
            theme.track
        }));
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
        .p(px(style::CARD_PADDING))
        .rounded(style::RADIUS_LG)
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
        .flex_1()
        .h(px(46.0))
        .flex()
        .items_center()
        .justify_center()
        .rounded(style::RADIUS_MD)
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

pub(crate) fn timer_secondary_button(
    id: &'static str,
    label: &'static str,
    theme: Palette,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .flex_1()
        .h(px(46.0))
        .flex()
        .items_center()
        .justify_center()
        .rounded(style::RADIUS_MD)
        .bg(theme.surface)
        .border_1()
        .border_color(theme.border)
        .hover(move |style| style.bg(theme.surface_hover))
        .active(move |style| style.bg(theme.surface_pressed))
        .cursor_pointer()
        .text_color(theme.muted)
        .text_sm()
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
        .h(px(30.0))
        .px_2()
        .flex()
        .items_center()
        .justify_center()
        .rounded(style::RADIUS_SM)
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
        .rounded(style::RADIUS_SM)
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
    let track = if on {
        theme.accent
    } else {
        theme.surface_hover
    };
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
        .rounded(style::RADIUS_SM)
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

/// One equal-width segment of a horizontal preset control.
pub(crate) fn segment_button(
    id: &'static str,
    label: &'static str,
    selected: bool,
    theme: Palette,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .flex_1()
        .h(px(30.0))
        .flex()
        .items_center()
        .justify_center()
        .rounded(style::RADIUS_SM)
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

/// Header of a secondary screen: left action, draggable centered title, right action.
pub(crate) fn screen_header(
    drag_id: &'static str,
    title: &'static str,
    theme: Palette,
    left: impl IntoElement,
    right: impl IntoElement,
) -> impl IntoElement {
    div()
        .w_full()
        .flex()
        .items_center()
        .justify_between()
        .gap_2()
        .child(
            div()
                .min_w(px(72.0))
                .flex()
                .items_center()
                .justify_start()
                .child(left),
        )
        .child(
            div()
                .id(drag_id)
                .flex_1()
                .h(px(32.0))
                .flex()
                .items_center()
                .justify_center()
                .cursor_grab()
                .on_mouse_down(MouseButton::Left, |_, window, _| {
                    topmost::start_window_drag(window);
                })
                .child(
                    div()
                        .text_base()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.text)
                        .child(title),
                ),
        )
        .child(
            div()
                .min_w(px(72.0))
                .flex()
                .items_center()
                .justify_end()
                .child(right),
        )
}

/// One equal-width tab in the timer navigation bar.
pub(crate) fn nav_tab(
    id: &'static str,
    label: &'static str,
    theme: Palette,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .flex_1()
        .h(px(32.0))
        .flex()
        .items_center()
        .justify_center()
        .rounded(style::RADIUS_SM)
        .hover(move |s| s.bg(theme.surface_hover))
        .active(move |s| s.bg(theme.surface_pressed))
        .cursor_pointer()
        .text_color(theme.muted)
        .text_sm()
        .font_weight(FontWeight::MEDIUM)
        .on_click(on_click)
        .child(label)
}

pub(crate) fn icon_button(
    id: &'static str,
    label: &'static str,
    theme: Palette,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    icon_button_content(id, label, theme, on_click)
}

pub(crate) fn expand_button(
    id: &'static str,
    theme: Palette,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let arrow = canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            let center = bounds.center();
            let mut path =
                PathBuilder::stroke(px(1.7)).with_style(PathStyle::Stroke(StrokeOptions {
                    line_width: 1.7,
                    line_cap: LineCap::Round,
                    ..Default::default()
                }));
            path.move_to(point(center.x - px(5.0), center.y + px(5.0)));
            path.line_to(point(center.x + px(5.0), center.y - px(5.0)));
            path.move_to(point(center.x - px(2.0), center.y - px(5.0)));
            path.line_to(point(center.x + px(5.0), center.y - px(5.0)));
            path.line_to(point(center.x + px(5.0), center.y + px(2.0)));
            if let Ok(path) = path.build() {
                window.paint_path(path, theme.text);
            }
        },
    )
    .size(px(16.0));
    icon_button_content(id, arrow, theme, on_click)
}

fn icon_button_content(
    id: &'static str,
    content: impl IntoElement,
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
        .rounded(style::RADIUS_SM)
        .bg(theme.surface_hover)
        .hover(move |style| style.bg(theme.surface_pressed))
        .active(move |style| style.opacity(0.7))
        .cursor_pointer()
        .text_color(theme.text)
        .text_sm()
        .font_weight(FontWeight::SEMIBOLD)
        .on_click(on_click)
        .child(content)
}
