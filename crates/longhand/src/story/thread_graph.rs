//! The thread graph (`docs/design.md` §8, "In the app (milestone 6)"): a
//! lane per thread, its events as nodes left to right in story order,
//! joined in thread order, with `leads_to` links as dashed arrows.
//!
//! The layout is a pure function ([`layout`]); this view draws it (lanes
//! and edges on a canvas, nodes and titles as elements), scrolls it both
//! ways, and moves the selection with the keyboard and the mouse.

mod layout;

use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;

use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::story::time::TimeRef;
use longhand_core::story::{Event, RecordRef, Thread};
use longhand_core::{Project, Slug};

use self::layout::{EdgeKind, Graph, LANE_H, Pt, Rect, Selection, Step};
use super::StoryEvent;
use super::colors::thread_color;
use crate::binder::BinderRef;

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

/// What a lane shows in its title.
struct LaneInfo {
    title: SharedString,
    /// "Main plot · 5 events".
    detail: SharedString,
    /// The thread's `color` key and its index among the threads (`None`
    /// for Unthreaded).
    color: Option<(Option<String>, usize)>,
}

/// What a node shows.
struct EventInfo {
    title: SharedString,
    /// The short date; `None` if undated.
    date: Option<SharedString>,
    stale: bool,
    tooltip: SharedString,
}

/// The graph of a project and what its nodes and lanes show.
#[derive(Default)]
struct Model {
    graph: Rc<Graph>,
    lanes: Vec<LaneInfo>,
    events: HashMap<Slug, EventInfo>,
    /// A label on the axis where the year changes: (column, year).
    years: Vec<(usize, SharedString)>,
}

impl Model {
    fn build(project: &Project) -> Self {
        let threads = project.records::<Thread>();
        let events = project.records::<Event>();
        let timeline = project.timeline();
        let calendars = project.calendars();
        let graph = layout::build(threads, events, &timeline);

        let lanes = (graph.lanes.iter())
            .map(|lane| {
                let count = lane.nodes.len();
                let plural = if count == 1 { "event" } else { "events" };
                match lane.thread.as_ref().and_then(|id| threads.get(id)) {
                    Some(thread) => LaneInfo {
                        title: non_empty(&thread.title, &thread.id).into(),
                        detail: format!("{} · {count} {plural}", thread.kind.label()).into(),
                        color: Some((
                            thread.color.clone(),
                            threads.keys().position(|id| id == &thread.id).unwrap_or(0),
                        )),
                    },
                    None => LaneInfo {
                        title: "Unthreaded".into(),
                        detail: format!("{count} {plural} in no thread").into(),
                        color: None,
                    },
                }
            })
            .collect();

        let mut infos = HashMap::new();
        for (id, event) in events {
            let span = timeline.span(&TimeRef::Event(id.clone()));
            let date = match (&event.time, span) {
                (Some(time), Some(span)) => {
                    Some(time.label.clone().unwrap_or_else(|| calendars.format(&span, None)).into())
                }
                _ => None,
            };
            let stale = project.staleness(&RecordRef::Event(id.clone()));
            let title = non_empty(&event.title, id);
            let mut tooltip = format!(
                "{title}\n{}",
                match (&date, &event.time) {
                    (Some(date), _) => SharedString::to_string(date),
                    (None, Some(_)) => "Its time doesn't resolve".to_owned(),
                    (None, None) => "Undated".to_owned(),
                }
            );
            if let Some(stale) = &stale {
                let scenes: Vec<String> = stale.scenes.iter().map(|(scene, _)| scene.to_string()).collect();
                tooltip.push_str(&format!("\nStale: based on scenes that changed ({})", scenes.join(", ")));
            }
            let date = date.or_else(|| event.time.as_ref().map(|_| "Time doesn't resolve".into()));
            infos.insert(
                id.clone(),
                EventInfo { title: title.into(), date, stale: stale.is_some(), tooltip: tooltip.into() },
            );
        }

        let mut years = Vec::new();
        let mut last = None;
        for (column, id) in graph.columns.iter().enumerate().take(graph.dated_columns) {
            let Some(span) = timeline.span(&TimeRef::Event(id.clone())) else { continue };
            let year = calendars.date_at(span.start, None).year;
            if last != Some(year) {
                let label = match calendars.default_calendar().epoch_label.as_str() {
                    "" => year.to_string(),
                    epoch => format!("{year} {epoch}"),
                };
                years.push((column, label.into()));
                last = Some(year);
            }
        }
        Self { graph: Rc::new(graph), lanes, events: infos, years }
    }
}

