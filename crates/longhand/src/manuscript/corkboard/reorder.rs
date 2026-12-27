//! Sibling order shared by drop indicators, keyboard moves and commits.

use super::{Corkboard, ItemRef, GroupBy, LayoutMode};
use crate::manuscript::model::Manuscript;
use longhand_core::Slug;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CardMove {
    pub scope: Option<Slug>,
    pub parent: Option<Slug>,
    pub sources: Vec<ItemRef>,
    pub target: ItemRef,
    pub after: bool,
}

pub(crate) struct Siblings {
    pub order: Vec<Slug>,
    pub moving: Vec<Slug>,
}

impl Siblings {
    pub fn new(order: Vec<Slug>, sources: &[Slug]) -> Option<Self> {
        let moving: Vec<_> = order.iter().filter(|id| sources.contains(id)).cloned().collect();
        (!moving.is_empty() && moving.len() == sources.len()).then_some(Self { order, moving })
    }

    pub fn changes(&self, target: &Slug, after: bool) -> bool {
        let mut rest = self.order.clone();
        rest.retain(|id| !self.moving.contains(id));
        let Some(at) = rest.iter().position(|id| id == target) else {
            return false;
        };
        let at = at + usize::from(after);
        rest.splice(at..at, self.moving.iter().cloned());
        rest != self.order
    }

    pub fn neighbor(&self, up: bool) -> Option<&Slug> {
        let edge = if up { self.moving.first()? } else { self.moving.last()? };
        let position = self.order.iter().position(|id| id == edge)?;
        self.order.get(if up { position.checked_sub(1)? } else { position + 1 })
    }
}

impl Corkboard {
    pub(crate) fn scope(&self) -> Option<Slug> {
        self.manuscript.scope_id.clone()
    }

    fn structured_rows(&self) -> bool {
        !self.unplaced && self.group_by == GroupBy::Structure && self.layout == LayoutMode::Grid
    }

    pub(crate) fn move_sources(&self) -> Option<Vec<ItemRef>> {
        if !self.structured_rows() { return None }
        let item = self.selected.as_ref()?;
        if !self.is_visible(item) {
            return None;
        }
        Some(match item {
            ItemRef::Scene(id) => self.target_scenes(id).into_iter().map(ItemRef::Scene).collect(),
            ItemRef::Section(_) => vec![item.clone()],
        })
    }

    pub(crate) fn can_reorder(&self, movement: &CardMove) -> bool {
        self.structured_rows() && self.manuscript.can_drop(movement)
    }
}

impl Manuscript {
    pub(crate) fn placement(&self, item: &ItemRef) -> Option<(&Slug, Option<&Slug>)> {
        match item {
            ItemRef::Section(id) => {
                let row = self.section(id)?;
                Some((&row.id, row.parent.as_ref()))
            }
            ItemRef::Scene(id) => {
                let row = self.scene(id)?;
                Some((row.document.as_ref()?, row.parent.as_ref()))
            }
        }
    }

    pub(crate) fn can_drop(&self, movement: &CardMove) -> bool {
        if self.scope_id != movement.scope {
            return false;
        }
        let Some((target, parent)) = self.placement(&movement.target) else { return false };
        if parent != movement.parent.as_ref() {
            return false;
        }
        let Some(sources) = movement.sources.iter()
            .map(|item| self.placement(item).map(|(id, _)| id.clone()))
            .collect::<Option<Vec<_>>>() else { return false };
        let order = self.lines.iter()
            .filter_map(|line| self.line_item(line))
            .filter_map(|item| self.placement(&item))
            .filter(|(_, p)| *p == parent)
            .map(|(id, _)| id.clone()).collect();
        Siblings::new(order, &sources).is_some_and(|siblings| siblings.changes(target, movement.after))
    }
}
