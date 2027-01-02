//! The panels around the editor (`docs/design/ui/page-and-panels.md`): how
//! wide the binder and the inspector and how tall the bottom panel are, kept
//! in UI state; hiding them by button, key or drag; and the rails that stand
//! in for the binder and the inspector while they're hidden.

use gpui_kit::component::resizable::{ResizableState, h_resizable, resizable_panel, v_resizable};
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{Doc, FocusEditor, ToggleBinder, ToggleInspector, Workspace};
use crate::ui_state::UiState;

mod slide;
pub(super) use slide::{Panel, viewport};

/// The width of the strip left where a panel is hidden.
const RAIL: Pixels = px(28.);
/// What the panels leave the editor, or each of two panes, in a window with room for their
/// minimums.
pub(super) const MIN_EDITOR_WIDTH: Pixels = px(320.);
const MIN_EDITOR_HEIGHT: Pixels = px(160.);

/// The panels' places in their resizable groups.
const BINDER_IX: usize = 0;
const INSPECTOR_IX: usize = 2;
const BOTTOM_IX: usize = 1;

/// How big a panel can be.
struct Limits {
    default: Pixels,
    min: Pixels,
    max: Pixels,
}

impl Limits {
    /// Dragged to less than half its minimum, a panel is hidden.
    fn collapse_below(&self) -> Pixels {
        self.min / 2.
    }

    /// The size the writer chose, if they did and it makes sense.
    fn size(&self, chosen: Option<f32>) -> Pixels {
        chosen.filter(|size| size.is_finite()).map_or(self.default, |size| px(size).clamp(self.min, self.max))
    }
}

const BINDER: Limits = Limits { default: px(260.), min: px(160.), max: px(520.) };
const INSPECTOR: Limits = Limits { default: px(300.), min: px(220.), max: px(560.) };
const BOTTOM: Limits = Limits { default: px(300.), min: px(120.), max: px(900.) };

/// The sizes of the panels.
pub(super) struct Panels {
    slide: slide::Slide,
    pub(super) pane_edges: (Pixels, Pixels, Pixels),
    pub(super) pane_motion: slide::PaneMotion,
    /// The binder, the editor area and the inspector.
    columns: Entity<ResizableState>,
    /// The editor and the bottom panel.
    rows: Entity<ResizableState>,
    /// The two panes of the editor area.
    panes: Entity<ResizableState>,
    /// How much of their width the left one has, if the writer dragged it.
    pub(super) pane_split: Option<f32>,
    /// There was room for both when the window was last drawn.
    both_fit: bool,
    /// Show both panes by borrowing sidebar space until the window grows.
    prefer_panes: bool,
    /// The sizes the writer dragged the panels to, if they did.
    binder_width: Option<f32>,
    inspector_width: Option<f32>,
    bottom_height: Option<f32>,
}

impl Panels {
    pub(super) fn new(restored: &UiState, cx: &mut Context<Workspace>) -> Self {
        let columns = cx.new(|_| ResizableState::default());
        let rows = cx.new(|_| ResizableState::default());
        let panes = cx.new(|_| ResizableState::default());
        // Drawn again as a drag starts or stops collapsing a panel.
        cx.observe(&columns, |_, _, cx| cx.notify()).detach();
        cx.observe(&rows, |_, _, cx| cx.notify()).detach();
        Self {
            slide: Default::default(),
            pane_edges: Default::default(),
            pane_motion: Default::default(),
            columns,
            rows,
            panes,
            pane_split: restored.pane_split.filter(|split| split.is_finite()),
            both_fit: true,
            prefer_panes: false,
            binder_width: restored.binder_width,
            inspector_width: restored.inspector_width,
            bottom_height: restored.bottom_height,
        }
    }

    pub(super) fn save_to(&self, state: &mut UiState) {
        state.binder_width = self.binder_width;
        state.inspector_width = self.inspector_width;
        state.bottom_height = self.bottom_height;
    }

    pub(super) fn saved_split(&self) -> Option<f32> {
        self.pane_split
    }

    pub(super) fn pane_columns(&self) -> &Entity<ResizableState> {
        &self.panes
    }

