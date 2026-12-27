//! Corkboard selection, multi-select, scrolling, and keyboard navigation
//! across cards and expanded section headings.

use gpui_kit::*;
use longhand_core::Slug;

use super::{CardItem, Corkboard, Row};
use crate::binder::BinderRef;
use crate::manuscript::ItemRef;
use crate::story::StoryEvent;

impl Corkboard {
    pub(super) fn is_visible(&self, item: &ItemRef) -> bool {
        match item {
            ItemRef::Scene(id) => self.shows(id),
            ItemRef::Section(id) => self.manuscript.section_position(id).is_some_and(|ix| {
                self.visible.contains(&CardItem::Section(ix))
                    || self.rows.iter().any(|r| matches!(r, Row::SectionHeading { ix: i, .. } if *i == ix))
            }),
        }
    }

    pub(super) fn card_ref(&self, card: &CardItem) -> Option<ItemRef> {
        match card {
            CardItem::Scene(ix) => self.manuscript.scenes.get(*ix).map(|s| ItemRef::Scene(s.id().clone())),
            CardItem::Section(ix) => self.manuscript.sections.get(*ix).map(|s| ItemRef::Section(s.id.clone())),
        }
    }

    fn selected_card(&self) -> Option<CardItem> {
        match self.selected.as_ref()? {
            ItemRef::Scene(id) => self.manuscript.position(id).map(CardItem::Scene),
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
            Row::SectionHeading { .. } | Row::LaneHeading { .. } | Row::Unplaced(_) | Row::Gap(..) | Row::Empty(..) => None,
        })
    }

    pub(super) fn selected_row(&self) -> Option<usize> {
        if let Some((row, _)) = self.selected_place() {
            return Some(row);
        }
        if let Some(ItemRef::Section(id)) = &self.selected
            && let Some(ix) = self.manuscript.section_position(id)
        {
            return self.rows.iter().position(|r| matches!(r, Row::SectionHeading { ix: r_ix, .. } if *r_ix == ix));
        }
        None
    }

    pub(super) fn set_selected(&mut self, item: Option<ItemRef>, cx: &mut Context<Self>) {
        self.selected_scenes.clear();
        if let Some(ItemRef::Scene(id)) = &item {
            self.selected_scenes.insert(id.clone());
        }
        if self.selected != item {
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

    /// Nearest ancestor section of `item` currently visible as a heading row.
    pub(super) fn visible_ancestor_of(&self, item: &ItemRef) -> Option<ItemRef> {
        for ancestor in self.manuscript.ancestors_of(item) {
            if let Some(ix) = self.manuscript.section_position(&ancestor)
                && (self.visible.contains(&CardItem::Section(ix)) || self.rows.iter().any(|r| matches!(r, Row::SectionHeading { ix: r_ix, .. } if *r_ix == ix)))
            {
                return Some(ItemRef::Section(ancestor));
            }
        }
        None
    }

    /// First navigable card or visible section heading on the board.
    pub(super) fn first_visible_item(&self) -> Option<ItemRef> {
        self.visible.first().and_then(|c| self.card_ref(c)).or_else(|| {
            self.rows.iter().find_map(|r| match r {
                Row::SectionHeading { ix, .. } => {
                    self.manuscript.sections.get(*ix).map(|s| ItemRef::Section(s.id.clone()))
                }
                Row::LaneHeading { .. } | Row::Unplaced(_) | Row::Gap(..) | Row::Cards(..) | Row::Empty(..) => None,
            })
        })
    }

    /// Find where the row currently at the top of the viewport lands in `new_rows`
    /// (falling back to the row's owning section or nearest surviving ancestor).
    pub(super) fn relocate_scroll_top(&self, old_top: ListOffset, new_rows: &[Row]) -> Option<ListOffset> {
        let anchor = self.rows.get(old_top.item_ix)?;
        if let Some(ix) = new_rows.iter().position(|r| r == anchor) {
            return Some(ListOffset { item_ix: ix, offset_in_item: old_top.offset_in_item });
        }
        if let Row::SectionHeading { ix: sec_ix, .. } = anchor
            && let Some(ix) = new_rows.iter().position(|r| matches!(r, Row::SectionHeading { ix, .. } if *ix == *sec_ix))
        {
            return Some(ListOffset { item_ix: ix, offset_in_item: old_top.offset_in_item });
        }
        if let Row::Cards(cards) = anchor
            && let Some(first) = cards.first()
            && let Some(ix) = new_rows.iter().position(|r| matches!(r, Row::Cards(c) if c.contains(first)))
        {
            return Some(ListOffset { item_ix: ix, offset_in_item: px(0.) });
        }
        let mut sec_id = self.row_section_id(old_top.item_ix);
        while let Some(id) = sec_id {
            if let Some(sec_ix) = self.manuscript.section_position(&id)
                && let Some(ix) =
                    new_rows.iter().position(|r| matches!(r, Row::SectionHeading { ix, .. } if *ix == sec_ix))
            {
                return Some(ListOffset { item_ix: ix, offset_in_item: px(0.) });
            }
            sec_id = self.manuscript.section(&id).and_then(|s| s.parent.clone());
        }
        None
    }

    fn row_section_id(&self, row_ix: usize) -> Option<Slug> {
        match self.rows.get(row_ix)? {
            Row::SectionHeading { ix, .. } => self.manuscript.sections.get(*ix).map(|s| s.id.clone()),
            Row::Empty(id) => Some(id.clone()),
            Row::Cards(cards) => cards.first().and_then(|card| match card {
                CardItem::Scene(ix) => self.manuscript.scenes.get(*ix).and_then(|s| s.section.clone()),
                CardItem::Section(ix) => self.manuscript.sections.get(*ix).map(|s| s.id.clone()),
            }),
            Row::LaneHeading { .. } | Row::Unplaced(_) | Row::Gap(..) => None,
        }
    }

    /// Click selection on a scene card with Shift (range) or Ctrl/Cmd (toggle) multi-select.
    pub(super) fn click_scene_card(&mut self, id: &Slug, modifiers: Modifiers, cx: &mut Context<Self>) {
        let toggle = modifiers.control || modifiers.platform;
        if modifiers.shift {
            let anchor = self.selected_visible_index();
            let dest = self
                .manuscript
                .position(id)
                .and_then(|ix| self.visible.iter().position(|c| *c == CardItem::Scene(ix)));
            if let (Some(a), Some(b)) = (anchor, dest) {
                let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
                self.selected_scenes.clear();
                for card in self.visible.get(lo..=hi).unwrap_or_default() {
                    if let CardItem::Scene(ix) = card
                        && let Some(s) = self.manuscript.scenes.get(*ix)
                    {
                        self.selected_scenes.insert(s.id().clone());
                    }
                }
                self.editing = None;
                self.selected = Some(ItemRef::Scene(id.clone()));
                cx.emit(StoryEvent::Selected(Some(BinderRef::Scene(id.clone()))));
                cx.notify();
                return;
            }
        } else if toggle {
            if self.selected_scenes.is_empty()
                && let Some(ItemRef::Scene(prev)) = &self.selected
            {
                self.selected_scenes.insert(prev.clone());
            }
            if !self.selected_scenes.remove(id) {
                self.selected_scenes.insert(id.clone());
            }
            self.editing = None;
            self.selected = Some(ItemRef::Scene(id.clone()));
            cx.emit(StoryEvent::Selected(Some(BinderRef::Scene(id.clone()))));
            cx.notify();
            return;
        }
        self.select(Some(ItemRef::Scene(id.clone())), cx);
    }

    pub(super) fn select_all_visible(&mut self, cx: &mut Context<Self>) {
        self.selected_scenes.clear();
        for card in &self.visible {
            if let CardItem::Scene(ix) = card
                && let Some(s) = self.manuscript.scenes.get(*ix)
            {
                self.selected_scenes.insert(s.id().clone());
            }
        }
        cx.notify();
    }

    pub(super) fn scroll_to_selection(&self) {
        let Some(row) = self.selected_row() else {
            return;
        };
        // Include all consecutive ancestor section headings directly above the row
        // so the top Part heading is never clipped off the viewport edge.
        let mut top = row;
        while top > 0
            && matches!(
                self.rows.get(top - 1),
                Some(Row::SectionHeading { .. } | Row::LaneHeading { .. } | Row::Unplaced(_))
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

    pub(super) fn step(&mut self, by: isize, cx: &mut Context<Self>) {
        // On a folded/expanded section heading, Left folds and Right unfolds it in place.
        if let Some(ItemRef::Section(id)) = self.selected.clone()
            && self.selected_card().is_none()
        {
            if by == -1 && !self.collapsed.contains(&id) {
                self.toggle_collapsed(&id, cx);
                return;
            }
            if by == 1 && self.collapsed.contains(&id) {
                self.toggle_collapsed(&id, cx);
                return;
            }
        }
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
        // When a section heading is selected, Up/Down steps cleanly between section headings.
        if self.selected_place().is_none() && matches!(self.selected, Some(ItemRef::Section(_))) {
            return self.step_section(by > 0, cx);
        }
        let Some((row, column)) = self.selected_place() else {
            return self.step(0, cx);
        };
        let cards = |row: &Row| match row {
            Row::Cards(cards) => Some(cards.clone()),
            Row::SectionHeading { .. } | Row::LaneHeading { .. } | Row::Unplaced(_) | Row::Gap(..) | Row::Empty(..) => None,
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

    /// Jump to the previous or next section heading (making expanded headings keyboard-reachable).
    pub(super) fn step_section(&mut self, forward: bool, cx: &mut Context<Self>) {
        let current = self.selected_row().unwrap_or(0);
        let found = if forward {
            self.rows
                .iter()
                .enumerate()
                .skip(current + 1)
                .find_map(|(_, r)| if let Row::SectionHeading { ix, .. } = r { Some(*ix) } else { None })
        } else {
            self.rows
                .iter()
                .enumerate()
                .take(current)
                .rev()
                .find_map(|(_, r)| if let Row::SectionHeading { ix, .. } = r { Some(*ix) } else { None })
        };
        if let Some(sec_ix) = found
            && let Some(sec) = self.manuscript.sections.get(sec_ix)
        {
            self.select(Some(ItemRef::Section(sec.id.clone())), cx);
        }
    }

    /// Collapse or expand the selected section, or the chapter holding the selected scene.
    pub(super) fn toggle_current_section_collapse(&mut self, cx: &mut Context<Self>) {
        if !self.structured_rows() || self.showing_contents() { return; }
        let id = match &self.selected {
            Some(ItemRef::Section(id)) => Some(id.clone()),
            Some(ItemRef::Scene(id)) => self.manuscript.scene(id).and_then(|s| s.section.clone()),
            None => None,
        };
        if let Some(id) = id {
            self.toggle_collapsed(&id, cx);
        }
    }

    pub(super) fn open(&mut self, cx: &mut Context<Self>) {
        self.finish(cx);
        match self.selected.clone() {
            Some(ItemRef::Scene(scene)) => cx.emit(StoryEvent::Open(BinderRef::Scene(scene))),
            Some(ItemRef::Section(section)) => self.drill_into(&section, cx),
            None => {}
        }
    }
}
