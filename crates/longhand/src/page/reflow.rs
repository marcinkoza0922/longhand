//! Destination-width toolbars inside a changing pane. The viewport owns
//! clipping. Only keyed controls that survive the change move between lines.
//! See docs/spec/workspace.md#ui-021.

mod swap;
pub(crate) use swap::Side;

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use gpui_kit::{component::ActiveTheme as _, prelude::FluentBuilder as _, *};

#[derive(Clone, Copy, Default)]
pub(crate) struct Reflow {
    pub(crate) width: Pixels,
    pub(crate) start: Pixels,
    /// Visible width minus destination width.
    pub(crate) remaining: Pixels,
}

impl Reflow {
    /// A hosted view gets its width before layout. Standalone views
    /// measure their own bounds in prepaint.
    pub(crate) fn managed(self) -> bool {
        self.width > px(0.)
    }

    /// Choose a menu before narrowing, but wait for enough visible
    /// space before unfolding it into a wider row of buttons.
    pub(crate) fn control_width(self, width: Pixels) -> Pixels {
        width + self.remaining.min(px(0.))
    }

    pub(crate) fn moving(self) -> bool {
        self.remaining != Pixels::ZERO
    }

    fn retargeted(self, previous: Self) -> bool {
        previous.width != self.width || previous.remaining * self.remaining.as_f32() <= Pixels::ZERO
    }

    fn step(self, previous: Self) -> f32 {
        if !self.moving() {
            1.
        } else if self.retargeted(previous) {
            0.
        } else {
            (1. - self.remaining / previous.remaining).clamp(0., 1.)
        }
    }

    pub(crate) fn bar(self, child: impl IntoElement) -> impl IntoElement {
        Bar {
            frame: self,
            child: child.into_any_element(),
        }
    }

    pub(crate) fn group(self, id: impl Into<ElementId>, child: impl IntoElement) -> AnyElement {
        self.item(id, child, false, None)
    }

    pub(crate) fn card(self, id: impl Into<ElementId>, child: impl IntoElement) -> AnyElement {
        self.item(id, child, true, None)
    }

    pub(crate) fn filters(self, controls: impl Iterator<Item = AnyElement>) -> impl Iterator<Item = AnyElement> {
        let row = self.moving().then(Occupied::default);
        controls
            .enumerate()
            .map(move |(ix, child)| self.item(("filter-motion", ix), child, false, row.clone()))
    }

    fn item(self, id: impl Into<ElementId>, child: impl IntoElement, card: bool, row: Option<Occupied>) -> AnyElement {
        Group {
            frame: self,
            id: id.into(),
            card,
            row,
            child: child.into_any_element(),
        }
        .into_any_element()
    }
}

#[derive(Default)]
struct Height {
    target: Rc<Cell<Pixels>>,
    displayed: Pixels,
    previous: Reflow,
}

#[derive(IntoElement)]
struct Bar {
    frame: Reflow,
    child: AnyElement,
}

impl RenderOnce for Bar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let frame = self.frame;
        let height = window.use_keyed_state("bar-height", cx, |_, _| Height::default());
        let (height, target) = height.update(cx, |state, _| {
            let measured = state.target.get();
            state.displayed = if !frame.moving() || state.displayed == px(0.) {
                measured
            } else {
                state.displayed + (measured - state.displayed) * frame.step(state.previous)
            };
            state.previous = frame;
            (state.displayed, state.target.clone())
        });
        let measure = canvas(move |bounds, _, _| target.set(bounds.size.height), |_, (), _, _| ());
        let moving = frame.moving() && height > px(0.);
        div()
            .relative()
            .w_full()
            .flex_none()
            .when(moving, |d| d.h(height.round()).overflow_hidden())
            .child(
                div()
                    .relative()
                    .w_full()
                    .flex_none()
                    .when(moving, |d| d.w(frame.width))
                    .child(self.child)
                    .child(measure.absolute().inset_0()),
            )
            .when(moving, |d| {
                d.child(div().absolute().bottom_0().w_full().h(px(1.)).bg(cx.theme().border))
            })
    }
}

#[derive(Clone, Copy)]
struct Position {
    from: Bounds<Pixels>,
    shown: Bounds<Pixels>,
    initial: Reflow,
}

