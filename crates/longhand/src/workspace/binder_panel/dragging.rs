//! Dragging binder rows moves documents and folders within the manuscript,
//! entries to another Codex type, and notes and folders to
//! another folder. `landing` (in [`super::landing`]) says where a row would
//! go; here is the rest: what shows meanwhile, folded rows that open under
//! the pointer, the list that scrolls near its edges, Escape.
//!
//! The pointer's row is worked out from its place in the list, whose rows are
//! all as tall, rather than by each row for itself: the list also scrolls
//! under a pointer that rests.

use std::time::Duration;

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::tree::TreeState;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::num::LossyFrom;

use super::super::Workspace;
use super::landing::{Landing, Over};
use crate::binder::BinderRef;
use crate::reorder_motion::InsertionMotion;
use crate::workspace::import::{Destination, folder_label};

/// How long the pointer rests on a folded row before it opens.
const OPENS_AFTER: Duration = Duration::from_millis(600);
/// The list scrolls with the pointer this near its top or bottom…
const EDGE: Pixels = px(24.);
/// …by this much at a time.
const SCROLL_STEP: Pixels = px(6.);
const SCROLL_EVERY: Duration = Duration::from_millis(16);

/// The row being dragged, and what is drawn at the pointer.
#[derive(Clone)]
pub(super) struct Dragged {
    pub(super) item: BinderRef,
    title: SharedString,
    /// Where on the row it was taken.
    grip: Point<Pixels>,
}

impl Render for Dragged {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        // GPUI draws this where the row would be; beside the pointer it hides
        // neither the row under it nor the mark.
        div().pl(self.grip.x + px(14.)).pt(self.grip.y + px(10.)).child(
            div()
                .px_2()
                .py_0p5()
                .max_w(px(220.))
                .truncate()
                .text_sm()
                .rounded(theme.radius)
                .border_1()
                .border_color(theme.border)
                .bg(theme.popover)
                .text_color(theme.popover_foreground)
                .child(self.title.clone()),
        )
    }
}

/// Where the mark is drawn: a line above or below a row, as deep in the tree
/// as what is dragged would be, or the row lit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Mark {
    Above { depth: usize },
    Below { depth: usize },
    Into,
    Combine,
}

/// A drag in the binder. There is at most one.
#[derive(Default)]
pub(in crate::workspace) struct Dragging {
    item: Option<BinderRef>,
    external: Option<(SharedString, Mark, String)>,
    /// Where the pointer was last, in the window.
    pointer: Point<Pixels>,
    /// Where the row would land, and the row with the mark.
    landing: Option<(Landing, SharedString, Mark)>,
    motion: InsertionMotion<SharedString>,
    /// The folded row under the pointer, about to open.
    opening: Option<(SharedString, Task<()>)>,
    scrolling: Option<Task<()>>,
    /// Takes Escape before anything else does.
    _escape: Option<Subscription>,
}

/// What the rows need to draw a drag, taken once for all of them.
pub(super) struct DragMarks {
    this: WeakEntity<Workspace>,
    dragged: Option<SharedString>,
    mark: Option<(SharedString, Mark)>,
    action: Option<String>,
    offsets: Vec<(SharedString, Pixels)>,
}

impl DragMarks {
    pub(super) fn action(&self, id: &SharedString) -> Option<SharedString> {
        self.mark.as_ref().filter(|(row, _)| row == id)?;
        self.action.clone().map(Into::into)
    }

    pub(super) fn offset(&self, id: &SharedString) -> Pixels {
        self.offsets.iter().find(|(item, _)| item == id).map_or(Pixels::ZERO, |(_, offset)| *offset)
    }

