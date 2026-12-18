//! The thread graph (`docs/design/ui/views/thread-graph.md`): a
//! lane per thread, its events as nodes left to right in story order,
//! joined in thread order, with `leads_to` links as dashed arrows.
//!
//! The layout is a pure function ([`layout`]); this view draws it (lanes
//! and edges on a canvas, nodes and titles as elements), scrolls it both
//! ways, and moves the selection with the keyboard and the mouse.
//!
//! The graph is spaced **by order** (a column per event) or **to scale**
//! (along story time, with zoom), switched in the toolbar
//! (`docs/design/ui/views/thread-graph.md#to-scale-milestone-10`).
//!
//! This module holds the view's state and selection; [`model`] says what
//! the lanes and nodes show, [`render`] draws them over what [`paint`]
//! paints, [`headers`] draws the axis and the lane titles, [`ticks`] says
//! where the axis to scale is labelled, [`toolbar`] draws the toolbar,
//! [`zoom`] switches the spacing and zooms, and [`navigation`] scrolls and
//! handles the mouse and the keys.

mod headers;
mod layout;
mod model;
mod navigation;
mod paint;
mod render;
mod ticks;
mod toolbar;
mod zoom;

use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::*;
use longhand_core::num::LossyFrom as _;
use longhand_core::{Project, Slug};

use self::layout::{Pt, Selection, Spacing, Step};
use self::model::Model;
use super::StoryEvent;
use crate::binder::BinderRef;
use crate::manuscript::model::Filters;

/// What the thread graph lays out across its columns: Story Events or Manuscript Scenes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ThreadMode {
    #[default]
    Events,
    Manuscript,
}

pub const CONTEXT: &str = "ThreadGraph";

actions!(
    thread_graph,
    [
        /// The previous node in the lane, or the lane's title.
        SelectLeft,
        /// The next node in the lane.
        SelectRight,
        /// The nearest node in the lane above.
        SelectUp,
        /// The nearest node in the lane below.
        SelectDown,
        /// The lane's first node.
        SelectLaneStart,
        /// The lane's last node.
        SelectLaneEnd,
        /// Open the selected event, or the thread whose title is selected.
        OpenSelected,
        /// Open the thread of the selected node's lane.
        OpenThread,
        /// Switch between spacing by order and to scale.
        ToggleSpacing,
        /// Zoom in (to scale).
        ZoomIn,
        /// Zoom out (to scale).
        ZoomOut,
        /// Fit the dated events to the view's width (to scale).
        ZoomFit,
    ]
);

/// The width of the lane titles on the left.
const GUTTER_W: f32 = 188.;
/// The height of the axis along the top.
const HEADER_H: f32 = 28.;
/// Space kept between the selection and the edge of the view when
/// scrolling to it.
const REVEAL_MARGIN: f32 = 24.;
/// Room for the year pinned at the axis's left edge.
const PINNED_YEAR_W: f32 = 96.;
/// How far the mouse moves before a press becomes a drag that scrolls.
const DRAG_SLOP: f32 = 4.;

/// A selection by what it points at, to find it again in a new layout.
#[derive(Debug, Clone)]
struct SelectionKey {
    /// The event of a node; `None` for a lane's title.
    event: Option<Slug>,
    /// The lane's thread (`None`: Unthreaded).
    thread: Option<Slug>,
    column: usize,
}

/// A press that may become a drag: where it started, and the scroll then.
#[derive(Clone, Copy)]
struct Drag {
    start: Point<Pixels>,
    scroll: Pt,
    moved: bool,
}

pub struct ThreadGraph {
    focus: FocusHandle,
    mode: ThreadMode,
    scope: Option<Slug>,
    filters: Filters,
    model: Model,
    selected: Option<Selection>,
    /// How far the content is scrolled, right and down.
    scroll: Pt,
    /// Spaced along story time rather than by order.
    to_scale: bool,
    /// The zoom to scale, in pixels per second; `None`: fitted to the view.
    scale: Option<f64>,
    /// The bounds of the part under the toolbar when last drawn.
    viewport: Rc<Cell<Bounds<Pixels>>>,
    /// Scroll to the selection once the view's size is known.
    reveal_pending: bool,
    drag: Option<Drag>,
}

impl EventEmitter<StoryEvent> for ThreadGraph {}

impl ThreadGraph {
    pub fn new(project: &Project, window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self::new_scoped(project, None, Filters::default(), window, cx)
    }