fn non_empty(title: &str, id: &Slug) -> String {
    if title.trim().is_empty() { id.to_string() } else { title.to_owned() }
}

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
    model: Model,
    selected: Option<Selection>,
    /// How far the content is scrolled, right and down.
    scroll: Pt,
    /// The view's bounds when last drawn.
    viewport: Rc<Cell<Bounds<Pixels>>>,
    /// Scroll to the selection once the view's size is known.
    reveal_pending: bool,
    drag: Option<Drag>,
}

impl EventEmitter<StoryEvent> for ThreadGraph {}

impl ThreadGraph {
    pub fn new(project: &Project, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let _ = window;
        let model = Model::build(project);
        let selected = model.graph.first_selection();
        Self {
            focus: cx.focus_handle(),
            model,
            selected,
            scroll: Pt::default(),
            viewport: Rc::default(),
            reveal_pending: true,
            drag: None,
        }
    }

    /// The project changed (a record, a scene, the bible, an external
    /// change): show it as it is now, keeping the selection if it still
    /// exists.
    pub fn project_changed(&mut self, project: &Project, cx: &mut Context<Self>) {
        let before = self.selection_key();
        self.model = Model::build(project);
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
        let graph = &self.model.graph;
        match self.selected? {
            Selection::Node(n) => Some(BinderRef::Event(graph.nodes[n].event.clone())),
            Selection::Lane(l) => graph.lanes[l].thread.clone().map(BinderRef::Thread),
        }
    }

    /// Modes to remember between sessions (kept in UI state): the
    /// selection and the scroll position.
    pub fn view_state(&self) -> toml::Table {
        let mut state = toml::Table::new();
        if let Some(key) = self.selection_key() {
            if let Some(event) = key.event {
                state.insert("event".into(), event.to_string().into());
            }
            state.insert("thread".into(), key.thread.map_or(String::new(), |t| t.to_string()).into());
        }
        state.insert("scroll_x".into(), f64::from(self.scroll.x.round()).into());
        state.insert("scroll_y".into(), f64::from(self.scroll.y.round()).into());
        state
    }