impl Position {
    fn sample(last: Option<Self>, frame: Reflow, bounds: Bounds<Pixels>, card: bool) -> Self {
        let Some(last) = last.filter(|_| frame.moving()) else {
            return Self {
                from: bounds,
                shown: bounds,
                initial: frame,
            };
        };
        let (from, initial) = if frame.retargeted(last.initial) {
            (last.shown, frame)
        } else {
            (last.from, last.initial)
        };
        let t = frame.step(initial);
        let mut shown = bounds;
        let target = bounds.left() - frame.start;
        if card {
            // The bar already carries the row vertically. Reveal wider cards
            // inside their changing slots so they never cover a neighbour.
            shown.origin.x = from.left() + (target - from.left()) * t;
            shown.size.width = from.size.width + (bounds.size.width - from.size.width) * t;
        } else {
            // When a line breaks, separate the rows before crossing their
            // controls. Do the reverse when they rejoin.
            let first = (2. * t).min(1.);
            let second = (2. * t - 1.).max(0.);
            let (x, y) = if initial.remaining > px(0.) {
                (second, first)
            } else {
                (first, second)
            };
            let same_line = (bounds.top() - from.top()).abs() < px(1.);
            // Stage only the change of position *within* the pane. The
            // moving right edge carries a trailing group throughout.
            let end = frame.start + frame.remaining;
            // The menu and the full strip have different widths. Their
            // trailing edges share the same anchor through the swap.
            let old = from.right() - bounds.size.width - initial.start - initial.remaining;
            let horizontal = if !same_line {
                y
            } else if (target - old).abs() <= initial.remaining.abs() + px(1.) {
                t
            } else {
                x
            };
            shown.origin.x = end + old + (target - old) * horizontal;
            shown.origin.y = from.top() + (bounds.top() - from.top()) * y;
        }
        Self { from, shown, initial }
    }
}

type Occupied = Rc<RefCell<Vec<Bounds<Pixels>>>>;

struct Group {
    row: Option<Occupied>,
    card: bool,
    frame: Reflow,
    id: ElementId,
    child: AnyElement,
}

impl Element for Group {
    type RequestLayoutState = ();
    type PrepaintState = Option<ContentMask<Pixels>>;

    fn id(&self) -> Option<ElementId> {
        Some(self.id.clone())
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
        id: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let id = id.expect("a moving control has a stable id");
        let viewport = window.content_mask().bounds;
        let shown = window.with_element_state(id, |last, _| {
            let mut position = Position::sample(last, self.frame, bounds, self.card);
            // One flex row can both lose and gain buttons. Keep the
            // following controls clear until the newcomer has passed.
            if let Some(row) = &self.row {
                let mut row = row.borrow_mut();
                let left = viewport.left() + px(8.);
                let right = (viewport.right() - px(8.) - bounds.size.width).max(left);
                let shown = &mut position.shown;
                shown.origin.x = shown.left().clamp(left, right);
                for previous in row.iter() {
                    if previous.intersects(shown) {
                        let next = previous.right() + px(6.);
                        if next <= right && (previous.top() - shown.top()).abs() < px(3.) {
                            shown.origin.x = next;
                        } else {
                            // No horizontal room. Complete the change of
                            // line before crossing the adjacent controls.
                            shown.origin.y = previous.bottom() + px(6.);
                            let trailing = if self.frame.remaining > px(0.) {
                                bounds.left() + self.frame.remaining
                            } else {
                                let previous_edge = position.initial.start + position.initial.remaining;
                                position.from.left() + self.frame.start + self.frame.remaining - previous_edge
                            };
                            shown.origin.x = trailing.clamp(left, right);
                        }
                    }
                }
                row.push(position.shown);
            }
            (position.shown, position)
        });
        let mask = (self.card && self.frame.moving()).then_some(ContentMask { bounds: shown });
        window.with_content_mask(mask, |window| {
            window.with_element_offset(shown.origin - bounds.origin, |window| self.child.prepaint(window, cx));
        });
        mask
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        mask: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        window.with_content_mask(*mask, |window| self.child.paint(window, cx));
    }
}
