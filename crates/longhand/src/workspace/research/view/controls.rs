//! Image-local commands, panning, placement and hit testing.
use super::*;
use crate::picker::{Picker, PickerItem};

impl ResearchView {
    pub(super) fn controls(&self, _window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut bar = h_flex().gap_1().flex_wrap();
        for (label, key) in [
            ("−", "-"),
            ("+", "="),
            ("Fit", "0"),
            ("100%", "1"),
            ("Rotate", "r"),
            ("More…", "m"),
        ] {
            bar = bar.child(Button::new(key).small().label(label).on_click(cx.listener(
                move |v, _, window, cx| {
                    window.focus(&v.focus, cx);
                    v.command(key, window, cx);
                },
            )));
        }
        if self.album.as_ref().is_ok_and(|a| !a.details.is_empty()) {
            bar = bar.child(
                Button::new("find-image-detail")
                    .small()
                    .label("Find…")
                    .on_click(cx.listener(|v, _, window, cx| v.find(window, cx))),
            );
        }
        bar
    }

    pub(super) fn toggle_fullscreen(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.fullscreen {
            self.restore_window = !window.is_fullscreen();
        }
        self.fullscreen = !self.fullscreen;
        if self.restore_window && window.is_fullscreen() != self.fullscreen {
            window.toggle_fullscreen();
        }
        window.focus(&self.focus, cx);
        self.workspace.update(cx, |_, cx| cx.notify()).ok();
        cx.notify();
    }
    pub(super) fn more(&self, window: &mut Window, cx: &mut Context<Self>) {
        let mut choices = vec![
            ("Add pin", "p"),
            ("Add rectangle", "b"),
            ("Add arrow", "a"),
            ("Save view…", "v"),
            (
                if self.hidden {
                    "Show marks"
                } else {
                    "Hide marks"
                },
                "h",
            ),
            (
                if self.fullscreen {
                    "Exit fullscreen"
                } else {
                    "Fullscreen"
                },
                "f",
            ),
            ("Browse folder images…", "g"),
        ];
        if self.pdf.is_some() {
            choices.retain(|(_, key)| !matches!(*key, "f" | "g"));
            choices.insert(1, ("Highlight region", "l"));
        }
        if let Some(d) = self.current() {
            choices.push(("Edit selected detail…", "e"));
            choices.push(("Remove selected detail…", "d"));
            if self.pdf.is_none() && d.kind == Kind::Rectangle && self.matches(d) {
                choices.push(("Save rectangle as crop", "c"));
            }
        }
        let items = choices
            .iter()
            .map(|(label, k)| PickerItem::new(*label).detail(k.to_uppercase()))
            .collect();
        let view = cx.entity().downgrade();
        Picker::open(
            if self.pdf.is_some() {
                "Annotate PDF"
            } else {
                "Image actions"
            },
            items,
            move |i, window, cx| {
                if let Some((_, key)) = choices.get(i) {
                    view.update(cx, |v, cx| {
                        v.command(key, window, cx);
                    })
                    .ok();
                }
            },
            window,
            cx,
        );
    }

