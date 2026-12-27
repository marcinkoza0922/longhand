//! Measured gradient surfaces and window-level drag capture.
use super::*;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::prelude::FluentBuilder as _;
use std::{cell::Cell, rc::Rc};

fn gradient(angle: f32, a: Hsla, b: Hsla) -> Background {
    linear_gradient(angle, linear_color_stop(a, 0.), linear_color_stop(b, 1.))
}

impl Picker {
    fn drag_to(&mut self, p: Point<Pixels>, w: &mut Window, cx: &mut Context<Self>) {
        let Some((axis, bounds)) = self.drag else { return };
        if self.state.hsv.pointer(axis, bounds, p) {
            self.changed(w, cx);
        }
    }

    pub(super) fn gradient(&self, axis: Axis, w: &Window, cx: &mut Context<Self>) -> Stateful<Div> {
        let hsv = &self.state.hsv;
        let square = axis == Axis::Square;
        let focus = if square { self.square.clone() } else { self.hue.clone() };
        let bounds = Rc::new(Cell::new(Bounds::default()));
        let measure = bounds.clone();
        let entity = cx.entity().downgrade();
        let capture = self.drag.is_some_and(|(a, _)| a == axis);
        let surface = canvas(
            move |b, _, _| measure.set(b),
            move |_, (), window, _| {
                if !capture {
                    return;
                }
                let moving = entity.clone();
                window.on_mouse_event(move |ev: &MouseMoveEvent, phase, w, cx| {
                    if phase == DispatchPhase::Capture && ev.dragging() {
                        moving.update(cx, |p, cx| p.drag_to(ev.position, w, cx)).ok();
                    }
                });
                window.on_mouse_event(move |ev: &MouseUpEvent, phase, w, cx| {
                    if phase == DispatchPhase::Capture && ev.button == MouseButton::Left {
                        entity
                            .update(cx, |p, cx| {
                                p.drag_to(ev.position, w, cx);
                                p.drag = None;
                                cx.notify();
                            })
                            .ok();
                    }
                });
            },
        )
        .absolute()
        .size_full();
        let white = rgb(0xffffff).into();
        let black: Hsla = rgb(0).into();
        let marker = div()
            .absolute()
            .top(relative(if square { 1. - hsv.value } else { hsv.hue / 360. }))
            .left(relative(if square { hsv.saturation } else { 0. }))
            .mt(px(-7.))
            .when(square, |d| d.ml(px(-7.)).size(px(14.)).rounded_full())
            .when(!square, |d| d.w_full().h(px(14.)))
            .border_2()
            .border_color(white)
            .child(
                div()
                    .size_full()
                    .border_2()
                    .border_color(black)
                    .when(square, |d| d.rounded_full()),
            );
        let colors = [0xff0000, 0xffff00, 0x00ff00, 0x00ffff, 0x0000ff, 0xff00ff, 0xff0000];
        let fill = if square {
            let hue = Hsv {
                hue: hsv.hue,
                saturation: 1.,
                value: 1.,
            }
            .color();
            div()
                .size_full()
                .bg(gradient(90., white, crate::theme::hsla(hue)))
                .child(div().size_full().bg(gradient(180., black.opacity(0.), black)))
        } else {
            v_flex().size_full().children(colors.windows(2).filter_map(|pair| {
                let [a, b] = pair else { return None };
                Some(
                    div()
                        .flex_1()
                        .w_full()
                        .bg(gradient(180., rgb(*a).into(), rgb(*b).into())),
                )
            }))
        };
        let label = if square {
            format!(
                "Saturation {:.0}%, brightness {:.0}%",
                hsv.saturation * 100.,
                hsv.value * 100.
            )
        } else {
            format!("Hue {:.0}°", hsv.hue)
        };
        div()
            .id(if square { "color-square" } else { "color-hue" })
            .track_focus(&focus)
            .relative()
            .h_full()
            .when(square, |d| d.flex_1())
            .when(!square, |d| d.w_8())
            .cursor_crosshair()
            .when(focus.is_focused(w), |d| d.border_2().border_color(cx.theme().primary))
            .child(fill)
            .child(surface)
            .child(marker)
            .tooltip(move |window, cx| Tooltip::new(label.clone()).build(window, cx))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |p, e: &MouseDownEvent, w, cx| {
                    focus.focus(w, cx);
                    p.drag = Some((axis, bounds.get()));
                    p.drag_to(e.position, w, cx);
                    cx.notify();
                    cx.stop_propagation();
                }),
            )
            .on_key_down(cx.listener(move |p, e: &KeyDownEvent, w, cx| {
                let key = e.keystroke.key.as_str();
                if key == "enter" {
                    p.apply(w, cx);
                } else if p.state.hsv.step(axis, key, e.keystroke.modifiers.shift) {
                    p.changed(w, cx);
                } else {
                    return;
                }
                cx.stop_propagation();
            }))
    }
}
