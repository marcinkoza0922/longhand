//! Review preview ownership and the measured origin of the passage connector.

use super::{Inspector, Item, ReviewKey};
use crate::inspector::{InspectorEvent, InspectorTab};
use gpui_kit::*;
use std::{cell::Cell, rc::Rc};

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Source {
    Pointer,
    Keyboard,
}

type Origin = (Point<Pixels>, Hsla);

#[derive(Clone)]
pub(super) struct Row {
    pub handle: FocusHandle,
    origin: Rc<Cell<Option<Origin>>>,
}

impl Row {
    pub fn new(cx: &Context<Inspector>) -> Self {
        Self {
            handle: cx.focus_handle().tab_stop(true),
            origin: Rc::default(),
        }
    }

    pub fn measure(&self, accent: Hsla) -> impl IntoElement {
        let origin = self.origin.clone();
        canvas(
            move |bounds, window, _| {
                let visible = bounds.intersect(&window.content_mask().bounds);
                origin.set(
                    (visible.size.height > px(0.))
                        .then(|| (point(visible.left(), visible.center().y), accent)),
                );
            },
            |_, (), _, _| {},
        )
        .absolute()
        .inset_0()
    }
}

impl Inspector {
    pub(crate) fn preview_origin(&self, key: &ReviewKey) -> Option<Origin> {
        let (active, _) = self.review.preview.as_ref()?;
        if active != key || self.review.collapsed(self.review.find(key)?) {
            return None;
        }
        self.review.handles.get(key)?.origin.get()
    }

    pub(crate) fn end_preview(&mut self, cx: &mut Context<Self>) {
        self.review.blur = None;
        if self.review.preview.take().is_some() {
            cx.emit(InspectorEvent::ReviewPreview(None));
        }
    }

    fn preview(&mut self, key: &ReviewKey, source: Source, cx: &mut Context<Self>) {
        if self.review.expanded.as_ref() == Some(key) {
            self.end_preview(cx);
            return;
        }
        if self
            .review
            .preview
            .as_ref()
            .is_some_and(|(active, owner)| active == key && *owner == source)
        {
            return;
        }
        self.review.blur = None;
        let target = self
            .review
            .groups
            .values()
            .flatten()
            .find(|item| &item.key == key)
            .and_then(Item::hover_target);
        if let Some(target) = target {
            self.review.preview = Some((key.clone(), source));
            cx.emit(InspectorEvent::ReviewPreview(Some((key.clone(), target))));
        } else {
            self.end_preview(cx);
        }
    }

    pub(in crate::inspector) fn review_keystroke(
        &mut self,
        event: &KeystrokeEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.tab != InspectorTab::Review || event.keystroke.key != "tab" {
            return;
        }
        self.review.pointer = Some(window.mouse_position());
        let focused = self
            .review
            .handles
            .iter()
            .find(|(_, row)| row.handle.is_focused(window))
            .map(|(key, row)| (key.clone(), row.handle.clone()));
        let Some((key, handle)) = focused else {
            self.end_preview(cx);
            return;
        };
        if self.review.motion.values().any(crate::disclosure::Disclosure::running) {
            self.review.motion.clear();
            cx.notify();
        }
        self.preview(&key, Source::Keyboard, cx);
        self.review.blur = Some(cx.on_blur(&handle, window, move |this, _, cx| {
            if this.review.preview.as_ref() == Some(&(key.clone(), Source::Keyboard)) {
                this.end_preview(cx);
            }
        }));
    }
}

impl Item {
    pub(super) fn hover_listener(
        &self,
        cx: &Context<Inspector>,
    ) -> impl Fn(&bool, &mut Window, &mut App) + 'static {
        let key = self.key.clone();
        cx.listener(move |this, hovered: &bool, window, cx| {
            if *hovered {
                this.review.hovered = Some(key.clone());
                if this.review.pointer != Some(window.mouse_position()) {
                    this.review.pointer = None;
                    this.preview(&key, Source::Pointer, cx);
                }
            } else if this.review.hovered.as_ref() == Some(&key) {
                // An enter can precede the old row's exit.
                this.review.hovered = None;
                if this.review.pointer != Some(window.mouse_position()) {
                    this.review.pointer = None;
                }
                if this.review.preview.as_ref() == Some(&(key.clone(), Source::Pointer)) {
                    this.end_preview(cx);
                }
            }
        })
    }
}
/// The group clips its rows together. Measure the requested row in the
/// scroll viewport after layout so a jump still targets the individual item.
pub(super) fn reveal_target(scroll: ScrollHandle) -> impl IntoElement {
    canvas(
        move |bounds, window, _| {
            let viewport = scroll.bounds();
            let delta = if bounds.size.height > viewport.size.height || bounds.top() < viewport.top() {
                viewport.top() - bounds.top()
            } else {
                (viewport.bottom() - bounds.bottom()).min(px(0.))
            };
            if delta != px(0.) {
                let mut offset = scroll.offset();
                offset.y += delta;
                scroll.set_offset(offset);
                window.request_animation_frame();
            }
        },
        |_, (), _, _| {},
    ).absolute().inset_0()
}