    /// Restore what [`Self::view_state`] saved; unknown or stale values
    /// are ignored.
    pub fn restore_view_state(&mut self, state: &toml::Table, cx: &mut Context<Self>) {
        let slug = |key: &str| state.get(key).and_then(|v| v.as_str()).and_then(|s| Slug::new(s).ok());
        if state.contains_key("thread") {
            let key = SelectionKey { event: slug("event"), thread: slug("thread"), column: 0 };
            if let Some(selection) = self.find(&key).filter(|_| key.event.is_none() || self.has_event(&key)) {
                self.selected = Some(selection);
            }
        }
        let number = |key: &str| state.get(key).and_then(|v| v.as_float().or(v.as_integer().map(|i| i as f64)));
        if let Some(x) = number("scroll_x") {
            self.scroll.x = x.max(0.) as f32;
        }
        if let Some(y) = number("scroll_y") {
            self.scroll.y = y.max(0.) as f32;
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
                let node = &graph.nodes[n];
                SelectionKey {
                    event: Some(node.event.clone()),
                    thread: graph.lanes[node.lane].thread.clone(),
                    column: node.column,
                }
            }
            Selection::Lane(l) => SelectionKey { event: None, thread: graph.lanes[l].thread.clone(), column: 0 },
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
                let lane = &graph.lanes[lane?];
                let nearest = lane.nodes.iter().min_by_key(|&&n| graph.nodes[n].column.abs_diff(key.column))?;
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

    fn step(&mut self, step: Step, cx: &mut Context<Self>) {
        let next = match self.selected {
            Some(from) => Some(self.model.graph.step(from, step)),
            None => self.model.graph.first_selection(),
        };
        self.select(next, cx);
    }

    fn open(&mut self, selection: Selection, cx: &mut Context<Self>) {
        let graph = &self.model.graph;
        let item = match selection {
            Selection::Node(n) => Some(BinderRef::Event(graph.nodes[n].event.clone())),
            Selection::Lane(l) => graph.lanes[l].thread.clone().map(BinderRef::Thread),
        };
        if let Some(item) = item {
            cx.emit(StoryEvent::Open(item));
        }
    }

    // ---- Scrolling ----------------------------------------------------------

    /// The part of the view the content scrolls in.
    fn area_size(&self) -> Option<(f32, f32)> {
        let size = self.viewport.get().size;
        (size.width > px(0.)).then(|| (f32::from(size.width) - GUTTER_W, f32::from(size.height) - HEADER_H))
    }

    fn clamp_scroll(&mut self) {
        let Some((w, h)) = self.area_size() else { return };
        let graph = &self.model.graph;
        self.scroll.x = self.scroll.x.min(graph.width - w).max(0.);
        self.scroll.y = self.scroll.y.min(graph.height - h).max(0.);
    }

    /// Scroll so the selection is in sight (a node, and its whole lane
    /// where it fits).
    fn reveal(&mut self) {
        let Some((w, h)) = self.area_size() else {
            self.reveal_pending = true;
            return;
        };
        self.reveal_pending = false;
        let graph = &self.model.graph;
        let (x_range, lane) = match self.selected {
            Some(Selection::Node(n)) => {
                let rect = graph.nodes[n].rect;
                (Some((rect.x, rect.right())), graph.nodes[n].lane)
            }
            Some(Selection::Lane(l)) => (None, l),
            None => return,
        };
        let scroll_to = |scroll: &mut f32, start: f32, end: f32, size: f32| {
            if end + REVEAL_MARGIN > *scroll + size {
                *scroll = end + REVEAL_MARGIN - size;
            }
            if start - REVEAL_MARGIN < *scroll {
                *scroll = start - REVEAL_MARGIN;
            }
        };
        if let Some((x0, x1)) = x_range {
            scroll_to(&mut self.scroll.x, x0, x1, w);
        }
        let top = graph.lanes[lane].top;
        scroll_to(&mut self.scroll.y, top + REVEAL_MARGIN, top + LANE_H - REVEAL_MARGIN, h);
        self.clamp_scroll();
    }

    fn on_scroll(&mut self, event: &ScrollEvent, window: &mut Window, cx: &mut Context<Self>) {
        let delta = event.delta.pixel_delta(window.line_height());
        let (mut dx, mut dy) = (f32::from(delta.x), f32::from(delta.y));
        if event.modifiers.shift && dx == 0. {
            (dx, dy) = (dy, 0.);
        }
        self.scroll.x -= dx;
        self.scroll.y -= dy;
        self.clamp_scroll();
        cx.notify();
    }

    fn on_mouse_down(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.focus.focus(window, cx);
        self.drag = Some(Drag { start: event.position, scroll: self.scroll, moved: false });
    }

    fn on_mouse_move(&mut self, event: &MouseMoveEvent, _: &mut Window, cx: &mut Context<Self>) {
        let Some(drag) = self.drag.as_mut() else { return };
        if !event.dragging() {
            self.drag = None;
            return;
        }
        let (dx, dy) = (f32::from(event.position.x - drag.start.x), f32::from(event.position.y - drag.start.y));
        if !drag.moved && dx.abs().max(dy.abs()) < DRAG_SLOP {
            return;
        }
        drag.moved = true;
        self.scroll = Pt { x: drag.scroll.x - dx, y: drag.scroll.y - dy };
        self.clamp_scroll();
        cx.notify();
    }

    /// A click on a node or a lane's title: select it; open it on a double
    /// click. Not at the end of a drag.
    fn on_click(&mut self, selection: Selection, event: &ClickEvent, cx: &mut Context<Self>) {
        if self.drag.is_some_and(|drag| drag.moved) {
            return;
        }
        self.select(Some(selection), cx);
        if event.click_count() >= 2 {
            self.open(selection, cx);
        }
    }

    // ---- Actions ------------------------------------------------------------

    fn on_select_left(&mut self, _: &SelectLeft, _: &mut Window, cx: &mut Context<Self>) {
        self.step(Step::Left, cx);
    }

    fn on_select_right(&mut self, _: &SelectRight, _: &mut Window, cx: &mut Context<Self>) {
        self.step(Step::Right, cx);
    }

    fn on_select_up(&mut self, _: &SelectUp, _: &mut Window, cx: &mut Context<Self>) {
        self.step(Step::Up, cx);
    }

    fn on_select_down(&mut self, _: &SelectDown, _: &mut Window, cx: &mut Context<Self>) {
        self.step(Step::Down, cx);
    }

    fn on_select_lane_start(&mut self, _: &SelectLaneStart, _: &mut Window, cx: &mut Context<Self>) {
        self.step(Step::LaneStart, cx);
    }

    fn on_select_lane_end(&mut self, _: &SelectLaneEnd, _: &mut Window, cx: &mut Context<Self>) {
        self.step(Step::LaneEnd, cx);
    }

    fn on_open_selected(&mut self, _: &OpenSelected, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(selection) = self.selected {
            self.open(selection, cx);
        }
    }

    fn on_open_thread(&mut self, _: &OpenThread, _: &mut Window, cx: &mut Context<Self>) {
        let lane = match self.selected {
            Some(Selection::Node(n)) => self.model.graph.nodes[n].lane,
            Some(Selection::Lane(l)) => l,
            None => return,
        };
        self.open(Selection::Lane(lane), cx);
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

impl Render for ThreadGraph {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.reveal_pending && self.area_size().is_some() {
            self.reveal();
        }
        let c = Colors::of(cx);
        let focused = self.focus.contains_focused(window, cx);
        let root = div()
            .id("thread_graph")
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .on_action(cx.listener(Self::on_select_left))
            .on_action(cx.listener(Self::on_select_right))
            .on_action(cx.listener(Self::on_select_up))
            .on_action(cx.listener(Self::on_select_down))
            .on_action(cx.listener(Self::on_select_lane_start))
            .on_action(cx.listener(Self::on_select_lane_end))
            .on_action(cx.listener(Self::on_open_selected))
            .on_action(cx.listener(Self::on_open_thread))
            .size_full()
            .relative()
            .overflow_hidden()
            .bg(c.background);
        let graph = self.model.graph.clone();
        if graph.lanes.is_empty() {
            return root
                .flex()
                .items_center()
                .justify_center()
                .text_color(c.muted)
                .child("No threads or events yet. New thread and New event in the command palette add them.");
        }

        let lane_colors: Vec<Hsla> = (self.model.lanes.iter())
            .map(|lane| lane.color.as_ref().map_or(c.muted, |(key, index)| thread_color(key.as_deref(), *index, cx)))
            .collect();
        let scroll = self.scroll;
        // What's in sight, in content coordinates (everything until the
        // view's size is known).
        let visible = match self.area_size() {
            Some((w, h)) => Rect { x: scroll.x, y: scroll.y, w, h },
            None => Rect { x: 0., y: 0., w: graph.width, h: graph.height },
        };
        let selected_node = match self.selected {
            Some(Selection::Node(n)) => Some(n),
            _ => None,
        };

        let nodes = (graph.nodes.iter().enumerate())
            .filter(|(_, node)| node.rect.intersects(&visible))
            .map(|(n, node)| {
                let info = self.model.events.get(&node.event);
                let selected = selected_node == Some(n);
                let color = lane_colors[node.lane];
                self.render_node(n, node.rect, info, color, selected, focused, c, cx)
            })
            .collect::<Vec<_>>();

        let canvas = {
            let graph = graph.clone();
            let viewport = self.viewport.clone();
            let entity = cx.entity().downgrade();
            let lane_colors = lane_colors.clone();
            canvas(
                move |bounds, _, cx| {
                    if viewport.replace(bounds).size != bounds.size {
                        cx.defer(move |cx| {
                            let _ = entity.update(cx, |this, cx| {
                                this.clamp_scroll();
                                if this.reveal_pending {
                                    this.reveal();
                                }
                                cx.notify();
                            });
                        });
                    }
                },
                move |bounds, _, window, _| {
                    paint_graph(&graph, bounds, scroll, &lane_colors, selected_node, c, window);
                },
            )
            .absolute()
            .top_0()
            .left_0()
            .size_full()
        };

        root.on_mouse_down(MouseButton::Left, cx.listener(Self::on_mouse_down))
            .on_mouse_move(cx.listener(Self::on_mouse_move))
            .on_scroll(cx.listener(Self::on_scroll))
            .child(canvas)
            .children(nodes)
            .child(self.render_axis(&graph, scroll, visible, c))
            .child(self.render_gutter(&graph, scroll, &lane_colors, focused, c, cx))
    }
}

impl ThreadGraph {
    #[allow(clippy::too_many_arguments)]
    fn render_node(
        &self,
        n: usize,
        rect: Rect,
        info: Option<&EventInfo>,
        color: Hsla,
        selected: bool,
        focused: bool,
        c: Colors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let title = info.map_or(SharedString::default(), |i| i.title.clone());
        let date = info.and_then(|i| i.date.clone());
        let stale = info.is_some_and(|i| i.stale);
        let tooltip = info.map_or(SharedString::default(), |i| i.tooltip.clone());
        let (border, bg) = match (selected, focused) {
            (true, true) => (c.ring, c.selected_bg),
            (true, false) => (c.muted, c.selected_bg.opacity(0.6)),
            _ if stale => (c.warning, c.background),
            _ => (color.opacity(0.7), c.background),
        };
        let undated = date.is_none();
        div()
            .id(("node", n))
            .absolute()
            .left(px(GUTTER_W + rect.x - self.scroll.x))
            .top(px(HEADER_H + rect.y - self.scroll.y))
            .w(px(rect.w))
            .h(px(rect.h))
            .flex()
            .overflow_hidden()
            .rounded(px(4.))
            .border_1()
            .when(selected, |d| d.border_2())
            .border_color(border)
            .bg(bg)
            .child(div().flex_none().w(px(4.)).h_full().bg(color))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .px_2()
                    .justify_center()
                    .child(
                        h_flex()
                            .gap_1()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_sm()
                                    .text_color(c.foreground)
                                    .whitespace_nowrap()
                                    .overflow_hidden()
                                    .text_ellipsis()
                                    .child(title),
                            )
                            .when(stale, |d| d.child(Icon::new(IconName::CircleAlert).xsmall().text_color(c.warning))),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(c.muted)
                            .when(undated, |d| d.italic())
                            .whitespace_nowrap()
                            .overflow_hidden()
                            .text_ellipsis()
                            .child(date.unwrap_or_else(|| "Undated".into())),
                    ),
            )
            .tooltip(move |window, cx| Tooltip::new(tooltip.clone()).build(window, cx))
            .on_click(cx.listener(move |this, event: &ClickEvent, _, cx| this.on_click(Selection::Node(n), event, cx)))
            .into_any_element()
    }