    pub fn new_scoped(
        project: &Project,
        scope: Option<Slug>,
        filters: Filters,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let _ = window;
        let mode = if project.records::<longhand_core::story::Event>().is_empty() && project.scenes().next().is_some() {
            ThreadMode::Manuscript
        } else {
            ThreadMode::Events
        };
        let model = Model::build(project, mode, scope.as_ref(), &filters, Spacing::Order);
        let selected = model.graph.first_selection();
        Self {
            focus: cx.focus_handle(),
            mode,
            scope,
            filters,
            model,
            selected,
            scroll: Pt::default(),
            to_scale: false,
            scale: None,
            viewport: Rc::default(),
            reveal_pending: true,
            drag: None,
        }
    }

    /// Switch between Story Events and Manuscript Scenes mode.
    pub(super) fn set_mode(&mut self, mode: ThreadMode, cx: &mut Context<Self>) {
        if self.mode == mode {
            return;
        }
        self.mode = mode;
        if mode == ThreadMode::Manuscript {
            self.to_scale = false;
        }
        cx.emit(StoryEvent::StateChanged);
        cx.notify();
    }

    pub fn mode(&self) -> ThreadMode {
        self.mode
    }

    /// The project changed (a record, a scene, the Codex, an external
    /// change): show it as it is now, keeping the selection if it still
    /// exists.
    pub fn project_changed(&mut self, project: &Project, cx: &mut Context<Self>) {
        let scope = self.scope.clone();
        let filters = self.filters.clone();
        self.project_changed_scoped(project, scope.as_ref(), &filters, cx);
    }

    /// Refresh with an updated section scope and shared filters from the Manuscript views.
    pub fn project_changed_scoped(
        &mut self,
        project: &Project,
        scope: Option<&Slug>,
        filters: &Filters,
        cx: &mut Context<Self>,
    ) {
        self.scope = scope.cloned();
        self.filters = filters.clone();
        let before = self.selection_key();
        self.model = Model::build(project, self.mode, self.scope.as_ref(), &self.filters, Spacing::Order);
        if self.to_scale && self.mode == ThreadMode::Events {
            self.model.relayout(self.spacing());
        }
        let selected = before.as_ref().and_then(|key| self.find(key)).or_else(|| self.model.graph.first_selection());
        self.selected = selected;
        let item = |key: Option<SelectionKey>| key.map(|key| (key.event, key.thread));
        if item(self.selection_key()) != item(before) {
            cx.emit(StoryEvent::Selected(self.selected()));
        }
        self.clamp_scroll();
        self.reveal();
        cx.notify();
    }

    pub fn focus(&self, window: &mut Window, cx: &mut App) {
        self.focus.focus(window, cx);
    }

    pub fn is_focused(&self, window: &Window, cx: &App) -> bool {
        self.focus.contains_focused(window, cx)
    }

    /// The selected event or thread, for the inspector.
    pub fn selected(&self) -> Option<BinderRef> {
        self.item(self.selected?)
    }

    /// The event or scene of a node, or the thread of a lane's title.
    fn item(&self, selection: Selection) -> Option<BinderRef> {
        let graph = &self.model.graph;
        match selection {
            Selection::Node(n) => graph.nodes.get(n).map(|node| match self.model.mode {
                ThreadMode::Events => BinderRef::Event(node.event.clone()),
                ThreadMode::Manuscript => BinderRef::Scene(node.event.clone()),
            }),
            Selection::Lane(l) => graph.lanes.get(l)?.thread.clone().map(BinderRef::Thread),
        }
    }

    /// Modes to remember between sessions (kept in UI state): the
    /// selection, the scroll position, the mode, the spacing and the zoom.
    pub fn view_state(&self) -> toml::Table {
        let mut state = toml::Table::new();
        state.insert(
            "mode".into(),
            match self.mode {
                ThreadMode::Events => "events",
                ThreadMode::Manuscript => "manuscript",
            }
            .into(),
        );
        if let Some(key) = self.selection_key() {
            if let Some(event) = key.event {
                state.insert("event".into(), event.to_string().into());
            }
            state.insert("thread".into(), key.thread.map_or(String::new(), |t| t.to_string()).into());
        }
        state.insert("scroll_x".into(), f64::from(self.scroll.x.round()).into());
        state.insert("scroll_y".into(), f64::from(self.scroll.y.round()).into());
        state.insert("spacing".into(), if self.to_scale { "scale" } else { "order" }.into());
        if let Some(scale) = self.scale {
            state.insert("scale".into(), scale.into());
        }
        state
    }

