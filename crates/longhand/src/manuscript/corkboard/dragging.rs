//! Dragging cards on the corkboard: single or multi-selected scenes,
//! collapsed container sections, and drops into chapters, between cards, or
//! onto Kanban group lanes (Status / POV / Thread).

use std::time::Duration;

use gpui_kit::component::{ActiveTheme as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::scene::SceneStatus;

use super::Corkboard;
use super::options::GroupBy;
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
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let count = self.count();
        v_flex()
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
                    .child(div().flex_1().min_w_0().truncate().text_sm().font_semibold().child(self.title.clone()))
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
                card.child(div().text_xs().text_color(theme.muted_foreground).child(self.meta.clone()))
            })
    }
}

/// Target lane when dropping scenes in a grouped / Kanban board.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum LaneTarget {
    Status(SceneStatus),
    Pov(Option<Slug>),
    Thread(Option<Slug>),
}

/// Visual marker showing where the dragged item would land.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Mark {
    Before(Slug),
    After(Slug),
    BeforeSection(Slug),
    AfterSection(Slug),
    Into(Slug),
    Lane(LaneTarget),
}

/// Resolved drop action.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum DropAction {
    PlaceScenes { section: Slug, at: usize },
    MoveSectionBeside { beside: Slug, after: bool },
    MoveSectionInto { parent: Slug },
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
    pointer: Point<Pixels>,
    scrolling: Option<Task<()>>,
    /// Takes Escape before anything else does.
    _escape: Option<Subscription>,
}

impl Corkboard {
    pub(super) fn is_dragged_scene(&self, id: &Slug) -> bool {
        matches!(&self.dragging.active, Some(DragKind::Scenes(ids)) if ids.contains(id))
    }

    pub(super) fn is_dragged_section(&self, id: &Slug) -> bool {
        matches!(&self.dragging.active, Some(DragKind::Section(sec)) if sec == id)
    }

