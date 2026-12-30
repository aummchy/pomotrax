//! Config screen: timer durations via sliders and typed values.

use gpui::{
    Context, FontWeight, InteractiveElement, IntoElement, MouseButton, MouseDownEvent,
    MouseMoveEvent, Pixels, ParentElement, StatefulInteractiveElement, Styled, div, px,
};

use crate::theme::Palette;
use crate::timer::TimerConfig;
use crate::{EditTarget, Field, FULL_WIDTH, Pomotrax, Screen, topmost};

use super::widgets::{card, ghost_button, section_label};

// Fixed geometry of the 560 px Full window: 20 px root padding, 1 px card
// border, 12 px card padding. Mouse coordinates are window-local, so the slider
// needs its x offset and width to map a drag to minutes.
const ROW_LEFT: f32 = 20.0 + 1.0 + 12.0;
const LABEL_W: f32 = 88.0;
const GAP: f32 = 8.0;
const VALUE_W: f32 = 96.0;
const CARD_CONTENT_W: f32 = FULL_WIDTH - 2.0 * ROW_LEFT;
const TRACK_X: f32 = ROW_LEFT + LABEL_W + GAP;
const TRACK_W: f32 = CARD_CONTENT_W - LABEL_W - GAP * 2.0 - VALUE_W;
const THUMB_SIZE: f32 = 16.0;

fn current_minutes(config: TimerConfig, field: Field) -> u64 {
    match field {
        Field::Work => config.work_secs / 60,
        Field::ShortBreak => config.short_break_secs / 60,
        Field::LongBreak => config.long_break_secs / 60,
        Field::LongBreakAfter => config.long_break_after as u64,
    }
}

fn slider_minutes(field: Field, position_x: Pixels) -> u64 {
    let (min, max) = field.slider_range();
    let fraction = ((f32::from(position_x) - TRACK_X) / TRACK_W).clamp(0.0, 1.0);
    (min as f32 + fraction * (max - min) as f32).round() as u64
}

impl Pomotrax {
    fn field_value_text(&self, field: Field, current_val: u64, unit: &str) -> String {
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

    fn slider_row(
        &self,
        field: Field,
        label: &'static str,
        unit: &'static str,
        cx: &mut Context<Self>,
        theme: Palette,
    ) -> impl IntoElement {
        let config = self.timer.config();
        let mins = current_minutes(config, field);
        let (min, max) = field.slider_range();
        let fraction = (mins.saturating_sub(min)) as f32 / (max - min) as f32;
        let editing = self.editing == Some(EditTarget::Field(field));
        let value_text = self.field_value_text(field, mins, unit);

        div()
            .w_full()
            .h(px(34.0))
            .flex()
            .items_center()
            .gap_2()
            .child(
                div()
                    .w(px(LABEL_W))
                    .text_sm()
                    .text_color(theme.text)
                    .child(label),
            )
            .child(
                div()
                    .id(format!("slider-{field:?}"))
                    .flex_1()
                    .h(px(28.0))
                    .flex()
                    .items_center()
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |view, event: &MouseDownEvent, _, cx| {
                            view.dragging_slider = Some(field);
                            view.set_field_minutes(field, slider_minutes(field, event.position.x));
                            cx.notify();
                        }),
                    )
                    .on_mouse_move(cx.listener(move |view, event: &MouseMoveEvent, _, cx| {
                        if view.dragging_slider == Some(field) {
                            let mins = slider_minutes(field, event.position.x);
                            if mins != current_minutes(view.timer.config(), field) {
                                view.set_field_minutes(field, mins);
                                cx.notify();
                            }
                        }
                    }))
                    .on_mouse_up(MouseButton::Left, cx.listener(|view, _, _, cx| {
                        view.finish_slider_drag();
                        cx.notify();
                    }))
                    .on_mouse_up_out(MouseButton::Left, cx.listener(|view, _, _, cx| {
                        view.finish_slider_drag();
                        cx.notify();
                    }))
                    .child(
                        div()
                            .relative()
                            .w_full()
                            .h(px(20.0))
                            .child(
                                div()
                                    .absolute()
                                    .left_0()
                                    .top(px(7.0))
                                    .w_full()
                                    .h(px(6.0))
                                    .rounded_full()
                                    .bg(theme.track)
                                    .child(
                                        div()
                                            .h_full()
                                            .w(px(TRACK_W * fraction))
                                            .rounded_full()
                                            .bg(theme.accent),
                                    ),
                            )
                            // Thumb knob shows that the row is draggable.
                            .child(
                                div()
                                    .absolute()
                                    .left(px((TRACK_W * fraction - THUMB_SIZE / 2.0)
                                        .clamp(0.0, TRACK_W - THUMB_SIZE)))
                                    .top(px(2.0))
                                    .size(px(THUMB_SIZE))
                                    .rounded_full()
                                    .bg(theme.on_accent)
                                    .border_2()
                                    .border_color(theme.accent),
                            ),
                    ),
            )
            .child(self.value_button(field, value_text, editing, cx, theme))
    }

    fn value_button(
        &self,
        field: Field,
        text: String,
        editing: bool,
        cx: &mut Context<Self>,
        theme: Palette,
    ) -> impl IntoElement {
        div()
            .id(format!("config-val-{field:?}"))
            .w(px(VALUE_W))
            .px_2()
            .py_1()
            .rounded(px(8.0))
            .bg(if editing {
                theme.surface_hover
            } else {
                theme.surface
            })
            .border_1()
            .border_color(if editing { theme.accent } else { theme.border })
            .cursor_pointer()
            .text_center()
            .text_sm()
            .text_color(if editing { theme.accent } else { theme.text })
            .on_click(cx.listener(move |view, _, _, cx| {
                let val = current_minutes(view.timer.config(), field);
                view.start_edit(EditTarget::Field(field), val);
                cx.notify();
            }))
            .child(text)
    }

    pub(crate) fn config_view(
        &self,
        cx: &mut Context<Self>,
        theme: Palette,
    ) -> impl IntoElement {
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
                        "close-config",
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
                            .id("config-drag")
                            .flex_1()
                            .text_center()
                            .text_base()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.text)
                            .cursor_grab()
                            .on_mouse_down(MouseButton::Left, |_, window, _| {
                                topmost::start_window_drag(window);
                            })
                            .child("Config"),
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
            .child(section_label("Durations — drag or click value to type", theme))
            .child(
                card(theme)
                    .child(self.slider_row(Field::Work, "Work", "min", cx, theme))
                    .child(self.slider_row(Field::ShortBreak, "Short break", "min", cx, theme))
                    .child(self.slider_row(Field::LongBreak, "Long break", "min", cx, theme))
                    .child(self.slider_row(
                        Field::LongBreakAfter,
                        "Long break after",
                        "cycles",
                        cx,
                        theme,
                    )),
            )
    }
}
