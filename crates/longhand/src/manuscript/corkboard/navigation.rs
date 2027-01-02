//! Corkboard selection, multi-select, scrolling, and keyboard navigation.

use gpui_kit::*;
use longhand_core::Slug;

use super::{CardItem, Corkboard, Row};
use crate::binder::BinderRef;
use crate::manuscript::ItemRef;
use crate::story::StoryEvent;

impl Corkboard {
    pub(super) fn is_visible(&self, item: &ItemRef) -> bool {
        match item {
            ItemRef::Document(id) => self.shows(id),
            ItemRef::Section(id) => self.manuscript.section_position(id).is_some_and(|ix| {
                self.visible.contains(&CardItem::Section(ix))
            }),
        }
    }

    pub(super) fn card_ref(&self, card: &CardItem) -> Option<ItemRef> {
        match card {
            CardItem::Document(ix) => self.manuscript.scenes.get(*ix).map(|s| ItemRef::Document(s.id().clone())),
            CardItem::Section(ix) => self.manuscript.sections.get(*ix).map(|s| ItemRef::Section(s.id.clone())),
        }
    }

    fn selected_card(&self) -> Option<CardItem> {
        match self.selected.as_ref()? {
            ItemRef::Document(id) => self.manuscript.position(id).map(CardItem::Document),
            ItemRef::Section(id) => {
                let card = CardItem::Section(self.manuscript.section_position(id)?);
                self.visible.contains(&card).then_some(card)
            }
        }
    }

    pub(super) fn selected_visible_index(&self) -> Option<usize> {
        let card = self.selected_card()?;
        self.visible.iter().position(|c| *c == card)
    }

    fn selected_place(&self) -> Option<(usize, usize)> {
        let selected = self.selected_card()?;
        self.rows.iter().enumerate().find_map(|(row, item)| match item {
            Row::Cards(cards) => Some((row, cards.iter().position(|card| *card == selected)?)),
            Row::LaneHeading { .. } | Row::Gap(..) => None,
        })
    }

    pub(super) fn selected_row(&self) -> Option<usize> {
        self.selected_place().map(|(row, _)| row)
    }

    pub(super) fn set_selected(&mut self, item: Option<ItemRef>, cx: &mut Context<Self>) {
        if self.selected != item {
            self.arrival.clear();
            self.finish(cx);
        }
        self.selected_documents.clear();
        if let Some(ItemRef::Document(id)) = &item {
            self.selected_documents.insert(id.clone());
        }
        if self.selected != item {
            self.returning = None;
            self.editing = None;
            self.selected = item;
            cx.emit(StoryEvent::Selected(self.selected.as_ref().map(ItemRef::to_binder)));
        }
    }

    pub(super) fn select(&mut self, item: Option<ItemRef>, cx: &mut Context<Self>) {
        self.set_selected(item, cx);
        self.scroll_to_selection();
        cx.notify();
    }

    pub(in crate::manuscript) fn flash_selected(&mut self, item: &ItemRef, cx: &mut Context<Self>) {
        // A document can have a card in several thread groups. There is no
        // single destination to tint in that layout (docs/spec/arrival.md#ui-023).
        if self.selected.as_ref() == Some(item)
            && self.selected_card().is_some_and(|card| self.visible.iter().filter(|visible| **visible == card).take(2).count() == 1)
        {
            self.arrival.flash(item.clone(), |view| &mut view.arrival, cx);
        }
    }

    pub(super) fn visible_ancestor_of(&self, item: &ItemRef) -> Option<ItemRef> {
        self.manuscript.ancestors_of(item).into_iter().map(ItemRef::Section).find(|ancestor| self.is_visible(ancestor))
    }

    pub(super) fn first_visible_item(&self) -> Option<ItemRef> {
        self.visible.first().and_then(|card| self.card_ref(card))
    }

    /// Find where the row currently at the top of the viewport lands in `new_rows`
    /// after the cards wrap into different rows.
    pub(super) fn relocate_scroll_top(&self, old_top: ListOffset, new_rows: &[Row]) -> Option<ListOffset> {
        let anchor = self.rows.get(old_top.item_ix)?;
        if let Some(ix) = new_rows.iter().position(|r| r == anchor) {
            return Some(ListOffset { item_ix: ix, offset_in_item: old_top.offset_in_item });
        }
        if let Row::Cards(cards) = anchor
            && let Some(first) = cards.first()
            && let Some(ix) = new_rows.iter().position(|r| matches!(r, Row::Cards(c) if c.contains(first)))
        {
            return Some(ListOffset { item_ix: ix, offset_in_item: px(0.) });
        }
        None
    }

