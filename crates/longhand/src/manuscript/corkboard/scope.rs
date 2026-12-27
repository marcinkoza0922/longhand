//! The board's transient scale and navigation by stable binder identity.

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::*;
use longhand_core::Slug;

use super::{BoardChoice, Corkboard, GroupBy, ItemRef, LayoutMode};
use crate::story::StoryEvent;

pub(super) fn excluded(cx: &App) -> impl IntoElement {
    div().flex_none().text_xs().text_color(cx.theme().muted_foreground).child("Excluded")
}

impl Corkboard {
    pub fn reset_choice(&mut self) {
        self.choice = BoardChoice::Contents;
        self.selected_scenes.clear();
    }

    pub(super) fn structured_rows(&self) -> bool {
        self.group_by == GroupBy::Structure && self.layout == LayoutMode::Grid
            && !self.manuscript.planning.filters.active()
    }

    pub(super) fn showing_contents(&self) -> bool {
        self.structured_rows() && matches!(self.choice, BoardChoice::Contents)
    }

    pub(super) fn active_card_level(&self) -> Option<&Slug> {
        match &self.choice {
            BoardChoice::Level(level) if self.structured_rows() => level.as_ref(),
            BoardChoice::Contents | BoardChoice::Level(_) => None,
        }
    }

    pub(super) fn set_card_level(&mut self, choice: BoardChoice, cx: &mut Context<Self>) {
        self.finish(cx);
        if let BoardChoice::Level(level) = &choice {
            self.overview.choose_level(&self.manuscript, level.as_ref());
        }
        self.choice = choice;
        let next = self.selected.clone();
        if let Some(item) = next {
            self.reveal_item(item, cx);
        } else {
            self.rebuild(None, true, cx);
        }
        cx.emit(StoryEvent::StateChanged);
    }

    pub fn reveal(&mut self, scene: &Slug, cx: &mut Context<Self>) {
        self.reveal_item(ItemRef::Scene(scene.clone()), cx);
    }

    pub fn reveal_section(&mut self, section: &Slug, cx: &mut Context<Self>) {
        self.reveal_item(ItemRef::Section(section.clone()), cx);
    }

    pub fn reveal_item(&mut self, item: ItemRef, cx: &mut Context<Self>) {
        let target = if self.showing_contents() {
            Some(item)
        } else {
            self.manuscript.at_level(&item, self.active_card_level())
        };
        if let Some(target) = &target {
            self.manuscript.unfold(target, &mut self.collapsed);
        }
        self.lay_out(cx);
        let visible = target.and_then(|target| {
            if self.is_visible(&target) { Some(target) } else { self.visible_ancestor_of(&target) }
        });
        self.select(visible.or_else(|| self.first_visible_item()), cx);
    }

    pub fn can_show_selected(&self) -> bool {
        self.selected.as_ref().is_some_and(|item| self.can_show_in_folder(item))
    }

    pub(super) fn can_show_in_folder(&self, item: &ItemRef) -> bool {
        let parent = match item {
            ItemRef::Scene(id) => self.manuscript.scene(id).filter(|row| row.document.is_some()).map(|row| &row.parent),
            ItemRef::Section(id) => self.manuscript.section(id).map(|row| &row.parent),
        };
        parent.is_some_and(|parent| !self.showing_contents() || parent != &self.manuscript.scope_id)
    }

    pub(super) fn show_in_folder(&mut self, item: &ItemRef, cx: &mut Context<Self>) {
        if self.can_show_in_folder(item) {
            self.finish(cx);
            cx.emit(StoryEvent::ShowInFolder(item.clone()));
        }
    }

    pub fn use_contents(&mut self, cx: &mut Context<Self>) {
        self.group_by = GroupBy::Structure;
        self.layout = LayoutMode::Grid;
        self.set_card_level(BoardChoice::Contents, cx);
    }
}