    /// Let `row` be dragged, if it can be, and draw the mark on it.
    pub(super) fn row(&self, row: Stateful<Div>, id: &SharedString, title: &SharedString, cx: &App) -> Stateful<Div> {
        let mark = self.mark.as_ref().filter(|(marked, _)| marked == id).map(|(_, mark)| *mark);
        let name = id.clone();
        let item = BinderRef::parse(id).filter(Workspace::can_drag);
        let line = cx.theme().drag_border;
        let offset = self.offset(id);
        row.relative()
            .debug_selector(move || format!("binder-row-{name}"))
            .when(self.dragged.as_ref() == Some(id), |this| this.opacity(0.5))
            .when(matches!(mark, Some(Mark::Into)), |this| {
                this.rounded(cx.theme().radius).bg(cx.theme().drop_target).debug_selector(|| "binder-drop-into".into())
            })
            .when(matches!(mark, Some(Mark::Combine)), |this| {
                let color = cx.theme().drag_border;
                this.rounded(cx.theme().radius)
                    .bg(cx.theme().drop_target)
                    .debug_selector(|| "binder-drop-combine".into())
                    .child(div().absolute().inset_0().rounded(cx.theme().radius).border_1().with_animation(
                        "combine-target",
                        Animation::new(Duration::from_millis(180)),
                        move |edge, t| edge.border_color(color.opacity(0.25 + 0.55 * t)),
                    ))
            })
            .map(|this| {
                // Between this row and the next, whichever of them draws it.
                let at = |depth: usize| {
                    let line =
                        div().debug_selector(|| "binder-drop-line".into()).absolute().right_0().h(px(2.)).bg(line);
                    line.left(super::indent(depth))
                };
                match mark {
                    Some(Mark::Above { depth }) => this.child(at(depth).top(px(-3.) - offset)),
                    Some(Mark::Below { depth }) => this.child(at(depth).bottom(px(-3.) + offset)),
                    Some(Mark::Into | Mark::Combine) | None => this,
                }
            })
            .when_some(item, |row, item| {
                let this = self.this.clone();
                let dragged = Dragged { item, title: title.clone(), grip: Point::default() };
                row.on_drag(dragged, move |dragged, grip, _, cx| {
                    let item = dragged.item.clone();
                    this.update(cx, |this, cx| this.start_drag(item, cx)).ok(); // gone with its window
                    cx.new(|_| Dragged { grip, ..dragged.clone() })
                })
            })
    }
}

impl Workspace {
    pub(super) fn sample_drag_motion(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let tree = self.binder.read(cx);
        let neighbors = self.dragging.landing.as_ref().and_then(|(_, id, mark)| {
            let index = tree.index_of(id)?;
            let split = match mark {
                Mark::Above { .. } => index,
                Mark::Below { .. } => index + 1,
                Mark::Into | Mark::Combine => return None,
            };
            let item_at = |ix| {
                let id = &tree.entry(ix)?.item().id;
                matches!(BinderRef::parse(id), Some(BinderRef::Section(_) | BinderRef::Document(_)))
                    .then(|| id.clone())
            };
            Some([split.checked_sub(1).and_then(item_at), item_at(split)])
        });
        self.dragging.motion.sample(neighbors.as_ref(), px(3.), window, cx);
    }

    pub(super) fn drag_marks(&self, cx: &mut Context<Self>) -> DragMarks {
        let dragging = cx.has_active_drag();
        let mark = self.dragging.landing.as_ref().map(|(_, row, mark)| (row.clone(), *mark));
        let external = self.dragging.external.as_ref().filter(|_| dragging && self.dragging.item.is_none());
        DragMarks {
            action: external.map(|(_, _, action)| action.clone()),
            this: cx.entity().downgrade(),
            dragged: self.dragging.item.as_ref().filter(|_| dragging).map(BinderRef::id),
            mark: external.map(|(row, mark, _)| (row.clone(), *mark)).or(mark.filter(|_| dragging)),
            offsets: self.dragging.motion.offsets().map(|(item, offset)| (item.clone(), offset)).collect(),
        }
    }

