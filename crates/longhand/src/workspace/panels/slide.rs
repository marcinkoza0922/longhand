//! Panels slide over the final workspace layout. Only the drawing
//! survives a close, so focus and hit testing follow the command immediately.

use std::{cell::RefCell, ops::Range, rc::Rc, time::Duration};

use gpui_base::{MotionStatus, Transition, TransitionState};
use gpui_kit::component::resizable::{ResizablePanelGroup, h_resizable};
use gpui_kit::{component::ActiveTheme as _, *};

use super::{RAIL, Workspace};

mod panes;
pub(in crate::workspace) use panes::PaneMotion;

type Drawing = Rc<RefCell<Option<(Range<usize>, Point<Pixels>)>>>;

#[derive(Clone, Copy, PartialEq)]
pub(in crate::workspace) enum Panel {
    Binder,
    Inspector,
    Bottom,
}

impl Panel {
    fn rail(self) -> Pixels {
        match self {
            Self::Binder | Self::Inspector => RAIL,
            Self::Bottom => px(0.),
        }
    }

    fn offset(self, distance: Pixels) -> Point<Pixels> {
        match self {
            Self::Binder => point(-distance, px(0.)),
            Self::Inspector => point(distance, px(0.)),
            Self::Bottom => point(px(0.), distance),
        }
    }
}

#[derive(Default)]
pub(super) struct Slide {
    binder: Drawing,
    inspector: Drawing,
    bottom: Drawing,
    active: Option<Active>,
    moving: Option<WeakEntity<crate::editor::ProseEditor>>,
}

struct Active {
    panel: Panel,
    progress: TransitionState<f32>,
    width: Pixels,
    shown: bool,
    viewport: Size<Pixels>,
    scale: u32,
    theme: Hsla,
    target: Option<crate::binder::BinderRef>,
    exit: Option<(Rc<PreviousPaint>, Point<Pixels>)>,
}

fn policy() -> Transition {
    Transition::new(Duration::from_millis(150))
}

/// During a reveal the destination divider would cut through the moving
/// controls. Draw the line at the visible edge until the slide finishes.
pub(super) fn columns(center: Pixels, start: Pixels, end: Pixels) -> ResizablePanelGroup {
    let columns = h_resizable("workspace");
    if start >= Pixels::ZERO && end <= Pixels::ZERO {
        return columns;
    }
    columns.with_handle_appearance(Rc::new(move |_, _, cx| {
        let color = cx.theme().border;
        let line = canvas(|_, _, _| {}, move |mut bounds, (), window, _| {
            bounds.origin.x += if bounds.left() < center { start } else { end };
            window.paint_quad(fill(bounds, color));
        });
        Some(line.w(px(1.)).h_full().into_any_element())
    }))
}

impl Workspace {
    pub(super) fn editor_geometry(&self, window: &Window, widths: [Pixels; 2]) -> (Pixels, Pixels) {
        let [left, right] = self.sidebars(window).map(|shown| if shown { px(0.) } else { self.rail_width() });
        let start = widths[0] + left;
        (start, window.viewport_size().width - start - widths[1] - right)
    }