    pub(super) fn start_drag_kind(&mut self, kind: DragKind, cx: &mut Context<Self>) {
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
                    self.select(Some(crate::manuscript::ItemRef::Scene(first.clone())), cx);
                }
            }
            DragKind::Section(sec) => {
                self.select(Some(crate::manuscript::ItemRef::Section(sec.clone())), cx);
            }
        }
        self.dragging = Dragging { active: Some(kind), _escape: Some(escape), ..Default::default() };
        cx.notify();
    }

    pub(super) fn end_drag(&mut self, cx: &mut Context<Self>) {
        self.dragging = Dragging::default();
        cx.notify();
    }

    /// Pointer over a scene card (left half = before, right half = after).
    pub(super) fn drag_over_card(&mut self, drag: &DragKind, over: &Slug, before: bool, cx: &mut Context<Self>) {
        let DragKind::Scenes(moving) = drag else { return };
        if self.group_by != GroupBy::Structure || moving.contains(over) {
            return;
        }
        let place = self.manuscript.scene(over).and_then(|scene| scene.section.clone()).and_then(|section| {
            let ix = self.scenes_of(&section).filter(|id| !moving.contains(id)).position(|id| id == over)?;
            let mark = if before { Mark::Before(over.clone()) } else { Mark::After(over.clone()) };
            let at = if before { ix } else { ix + 1 };
            Some(Drop { action: DropAction::PlaceScenes { section, at }, mark })
        });
        self.set_drop(drag, place, cx);
    }

    /// Pointer over a chapter heading, empty drop zone, or collapsed chapter card.
    pub(super) fn drag_over_chapter(&mut self, drag: &DragKind, section: &Slug, cx: &mut Context<Self>) {
        match drag {
            DragKind::Scenes(moving) => {
                if self.group_by != GroupBy::Structure {
                    return;
                }
                let at = self.scenes_of(section).filter(|id| !moving.contains(id)).count();
                let drop = Drop {
                    action: DropAction::PlaceScenes { section: section.clone(), at },
                    mark: Mark::Into(section.clone()),
                };
                self.set_drop(drag, Some(drop), cx);
            }
            DragKind::Section(moving) => {
                if moving == section {
                    return;
                }
                let drop = Drop {
                    action: DropAction::MoveSectionInto { parent: section.clone() },
                    mark: Mark::Into(section.clone()),
                };
                self.set_drop(drag, Some(drop), cx);
            }
        }
    }

    /// Pointer over a collapsed section card while dragging another section card.
    pub(super) fn drag_over_section_card(
        &mut self,
        drag: &DragKind,
        over: &Slug,
        before: bool,
        cx: &mut Context<Self>,
    ) {
        match drag {
            DragKind::Section(moving) => {
                if moving == over {
                    return;
                }
                let mark = if before { Mark::BeforeSection(over.clone()) } else { Mark::AfterSection(over.clone()) };
                let drop = Drop {
                    action: DropAction::MoveSectionBeside { beside: over.clone(), after: !before },
                    mark,
                };
                self.set_drop(drag, Some(drop), cx);
            }
            DragKind::Scenes(_) => {
                if self.manuscript.section(over).is_some_and(|s| s.holds_scenes) {
                    self.drag_over_chapter(drag, over, cx);
                }
            }
        }
    }

    /// Pointer over a Status / POV / Thread group lane in Kanban or grouped view.
    pub(super) fn drag_over_lane(&mut self, drag: &DragKind, target: LaneTarget, cx: &mut Context<Self>) {
        let DragKind::Scenes(_) = drag else { return };
        let drop = Drop { action: DropAction::AssignLane(target.clone()), mark: Mark::Lane(target) };
        self.set_drop(drag, Some(drop), cx);
    }

    pub(super) fn scenes_of<'a>(&'a self, section: &'a Slug) -> impl Iterator<Item = &'a Slug> {
        let scenes = self.manuscript.scenes.iter();
        scenes.filter(move |scene| scene.section.as_ref() == Some(section)).map(|scene| scene.id())
    }

    /// Suppress drop indicators when nothing would change.
    fn set_drop(&mut self, drag: &DragKind, drop: Option<Drop>, cx: &mut Context<Self>) {
        let drop = drop.filter(|drop| match (&drop.action, drag) {
            (DropAction::PlaceScenes { section, at }, DragKind::Scenes(moving)) => {
                if let [single] = moving.as_slice() {
                    let stays = self.scenes_of(section).position(|id| id == single);
                    stays != Some(*at)
                } else {
                    true
                }
            }
            (DropAction::AssignLane(target), DragKind::Scenes(moving)) => moving.iter().any(|id| {
                self.manuscript.scene(id).is_some_and(|scene| match target {
                    LaneTarget::Status(s) => scene.meta.status != *s,
                    LaneTarget::Pov(p) => &scene.meta.pov != p,
                    LaneTarget::Thread(Some(t)) => !scene.meta.threads.contains(t),
                    LaneTarget::Thread(None) => !scene.meta.threads.is_empty(),
                })
            }),
            (DropAction::MoveSectionBeside { .. } | DropAction::MoveSectionInto { .. }, DragKind::Section(_))
            | (DropAction::PlaceScenes { .. } | DropAction::AssignLane(_), DragKind::Section(_))
            | (DropAction::MoveSectionBeside { .. } | DropAction::MoveSectionInto { .. }, DragKind::Scenes(_)) => true,
        });
        if self.dragging.drop != drop {
            self.dragging.drop = drop;
            cx.notify();
        }
    }

    pub(super) fn drop_card(&mut self, card: &DraggedCard, cx: &mut Context<Self>) {
        let drop = self.dragging.drop.take();
        self.end_drag(cx);
        let Some(Drop { action, .. }) = drop else { return };
        match (action, &card.kind) {
            (DropAction::PlaceScenes { section, at }, DragKind::Scenes(scenes)) => {
                if let [single] = scenes.as_slice() {
                    cx.emit(StoryEvent::PlaceScene { scene: single.clone(), section, at });
                } else {
                    cx.emit(StoryEvent::PlaceScenes { scenes: scenes.clone(), section, at });
                }
            }
            (DropAction::MoveSectionBeside { beside, after }, DragKind::Section(section)) => {
                cx.emit(StoryEvent::MoveSectionBeside { section: section.clone(), beside, after });
            }
            (DropAction::MoveSectionInto { parent }, DragKind::Section(section)) => {
                cx.emit(StoryEvent::MoveSectionInto { section: section.clone(), parent });
            }
            (DropAction::AssignLane(target), DragKind::Scenes(scenes)) => match target {
                LaneTarget::Status(status) => self.apply_status(scenes, status, cx),
                LaneTarget::Pov(pov) => self.apply_pov(scenes, pov, cx),
                LaneTarget::Thread(Some(thread)) => self.toggle_thread(scenes, &thread, cx),
                LaneTarget::Thread(None) => {
                    for id in scenes {
                        if let Some(row) = self.manuscript.scene(id)
                            && !row.meta.threads.is_empty()
                        {
                            let mut next = row.meta.clone();
                            next.threads.clear();
                            cx.emit(StoryEvent::SceneMeta(Box::new(next)));
                        }
                    }
                }
            },
            (DropAction::PlaceScenes { .. } | DropAction::AssignLane(_), DragKind::Section(_))
            | (DropAction::MoveSectionBeside { .. } | DropAction::MoveSectionInto { .. }, DragKind::Scenes(_)) => {}
        }
    }

    /// Pointer moved during a drag, anywhere in the board.
    pub(super) fn follow_drag(&mut self, event: &DragMoveEvent<DraggedCard>, cx: &mut Context<Self>) {
        self.dragging.pointer = event.event.position;
        if !event.bounds.contains(&event.event.position) {
            self.dragging.scrolling = None;
            if self.dragging.drop.take().is_some() {
                cx.notify();
            }
            return;
        }
        if self.scroll_by().is_none() || self.dragging.scrolling.is_some() {
            return;
        }
        self.dragging.scrolling = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(SCROLL_EVERY).await;
                let goes_on = this.update(cx, |this, cx| {
                    let Some(step) = this.scroll_by().filter(|_| cx.has_active_drag()) else { return false };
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