    /// The axis along the top: the year where it changes, and where the
    /// undated events start.
    fn render_axis(&self, graph: &Graph, scroll: Pt, visible: Rect, c: Colors) -> AnyElement {
        let label = |x: f32, text: SharedString, italic: bool| {
            div()
                .absolute()
                .left(px(x - scroll.x))
                .top_0()
                .h_full()
                .pl_1()
                .flex()
                .items_center()
                .border_l_1()
                .border_color(c.border)
                .text_xs()
                .text_color(c.muted)
                .whitespace_nowrap()
                .when(italic, |d| d.italic())
                .child(text)
        };
        let in_sight = |x: f32| x + 200. > visible.x && x < visible.x + visible.w;
        // The year scrolled past stays at the left edge until the next one
        // pushes it out.
        let years: Vec<(f32, SharedString)> =
            self.model.years.iter().map(|(column, year)| (graph.column_x(*column), year.clone())).collect();
        let current = years.iter().rposition(|(x, _)| *x < visible.x);
        let years = years.iter().enumerate().filter_map(|(i, (x, year))| {
            if Some(i) == current {
                let next = years.get(i + 1).map_or(f32::MAX, |(x, _)| *x);
                return Some(label(visible.x.min(next - PINNED_YEAR_W), year.clone(), false));
            }
            in_sight(*x).then(|| label(*x, year.clone(), false))
        });
        let undated = graph.undated_divider().or((graph.dated_columns == 0).then_some(graph.column_x(0)));
        div()
            .absolute()
            .top_0()
            .left(px(GUTTER_W))
            .right_0()
            .h(px(HEADER_H))
            .overflow_hidden()
            .bg(c.background)
            .border_b_1()
            .border_color(c.border)
            .children(years)
            .children(undated.filter(|x| in_sight(*x)).map(|x| label(x, "Undated".into(), true)))
            .into_any_element()
    }

