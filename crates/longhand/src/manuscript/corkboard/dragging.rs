//! Corkboard drops between siblings and onto field lanes.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::component::{ActiveTheme as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::scene::DocumentStatus;

use super::options::GroupBy;
use super::reorder::CardMove;
use super::{CardItem, Corkboard, ItemRef, LayoutMode, Row};
use crate::reorder_motion::InsertionMotion;
use crate::story::StoryEvent;

/// The board scrolls with the pointer this near its top or bottom…
const EDGE: Pixels = px(32.);
/// …by this much at a time.
const SCROLL_STEP: Pixels = px(8.);
const SCROLL_EVERY: Duration = Duration::from_millis(16);

/// What is being dragged on the corkboard.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum DragKind {
    Scenes(Vec<Slug>),
    Section(Slug),
}

/// The payload drawn as a card-shaped ghost under the pointer.
#[derive(Clone)]
pub(super) struct DraggedCard {
    pub(super) kind: DragKind,
    pub(super) title: SharedString,
    pub(super) preview: SharedString,
    pub(super) meta: SharedString,
    pub(super) stripe: Option<Hsla>,
}

impl DraggedCard {
    pub(super) fn count(&self) -> usize {
        match &self.kind {
            DragKind::Scenes(ids) => ids.len(),
            DragKind::Section(_) => 1,
        }
    }
}

impl Render for DraggedCard {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let count = self.count();
        let preview = v_flex()
            .w(px(210.))
            .p_2p5()
            .gap_1()
            .rounded(theme.radius)
            .border_1()
            .border_color(theme.primary)
            .when_some(self.stripe, |card, color| card.border_l_4().border_color(color))
            .bg(theme.popover)
            .text_color(theme.popover_foreground)
            .shadow_lg()
            .opacity(0.95)
            .child(
                h_flex()
                    .w_full()
                    .items_center()
                    .gap_1p5()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_sm()
                            .font_semibold()
                            .child(self.title.clone()),
                    )
                    .when(count > 1, |row| {
                        row.child(
                            div()
                                .flex_none()
                                .px_1p5()
                                .py_0p5()
                                .rounded_full()
                                .bg(theme.primary)
                                .text_color(theme.primary_foreground)
                                .text_xs()
                                .font_semibold()
                                .child(format!("{count}")),
                        )
                    }),
            )
            .when(!self.preview.is_empty(), |card| {
                card.child(
                    div()
                        .w_full()
                        .truncate()
                        .text_xs()
                        .text_color(theme.muted_foreground)
                        .child(self.preview.clone()),
                )
            })
            .when(!self.meta.is_empty(), |card| {
                card.child(
                    div()
                        .text_xs()
                        .text_color(theme.muted_foreground)
                        .child(self.meta.clone()),
                )
            });
        crate::manuscript::feedback::preview(preview, window)
    }
}

/// Target lane when dropping documents in a grouped / Kanban board.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum LaneTarget {
    Status(DocumentStatus),
    Pov(Option<Slug>),
    Thread(Option<Slug>),
}

/// Visual marker showing where the dragged item would land.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Mark {
    Before(ItemRef),
    After(ItemRef),
    Lane(LaneTarget),
}

/// Resolved drop action.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum DropAction {
    Reorder(CardMove),
    AssignLane(LaneTarget),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Drop {
    pub(super) action: DropAction,
    pub(super) mark: Mark,
}

#[derive(Default)]
pub(super) struct Dragging {
    pub(super) active: Option<DragKind>,
    pub(super) drop: Option<Drop>,
    pub(super) motion: InsertionMotion<ItemRef>,
    pub(super) neighbors: Option<(Mark, [Option<ItemRef>; 2])>,
    scope: Option<Slug>,
    parent: Option<Slug>,
    pub(super) pointer: Point<Pixels>,
    pub(super) scrolling: Option<Task<()>>,
    /// Card under the stationary pointer after the list scrolls.
    pub(super) hit: Rc<Cell<Option<(ItemRef, bool)>>>,
    /// Takes Escape before anything else does.
    _escape: Option<Subscription>,
}

impl Corkboard {
    pub(super) fn sample_insertion(&mut self, window: &mut Window, cx: &mut App) {
        if !cx.has_active_drag() && (self.dragging.active.is_some() || self.dragging.drop.is_some()) {
            self.dragging = Dragging::default();
        }
        let mark = self.dragging.drop.as_ref().map(|drop| &drop.mark);
        if mark != self.dragging.neighbors.as_ref().map(|(mark, _)| mark) {
            self.dragging.neighbors = mark.and_then(|mark| {
                self.insertion_neighbors(mark).map(|neighbors| (mark.clone(), neighbors))
            });
        }
        self.dragging.motion.sample(self.dragging.neighbors.as_ref().map(|(_, neighbors)| neighbors), px(4.), window, cx);
    }

