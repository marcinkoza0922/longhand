//! The binder slides over the final workspace layout. Only its drawing
//! survives a close, so focus and hit testing follow the command immediately.

use std::{cell::RefCell, ops::Range, rc::Rc, time::Duration};

use gpui_base::{MotionStatus, Transition, TransitionState};
use gpui_kit::{component::ActiveTheme as _, *};

use super::{RAIL, Workspace};

type Drawing = Rc<RefCell<Option<(Range<usize>, Pixels)>>>;

#[derive(Default)]
pub(super) struct Slide {
    drawing: Drawing,
    active: Option<Active>,
    moving: Option<WeakEntity<crate::editor::SceneEditor>>,
}

struct Active {
    progress: TransitionState<f32>,
    width: Pixels,
    shown: bool,
    viewport: Size<Pixels>,
    scale: u32,
    theme: Hsla,
    target: Option<crate::binder::BinderRef>,
    exit: Option<(Rc<PreviousPaint>, Pixels)>,
}

fn policy() -> Transition {
    Transition::new(Duration::from_millis(150))
}

impl Workspace {
    pub(super) fn editor_geometry(&self, window: &Window, widths: [Pixels; 2]) -> (Pixels, Pixels) {
        let [left, right] = self.sidebars(window).map(|shown| if shown { px(0.) } else { self.rail_width() });
        let start = widths[0] + left;
        (start, window.viewport_size().width - start - widths[1] - right)
    }

    pub(super) fn prepare_binder_reflow(&self, window: &Window, cx: &mut Context<Self>) {
        // docs/spec/workspace.md#ui-018. Keep the reading position even
        // when the writer has requested reduced motion.
        if self.beside.is_none() && let Some(editor) = self.scene_editor() {
            let (_, width) = self.editor_geometry(window, self.column_widths(window).0);
            editor.update(cx, |editor, cx| editor.prepare_panel_reflow(width, cx));
        } else {
            for editor in self.prose_editors(cx) {
                editor.update(cx, |editor, cx| editor.prepare_zoom(cx));
            }
        }
    }

    /// The page follows half the edge's travel while it fits on the desk.
    /// Its width and the editor's wrapping already match the destination.
    pub(super) fn position_sheet(
        &mut self,
        edge: Option<Pixels>,
        destination: Pixels,
        width: Pixels,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let moving = edge
            .filter(|_| !self.shows_both())
            .zip(self.scene_editor().cloned());
        let previous = self.panels.slide.moving.take();
        if let Some(previous) = previous.and_then(|editor| editor.upgrade())
            && moving
                .as_ref()
                .is_none_or(|(_, editor)| *editor != previous)
        {
            previous.update(cx, |editor, cx| editor.move_sheet(px(0.), cx));
        }
        let Some((edge, editor)) = moving else { return };
        let column = crate::editor::prose_column_width(false, window, cx);
        let room = ((width - column) / 2. - crate::page::MIN_DESK).max(px(0.));
        let offset = ((edge - destination) / 2.).clamp(-room, room).round();
        editor.update(cx, |editor, cx| editor.move_sheet(offset, cx));
        self.panels.slide.moving = Some(editor.downgrade());
    }

    pub(super) fn start_slide(&mut self, shown: bool, window: &mut Window, cx: &mut Context<Self>) {
        if cx.reduce_motion() || self.in_focus_mode() || self.panels.prefer_panes {
            self.panels.slide.cancel();
            return;
        }
        let width = self.column_widths(window).0[0];
        let slide = &mut self.panels.slide;
        let mut active = slide.active.take().unwrap_or_else(|| {
            let progress = TransitionState::default();
            progress.sample(if shown { 0. } else { 1. }, policy(), window, cx);
            Active {
                progress,
                width,
                shown,
                viewport: window.viewport_size(),
                scale: window.scale_factor().to_bits(),
                theme: cx.theme().sidebar,
                target: self.pane.target().cloned(),
                exit: None,
            }
        });
        active.shown = shown;
        if !shown {
            active.exit = slide.drawing.borrow_mut().take().and_then(|(range, offset)| {
                window
                    .previous_paint(range)
                    .map(|paint| (Rc::new(paint), offset))
            });
            if active.exit.is_none() {
                return;
            }
        }
        slide.active = Some(active);
    }

