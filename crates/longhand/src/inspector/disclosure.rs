//! Related Material disclosure. Only the drawing survives a close, so
//! the rows leave hit testing and Tab order immediately (docs/spec/workspace.md#ui-020).

use std::{cell::RefCell, ops::Range, rc::Rc, time::Duration};

use gpui_base::{MotionReveal, MotionStatus, Transition, TransitionState};
use gpui_kit::*;

type Drawing = Rc<RefCell<Option<(Bounds<Pixels>, Range<usize>)>>>;

#[derive(Default)]
pub(super) struct Disclosure {
    drawing: Drawing,
    transition: Option<TransitionState<f32>>,
    exit: Option<(Bounds<Pixels>, Rc<PreviousPaint>)>,
    progress: f32,
}

fn policy() -> Transition {
    Transition::new(Duration::from_millis(120))
}

impl Disclosure {
    pub(super) fn toggle(&mut self, opening: bool, window: &mut Window, cx: &mut App) {
        if cx.reduce_motion() {
            *self = Self::default();
            return;
        }
        self.exit = if opening {
            None
        } else {
            self.drawing
                .borrow_mut()
                .take()
                .and_then(|(bounds, range)| {
                    window
                        .previous_paint(range)
                        .map(|paint| (bounds, Rc::new(paint)))
                })
        };
        if !opening && self.exit.is_none() {
            *self = Self::default();
            return;
        }
        self.transition.get_or_insert_with(|| {
            let state = TransitionState::default();
            state.sample(if opening { 0. } else { 1. }, policy(), window, cx);
            state
        });
    }

    pub(super) fn sample(&mut self, collapsed: bool, window: &mut Window, cx: &mut App) {
        if let Some(state) = &self.transition {
            let target = if collapsed { 0. } else { 1. };
            let sample = state.sample(target, policy(), window, cx);
            self.progress = sample.value;
            if sample.status != MotionStatus::Running {
                self.transition = None;
                self.exit = None;
            }
        }
    }

    pub(super) fn body(&self, content: Option<AnyElement>) -> Option<AnyElement> {
        let child = if let Some(content) = content {
            Capture {
                child: div().pt_1p5().child(content).into_any_element(),
                drawing: self.drawing.clone(),
            }
            .into_any_element()
        } else {
            let (original, paint) = self.exit.clone()?;
            canvas(
                |_, _, _| {},
                move |bounds, (), window, _| {
                    window.paint_previous(&paint, bounds.origin - original.origin);
                },
            )
            .w_full()
            .h(original.size.height)
            .into_any_element()
        };
        // Keep the measured height across reversals, including when
        // the live rows have been replaced by their drawing.
        let progress = if self.transition.is_some() {
            self.progress
        } else {
            1.
        };
        Some(
            div()
                .debug_selector(|| "related-reveal".into())
                .child(MotionReveal::new("related-body", progress, child))
                .into_any_element(),
        )
    }
}

struct Capture {
    child: AnyElement,
    drawing: Drawing,
}

impl Element for Capture {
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
        let start = window.paint_marker();
        self.child.paint(window, cx);
        *self.drawing.borrow_mut() = Some((bounds, start..window.paint_marker()));
    }
}