    pub(super) fn key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !(self.pdf.is_some() && event.keystroke.key == "/")
            && !event.keystroke.modifiers.modified() && self.command(&event.keystroke.key, window, cx) {
            cx.stop_propagation();
        }
    }
    pub(super) fn command(
        &mut self,
        key: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.pdf.is_some()
            && !matches!(
                key,
                "-" | "="
                    | "+"
                    | "0"
                    | "left"
                    | "right"
                    | "up"
                    | "down"
                    | "p"
                    | "b"
                    | "a"
                    | "enter"
                    | "escape"
                    | "e"
                    | "d"
                    | "h"
                    | "v"
                    | "l"
            )
        {
            return self.pdf_command(key, window, cx);
        }
        let Some(frame) = self.frame() else {
            return false;
        };
        let center = self.viewport.get().center();
        match key {
            "m" => self.more(window, cx),
            "-" => self.zoom(0.8, center),
            "=" | "+" => self.zoom(1.25, center),
            "0" => {
                self.camera = Camera {
                    turns: self.camera.turns,
                    ..Camera::default()
                }
            }
            "1" => self.camera.scale = 1.,
            "r" => {
                self.camera.turns = (self.camera.turns + 1) % 4;
                self.load_picture(cx);
            }
            "f" => self.toggle_fullscreen(window, cx),
            "left" | "right" | "up" | "down" => {
                let step = px(32.);
                let delta = match key {
                    "left" => point(-step, px(0.)),
                    "right" => point(step, px(0.)),
                    "up" => point(px(0.), -step),
                    _ => point(px(0.), step),
                };
                self.camera.center = frame.source(center + delta);
            }
            "p" | "b" | "a" | "l" if key != "l" || self.pdf.is_some() => {
                self.tool = Some(match key {
                    "p" => Kind::Pin,
                    "b" => Kind::Rectangle,
                    "l" => Kind::Highlight,
                    _ => Kind::Arrow,
                });
                self.start = None;
                self.hidden = false;
                self.selected = None;
                self.arrival.clear();
            }
            "enter" if self.tool.is_some() => self.place(self.camera.center, window, cx),
            "v" => self.add(
                Kind::View,
                self.camera.center,
                self.camera.center,
                window,
                cx,
            ),
            "h" => self.hidden = !self.hidden,
            "/" => self.find(window, cx),
            "e" if self.current().is_some() => self.edit(window, cx),
            "d" if self.current().is_some() => self.remove_detail(window, cx),
            "c" => self.crop(window, cx),
            "g" => {
                if self.fullscreen {
                    self.toggle_fullscreen(window, cx);
                }
                if let Some((folder, _)) = self.path.rsplit_once('/') {
                    self.workspace
                        .update(cx, |ws, cx| ws.gallery(folder.to_owned(), window, cx))
                        .ok();
                }
            }
            "escape" if self.tool.is_some() || self.selected.is_some() => {
                self.tool = None;
                self.start = None;
                self.selected = None;
                self.arrival.clear();
            }
            "escape" if self.fullscreen => self.toggle_fullscreen(window, cx),
            _ => return false,
        }
        cx.notify();
        true
    }
    fn zoom(&mut self, factor: f32, anchor: Point<Pixels>) {
        if let Some(f) = self.frame() {
            let anchor = if f.contains(anchor) {
                anchor
            } else {
                self.viewport.get().center()
            };
            let target = f.source(anchor);
            self.camera.scale = (f.scale * factor).clamp(0.0001, 32.);
            if let Some(next) = self.frame() {
                self.camera.center =
                    next.source(self.viewport.get().center() + (next.screen(target) - anchor));
            }
        }
    }
    pub(super) fn wheel(&mut self, e: &ScrollEvent, _: &mut Window, cx: &mut Context<Self>) {
        let steps = match e.delta {
            ScrollDelta::Lines(d) => d.y,
            ScrollDelta::Pixels(d) => f32::from(d.y) / 80.,
        };
        self.zoom(1.2_f32.powf(steps.clamp(-5., 5.)), e.position);
        cx.stop_propagation();
        cx.notify();
    }
    pub(super) fn motion(&mut self, e: &MouseMoveEvent, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(from) = self.drag
            && let Some(f) = self.frame()
        {
            self.camera.center = f.source(self.viewport.get().center() + (from - e.position));
            self.drag = Some(e.position);
            cx.notify();
        }
    }
    pub(super) fn up(&mut self, _: &MouseUpEvent, _: &mut Window, _: &mut Context<Self>) {
        self.drag = None;
    }
    pub(super) fn down(&mut self, e: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
        let Some(f) = self.frame() else { return };
        if self.tool.is_some() {
            if f.contains(e.position) {
                self.place(f.source(e.position), window, cx);
            }
        } else {
            let hit = self
                .marks()
                .filter(|d| hit(d.kind, f.screen(d.start), f.screen(d.end), e.position))
                .map(|d| d.id)
                .last();
            self.selected = hit;
            self.arrival.clear();
            self.drag = Some(e.position);
        }
        cx.notify();
    }
    fn place(&mut self, spot: Spot, window: &mut Window, cx: &mut Context<Self>) {
        let Some(kind) = self.tool else { return };
        if kind != Kind::Pin && self.start.is_none() {
            self.start = Some(spot);
            return;
        }
        let start = self.start.unwrap_or(spot);
        if (matches!(kind, Kind::Rectangle | Kind::Highlight)
            && ((start.x - spot.x).abs() < f32::EPSILON || (start.y - spot.y).abs() < f32::EPSILON))
            || (kind == Kind::Arrow && start == spot)
        {
            return;
        }
        self.start = None;
        self.tool = None;
        self.add(kind, start, spot, window, cx);
    }
}

fn hit(kind: Kind, a: Point<Pixels>, b: Point<Pixels>, p: Point<Pixels>) -> bool {
    let (x, y) = (f32::from(p.x - a.x), f32::from(p.y - a.y));
    let (dx, dy) = (f32::from(b.x - a.x), f32::from(b.y - a.y));
    if matches!(kind, Kind::Rectangle | Kind::Highlight) {
        return (dx.min(0.) - 6. ..=dx.max(0.) + 6.).contains(&x)
            && (dy.min(0.) - 6. ..=dy.max(0.) + 6.).contains(&y);
    }
    let t = ((x * dx + y * dy) / (dx * dx + dy * dy).max(0.001)).clamp(0., 1.);
    (x - dx * t).hypot(y - dy * t) <= 10.
}