    pub(super) fn binder_edge(
        &mut self,
        editor_width: Pixels,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Pixels> {
        let [shown, _] = self.sidebars(window);
        let [width, _] = self.column_widths(window).0;
        let focus_mode = self.in_focus_mode();
        let single_scene = self.beside.is_none() && self.scene_editor().is_some();
        let slide = &mut self.panels.slide;
        let active = slide.active.as_mut()?;
        if cx.reduce_motion()
            || focus_mode
            || shown != active.shown
            || window.viewport_size() != active.viewport
            || window.scale_factor().to_bits() != active.scale
            || cx.theme().sidebar != active.theme
            || self.pane.target() != active.target.as_ref()
            || cx.has_active_drag()
            || self.panels.columns.read(cx).is_resizing()
            || (shown
                && (self.binder.focus_handle(cx).contains_focused(window, cx)
                    || self
                        .binder_filter
                        .focus_handle(cx)
                        .contains_focused(window, cx)))
        {
            slide.cancel();
            return None;
        }
        if shown {
            active.width = width;
        }
        let sample = active
            .progress
            .sample(if shown { 1. } else { 0. }, policy(), window, cx);
        if sample.status != MotionStatus::Running {
            slide.cancel();
            return None;
        }
        let edge = (RAIL + (active.width - RAIL) * sample.value).round();
        // On a narrow page the departing binder would cover the first words
        // of every line. Keep the drawing on the desk, or settle immediately.
        if !shown && single_scene {
            let column = crate::editor::prose_column_width(false, window, cx);
            let desk = ((editor_width - column) / 2. - crate::page::MIN_DESK).max(px(0.));
            if desk == px(0.) {
                slide.cancel();
                return None;
            }
            return Some(edge.min(RAIL + desk * 2.));
        }
        Some(edge)
    }
}

impl Slide {
    pub(super) fn cancel(&mut self) {
        self.active = None;
    }

    pub(super) fn binder(
        &self,
        content: AnyElement,
        edge: Option<Pixels>,
        width: Pixels,
        cx: &App,
    ) -> AnyElement {
        if cx.reduce_motion() {
            self.drawing.borrow_mut().take();
            return content;
        }
        let offset = edge.unwrap_or(width) - width;
        div()
            .size_full()
            .bg(crate::theme::page_colors(cx).desk)
            .child(Binder {
                content,
                offset,
                drawing: self.drawing.clone(),
            })
            .into_any_element()
    }

    pub(super) fn exit(&self, edge: Option<Pixels>, shown: bool) -> Option<AnyElement> {
        if shown {
            return None;
        }
        let edge = edge?;
        let active = self.active.as_ref()?;
        let (paint, offset) = active.exit.clone()?;
        let shift = edge - active.width - offset;
        Some(
            canvas(
                |_, _, _| {},
                move |mut bounds, (), window, _| {
                    bounds.size.width = edge;
                    window.with_content_mask(Some(ContentMask { bounds }), |window| {
                        window.paint_previous(&paint, point(shift, px(0.)));
                    });
                },
            )
            .absolute()
            .inset_0()
            .into_any_element(),
        )
    }
}

struct Binder {
    content: AnyElement,
    offset: Pixels,
    drawing: Drawing,
}

impl Element for Binder {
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
        (self.content.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        window.with_content_mask(Some(ContentMask { bounds }), |window| {
            window.with_element_offset(point(self.offset, px(0.)), |window| {
                self.content.prepaint(window, cx);
            });
        });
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
        window.with_content_mask(Some(ContentMask { bounds }), |window| {
            self.content.paint(window, cx)
        });
        *self.drawing.borrow_mut() = Some((start..window.paint_marker(), self.offset));
    }
}
