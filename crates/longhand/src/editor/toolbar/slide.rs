//! Move toolbar controls with the sidebar while flex wraps at the destination
//! width. The editor can lay out the prose once (docs/spec/workspace.md#ui-021).

use std::{cell::Cell, rc::Rc};

use gpui_kit::*;

#[derive(Default)]
pub(super) struct Slide {
    pub(super) edges: (Pixels, Pixels),
    previous: Pixels,
    pub(super) fraction: f32,
}

impl Slide {
    pub(super) fn sample(&mut self) -> bool {
        let was_moving = self.previous != Pixels::ZERO;
        let (start, end) = self.edges;
        let remaining = if start.abs() > end.abs() { start } else { end };
        // The fraction of the remaining journey covered since the last frame.
        // A toggle or reversal starts from the last displayed positions.
        self.fraction = if remaining == Pixels::ZERO {
            1.
        } else if self.previous == Pixels::ZERO
            || (remaining < Pixels::ZERO) != (self.previous < Pixels::ZERO)
        {
            0.
        } else {
            (1. - remaining / self.previous).clamp(0., 1.)
        };
        self.previous = remaining;
        was_moving
    }

    pub(super) fn moving(&self) -> bool {
        self.edges != (Pixels::ZERO, Pixels::ZERO)
    }

    pub(super) fn groups(&self, controls: [Div; 6]) -> impl Iterator<Item = impl IntoElement> {
        let line = Rc::new(Cell::new(None));
        let fraction = self.fraction;
        let (start, end) = self.edges;
        let center = (start + end) / 2.;
        let ids = [
            "styles",
            "fonts",
            "emphasis",
            "colors",
            "paragraphs",
            "inserts",
        ];
        ids.into_iter()
            .zip(controls)
            .map(move |(id, child)| MovingGroup {
                id,
                child: child.into_any_element(),
                fraction,
                center,
                line: line.clone(),
            })
    }
}

/// Keep each group together. Centering the final toolbar alone would still
/// jump when alignment buttons collapse into a menu or inserts change lines.
struct MovingGroup {
    id: &'static str,
    child: AnyElement,
    fraction: f32,
    center: Pixels,
    line: Rc<Cell<Option<(Pixels, Pixels)>>>,
}

impl Element for MovingGroup {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        Some(self.id.into())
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
    ) {
        let id = id.expect("each formatting group has a stable id");
        // Use one translation per flex line so expanding a menu into several
        // buttons never overlaps adjacent tools. Anchor the first line just
        // after the style picker, whose own width changes in compact mode.
        let x = if self.id == "styles" {
            bounds.right()
        } else {
            bounds.left()
        };
        let y = bounds.center().y;
        let offset = window.with_element_state(id, |previous: Option<Point<Pixels>>, _| {
            let offset = match self.line.get() {
                Some((top, offset)) if (top - y).abs() <= px(1.) => offset,
                _ => previous
                    .filter(|p| (p.y - y).abs() <= px(1.))
                    .map_or(self.center, |p| (p.x - x) * (1. - self.fraction)),
            };
            self.line.set(Some((y, offset)));
            (offset, point(x + offset, y))
        });
        window.with_element_offset(point(offset, Pixels::ZERO), |window| {
            self.child.prepaint(window, cx)
        });
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.child.paint(window, cx);
    }
}