    /// How much of the two panes' width the left one has.
    pub(super) fn pane_split(&self) -> f32 {
        self.pane_split.unwrap_or(0.5)
    }
}

/// `wanted` made to fit in `room`: each gives up some of what it has above
/// its minimum, in proportion.
fn fit(wanted: [Pixels; 2], min: [Pixels; 2], room: Pixels) -> [Pixels; 2] {
    let [a, b] = wanted;
    let [min_a, min_b] = min;
    let over = a + b - room;
    let spare = (a - min_a) + (b - min_b);
    if over <= px(0.) || spare <= px(0.) {
        return wanted;
    }
    let give = (over / spare).min(1.);
    [a - (a - min_a) * give, b - (b - min_b) * give]
}

/// A size a drag left, if the drag changed it from what was `shown`.
fn dragged(size: Option<&Pixels>, shown: Pixels) -> Option<f32> {
    size.filter(|size| (**size - shown).abs() >= px(1.)).map(|size| f32::from(size.round()))
}

#[derive(Clone, Copy)]
enum Side {
    Left,
    Right,
}

impl Workspace {
    /// Show or hide the binder. The keyboard doesn't stay in a hidden panel.
    pub(super) fn set_binder_shown(&mut self, shown: bool, window: &mut Window, cx: &mut Context<Self>) {
        if shown != self.show_binder {
            self.start_slide(Panel::Binder, shown, window, cx);
        }
        self.change_binder(shown, window, cx);
    }

    fn change_binder(&mut self, shown: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.panels.prefer_panes = false;
        self.show_binder = shown;
        self.prepare_sidebar_reflow(window, cx);
        let focused = self.binder.focus_handle(cx).contains_focused(window, cx)
            || self.binder_filter.focus_handle(cx).contains_focused(window, cx);
        if !shown && focused {
            self.on_focus_editor(&FocusEditor, window, cx);
            self.panels.slide.returning_focus(window, cx);
        }
        self.persist_ui_state(cx);
        cx.notify();
    }

    /// Whether the inspector could have something to say about the open
    /// document. The story views' selection comes and goes, so theirs stays.
    fn has_details(&self) -> bool {
        if self.has_related() { return true; }
        match self.pane.open.as_ref().map(|open| &open.doc) {
            // All manuscript views share the writer's choice, even when the
            // current selection has no details (docs/spec/planning.md#plan-005).
            Some(
                Doc::Manuscript(_)
                | Doc::Document(_)
                | Doc::Entity(_)
                | Doc::Record(_)
                | Doc::Timeline(_)
                | Doc::Knowledge(_)
                | Doc::Issues(_),
            ) => true,
            Some(Doc::Note(_)) => self.page_attachments().is_some(),
            Some(
                Doc::Calendar(_)
                | Doc::Research(_) | Doc::Manual(_)
                | Doc::History(_)
                | Doc::Progress(_)
                | Doc::Import(_),
            )
            | None => false,
        }
    }

    /// Whether the inspector is shown according to the current view and the writer’s choice.
    pub(super) fn inspector_shown(&self) -> bool {
        if self.has_details() { self.show_inspector } else { self.pane.inspector_anyway }
    }

    pub(super) fn toggle_inspector(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let shown = !self.inspector_shown();
        self.start_slide(Panel::Inspector, shown, window, cx);
        self.set_inspector_shown(shown, window, cx);
    }

    pub(super) fn toggle_bottom(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let shown = !self.show_bottom_panel;
        self.start_slide(Panel::Bottom, shown, window, cx);
        self.set_bottom_panel_shown(shown, window, cx);
    }

    /// Show or hide the inspector, as [`Self::set_binder_shown`]. Where there
    /// is nothing to inspect, that is for this page only, not a choice to keep.
    pub(super) fn set_inspector_shown(&mut self, shown: bool, window: &mut Window, cx: &mut Context<Self>) {
        if !shown {
            self.clear_review_hover(cx);
            self.clear_review_selection(cx);
        }
        self.panels.prefer_panes = false;
        if self.has_details() {
            self.show_inspector = shown;
        } else {
            self.pane.inspector_anyway = shown;
        }
        self.prepare_sidebar_reflow(window, cx);
        self.inspector_dirty = true;
        if !shown && self.inspector.read(cx).contains_focus(window, cx) {
            self.on_focus_editor(&FocusEditor, window, cx);
            self.panels.slide.returning_focus(window, cx);
        }
        self.persist_ui_state(cx);
        cx.notify();
    }