    pub(super) fn prepare_sidebar_reflow(&self, window: &Window, cx: &mut Context<Self>) {
        // docs/spec/workspace.md#ui-018. Keep the reading position even
        // when the writer has requested reduced motion.
        if self.beside.is_none() && let Some(editor) = self.document_editor() {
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
        displacement: Option<Pixels>,
        width: Pixels,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let moving = displacement
            .filter(|_| !self.shows_both())
            .zip(self.document_editor().cloned());
        let previous = self.panels.slide.moving.take();
        if let Some(previous) = previous.and_then(|editor| editor.upgrade())
            && moving
                .as_ref()
                .is_none_or(|(_, editor)| *editor != previous)
        {
            previous.update(cx, |editor, cx| editor.move_sheet(px(0.), cx));
        }
        let Some((displacement, editor)) = moving else { return };
        let column = crate::editor::prose_column_width(false, window, cx);
        let room = ((width - column) / 2. - crate::page::MIN_DESK).max(px(0.));
        let offset = (displacement / 2.).clamp(-room, room).round();
        editor.update(cx, |editor, cx| editor.move_sheet(offset, cx));
        self.panels.slide.moving = Some(editor.downgrade());
    }

    pub(super) fn start_slide(&mut self, panel: Panel, shown: bool, window: &mut Window, cx: &mut Context<Self>) {
        if cx.reduce_motion() || self.in_focus_mode() || self.panels.prefer_panes {
            self.panels.slide.cancel();
            return;
        }
        let width = match panel {
            Panel::Binder => self.column_widths(window).0[0],
            Panel::Inspector => self.column_widths(window).0[1],
            Panel::Bottom => self.bottom_height(window).0,
        };
        let slide = &mut self.panels.slide;
        let mut active = slide.active.take().filter(|active| active.panel == panel).unwrap_or_else(|| {
            let progress = TransitionState::default();
            progress.sample(if shown { 0. } else { 1. }, policy(), window, cx);
            Active {
                panel,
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
            active.exit = slide.drawing(panel).borrow_mut().take().and_then(|(range, offset)| {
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

    pub(super) fn panel_edge(
        &mut self,
        panel: Panel,
        editor_width: Pixels,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Pixels> {
        if self.panels.slide.active.as_ref().is_none_or(|active| active.panel != panel) {
            return None;
        }
        let [left, right] = self.sidebars(window);
        let [binder, inspector] = self.column_widths(window).0;
        let (shown, width, focused) = match panel {
            Panel::Binder => (left, binder, self.binder.focus_handle(cx).contains_focused(window, cx)
                || self.binder_filter.focus_handle(cx).contains_focused(window, cx)),
            Panel::Inspector => (right, inspector, self.inspector.read(cx).contains_focus(window, cx)),
            Panel::Bottom => (self.show_bottom_panel, self.bottom_height(window).0,
                self.bottom_panel.read(cx).focus_handle(cx).contains_focused(window, cx)),
        };
        let focus_mode = self.in_focus_mode();
        let single_scene = self.beside.is_none() && self.document_editor().is_some();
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
            || self.panels.rows.read(cx).is_resizing()
            || (shown && focused)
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
        let rail = panel.rail();
        let edge = (rail + (active.width - rail) * sample.value).round();
        // On a narrow page the departing sidebar would cover the words
        // of every line. Keep the drawing on the desk, or settle immediately.
        if panel != Panel::Bottom && !shown && single_scene {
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

    fn drawing(&self, panel: Panel) -> &Drawing {
        match panel {
            Panel::Binder => &self.binder,
            Panel::Inspector => &self.inspector,
            Panel::Bottom => &self.bottom,
        }
    }

    pub(super) fn content(
        &self,
        panel: Panel,
        content: AnyElement,
        edge: Option<Pixels>,
        width: Pixels,
        cx: &App,
    ) -> AnyElement {
        if cx.reduce_motion() {
            self.drawing(panel).borrow_mut().take();
            return content;
        }
        let offset = panel.offset(width - edge.unwrap_or(width));
        // The desk is behind all columns. Painting it inside the inspector
        // would cover the trailing toolbar buttons until the last frame.
        let base = div().size_full();
        let base = if panel == Panel::Bottom { base.bg(crate::theme::page_colors(cx).desk) } else { base };
        base.child(SlidingPanel {
            content,
            offset,
            drawing: self.drawing(panel).clone(),
        }).into_any_element()
    }

    pub(super) fn exit(&self, edge: Option<Pixels>, shown: bool) -> Option<AnyElement> {
        if shown {
            return None;
        }
        let edge = edge?;
        let active = self.active.as_ref()?;
        let (paint, offset) = active.exit.clone()?;
        let panel = active.panel;
        let shift = panel.offset(active.width - edge) - offset;
        Some(
            canvas(
                |_, _, _| {},
                move |mut bounds, (), window, _| {
                    match panel {
                        Panel::Binder => bounds.size.width = edge,
                        Panel::Inspector => {
                            bounds.origin.x = bounds.right() - edge;
                            bounds.size.width = edge;
                        }
                        Panel::Bottom => {
                            bounds.origin.y = bounds.bottom() - edge;
                            bounds.size.height = edge;
                        }
                    }
                    window.with_content_mask(Some(ContentMask { bounds }), |window| {
                        window.paint_previous(&paint, shift);
                    });
                },
            )
            .absolute()
            .inset_0()
            .into_any_element(),
        )
    }
}

struct SlidingPanel {
    content: AnyElement,
    offset: Point<Pixels>,
    drawing: Drawing,
}

impl Element for SlidingPanel {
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
            window.with_element_offset(self.offset, |window| {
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
