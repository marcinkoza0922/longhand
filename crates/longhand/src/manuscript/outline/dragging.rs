//! Outline insertion marks and sibling-only row moves.

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::Slug;

use super::{ItemRef, Line, OutlineView};
use crate::manuscript::corkboard::reorder::CardMove;
use crate::story::StoryEvent;

#[derive(Clone)]
pub(super) struct RowDrag {
    source: ItemRef,
    parent: Option<Slug>,
    scope: Option<Slug>,
    title: String,
}

struct DragPreview {
    title: String,
    _escape: Subscription,
}

pub(super) struct Insertion {
    target: ItemRef,
    boundary: usize,
    after: bool,
}

impl Render for DragPreview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let preview = div().max_w(px(240.)).truncate().px_2().py_1().rounded_sm().bg(cx.theme().popover)
            .text_color(cx.theme().popover_foreground).text_sm().child(self.title.clone());
        crate::manuscript::feedback::preview(preview, window)
    }
}

impl OutlineView {
    fn manual_order(&self) -> bool {
        !self.unplaced && (!self.table || self.sort.is_none())
    }

    pub(crate) fn move_sources(&self) -> Option<Vec<ItemRef>> {
        let item = self.selected.as_ref()?;
        (self.manual_order() && self.selected_row().is_some()).then(|| vec![item.clone()])
    }

    pub(crate) fn can_reorder(&self, movement: &CardMove) -> bool {
        self.manual_order() && self.manuscript.can_drop(movement)
    }

    pub(super) fn clear_insertion(&mut self, cx: &mut Context<Self>) {
        if self.insertion.take().is_some() {
            cx.notify();
        }
    }

    fn depth(&self, line: &Line) -> Option<usize> {
        match line {
            Line::Document(ix) => Some(self.manuscript.scenes.get(*ix)?.depth),
            Line::Section(ix) => Some(self.manuscript.sections.get(*ix)?.depth),
            Line::Gap(_) | Line::Unplaced(_) => None,
        }
    }

    fn boundary(&self, ix: usize, after: bool) -> Option<usize> {
        let row = self.rows.get(ix)?;
        let depth = self.depth(row)?;
        let mut last = ix;
        if after {
            for (index, child) in self.rows.iter().enumerate().skip(ix + 1) {
                let Some(next) = self.depth(child) else { continue };
                if next <= depth { break }
                last = index;
            }
        }
        Some(last)
    }

    pub(super) fn sample_insertion(&mut self, window: &mut Window, cx: &mut App) {
        if !cx.has_active_drag() {
            self.insertion = None;
        }
        let neighbors = self.insertion.as_ref().map(|insertion| {
            // Outline paints the line after the last visible descendant of an
            // expanded folder, beside the actual slot (docs/spec/planning.md#plan-014).
            let split = insertion.boundary + usize::from(insertion.after);
            let item_at = |ix| self.rows.get(ix).and_then(|line| self.item_on(line));
            [split.checked_sub(1).and_then(item_at), item_at(split)]
        });
        self.insertion_motion.sample(neighbors.as_ref(), px(3.), window, cx);
    }

    fn drag_parent(&self, target: &ItemRef) -> Option<Option<&Slug>> {
        if !self.manual_order() || self.editing.is_some() {
            return None;
        }
        self.manuscript.placement(target).map(|(_, parent)| parent)
    }

    pub(super) fn grip(&self, target: &ItemRef, cx: &App) -> Option<Div> {
        self.drag_parent(target).map(|_| crate::manuscript::controls::drag_grip(cx))
    }

    pub(super) fn drag_row(&self, ix: usize, row: AnyElement, cx: &mut Context<Self>) -> AnyElement {
        let Some(target) = self.rows.get(ix).and_then(|line| self.item_on(line)) else { return row };
        let Some(parent) = self.drag_parent(&target) else { return row };
        let title = match &target {
            ItemRef::Document(id) => self.manuscript.document(id).map(|scene| scene.label.clone()),
            ItemRef::Section(id) => self.manuscript.section(id).map(|folder| folder.title.clone()),
        };
        let payload = RowDrag {
            source: target.clone(),
            parent: parent.cloned(),
            scope: self.manuscript.scope_id.clone(),
            title: title.unwrap_or_default(),
        };
        let view = cx.entity().downgrade();
        let mark = self.insertion.as_ref().filter(|insertion| insertion.boundary == ix && cx.has_active_drag());
        let offset = self.insertion_motion.offset(&target);
        let over = target.clone();
        div().id(("outline-drag", ix)).relative().w_full().child(div().relative().w_full().top(offset).child(row))
            .when_some(mark, |row, insertion| {
                row.child(div().absolute().left_0().right_0().h(px(2.)).bg(cx.theme().primary)
                    .debug_selector(|| "outline-drop-line".into())
                    .when(insertion.after, |line| line.bottom_0()).when(!insertion.after, |line| line.top_0()))
            })
            .on_drag(payload, move |drag, _, window, cx| {
                view.update(cx, |this, cx| {
                    this.arrival.clear();
                    this.focus.focus(window, cx);
                    this.select(Some(drag.source.clone()), cx);
                }).ok();
                let view = view.clone();
                let escape = cx.intercept_keystrokes(move |event, window, cx| {
                    let plain = event.keystroke.key == "escape" && !event.keystroke.modifiers.modified();
                    if plain && cx.stop_active_drag(window) {
                        cx.stop_propagation();
                        view.update(cx, |this, cx| this.clear_insertion(cx)).ok();
                    }
                });
                cx.new(|_| DragPreview { title: drag.title.clone(), _escape: escape })
            })
            .on_drag_move(cx.listener(move |this, event: &DragMoveEvent<RowDrag>, _, cx| {
                if !event.bounds.contains(&event.event.position)
                    || !this.list.viewport_bounds().contains(&event.event.position) { return }
                let drag = event.drag(cx);
                let after = event.event.position.y >= event.bounds.center().y;
                if this.can_reorder(&drag.movement(over.clone(), after))
                    && let Some(boundary) = this.boundary(ix, after) {
                    this.insertion = Some(Insertion { target: over.clone(), boundary, after });
                    cx.notify();
                }
            }))
            .on_drop(cx.listener(move |this, drag: &RowDrag, window, cx| {
                let Some(insertion) = this.insertion.take() else { return };
                cx.notify();
                if insertion.target != target { return }
                let movement = drag.movement(target.clone(), insertion.after);
                if this.can_reorder(&movement) {
                    this.focus.focus(window, cx);
                    cx.emit(StoryEvent::ReorderCards(movement));
                }
            }))
            .into_any_element()
    }
}

impl RowDrag {
    fn movement(&self, target: ItemRef, after: bool) -> CardMove {
        CardMove {
            scope: self.scope.clone(),
            parent: self.parent.clone(),
            sources: vec![self.source.clone()],
            target,
            after,
        }
    }
}
