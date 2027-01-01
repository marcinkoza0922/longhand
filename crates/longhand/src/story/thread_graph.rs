//! The thread graph (`docs/design/ui/views/thread-graph.md`): a
//! lane per thread in manuscript or story order. Scenes use the shared
//! manuscript model with filters, pending edits and pacing over the full scope.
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

mod commands;
mod headers;
mod interaction;
mod layout;
mod model;
mod navigation;
mod overview;
mod paint;
mod preferences;
mod render;
mod scenes;
mod state;
mod summary;
mod ticks;
mod toolbar;
mod zoom;

use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::*;
use longhand_core::{Project, Slug};

use self::layout::{Pt, Selection, Step};
use self::model::Model;
use self::preferences::Preferences;
use super::StoryEvent;
use crate::binder::BinderRef;
use crate::manuscript::dropdown::{Dropdown, Host};
use crate::manuscript::model::Filters;
use crate::manuscript::model::Pending;

/// What the thread graph lays out across its columns: Story Events or Manuscript Scenes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ThreadMode {
    #[default]
    Manuscript,
    Events,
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
        ToggleMode,
        LaneActions,
        PinThread,
        OnlyThread,
        MoveLaneUp,
        MoveLaneDown,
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
const GUTTER_W: f32 = 212.;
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
    first_filter: FocusHandle,
    mode: ThreadMode,
    scope: Option<Slug>,
    filters: Filters,
    model: Model,
    prefs: Preferences,
    dropdown: Option<Dropdown>,
    unit: f32,
    gesture: Option<interaction::Gesture>,
    hover_cell: Option<(usize, usize)>,
    selected: Option<Selection>,
    /// How far the content is scrolled, right and down.
    scroll: Pt,
    /// Spaced along story time rather than by order.
    to_scale: bool,
    /// The zoom to scale, in pixels per second; `None`: fitted to the view.
    scale: Option<f64>,
    /// The bounds of the part under the toolbar when last drawn.
    pub(crate) reflow: crate::page::reflow::Reflow,
    viewport: Rc<Cell<Bounds<Pixels>>>,
    height: Pixels,
    /// Scroll to the selection once the view's size is known.
    reveal_pending: bool,
    drag: Option<Drag>,
}

impl EventEmitter<StoryEvent> for ThreadGraph {}

impl ThreadGraph {
    #[cfg(test)]
    fn new(project: &Project, _window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self::new_scoped(project, None, Filters::default(), &Pending::new(), &toml::Table::new(), cx)
    }

    pub fn new_scoped(
        project: &Project,
        scope: Option<Slug>,
        filters: Filters,
        pending: &Pending,
        state: &toml::Table,
        cx: &mut Context<Self>,
    ) -> Self {
        let mode = if state.get("mode").and_then(|v| v.as_str()) == Some("events") {
            ThreadMode::Events
        } else {
            ThreadMode::Manuscript
        };
        let mut prefs = Preferences::read(state);
        prefs.clean(project);
        let model = Model::build(project, mode, scope.as_ref(), &filters, pending, &prefs);
        let selected = model.graph.first_selection();
        let mut view = Self {
            focus: cx.focus_handle().tab_stop(true),
            first_filter: cx.focus_handle(),
            prefs,
            dropdown: None,
            unit: 1.,
            gesture: None,
            hover_cell: None,
            mode,
            scope,
            filters,
            model,
            selected,
            scroll: Pt::default(),
            to_scale: false,
            scale: None,
            reflow: Default::default(),
            viewport: Rc::default(),
            height: px(0.),
            reveal_pending: true,
            drag: None,
        };
        view.restore_view_state(state, cx);
        view
    }

    /// Switch between Story Events and Manuscript Scenes mode.
    pub(super) fn set_mode(&mut self, mode: ThreadMode, cx: &mut Context<Self>) {
        if self.mode == mode {
            return;
        }
        self.mode = mode;
        self.dropdown = None;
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
        self.project_changed_scoped(project, scope.as_ref(), &filters, &Pending::new(), cx);
    }

    /// Refresh with an updated section scope and shared filters from the Manuscript views.
    pub fn project_changed_scoped(
        &mut self,
        project: &Project,
        scope: Option<&Slug>,
        filters: &Filters,
        pending: &Pending,
        cx: &mut Context<Self>,
    ) {
        self.scope = scope.cloned();
        self.filters = filters.clone();
        let previous = self.selected();
        let before = self.selection_key();
        let switching = self.mode != self.model.mode;
        self.hover_cell = None;
        self.gesture = None;
        self.prefs.clean(project);
        self.model = Model::build(project, self.mode, self.scope.as_ref(), &self.filters, pending, &self.prefs);
        self.layout_for_width();
        self.selected = before
            .as_ref()
            .and_then(|key| if switching { self.counterpart(key, project) } else { self.find(key) })
            .or_else(|| self.model.graph.first_selection());
        if previous != self.selected() || self.selection_key().and_then(|k| k.thread) != before.and_then(|k| k.thread) {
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
                ThreadMode::Manuscript => BinderRef::Document(node.event.clone()),
            }),
            Selection::Lane(l) => graph.lanes.get(l)?.thread.clone().map(BinderRef::Thread),
        }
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

    pub(crate) fn reveal_document(&mut self, scene: &Slug, cx: &mut Context<Self>) {
        if self.mode == ThreadMode::Manuscript
            && let Some(n) = self.model.graph.find(scene, self.selected_lane().and_then(|l| self.lane_id(l)).as_ref())
        {
            self.select(Some(Selection::Node(n)), cx);
        }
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

impl Host for ThreadGraph {
    fn dropdown(&mut self) -> &mut Option<Dropdown> {
        &mut self.dropdown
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