    fn insertion_neighbors(&self, mark: &Mark) -> Option<[Option<ItemRef>; 2]> {
        let (item, after) = match mark {
            Mark::Before(item) => (item, false),
            Mark::After(item) => (item, true),
            Mark::Lane(_) => return None,
        };
        let target = match item {
            ItemRef::Document(id) => CardItem::Document(self.manuscript.position(id)?),
            ItemRef::Section(id) => CardItem::Section(self.manuscript.section_position(id)?),
        };
        if self.layout == LayoutMode::Grid {
            for row in &self.rows {
                let Row::Cards(cards) = row else { continue };
                if let Some(index) = cards.iter().position(|card| *card == target) {
                    let split = index + usize::from(after);
                    let item_at = |ix| cards.get(ix).and_then(|card| self.card_ref(card));
                    return Some([split.checked_sub(1).and_then(item_at), item_at(split)]);
                }
            }
        } else {
            let heads: Vec<_> = self.rows.iter().filter_map(|row| match row {
                Row::Cards(cards) => cards.first(),
                Row::LaneHeading { .. } | Row::Gap(_) => None,
            }).collect();
            if let Some(index) = heads.iter().position(|card| **card == target) {
                let split = index + usize::from(after);
                let item_at = |ix: usize| heads.get(ix).and_then(|card| self.card_ref(card));
                return Some([split.checked_sub(1).and_then(item_at), item_at(split)]);
            }
        }
        // Stacked cards have no horizontal neighbor beside their marked edge.
        Some(if after { [Some(item.clone()), None] } else { [None, Some(item.clone())] })
    }

    pub(super) fn card_drop_target(&self, card: Div, target: ItemRef, cx: &mut Context<Self>) -> AnyElement {
        let mark = self.dragging.drop.as_ref().map(|drop| &drop.mark);
        // Standalone columns clip at the card edge.
        let inset = if self.layout == LayoutMode::Columns { px(0.) } else { px(-super::GAP / 2. - 1.5) };
        let drop_bar = || {
            div()
                .absolute()
                .top_0()
                .bottom_0()
                .w(px(3.))
                .rounded_full()
                .bg(cx.theme().drag_border)
                .debug_selector(|| "board-drop-line".into())
        };
        let clip = Rc::new(Cell::new(Bounds::<Pixels>::default()));
        let capture = clip.clone();
        card.when(mark == Some(&Mark::Before(target.clone())), |card| card.child(drop_bar().left(inset)))
            .when(mark == Some(&Mark::After(target.clone())), |card| card.child(drop_bar().right(inset)))
            .on_children_prepainted(move |_, window, _| capture.set(window.content_mask().bounds))
            .on_drag_move(cx.listener(move |this, event: &DragMoveEvent<DraggedCard>, _, cx| {
                let pointer = event.event.position;
                if event.bounds.contains(&pointer) && clip.get().contains(&pointer) {
                    let drag = event.drag(cx).kind.clone();
                    this.drag_over_card(&drag, target.clone(), pointer.x < event.bounds.center().x, cx);
                }
            }))
            .into_any_element()
    }

    pub(super) fn is_dragged_document(&self, id: &Slug) -> bool {
        matches!(&self.dragging.active, Some(DragKind::Scenes(ids)) if ids.contains(id))
    }

    pub(super) fn is_dragged_section(&self, id: &Slug) -> bool {
        matches!(&self.dragging.active, Some(DragKind::Section(sec)) if sec == id)
    }

    pub(super) fn start_drag_kind(&mut self, kind: DragKind, cx: &mut Context<Self>) {
        self.arrival.clear();
        let this = cx.entity().downgrade();
        let escape = cx.intercept_keystrokes(move |event, window, cx| {
            let plain = event.keystroke.key == "escape" && !event.keystroke.modifiers.modified();
            if plain && cx.stop_active_drag(window) {
                cx.stop_propagation();
                this.update(cx, |this, cx| this.end_drag(cx)).ok(); // gone with its window
            }
        });
        match &kind {
            DragKind::Scenes(ids) => {
                if ids.len() == 1
                    && let Some(first) = ids.first()
                {
                    self.select(Some(ItemRef::Document(first.clone())), cx);
                }
            }
            DragKind::Section(sec) => {
                self.select(Some(ItemRef::Section(sec.clone())), cx);
            }
        }
        self.dragging = Dragging {
            scope: self.scope(),
            parent: self.selected.as_ref().and_then(|item| self.manuscript.placement(item)?.1.cloned()),
            active: Some(kind),
            _escape: Some(escape),
            ..Default::default()
        };
        cx.notify();
    }

    pub(super) fn end_drag(&mut self, cx: &mut Context<Self>) {
        self.dragging = Dragging::default();
        cx.notify();
    }