    /// How wide a rail is: there are none in focus mode.
    fn rail_width(&self) -> Pixels {
        if self.in_focus_mode() { px(0.) } else { RAIL }
    }

    /// Collapsing a sidebar to compare documents must not change a saved
    /// layout. A manual sidebar action always takes precedence.
    pub(super) fn show_side_by_side(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.panels.prefer_panes = true;
        self.focus_open(window, cx);
        cx.notify();
    }

    pub(super) fn can_fit_panes(&self, window: &Window) -> bool {
        window.viewport_size().width >= (MIN_EDITOR_WIDTH + RAIL) * 2.
    }

    pub(super) fn sidebars(&self, window: &Window) -> [bool; 2] {
        let normal = [self.show_binder, self.inspector_shown()];
        if !self.panels.prefer_panes || self.beside.is_none() || self.in_focus_mode() || !self.can_fit_panes(window) {
            return normal;
        }
        let space = window.viewport_size().width - MIN_EDITOR_WIDTH * 2.;
        let binder = if normal[0] { BINDER.min } else { RAIL };
        let inspector = if normal[1] { INSPECTOR.min } else { RAIL };
        if space >= binder + inspector {
            normal
        } else {
            [normal[0] && space >= binder + RAIL, false]
        }
    }

    /// The binder's and the inspector's widths in this window, and how much
    /// wider either could be. A hidden panel's is 0.
    fn column_widths(&self, window: &Window) -> ([Pixels; 2], Pixels) {
        let mut rails = px(0.);
        let mut column = |shown: bool, limits: &Limits, chosen: Option<f32>| {
            if shown {
                (limits.size(chosen), limits.min)
            } else {
                rails += self.rail_width();
                (px(0.), px(0.))
            }
        };
        let [left, right] = self.sidebars(window);
        let (binder, min_binder) = column(left, &BINDER, self.panels.binder_width);
        let (inspector, min_inspector) = column(right, &INSPECTOR, self.panels.inspector_width);
        // Two panes make the panels give up more, unless the window has no
        // room for both however much they do: then there is one.
        let width = window.viewport_size().width - rails;
        let both = MIN_EDITOR_WIDTH * 2.;
        let two = self.beside.is_some() && !self.in_focus_mode() && width - min_binder - min_inspector >= both;
        let room = width - if two { both } else { MIN_EDITOR_WIDTH };
        let [binder, inspector] = fit([binder, inspector], [min_binder, min_inspector], room);
        ([binder, inspector], (room - binder - inspector).max(px(0.)))
    }

    /// Both panes are shown: not in focus mode, nor in a window too narrow.
    pub(super) fn shows_both(&self) -> bool {
        self.beside.is_some() && !self.in_focus_mode() && self.panels.both_fit
    }

    /// A drag of the line between the panes ended: keep their share.
    pub(super) fn on_panes_dragged(&mut self, cx: &mut Context<Self>) {
        if let [left, right] = self.panels.panes.read(cx).sizes().as_slice()
            && *left + *right > px(0.)
        {
            self.panels.pane_split = Some(*left / (*left + *right));
            self.persist_ui_state(cx);
        }
    }

    /// The bottom panel's height in this window, and the most it can be.
    fn bottom_height(&self, window: &Window) -> (Pixels, Pixels) {
        let max = (window.viewport_size().height - MIN_EDITOR_HEIGHT).clamp(BOTTOM.min, BOTTOM.max);
        (BOTTOM.size(self.panels.bottom_height).min(max), max)
    }

