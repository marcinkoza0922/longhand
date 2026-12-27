//! Sibling order shared by drop indicators, keyboard moves and commits.

use super::{Corkboard, ItemRef};
use crate::manuscript::model::Line;
use longhand_core::Slug;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CardMove {
    pub scope: Option<Slug>,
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

    pub(crate) fn move_sources(&self) -> Option<Vec<ItemRef>> {
        let item = self.selected.as_ref()?;
        if !self.is_visible(item) {
            return None;
        }
        Some(match item {
            ItemRef::Scene(id) => self.target_scenes(id).into_iter().map(ItemRef::Scene).collect(),
            ItemRef::Section(_) => vec![item.clone()],
        })
    }

    fn section_id(&self, item: &ItemRef) -> Option<&Slug> {
        match item {
            ItemRef::Section(id) => Some(&self.manuscript.section(id)?.id),
            ItemRef::Scene(id) => self.manuscript.scene(id)?.document.as_ref(),
        }
    }

    pub(super) fn can_drop(&self, movement: &CardMove) -> bool {
        if self.scope() != movement.scope {
            return false;
        }
        let Some(target) = self.section_id(&movement.target) else {
            return false;
        };
        let Some(sources) = movement
            .sources
            .iter()
            .map(|item| self.section_id(item).cloned())
            .collect::<Option<Vec<_>>>()
        else {
            return false;
        };
        let order = self
            .manuscript
            .contents
            .iter()
            .filter_map(|line| match line {
                Line::Section(ix) => Some(self.manuscript.sections.get(*ix)?.id.clone()),
                Line::Scene(ix) => self.manuscript.scenes.get(*ix)?.document.clone(),
                Line::Gap(_) | Line::Unplaced(_) => None,
            })
            .collect();
        Siblings::new(order, &sources).is_some_and(|siblings| siblings.changes(target, movement.after))
    }
}