    fn start_drag(&mut self, item: BinderRef, cx: &mut Context<Self>) {
        self.binder_reveal.arrival.clear();
        let this = cx.entity().downgrade();
        let escape = cx.intercept_keystrokes(move |event, window, cx| {
            let plain = event.keystroke.key == "escape" && !event.keystroke.modifiers.modified();
            if plain && cx.stop_active_drag(window) {
                cx.stop_propagation();
                this.update(cx, |this, cx| this.end_drag(cx)).ok(); // gone with its window
            }
        });
        self.dragging = Dragging { item: Some(item), _escape: Some(escape), ..Default::default() };
        cx.notify();
    }

    fn end_drag(&mut self, cx: &mut Context<Self>) {
        self.dragging = Dragging::default();
        cx.notify();
    }

    /// Put the list's rows in an element that follows drags over them.
    pub(super) fn drag_area(&self, rows: impl IntoElement, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("binder-rows")
            .debug_selector(|| "binder-rows".into())
            .overflow_hidden()
            .flex_1()
            .min_h_0()
            .on_drag_move(cx.listener(|this, event: &DragMoveEvent<Dragged>, _, cx| {
                this.dragging.pointer = event.event.position;
                if event.bounds.contains(&event.event.position) {
                    this.follow_drag(cx);
                } else {
                    this.leave_drag(cx);
                }
            }))
            .on_drag_move(cx.listener(|ws, event: &DragMoveEvent<ExternalPaths>, _, cx| {
                let pointer = event.event.position;
                let next = if event.bounds.contains(&pointer) {
                    ws.external_target(pointer, event.drag(cx).paths().len(), cx).map(|(_, mark)| mark)
                } else {
                    None
                };
                if ws.dragging.external != next {
                    ws.dragging.external = next;
                    cx.notify();
                }
            }))
            .on_drop(cx.listener(|ws, paths: &ExternalPaths, window, cx| {
                cx.stop_propagation();
                ws.end_drag(cx);
                let paths = paths.paths().to_vec();
                match ws.external_target(window.mouse_position(), paths.len(), cx).map(|(dest, _)| dest) {
                    Some(Destination::Files(folder)) => ws.offer_drop(folder, paths, window, cx),
                    Some(Destination::Manuscript(pos)) => ws.read_import(paths, pos, window, cx),
                    None => ws.report("Drop on a manuscript item, Notes or Research.".into(), cx),
                }
            }))
            // Wherever in the list: at the mark, which is what shows.
            .on_drop(cx.listener(|this, dragged: &Dragged, window, cx| {
                let landing = this.dragging.landing.take();
                this.end_drag(cx);
                if let Some((landing, ..)) = landing {
                    this.land(&dragged.item, landing, window, cx);
                }
            }))
            .child(rows)
    }

    fn external_target(
        &self,
        pointer: Point<Pixels>,
        count: usize,
        cx: &App,
    ) -> Option<(Destination, (SharedString, Mark, String))> {
        let tree = self.binder.read(cx);
        let Over { row, down, .. } = over(tree, pointer)?;
        let edge = if self.binder_filter.read(cx).value().trim().is_empty() && !(0.25..0.75).contains(&down) {
            Some(down >= 0.75)
        } else {
            None
        };
        let dest = self.row_destination(&row, edge)?;
        let label = &tree.entry(tree.index_of(&row)?)?.item().label;
        let noun = if count == 1 { "document".to_owned() } else { format!("{count} documents") };
        let mark = match &dest {
            Destination::Files(folder) => (row, Mark::Into, format!("Add to {}", folder_label(folder))),
            Destination::Manuscript(pos) => {
                if let Some((_, after)) = &pos.beside {
                    let depth = self.depth_of(&row, cx);
                    if *after {
                        (self.last_row_in(row, cx), Mark::Below { depth }, format!("Insert {noun} after {label}"))
                    } else {
                        (row, Mark::Above { depth }, format!("Insert {noun} before {label}"))
                    }
                } else {
                    (row, Mark::Into, format!("Add {noun} to {label}"))
                }
            }
        };
        Some((dest, mark))
    }