    /// The lane titles on the left, which stay in place when the graph
    /// scrolls sideways.
    fn render_gutter(
        &self,
        graph: &Graph,
        scroll: Pt,
        lane_colors: &[Hsla],
        focused: bool,
        c: Colors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let lanes = graph.lanes.iter().enumerate().map(|(l, lane)| {
            let info = &self.model.lanes[l];
            let selected = self.selected == Some(Selection::Lane(l));
            let unthreaded = lane.thread.is_none();
            div()
                .id(("lane", l))
                .absolute()
                .left_0()
                .top(px(HEADER_H + lane.top - scroll.y))
                .w(px(GUTTER_W))
                .h(px(LANE_H))
                .p_1()
                .border_b_1()
                .border_color(c.border)
                .child(
                    h_flex()
                        .size_full()
                        .gap_2()
                        .px_2()
                        .rounded(px(4.))
                        .border_1()
                        .border_color(if selected && focused { c.ring } else { transparent_black() })
                        .when(selected, |d| d.bg(if focused { c.selected_bg } else { c.selected_bg.opacity(0.6) }))
                        .child(div().flex_none().w(px(4.)).h(px(LANE_H - 28.)).rounded(px(2.)).bg(lane_colors[l]))
                        .child(
                            v_flex()
                                .flex_1()
                                .min_w_0()
                                .gap_0p5()
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(if unthreaded { c.muted } else { c.foreground })
                                        .when(unthreaded, |d| d.italic())
                                        .whitespace_nowrap()
                                        .overflow_hidden()
                                        .text_ellipsis()
                                        .child(info.title.clone()),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(c.muted)
                                        .whitespace_nowrap()
                                        .overflow_hidden()
                                        .text_ellipsis()
                                        .child(info.detail.clone()),
                                ),
                        ),
                )
                .tooltip(crate::keys::tip(if unthreaded {
                    "Unthreaded: events in no thread".to_owned()
                } else {
                    format!("{}: double-click to open the thread", info.title)
                }))
                .on_click(
                    cx.listener(move |this, event: &ClickEvent, _, cx| this.on_click(Selection::Lane(l), event, cx)),
                )
        });
        div()
            .absolute()
            .top_0()
            .left_0()
            .bottom_0()
            .w(px(GUTTER_W))
            .overflow_hidden()
            .bg(c.gutter)
            .border_r_1()
            .border_color(c.border)
            .children(lanes)
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .w_full()
                    .h(px(HEADER_H))
                    .px_3()
                    .flex()
                    .items_center()
                    .bg(c.gutter)
                    .border_b_1()
                    .border_color(c.border)
                    .text_xs()
                    .text_color(c.muted)
                    .child("Threads · story order →"),
            )
            .into_any_element()
    }
}