    /// The binder, the editor area and the inspector, with a rail for each
    /// of the two that is hidden.
    pub(super) fn render_columns(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let [binder_visible, inspector_visible] = self.sidebars(window);
        if self.beside.is_none() || window.viewport_size().width >= BINDER.min + INSPECTOR.min + MIN_EDITOR_WIDTH * 2.
            || (!inspector_visible && self.inspector.read(cx).contains_focus(window, cx))
            || (!binder_visible && (self.binder.focus_handle(cx).contains_focused(window, cx)
                || self.binder_filter.focus_handle(cx).contains_focused(window, cx))) {
            self.panels.prefer_panes = false;
        }
        let [show_binder, show_inspector] = self.sidebars(window);
        let ([binder_width, inspector_width], spare) = self.column_widths(window);
        let rail = self.rail_width();
        let (_, editor_width) = self.editor_geometry(window, [binder_width, inspector_width]);
        self.panels.both_fit = editor_width >= MIN_EDITOR_WIDTH * 2.;
        let has_rails = !self.in_focus_mode();
        // Dragged past its threshold, a panel already looks collapsed.
        let collapsing = self.panels.columns.read(cx).collapsing_panel();
        let panel = |limits: &Limits, shown: bool, width: Pixels| {
            resizable_panel()
                .controlled_size(if shown { width } else { limits.default })
                .size_range(limits.min..(width + spare).clamp(limits.min, limits.max))
                .fixed()
                .collapsible(limits.collapse_below(), rail)
                .visible(shown)
        };
        let (start, end) = self.sidebar_edges(window, cx);
        self.panels.pane_edges = self.header_offsets(editor_width, start, end);
        let displacement = (start != Pixels::ZERO || end != Pixels::ZERO).then_some(start + end);
        self.position_sheet(displacement, editor_width, window, cx);
        let mut binder = panel(&BINDER, show_binder, binder_width)
            .when(collapsing == Some(BINDER_IX) && has_rails, |this| this.child(self.render_rail(Side::Left, cx)));
        if show_binder && collapsing != Some(BINDER_IX) {
            let content = self.render_binder(window, cx).into_any_element();
            binder = binder.child(self.panels.slide.sidebar(Panel::Binder, content, start, binder_width, cx));
        } else {
            self.draft_marks = Default::default();
        }
        let mut inspector = panel(&INSPECTOR, show_inspector, inspector_width);
        if collapsing == Some(INSPECTOR_IX) {
            inspector = inspector.when(has_rails, |this| this.child(self.render_rail(Side::Right, cx)));
        } else if show_inspector {
            let content = self.inspector_with_related(cx);
            inspector = inspector.child(self.panels.slide.sidebar(Panel::Inspector, content, -end, inspector_width, cx));
        }
        let this = cx.entity().downgrade();
        let columns = h_resizable("workspace")
            .with_state(&self.panels.columns)
            .child(binder)
            .child(resizable_panel().handle_offset(start).child(self.render_center(editor_width, window, cx)))
            .child(inspector.handle_offset(end))
            .on_resize(move |_, window, cx| {
                this.update(cx, |this, cx| this.on_columns_dragged(window, cx)).ok(); // closing
            });
        div()
            .flex()
            .size_full()
            .when(has_rails && !show_binder, |this| this.child(self.render_rail(Side::Left, cx)))
            .child(div().flex_1().min_w_0().h_full().bg(crate::theme::page_colors(cx).desk).child(columns))
            .children(self.panels.slide.sidebar_exit(Panel::Binder))
            .children(self.panels.slide.sidebar_exit(Panel::Inspector))
            .when(has_rails && !show_inspector, |this| this.child(self.render_rail(Side::Right, cx)))
            .into_any_element()
    }