    /// The pointer went out of the list: nothing would happen there.
    fn leave_drag(&mut self, cx: &mut Context<Self>) {
        self.dragging.opening = None;
        self.dragging.scrolling = None;
        if self.dragging.landing.take().is_some() {
            cx.notify();
        }
    }

    /// The pointer moved in the list, or the list under the pointer.
    fn follow_drag(&mut self, cx: &mut Context<Self>) {
        let Some(item) = self.dragging.item.clone() else { return };
        let over = over(self.binder.read(cx), self.dragging.pointer);
        let landing = over.as_ref().and_then(|over| self.landing(&item, over, cx));
        if self.dragging.landing != landing {
            self.dragging.landing = landing;
            cx.notify();
        }
        self.open_under_drag(over, cx);
        self.scroll_under_drag(cx);
    }

    /// Open a folded row once the pointer has rested on it.
    fn open_under_drag(&mut self, over: Option<Over>, cx: &mut Context<Self>) {
        let Some(row) = over.filter(|over| over.folded).map(|over| over.row) else {
            self.dragging.opening = None;
            return;
        };
        if self.dragging.opening.as_ref().is_some_and(|(opening, _)| *opening == row) {
            return;
        }
        let opens = row.clone();
        let task = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(OPENS_AFTER).await;
            this.update(cx, |this, cx| {
                if cx.has_active_drag() {
                    this.binder.update(cx, |tree, cx| tree.expand(&opens, cx));
                    this.follow_drag(cx);
                }
            })
            .ok(); // gone with its window
        });
        self.dragging.opening = Some((row, task));
    }

    /// Scroll the list while the pointer is near its top or bottom.
    fn scroll_under_drag(&mut self, cx: &mut Context<Self>) {
        if scroll_by(self.binder.read(cx), self.dragging.pointer).is_none() {
            self.dragging.scrolling = None;
            return;
        }
        if self.dragging.scrolling.is_some() {
            return;
        }
        self.dragging.scrolling = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(SCROLL_EVERY).await;
                let goes_on = this.update(cx, |this, cx| {
                    let step = scroll_by(this.binder.read(cx), this.dragging.pointer).filter(|_| cx.has_active_drag());
                    let Some(step) = step else { return false };
                    let list = this.binder.read(cx).scroll_handle().0.borrow().base_handle.clone();
                    let offset = list.offset();
                    list.set_offset(point(offset.x, (offset.y + step).clamp(-list.max_offset().y, px(0.))));
                    this.follow_drag(cx);
                    cx.notify();
                    list.offset().y != offset.y
                });
                if !goes_on.unwrap_or(false) {
                    break;
                }
            }
            // At the end, or elsewhere now: the next move starts it again.
            this.update(cx, |this, _| this.dragging.scrolling = None).ok(); // gone with its window
        }));
    }
}

/// The row at `pointer`, and how far down it that is.
fn over(tree: &TreeState, pointer: Point<Pixels>) -> Option<Over> {
    let count = (0..).take_while(|ix| tree.entry(*ix).is_some()).count();
    let (list, height) = {
        let state = tree.scroll_handle().0.borrow();
        (state.base_handle.clone(), state.last_item_size?.contents.height)
    };
    let row_height = height / f32::lossy_from(count.max(1));
    let rows = (pointer.y - list.bounds().top() - list.offset().y) / row_height;
    if !rows.is_finite() || rows < 0. {
        return None;
    }
    let ix = usize::lossy_from(rows.floor());
    let entry = tree.entry(ix)?;
    Some(Over { row: entry.item().id.clone(), down: rows.fract(), folded: entry.is_folder() && !entry.is_expanded() })
}

/// How far to scroll the list with the pointer there, if it is near an edge.
fn scroll_by(tree: &TreeState, pointer: Point<Pixels>) -> Option<Pixels> {
    let bounds = tree.scroll_handle().0.borrow().base_handle.bounds();
    if pointer.y < bounds.top() + EDGE {
        Some(SCROLL_STEP)
    } else if pointer.y > bounds.bottom() - EDGE {
        Some(-SCROLL_STEP)
    } else {
        None
    }
}