/// Paint the lanes' bands, the divider before the undated events and the
/// edges, under the nodes.
fn paint_graph(
    graph: &Graph,
    bounds: Bounds<Pixels>,
    scroll: Pt,
    lane_colors: &[Hsla],
    selected: Option<usize>,
    c: Colors,
    window: &mut Window,
) {
    let area = Bounds::from_corners(
        point(bounds.origin.x + px(GUTTER_W), bounds.origin.y + px(HEADER_H)),
        bounds.bottom_right(),
    );
    let origin = point(area.origin.x - px(scroll.x), area.origin.y - px(scroll.y));
    let at = |p: Pt| point(origin.x + px(p.x), origin.y + px(p.y));
    let visible = Rect { x: scroll.x, y: scroll.y, w: f32::from(area.size.width), h: f32::from(area.size.height) };
    window.with_content_mask(Some(ContentMask { bounds: area }), |window| {
        for (l, lane) in graph.lanes.iter().enumerate() {
            let top = origin.y + px(lane.top);
            let band = Bounds::new(point(area.origin.x, top), size(area.size.width, px(LANE_H)));
            window.paint_quad(fill(band, lane_colors[l].opacity(0.05)));
            let line = Bounds::new(point(area.origin.x, top + px(LANE_H - 1.)), size(area.size.width, px(1.)));
            window.paint_quad(fill(line, c.border));
        }
        if let Some(x) = graph.undated_divider() {
            let mut path = PathBuilder::stroke(px(1.)).dash_array(&[px(4.), px(4.)]);
            path.move_to(point(origin.x + px(x), area.origin.y));
            path.line_to(point(origin.x + px(x), origin.y + px(graph.height)));
            if let Ok(path) = path.build() {
                window.paint_path(path, c.muted.opacity(0.6));
            }
        }
        // Thread edges first, then the shared-event lines, then the links on
        // top; the selected node's own edges last.
        let mut order: Vec<usize> = (0..graph.edges.len()).collect();
        let touches = |e: usize| selected.is_some_and(|n| graph.edges[e].from == n || graph.edges[e].to == n);
        order.sort_by_key(|&e| {
            (touches(e), graph.edges[e].kind != EdgeKind::Thread, graph.edges[e].kind == EdgeKind::LeadsTo)
        });
        for e in order {
            let edge = &graph.edges[e];
            if !Rect::around(&edge.route).intersects(&Rect {
                x: visible.x - 2.,
                y: visible.y - 2.,
                w: visible.w + 4.,
                h: visible.h + 4.,
            }) {
                continue;
            }
            let highlight = touches(e);
            let (color, width, dashed, arrow) = match edge.kind {
                EdgeKind::Thread => (lane_colors[graph.nodes[edge.from].lane], 2., false, edge.is_routed()),
                EdgeKind::Shared => (if highlight { c.ring } else { c.muted }, 1., false, false),
                EdgeKind::LeadsTo => (
                    if highlight { c.ring } else { c.foreground.opacity(0.6) },
                    if highlight { 1.5 } else { 1.2 },
                    true,
                    true,
                ),
            };
            paint_route(&edge.route, at, width, dashed, color, window);
            if arrow {
                paint_arrowhead(&edge.route, at, color, window);
            }
        }
    });
}

