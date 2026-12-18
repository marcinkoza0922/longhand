//! Dragging a card to another place in the manuscript. The card or heading
//! under the pointer works out where it would go; the workspace puts it there
//! with the same code as the binder's drag and drop
//! (`workspace/binder_panel/landing.rs`).

use std::time::Duration;

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::*;
use longhand_core::Slug;

use super::Corkboard;
use crate::story::StoryEvent;

/// The board scrolls with the pointer this near its top or bottom…
const EDGE: Pixels = px(32.);
/// …by this much at a time.
const SCROLL_STEP: Pixels = px(8.);
const SCROLL_EVERY: Duration = Duration::from_millis(16);

/// The card being dragged, and what is drawn at the pointer.
#[derive(Clone)]
pub(super) struct DraggedCard {
    pub(super) scene: Slug,
    pub(super) title: SharedString,
}

impl Render for DraggedCard {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        div()
            .px_3()
            .py_1()
            .max_w(px(220.))
            .truncate()
            .text_sm()
            .rounded(theme.radius)
            .border_1()
            .border_color(theme.border)
            .bg(theme.popover)
            .text_color(theme.popover_foreground)
            .child(self.title.clone())
    }
}

/// Where the mark shows that the card would go.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Mark {
    /// Beside this card.
    Before(Slug),
    After(Slug),
    /// At the end of this chapter, whose heading or empty place is lit.
    Into(Slug),
}

/// Where a card would go: the place in the section once it is out of where
/// it was.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Drop {
    pub(super) section: Slug,
    pub(super) at: usize,
    pub(super) mark: Mark,
}

#[derive(Default)]
pub(super) struct Dragging {
    pub(super) drop: Option<Drop>,
    pointer: Point<Pixels>,
    scrolling: Option<Task<()>>,
    /// Takes Escape before anything else does.
    _escape: Option<Subscription>,
}

impl Corkboard {
    /// The card dragged is the one selected, here and in the binder.
    pub(super) fn start_drag(&mut self, scene: &Slug, cx: &mut Context<Self>) {
        let this = cx.entity().downgrade();
        let escape = cx.intercept_keystrokes(move |event, window, cx| {
            let plain = event.keystroke.key == "escape" && !event.keystroke.modifiers.modified();
            if plain && cx.stop_active_drag(window) {
                cx.stop_propagation();
                this.update(cx, |this, cx| this.end_drag(cx)).ok(); // gone with its window
            }
        });
        self.dragging = Dragging { _escape: Some(escape), ..Default::default() };
        self.select(Some(crate::manuscript::ItemRef::Scene(scene.clone())), cx);
        cx.notify();
    }

    pub(super) fn end_drag(&mut self, cx: &mut Context<Self>) {
        self.dragging = Dragging::default();
        cx.notify();
    }

    /// The pointer, over the card of `over`, in its left half or its right.
    pub(super) fn drag_over_card(&mut self, moving: &Slug, over: &Slug, before: bool, cx: &mut Context<Self>) {
        let place = self.manuscript.scene(over).and_then(|scene| scene.section.clone()).and_then(|section| {
            // Counted without the card itself, which leaves its place first.
            let ix = self.scenes_of(&section).filter(|id| *id != moving).position(|id| id == over)?;
            let mark = if before { Mark::Before(over.clone()) } else { Mark::After(over.clone()) };
            Some(Drop { section, at: if before { ix } else { ix + 1 }, mark })
        });
        self.set_drop(moving, place, cx);
    }

    /// The pointer, over a chapter's heading, or where its scenes would be.
    pub(super) fn drag_over_chapter(&mut self, moving: &Slug, section: &Slug, cx: &mut Context<Self>) {
        let at = self.scenes_of(section).filter(|id| *id != moving).count();
        self.set_drop(moving, Some(Drop { section: section.clone(), at, mark: Mark::Into(section.clone()) }), cx);
    }

    fn scenes_of<'a>(&'a self, section: &'a Slug) -> impl Iterator<Item = &'a Slug> {
        let scenes = self.manuscript.scenes.iter();
        scenes.filter(move |scene| scene.section.as_ref() == Some(section)).map(|scene| scene.id())
    }

    /// No mark where nothing would change.
    fn set_drop(&mut self, moving: &Slug, drop: Option<Drop>, cx: &mut Context<Self>) {
        let drop = drop.filter(|drop| {
            let stays = self.scenes_of(&drop.section).position(|id| id == moving);
            stays != Some(drop.at)
        });
        if self.dragging.drop != drop {
            self.dragging.drop = drop;
            cx.notify();
        }
    }

    pub(super) fn drop_card(&mut self, card: &DraggedCard, cx: &mut Context<Self>) {
        let drop = self.dragging.drop.take();
        self.end_drag(cx);
        if let Some(Drop { section, at, .. }) = drop {
            cx.emit(StoryEvent::PlaceScene { scene: card.scene.clone(), section, at });
        }
    }

    /// The pointer moved during a drag, anywhere in the window.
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

    /// How far to scroll with the pointer where it is, if it is near an edge.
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