    /// The editor, with the bottom panel under it when it's shown.
    fn render_center(&mut self, width: Pixels, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let (height, max) = self.bottom_height(window);
        let edge = self.bottom_edge(window, cx);
        let motion = self.pane_frame(width, window, cx);
        let top = self.zoomable(self.render_panes(width, motion, window, cx), cx);
        let collapsing = self.panels.rows.read(cx).collapsing_panel() == Some(BOTTOM_IX);
        let bottom = resizable_panel()
            .size(height)
            .size_range(BOTTOM.min..max)
            .fixed()
            .collapsible(BOTTOM.collapse_below(), px(0.))
            .visible(self.show_bottom_panel)
            .when(self.show_bottom_panel && !collapsing, |this| {
                let content = self.bottom_panel.clone().into_any_element();
                let content = self.panels.slide.content(Panel::Bottom, content, edge, height, cx);
                let (start, _, end) = self.panels.pane_edges;
                this.child(viewport(content, start, end))
            });
        let this = cx.entity().downgrade();
        let rows = v_resizable("editor-area")
            .with_state(&self.panels.rows)
            .child(resizable_panel().child(top))
            .child(bottom)
            .on_resize(move |_, window, cx| {
                this.update(cx, |this, cx| this.on_rows_dragged(window, cx)).ok(); // closing
            })
            .into_any_element();
        div().relative().size_full().child(rows)
            .children(self.panels.slide.exit(edge, self.show_bottom_panel))
            .into_any_element()
    }

    /// The strip in place of a hidden panel: a click anywhere on it brings
    /// the panel back. Not a tab stop, since the panel's key does the same.
    fn render_rail(&self, side: Side, cx: &mut Context<Self>) -> Stateful<Div> {
        let theme = cx.theme();
        let (id, icon, tooltip) = match side {
            Side::Left => {
                ("binder-rail", IconName::PanelLeftOpen, crate::keys::tooltip("Show binder", &ToggleBinder, cx))
            }
            Side::Right => (
                "inspector-rail",
                IconName::PanelRightOpen,
                crate::keys::tooltip("Show inspector", &ToggleInspector, cx),
            ),
        };
        let hover = theme.sidebar_accent;
        div()
            .id(id)
            .debug_selector(move || id.into())
            .flex_none()
            .w(RAIL)
            .h_full()
            .flex()
            .justify_center()
            .pt(px(9.))
            .bg(theme.sidebar)
            .text_color(theme.muted_foreground)
            .border_color(theme.sidebar_border)
            .map(|this| match side {
                Side::Left => this.border_r_1(),
                Side::Right => this.border_l_1(),
            })
            .cursor_pointer()
            .hover(|this| this.bg(hover))
            .child(Icon::new(icon).small())
            .tooltip(crate::keys::tip(tooltip))
            // Or the workspace would take the keyboard from the document.
            .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
            .on_click(cx.listener(move |this, _, window, cx| match side {
                Side::Left => this.set_binder_shown(true, window, cx),
                Side::Right => this.toggle_inspector(window, cx),
            }))
    }

    /// A drag between the columns ended: hide the panel it collapsed, or
    /// keep the new widths.
    fn on_columns_dragged(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.panels.slide.cancel();
        match self.panels.columns.update(cx, |columns, _| columns.take_collapsed()) {
            Some(BINDER_IX) => {
                self.change_binder(false, window, cx);
            }
            Some(INSPECTOR_IX) => self.set_inspector_shown(false, window, cx),
            _ => {
                let ([binder, inspector], _) = self.column_widths(window);
                let sizes = self.panels.columns.read(cx).sizes().clone();
                let [show_binder, show_inspector] = self.sidebars(window);
                if show_binder {
                    self.panels.binder_width = dragged(sizes.get(BINDER_IX), binder).or(self.panels.binder_width);
                }
                if show_inspector {
                    self.panels.inspector_width =
                        dragged(sizes.get(INSPECTOR_IX), inspector).or(self.panels.inspector_width);
                }
                self.persist_ui_state(cx);
                cx.notify();
            }
        }
    }

    /// The same for the bottom panel.
    fn on_rows_dragged(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.panels.slide.cancel();
        if self.panels.rows.update(cx, |rows, _| rows.take_collapsed()) == Some(BOTTOM_IX) {
            self.set_bottom_panel_shown(false, window, cx);
            return;
        }
        let (shown, _) = self.bottom_height(window);
        let height = dragged(self.panels.rows.read(cx).sizes().get(BOTTOM_IX), shown);
        self.panels.bottom_height = height.or(self.panels.bottom_height);
        self.persist_ui_state(cx);
        cx.notify();
    }
}

#[cfg(test)]
mod tests;