    pub(super) fn drag_over_card(&mut self, drag: &DragKind, target: ItemRef, before: bool, cx: &mut Context<Self>) {
        if self.group_by != GroupBy::Structure {
            return;
        }
        let sources = match drag {
            DragKind::Scenes(ids) => ids.iter().cloned().map(ItemRef::Document).collect(),
            DragKind::Section(id) => vec![ItemRef::Section(id.clone())],
        };
        let movement = CardMove {
            scope: self.dragging.scope.clone(),
            parent: self.dragging.parent.clone(),
            sources,
            target,
            after: !before,
        };
        if self.can_reorder(&movement) {
            let mark = if before {
                Mark::Before(movement.target.clone())
            } else {
                Mark::After(movement.target.clone())
            };
            self.dragging.drop = Some(Drop {
                action: DropAction::Reorder(movement),
                mark,
            });
            cx.notify();
        }
    }

    pub(super) fn drag_over_lane(&mut self, drag: &DragKind, target: LaneTarget, cx: &mut Context<Self>) {
        let DragKind::Scenes(moving) = drag else { return };
        let changes = moving.iter().any(|id| {
            self.manuscript.document(id).is_some_and(|scene| match &target {
                LaneTarget::Status(s) => scene.meta.status != *s,
                LaneTarget::Pov(p) => &scene.meta.pov != p,
                LaneTarget::Thread(Some(t)) => !scene.meta.threads.contains(t),
                LaneTarget::Thread(None) => !scene.meta.threads.is_empty(),
            })
        });
        if changes {
            self.dragging.drop = Some(Drop {
                action: DropAction::AssignLane(target.clone()),
                mark: Mark::Lane(target),
            });
            cx.notify();
        }
    }

    pub(super) fn documents_of<'a>(&'a self, section: &'a Slug) -> impl Iterator<Item = &'a Slug> {
        let scenes = self.manuscript.scenes.iter();
        scenes
            .filter(move |scene| scene.section.as_ref() == Some(section))
            .map(|scene| scene.id())
    }

    pub(super) fn drop_card(&mut self, card: &DraggedCard, cx: &mut Context<Self>) {
        if self.dragging.scrolling.is_some() {
            self.update_scrolled_target(cx);
        }
        let drop = self.dragging.drop.take();
        self.end_drag(cx);
        let Some(Drop { action, .. }) = drop else { return };
        match (action, &card.kind) {
            (DropAction::Reorder(movement), _) => cx.emit(StoryEvent::ReorderCards(movement)),
            (DropAction::AssignLane(target), DragKind::Scenes(scenes)) => match target {
                LaneTarget::Status(status) => self.apply_status(scenes, status, cx),
                LaneTarget::Pov(pov) => self.apply_pov(scenes, pov, cx),
                LaneTarget::Thread(Some(thread)) => self.toggle_thread(scenes, &thread, cx),
                LaneTarget::Thread(None) => {
                    for id in scenes {
                        if let Some(row) = self.manuscript.document(id)
                            && !row.meta.threads.is_empty()
                        {
                            let mut next = row.meta.clone();
                            next.threads.clear();
                            cx.emit(StoryEvent::DocumentMeta(Box::new(next)));
                        }
                    }
                }
            },
            (DropAction::AssignLane(_), DragKind::Section(_)) => {}
        }
    }

    /// Pointer moved during a drag, anywhere in the board.
    pub(super) fn follow_drag(&mut self, event: &DragMoveEvent<DraggedCard>, cx: &mut Context<Self>) {
        self.dragging.pointer = event.event.position;
        self.dragging.hit.take();
        // The board receives the move before its children. Only a hit card or lane sets a new mark.
        if self.dragging.drop.take().is_some() {
            cx.notify();
        }
        if !event.bounds.contains(&event.event.position) {
            self.dragging.scrolling = None;
            return;
        }
        if self.layout != LayoutMode::Grid || self.scroll_by().is_none() {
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
                    let Some(step) = this.scroll_by().filter(|_| cx.has_active_drag()) else {
                        return false;
                    };
                    this.update_scrolled_target(cx);
                    this.list.scroll_by(step);
                    cx.notify();
                    true
                });
                if !goes_on.unwrap_or(false) {
                    break;
                }
            }
            this.update(cx, |this, _| this.dragging.scrolling = None).ok(); // gone with its window
        }));
    }

    fn update_scrolled_target(&mut self, cx: &mut Context<Self>) {
        if self.group_by != GroupBy::Structure || self.layout != LayoutMode::Grid {
            return;
        }
        self.dragging.drop = None;
        if let Some((target, before)) = self.dragging.hit.take()
            && let Some(drag) = self.dragging.active.clone()
        {
            self.drag_over_card(&drag, target, before, cx);
        }
    }

    fn scroll_by(&self) -> Option<Pixels> {
        let bounds = self.list.viewport_bounds();
        if self.dragging.pointer.y < bounds.top() + EDGE {
            Some(-SCROLL_STEP)
        } else if self.dragging.pointer.y > bounds.bottom() - EDGE {
            Some(SCROLL_STEP)
        } else {
            None
        }
    }
}
