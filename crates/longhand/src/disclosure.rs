//! Vertical disclosure. Only the drawing survives a close, so
//! the rows leave hit testing and Tab order immediately (docs/spec/workspace.md#ui-020).

use std::{cell::RefCell, ops::Range, rc::Rc, time::Duration};

use gpui_base::{MotionReveal, MotionStatus, Transition, TransitionState};
use gpui_kit::*;

type Drawing = Rc<RefCell<Option<(Bounds<Pixels>, Range<usize>)>>>;

#[derive(Default)]
pub(crate) struct Disclosure {
    drawing: Drawing,
    transition: Option<TransitionState<f32>>,
    exit: Option<(Bounds<Pixels>, Rc<PreviousPaint>)>,
    progress: f32,
    start: f32,
    opening: bool,
    duration: u64,
}

fn policy(ms: u64) -> Transition {
    Transition::new(Duration::from_millis(ms))
}

impl Disclosure {
    pub(crate) fn toolbar_toggle(&mut self, opening: bool, window: &mut Window, cx: &mut App) {
        self.duration = 100;
        self.begin(opening, true, window, cx);
    }
    pub(crate) fn running(&self) -> bool {
        self.transition.is_some()
    }
    pub(crate) fn captured_height(&self) -> Pixels {
        self.drawing
            .borrow()
            .as_ref()
            .map_or(Pixels::ZERO, |(bounds, _)| bounds.size.height)
    }
    pub(crate) fn appearance(&self) -> f32 {
        if !self.running() {
            return 1.;
        }
        let target = if self.opening { 1. } else { 0. };
        let distance = target - self.start;
        if distance == 0. {
            return 1.;
        }
        ((self.progress - self.start) / distance).clamp(0., 1.)
    }
    pub(crate) fn toggle(&mut self, opening: bool, window: &mut Window, cx: &mut App) {
        self.begin(opening, false, window, cx);
    }

    fn begin(&mut self, opening: bool, allow_empty: bool, window: &mut Window, cx: &mut App) {
        self.opening = opening;
        if self.duration == 0 {
            self.duration = 120;
        }
        if cx.reduce_motion() {
            self.transition = None;
            self.exit = None;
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
        if !opening && self.exit.is_none() && !allow_empty {
            self.transition = None;
            self.exit = None;
            return;
        }
        self.start = if self.running() {
            self.progress
        } else if opening {
            0.
        } else {
            1.
        };
        self.transition.get_or_insert_with(|| {
            let state = TransitionState::default();
            state.sample(
                if opening { 0. } else { 1. },
                policy(self.duration),
                window,
                cx,
            );
            state
        });
    }

    pub(crate) fn sample(&mut self, window: &mut Window, cx: &mut App) {
        if let Some(state) = &self.transition {
            let target = if self.opening { 1. } else { 0. };
            let sample = state.sample(target, policy(self.duration), window, cx);
            self.progress = sample.value;
            if sample.status != MotionStatus::Running {
                self.transition = None;
                self.exit = None;
            }
        }
    }

    pub(crate) fn body(
        &self,
        content: Option<AnyElement>,
        id: String,
        gap: bool,
    ) -> Option<AnyElement> {
        let mut height = self
            .running()
            .then(|| self.captured_height())
            .filter(|height| *height > Pixels::ZERO);
        let child = if let Some(content) = content {
            Capture {
                child: div()
                    .pt(if gap { rems(0.375) } else { rems(0.) })
                    .child(content)
                    .into_any_element(),
                drawing: self.drawing.clone(),
            }
            .into_any_element()
        } else {
            let (original, paint) = self.exit.clone()?;
            height = Some(original.size.height);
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
        let child = if self.running() {
            MotionReveal::new(SharedString::from(id.clone()), self.progress, child)
                .into_any_element()
        } else {
            child
        };
        let row = div().debug_selector(move || id.clone());
        let row = if let Some(height) = height {
            row.flex_none().h(height * self.progress).overflow_hidden()
        } else {
            row
        };
        Some(row.child(child).into_any_element())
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