    /// Restore what [`Self::view_state`] saved; unknown or stale values
    /// are ignored.
    pub fn restore_view_state(&mut self, state: &toml::Table, cx: &mut Context<Self>) {
        if let Some(mode) = state.get("mode").and_then(|v| v.as_str()) {
            self.mode = match mode {
                "manuscript" => ThreadMode::Manuscript,
                _ => ThreadMode::Events,
            };
        }
        let number = |key: &str| state.get(key).and_then(|v| v.as_float().or(v.as_integer().map(f64::lossy_from)));
        self.to_scale = state.get("spacing").and_then(|v| v.as_str()) == Some("scale");
        self.scale = number("scale").filter(|s| s.is_finite() && *s > 0.);
        self.relayout();
        let slug = |key: &str| state.get(key).and_then(|v| v.as_str()).and_then(|s| Slug::new(s).ok());
        if state.contains_key("thread") {
            let key = SelectionKey { event: slug("event"), thread: slug("thread"), column: 0 };
            if let Some(selection) = self.find(&key).filter(|_| key.event.is_none() || self.has_event(&key)) {
                self.selected = Some(selection);
            }
        }
        if let Some(x) = number("scroll_x") {
            self.scroll.x = f32::lossy_from(x.max(0.));
        }
        if let Some(y) = number("scroll_y") {
            self.scroll.y = f32::lossy_from(y.max(0.));
        }
        self.reveal_pending = true;
        cx.notify();
    }

    fn has_event(&self, key: &SelectionKey) -> bool {
        key.event.as_ref().is_some_and(|event| self.model.graph.find(event, None).is_some())
    }

    fn selection_key(&self) -> Option<SelectionKey> {
        let graph = &self.model.graph;
        Some(match self.selected? {
            Selection::Node(n) => {
                let node = graph.nodes.get(n)?;
                SelectionKey {
                    event: Some(node.event.clone()),
                    thread: graph.lanes.get(node.lane)?.thread.clone(),
                    column: node.column,
                }
            }
            Selection::Lane(l) => SelectionKey { event: None, thread: graph.lanes.get(l)?.thread.clone(), column: 0 },
        })
    }

    /// A selection in the current layout: the same node or lane title; if
    /// the event is gone, the nearest node in its lane.
    fn find(&self, key: &SelectionKey) -> Option<Selection> {
        let graph = &self.model.graph;
        let lane = graph.lane_of(key.thread.as_ref());
        match &key.event {
            None => lane.map(Selection::Lane),
            Some(event) => graph.find(event, key.thread.as_ref()).map(Selection::Node).or_else(|| {
                let lane = graph.lanes.get(lane?)?;
                let distance =
                    |n: usize| graph.nodes.get(n).map_or(usize::MAX, |node| node.column.abs_diff(key.column));
                let nearest = lane.nodes.iter().min_by_key(|&&n| distance(n))?;
                Some(Selection::Node(*nearest))
            }),
        }
    }

    fn select(&mut self, selection: Option<Selection>, cx: &mut Context<Self>) {
        if selection != self.selected {
            self.selected = selection;
            cx.emit(StoryEvent::Selected(self.selected()));
        }
        self.reveal();
        cx.notify();
    }

    /// Select a thread, by its lane's title.
    pub fn reveal_thread(&mut self, thread: &Slug, cx: &mut Context<Self>) {
        if let Some(lane) = self.model.graph.lane_of(Some(thread)) {
            self.select(Some(Selection::Lane(lane)), cx);
        }
    }

    fn step(&mut self, step: Step, cx: &mut Context<Self>) {
        let next = match self.selected {
            Some(from) => Some(self.model.graph.step(from, step)),
            None => self.model.graph.first_selection(),
        };
        self.select(next, cx);
    }

    fn open(&mut self, selection: Selection, cx: &mut Context<Self>) {
        if let Some(item) = self.item(selection) {
            cx.emit(StoryEvent::Open(item));
        }
    }
}

impl Focusable for ThreadGraph {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

/// The colors the graph is drawn in.
#[derive(Clone, Copy)]
struct Colors {
    background: Hsla,
    foreground: Hsla,
    muted: Hsla,
    border: Hsla,
    selected_bg: Hsla,
    ring: Hsla,
    warning: Hsla,
    gutter: Hsla,
}

impl Colors {
    fn of(cx: &App) -> Self {
        let theme = cx.theme();
        Self {
            background: theme.background,
            foreground: theme.foreground,
            muted: theme.muted_foreground,
            border: theme.border,
            selected_bg: theme.list_active,
            ring: theme.list_active_border,
            warning: theme.warning,
            gutter: theme.sidebar,
        }
    }
}

#[cfg(test)]
mod tests;
