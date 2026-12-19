//! Corkboard selection, multi-select, scrolling, and keyboard navigation
//! across cards and expanded section headings.

use gpui_kit::*;
use longhand_core::Slug;

use super::{CardItem, Corkboard, Row};
use crate::binder::BinderRef;
use crate::manuscript::ItemRef;
use crate::story::StoryEvent;

impl Corkboard {
    pub(super) fn card_ref(&self, card: &CardItem) -> Option<ItemRef> {
        match card {
            CardItem::Scene(ix) => self.manuscript.scenes.get(*ix).map(|s| ItemRef::Scene(s.id().clone())),
            CardItem::Section(ix) => self.manuscript.sections.get(*ix).map(|s| ItemRef::Section(s.id.clone())),
            CardItem::GhostAdd { .. } => None,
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
            Row::SectionHeading(_) | Row::LaneHeading { .. } | Row::Unplaced(_) | Row::Gap(_) | Row::Empty(_) => None,
        })
    }

    pub(super) fn selected_row(&self) -> Option<usize> {
        if let Some((row, _)) = self.selected_place() {
            return Some(row);
        }
        if let Some(ItemRef::Section(id)) = &self.selected
            && let Some(ix) = self.manuscript.section_position(id)
        {
            return self.rows.iter().position(|r| *r == Row::SectionHeading(ix));
        }
        None
    }

    pub(super) fn select(&mut self, item: Option<ItemRef>, cx: &mut Context<Self>) {
        self.selected_scenes.clear();
        if let Some(ItemRef::Scene(id)) = &item {
            self.selected_scenes.insert(id.clone());
        }
        if self.selected != item {
            self.editing = None;
            self.selected = item;
            cx.emit(StoryEvent::Selected(self.selected.as_ref().map(ItemRef::to_binder)));
        }
        self.scroll_to_selection();
        cx.notify();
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
        let Some(row) = self.selected_row() else { return };
        // Include all consecutive ancestor section headings directly above the row
        // so the top Part heading is never clipped off the viewport edge.
        let mut top = row;
        while top > 0
            && matches!(
                self.rows.get(top - 1),
                Some(Row::SectionHeading(_) | Row::LaneHeading { .. } | Row::Unplaced(_))
            )
        {
            top -= 1;
        }
        if self.list.bounds_for_item(row).is_none() {
            self.list.scroll_to(ListOffset { item_ix: top, offset_in_item: px(0.) });
        } else {
            if top < row {
                self.list.scroll_to_reveal_item(top);
            }
            self.list.scroll_to_reveal_item(row);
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
        let ix = at.map_or(0, |ix| ix.saturating_add_signed(by).min(last));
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
        let Some((row, column)) = self.selected_place() else { return self.step(0, cx) };
        let cards = |row: &Row| match row {
            Row::Cards(cards) => {
                let real: Vec<CardItem> =
                    cards.iter().filter(|c| !matches!(c, CardItem::GhostAdd { .. })).cloned().collect();
                (!real.is_empty()).then_some(real)
            }
            Row::SectionHeading(_) | Row::LaneHeading { .. } | Row::Unplaced(_) | Row::Gap(_) | Row::Empty(_) => None,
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
                .find_map(|(_, r)| if let Row::SectionHeading(ix) = r { Some(*ix) } else { None })
        } else {
            self.rows
                .iter()
                .enumerate()
                .take(current)
                .rev()
                .find_map(|(_, r)| if let Row::SectionHeading(ix) = r { Some(*ix) } else { None })
        };
        if let Some(sec_ix) = found
            && let Some(sec) = self.manuscript.sections.get(sec_ix)
        {
            self.select(Some(ItemRef::Section(sec.id.clone())), cx);
        }
    }

    /// Collapse or expand the selected section, or the chapter holding the selected scene.
    pub(super) fn toggle_current_section_collapse(&mut self, cx: &mut Context<Self>) {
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
        match self.selected.clone() {
            Some(ItemRef::Scene(scene)) => cx.emit(StoryEvent::Open(BinderRef::Scene(scene))),
            Some(ItemRef::Section(section)) => self.drill_into(&section, cx),
            None => {}
        }
    }
}
