//! The split uses its destination widths throughout. Only the incoming pane
//! moves. A closed pane leaves a clipped drawing over the surviving document.

use super::{Drawing, MotionStatus, Rc, SlidingPanel, TransitionState, Workspace, policy};
use crate::binder::BinderRef;
use crate::workspace::panels::MIN_EDITOR_WIDTH;
use gpui_kit::{component::ActiveTheme as _, *};

#[derive(Default)]
pub(in crate::workspace) struct PaneMotion {
    left: Drawing,
    right: Drawing,
    active: Option<Active>,
}

struct Active {
    right: bool,
    progress: TransitionState<f32>,
    exit: Option<(Rc<PreviousPaint>, Point<Pixels>)>,
    extent: Pixels,
    geometry: (Pixels, Pixels),
    viewport: Size<Pixels>,
    scale: u32,
    theme: Hsla,
    lead: Option<BinderRef>,
    beside: Option<BinderRef>,
}

impl Workspace {
    pub(in crate::workspace) fn start_pane_motion(
        &mut self, right: bool, opening: bool, window: &mut Window, cx: &mut Context<Self>,
    ) {
        let geometry = self.editor_geometry(window, self.column_widths(window).0);
        let width = geometry.1;
        let left = self.left_width(width);
        let extent = if right { width - left } else { left };
        let survivor = if opening { self.beside.as_deref() } else { Some(&self.pane) };
        if let Some(editor) = survivor.and_then(|pane| pane.open.as_ref()).and_then(|doc| doc.prose(cx)) {
            let destination = if opening && width >= MIN_EDITOR_WIDTH * 2. {
                width - extent
            } else {
                width
            };
            editor.update(cx, |editor, cx| editor.prepare_panel_reflow(destination, cx));
        }

        let previous = self.panels.pane_motion.active.take();
        if cx.reduce_motion() || self.in_focus_mode() || self.panels.prefer_panes
            || width < MIN_EDITOR_WIDTH * 2. {
            return;
        }
        let previous = previous.filter(|active| active.right == right && active.geometry == geometry);
        let extent = previous.as_ref().map_or(extent, |active| active.extent);
        let progress = previous.map_or_else(|| {
            let progress = TransitionState::default();
            progress.sample(if opening { 0. } else { 1. }, policy(), window, cx);
            progress
        }, |active| active.progress);
        let exit = if opening {
            None
        } else {
            let Some((range, offset)) = self.panels.pane_motion.drawing(right).borrow_mut().take() else { return };
            let Some(paint) = window.previous_static_paint(range) else { return };
            Some((Rc::new(paint), offset))
        };
        self.panels.pane_motion.active = Some(Active {
            right, progress, exit, extent, geometry,
            viewport: window.viewport_size(),
            scale: window.scale_factor().to_bits(),
            theme: cx.theme().background,
            lead: self.pane.target().cloned(),
            beside: self.beside.as_deref().and_then(|pane| pane.target()).cloned(),
        });
    }

    pub(in crate::workspace) fn pane_frame(
        &mut self, width: Pixels, window: &mut Window, cx: &mut Context<Self>,
    ) -> Option<(bool, Pixels)> {
        let active = self.panels.pane_motion.active.take()?;
        let opening = active.exit.is_none();
        if cx.reduce_motion() || self.in_focus_mode() || self.shows_both() != opening
            || window.viewport_size() != active.viewport || window.scale_factor().to_bits() != active.scale
            || cx.theme().background != active.theme || width != active.geometry.1
            || self.pane.target() != active.lead.as_ref()
            || self.beside.as_deref().and_then(|pane| pane.target()) != active.beside.as_ref()
            || cx.has_active_drag() || self.panels.panes.read(cx).is_resizing()
            || self.panels.columns.read(cx).is_resizing() || self.panels.rows.read(cx).is_resizing()
            || self.panels.slide.active.is_some() || self.panels.slide.sides.is_some() {
            return None;
        }
        let sample = active.progress.sample(if opening { 1. } else { 0. }, policy(), window, cx);
        if sample.status != MotionStatus::Running {
            return None;
        }
        let frame = (active.right, (active.extent * sample.value).round());
        self.panels.pane_motion.active = Some(active);
        Some(frame)
    }
}

impl PaneMotion {
    fn drawing(&self, right: bool) -> &Drawing {
        if right { &self.right } else { &self.left }
    }

    pub(in crate::workspace) fn content(
        &self, content: AnyElement, right: bool, width: Pixels, frame: Option<(bool, Pixels)>, cx: &App,
    ) -> AnyElement {
        let drawing = self.drawing(right);
        if cx.reduce_motion() {
            drawing.borrow_mut().take();
            return content;
        }
        let distance = frame.filter(|(side, _)| *side == right).map_or(px(0.), |(_, edge)| width - edge);
        let offset = point(if right { distance } else { -distance }, px(0.));
        let pane = SlidingPanel { content, offset, drawing: drawing.clone() };
        if distance == px(0.) {
            return pane.into_any_element();
        }
        div().size_full().bg(crate::theme::page_colors(cx).desk).child(pane).into_any_element()
    }

    pub(in crate::workspace) fn single(&self, content: AnyElement, frame: Option<(bool, Pixels)>) -> AnyElement {
        let Some((right, edge)) = frame else { return content };
        let Some(active) = self.active.as_ref() else { return content };
        let Some((paint, offset)) = active.exit.as_ref() else { return content };
        let paint = paint.clone();
        let distance = active.extent - edge;
        let shift = point(if right { distance } else { -distance }, px(0.)) - *offset;
        let exit = canvas(|_, _, _| {}, move |mut bounds, (), window, cx| {
            if right {
                bounds.origin.x = bounds.right() - edge;
            }
            bounds.size.width = edge;
            window.with_content_mask(Some(ContentMask { bounds }), |window| {
                window.paint_quad(fill(bounds, crate::theme::page_colors(cx).desk));
                window.paint_previous(&paint, shift);
                let x = if right { bounds.left() } else { bounds.right() - px(1.) };
                let divider = Bounds::new(point(x, bounds.top()), size(px(1.), bounds.size.height));
                window.paint_quad(fill(divider, cx.theme().border));
            });
        });
        div().relative().size_full().child(content).child(exit.absolute().inset_0()).into_any_element()
    }
}
