//! Both fitted sidebars share a sample. Each edge can move even though
//! the writer toggled only one panel (docs/spec/workspace.md#ui-021).

use super::{MotionStatus, Panel, Rc, TransitionState, Workspace, policy};
use crate::binder::BinderRef;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{component::ActiveTheme as _, *};

type Exit = (Rc<PreviousPaint>, Pixels);

pub(super) struct Sidebars {
    from: [Pixels; 2],
    displayed: [Pixels; 2],
    shown: [bool; 2],
    opening: [bool; 2],
    exits: [Option<Exit>; 2],
    progress: TransitionState<f32>,
    viewport: Size<Pixels>,
    scale: u32,
    rem: Pixels,
    theme: Hsla,
    lead: Option<BinderRef>,
    beside: Option<BinderRef>,
    split: bool,
    focus: Option<FocusHandle>,
}

impl Workspace {
    fn extents(&self, window: &Window) -> [Pixels; 2] {
        self.column_widths(window).0.map(|width| width.max(self.rail_width()))
    }

    pub(super) fn start_sidebar(&mut self, panel: Panel, show: bool, window: &mut Window, cx: &mut Context<Self>) {
        let previous = self.panels.slide.sides.take();
        let from = previous.as_ref().map_or_else(|| self.extents(window), |s| s.displayed);
        let mut opening = previous.as_ref().map(|s| s.opening).unwrap_or_default();
        let [left_open, right_open] = &mut opening;
        let mut exits = previous.map(|s| s.exits).unwrap_or_default();
        let mut shown = self.sidebars(window);
        let [binder, inspector] = &mut shown;
        let [left, right] = &mut exits;
        let (visible, open, exit, width) = match panel {
            Panel::Binder => (binder, left_open, left, from[0]),
            Panel::Inspector => (inspector, right_open, right, from[1]),
            Panel::Bottom => return,
        };
        *visible = show;
        *open = show;
        *exit = if show {
            None
        } else {
            let Some((range, _)) = self.panels.slide.drawing(panel).borrow_mut().take() else {
                return;
            };
            let Some(paint) = window.previous_paint(range) else {
                return;
            };
            Some((Rc::new(paint), width))
        };
        let progress = TransitionState::default();
        progress.sample(0., policy(), window, cx);
        self.panels.slide.sides = Some(Sidebars {
            from,
            displayed: from,
            shown,
            opening,
            exits,
            progress,
            viewport: window.viewport_size(),
            scale: window.scale_factor().to_bits(),
            rem: window.rem_size(),
            theme: cx.theme().sidebar,
            lead: self.pane.target().cloned(),
            beside: self.beside.as_deref().and_then(|pane| pane.target()).cloned(),
            split: self.shows_both(),
            focus: window.focused(cx),
        });
    }

    pub(in crate::workspace::panels) fn sidebar_edges(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> (Pixels, Pixels) {
        let Some(mut active) = self.panels.slide.sides.take() else {
            return Default::default();
        };
        let [binder, inspector] = self.sidebars(window);
        if cx.reduce_motion()
            || self.in_focus_mode()
            || self.shows_both() != active.split
            || active.shown != [binder, inspector]
            || window.viewport_size() != active.viewport
            || window.scale_factor().to_bits() != active.scale
            || window.rem_size() != active.rem
            || cx.theme().sidebar != active.theme
            || self.pane.target() != active.lead.as_ref()
            || self.beside.as_deref().and_then(|pane| pane.target()) != active.beside.as_ref()
            || cx.has_active_drag()
            || self.panels.panes.read(cx).is_resizing()
            || self.panels.columns.read(cx).is_resizing()
            || self.panels.rows.read(cx).is_resizing()
            || (window.focused(cx) != active.focus && window.focused(cx).is_some())
        {
            return Default::default();
        }
        let sample = active.progress.sample(1., policy(), window, cx);
        if sample.status != MotionStatus::Running {
            return Default::default();
        }
        let to = self.extents(window);
        let [a, b] = active.from;
        let interpolate = |start: Pixels, end: Pixels| (start + (end - start) * sample.value).round();
        active.displayed = [interpolate(a, to[0]), interpolate(b, to[1])];
        let [left, right] = active.displayed;
        self.panels.slide.sides = Some(active);
        (left - to[0], to[1] - right)
    }
}

impl super::Slide {
    /// Closing a focused panel returns the keyboard to the document as
    /// part of the same action. A later focus command still settles it.
    pub(in crate::workspace::panels) fn returning_focus(&mut self, window: &Window, cx: &App) {
        if let Some(slide) = &mut self.sides {
            slide.focus = window.focused(cx);
        }
    }

    pub(in crate::workspace::panels) fn sidebar_exit(&self, panel: Panel) -> Option<AnyElement> {
        let active = self.sides.as_ref()?;
        let [binder, inspector] = &active.exits;
        let [left, right] = active.displayed;
        let (exit, edge) = match panel {
            Panel::Binder => (binder, left),
            Panel::Inspector => (inspector, right),
            Panel::Bottom => return None,
        };
        let (paint, width) = exit.clone()?;
        Some(
            canvas(
                |_, _, _| (),
                move |mut bounds, (), window, _| {
                    if panel == Panel::Inspector {
                        bounds.origin.x = bounds.right() - edge;
                    }
                    bounds.size.width = edge;
                    window.with_content_mask(Some(ContentMask { bounds }), |window| {
                        window.paint_previous(&paint, panel.offset(width - edge));
                    });
                },
            )
            .absolute()
            .inset_0()
            .into_any_element(),
        )
    }

    pub(in crate::workspace::panels) fn sidebar(
        &self,
        panel: Panel,
        content: AnyElement,
        offset: Pixels,
        width: Pixels,
        cx: &App,
    ) -> AnyElement {
        if offset == px(0.) {
            return self.content(panel, content, None, width, cx);
        }
        let edge = width + offset;
        // A fitted neighbour expands in place. Only a panel coming out
        // of its rail needs to translate a full-width set of controls.
        let opening = self.sides.as_ref().is_some_and(|s| match panel {
            Panel::Binder => s.opening[0],
            Panel::Inspector => s.opening[1],
            Panel::Bottom => false,
        });
        let extent = if opening { width.max(edge) } else { edge };
        let panel_body = self.content(panel, content, Some(edge), extent, cx);
        div()
            .absolute()
            .top_0()
            .h_full()
            .w(extent)
            .map(|d| {
                if panel == Panel::Binder {
                    d.left_0()
                } else {
                    d.right_0()
                }
            })
            .child(panel_body)
            .into_any_element()
    }
}