/// An orthogonal route with rounded corners.
fn paint_route(
    route: &[Pt],
    at: impl Fn(Pt) -> Point<Pixels>,
    width: f32,
    dashed: bool,
    color: Hsla,
    window: &mut Window,
) {
    const RADIUS: f32 = 6.;
    let (Some(&first), Some(&last)) = (route.first(), route.last()) else { return };
    let mut path = PathBuilder::stroke(px(width));
    if dashed {
        path = path.dash_array(&[px(5.), px(3.)]);
    }
    path.move_to(at(first));
    for w in route.windows(3) {
        let (prev, corner, next) = (w[0], w[1], w[2]);
        let r = RADIUS.min(distance(prev, corner) / 2.).min(distance(corner, next) / 2.);
        path.line_to(at(toward(corner, prev, r)));
        path.curve_to(at(toward(corner, next, r)), at(corner));
    }
    path.line_to(at(last));
    if let Ok(path) = path.build() {
        window.paint_path(path, color);
    }
}

/// An arrowhead at the end of a route, pointing along its last segment.
fn paint_arrowhead(route: &[Pt], at: impl Fn(Pt) -> Point<Pixels>, color: Hsla, window: &mut Window) {
    const LENGTH: f32 = 7.;
    const HALF_WIDTH: f32 = 3.5;
    let [.., prev, tip] = route else { return };
    let len = distance(*prev, *tip);
    if len == 0. {
        return;
    }
    let (dx, dy) = ((tip.x - prev.x) / len, (tip.y - prev.y) / len);
    let base = Pt { x: tip.x - dx * LENGTH, y: tip.y - dy * LENGTH };
    let mut path = PathBuilder::fill();
    path.add_polygon(
        &[
            at(*tip),
            at(Pt { x: base.x - dy * HALF_WIDTH, y: base.y + dx * HALF_WIDTH }),
            at(Pt { x: base.x + dy * HALF_WIDTH, y: base.y - dx * HALF_WIDTH }),
        ],
        true,
    );
    if let Ok(path) = path.build() {
        window.paint_path(path, color);
    }
}

fn distance(a: Pt, b: Pt) -> f32 {
    ((b.x - a.x).powi(2) + (b.y - a.y).powi(2)).sqrt()
}

/// The point `d` from `from` towards `to`.
fn toward(from: Pt, to: Pt, d: f32) -> Pt {
    let len = distance(from, to);
    if len == 0. {
        return from;
    }
    Pt { x: from.x + (to.x - from.x) / len * d, y: from.y + (to.y - from.y) / len * d }
}

#[cfg(test)]
mod tests;
