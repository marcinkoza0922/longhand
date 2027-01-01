//! Animate the space occupied by a command strip or a navigation column.
//! Only columns retain a drawing during closure. Replaying command labels
//! beside the live menu would show the current selection twice.

use super::Reflow;
use gpui_kit::{component::h_flex, prelude::FluentBuilder as _, *};
use std::{cell::RefCell, ops::Range, rc::Rc};

type Marker = Rc<RefCell<Option<(Bounds<Pixels>, Range<usize>)>>>;

#[derive(Default)]
struct Slot {
    marker: Marker,
    outgoing: Option<(Bounds<Pixels>, Rc<PreviousPaint>)>,
    presentation: u8,
    previous: Reflow,
    shown: Pixels,
}

#[derive(IntoElement)]
struct Swap {
    child: AnyElement,
    frame: Reflow,
    presentation: u8,
    side: Option<Side>,
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Side {
    Leading,
    Trailing,
}

impl Reflow {
    pub(crate) fn commands(self, compact: bool, icons: bool, child: AnyElement) -> impl IntoElement {
        Swap {
            child,
            frame: self,
            side: None,
            presentation: u8::from(compact) + u8::from(icons),
        }
    }
    /// The same treatment for a navigation column beside a reading area.
    /// Once closed, only its drawing can remain in the shrinking clip.
    pub(crate) fn column(self, side: Side, content: Option<AnyElement>) -> impl IntoElement {
        let visible = content.is_some();
        let child = content.unwrap_or_else(|| div().flex_none().w(px(0.)).h_full().into_any_element());
        Swap {
            child,
            frame: self,
            side: Some(side),
            presentation: u8::from(visible),
        }
    }
}

impl RenderOnce for Swap {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let trailing = self.side == Some(Side::Trailing);
        let key = if self.side.is_some() {
            "pane-column"
        } else {
            "pane-command-slot"
        };
        let slot = window.use_keyed_state(key, cx, |_, _| Slot::default());
        let frame = self.frame;
        let (width, marker, outgoing) = slot.update(cx, |slot, _| {
            let last = slot.marker.borrow_mut().take();
            let changed = self.presentation != slot.presentation;
            if !frame.moving() || self.side.is_none() {
                slot.outgoing = None;
            } else if changed {
                slot.outgoing = last
                    .as_ref()
                    .and_then(|(bounds, range)| Some((*bounds, Rc::new(window.previous_paint(range.clone())?))));
            }
            if let Some((bounds, _)) = last {
                if !slot.previous.moving() {
                    slot.shown = bounds.size.width;
                } else if !changed {
                    let advance = (bounds.size.width - slot.shown) * frame.step(slot.previous);
                    slot.shown += advance;
                }
            }
            slot.presentation = self.presentation;
            slot.previous = frame;
            (slot.shown, slot.marker.clone(), slot.outgoing.clone())
        });
        h_flex()
            .flex_none()
            .when(!trailing, |d| d.justify_end())
            .when(self.side.is_some(), |d| d.h_full())
            // Reserve the interpolated space for commands, always letting
            // the live menu or strip take its full intrinsic width.
            .when(frame.moving() && self.side.is_none(), |d| d.min_w(width))
            .when(frame.moving() && self.side.is_some(), |d| d.w(width).overflow_hidden())
            .child(Strip {
                child: self.child,
                marker,
                outgoing,
                trailing,
            })
    }
}

struct Strip {
    trailing: bool,
    child: AnyElement,
    marker: Marker,
    outgoing: Option<(Bounds<Pixels>, Rc<PreviousPaint>)>,
}

impl Element for Strip {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        (self.child.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.child.prepaint(window, cx);
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        if let Some((old, paint)) = &self.outgoing
            && old.size.width > bounds.size.width
        {
            let mut clip = window.content_mask();
            let x = if self.trailing {
                clip.bounds.origin.x = bounds.right();
                bounds.left() - old.left()
            } else {
                clip.bounds.size.width = (bounds.left() - clip.bounds.left()).max(px(0.));
                bounds.right() - old.right()
            };
            let shift = point(x, bounds.center().y - old.center().y);
            window.with_content_mask(Some(clip), |w| w.paint_previous(paint, shift));
        }
        let start = window.paint_marker();
        self.child.paint(window, cx);
        *self.marker.borrow_mut() = Some((bounds, start..window.paint_marker()));
    }
}