    /// Click selection on a document card with Shift (range) or Ctrl/Cmd (toggle) multi-select.
    pub(super) fn click_scene_card(&mut self, id: &Slug, modifiers: Modifiers, cx: &mut Context<Self>) {
        self.finish(cx);
        let toggle = modifiers.control || modifiers.platform;
        if modifiers.shift || toggle {
            self.arrival.clear();
        }
        if modifiers.shift {
            let anchor = self.selected_visible_index();
            let dest = self
                .manuscript
                .position(id)
                .and_then(|ix| self.visible.iter().position(|c| *c == CardItem::Document(ix)));
            if let (Some(a), Some(b)) = (anchor, dest) {
                let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
                self.selected_documents.clear();
                for card in self.visible.get(lo..=hi).unwrap_or_default() {
                    if let CardItem::Document(ix) = card
                        && let Some(s) = self.manuscript.scenes.get(*ix)
                    {
                        self.selected_documents.insert(s.id().clone());
                    }
                }
                self.editing = None;
                self.returning = None;
                self.selected = Some(ItemRef::Document(id.clone()));
                cx.emit(StoryEvent::Selected(Some(BinderRef::Document(id.clone()))));
                cx.notify();
                return;
            }
        } else if toggle {
            if self.selected_documents.is_empty()
                && let Some(ItemRef::Document(prev)) = &self.selected
            {
                self.selected_documents.insert(prev.clone());
            }
            if !self.selected_documents.remove(id) {
                self.selected_documents.insert(id.clone());
            }
            self.editing = None;
            self.returning = None;
            self.selected = Some(ItemRef::Document(id.clone()));
            cx.emit(StoryEvent::Selected(Some(BinderRef::Document(id.clone()))));
            cx.notify();
            return;
        }
        self.select(Some(ItemRef::Document(id.clone())), cx);
    }

    pub(super) fn select_all_visible(&mut self, cx: &mut Context<Self>) {
        self.arrival.clear();
        self.selected_documents.clear();
        for card in &self.visible {
            if let CardItem::Document(ix) = card
                && let Some(s) = self.manuscript.scenes.get(*ix)
            {
                self.selected_documents.insert(s.id().clone());
            }
        }
        cx.notify();
    }

    pub(super) fn scroll_to_selection(&self) {
        let Some(row) = self.selected_row() else {
            return;
        };
        let mut top = row;
        while top > 0
            && matches!(
                self.rows.get(top - 1),
                Some(Row::LaneHeading { .. })
            )
        {
            top -= 1;
        }
        if let Some(bounds) = self.list.bounds_for_item(row) {
            let viewport = self.list.viewport_bounds();
            if viewport.size.height > px(0.) && bounds.top() >= viewport.top() && bounds.bottom() <= viewport.bottom() {
                return;
            }
            if top < row {
                self.list.scroll_to_reveal_item(top);
            }
            self.list.scroll_to_reveal_item(row);
        } else {
            self.list.scroll_to(ListOffset { item_ix: top, offset_in_item: px(0.) });
        }
    }

    /// In Columns each logical row holds one vertical stack.
    pub(super) fn arrow(&mut self, horizontal: bool, by: isize, cx: &mut Context<Self>) {
        if self.layout == super::LayoutMode::Grid {
            if horizontal {
                self.step(by, cx);
            } else {
                self.step_row(by, cx);
            }
        } else if horizontal {
            self.step_row(by, cx);
        } else if let Some((row, index)) = self.selected_place()
            && let Some(Row::Cards(cards)) = self.rows.get(row)
            && let Some(card) = cards.get(index.saturating_add_signed(by)).or(cards.last())
            && let Some(item) = self.card_ref(card)
        {
            self.select(Some(item), cx);
        }
    }

    pub(super) fn step(&mut self, by: isize, cx: &mut Context<Self>) {
        let at = self.selected_visible_index();
        let last = self.visible.len().saturating_sub(1);
        let ix = match at {
            Some(ix) => ix.saturating_add_signed(by).min(last),
            None if by == isize::MAX => last,
            None => 0,
        };
        if let Some(card) = self.visible.get(ix)
            && let Some(item) = self.card_ref(card)
        {
            self.select(Some(item), cx);
        }
    }

    pub(super) fn step_row(&mut self, by: isize, cx: &mut Context<Self>) {
        let Some((row, column)) = self.selected_place() else {
            return self.step(0, cx);
        };
        let cards = |row: &Row| match row {
            Row::Cards(cards) => Some(cards.clone()),
            Row::LaneHeading { .. } | Row::Gap(..) => None,
        };
        let away = by.unsigned_abs();
        let reached: Vec<Vec<CardItem>> = if by < 0 {
            self.rows.iter().take(row).rev().filter_map(cards).take(away).collect()
        } else {
            self.rows.iter().skip(row + 1).filter_map(cards).take(away).collect()
        };
        let Some(cards) = reached.last() else { return };
        if let Some(card) = cards.get(column).or(cards.last())
            && let Some(item) = self.card_ref(card)
        {
            self.select(Some(item), cx);
        }
    }

    pub(super) fn open(&mut self, cx: &mut Context<Self>) {
        self.finish(cx);
        match self.selected.clone() {
            Some(ItemRef::Document(scene)) => cx.emit(StoryEvent::Open(BinderRef::Document(scene))),
            Some(ItemRef::Section(section)) => self.drill_into(&section, cx),
            None => {}
        }
    }
}
