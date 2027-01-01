//! Corkboard navigation by stable binder identity.

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::*;
use longhand_core::Slug;

use super::{Corkboard, GroupBy, ItemRef, LayoutMode};
use crate::story::StoryEvent;

pub(super) fn excluded(cx: &App) -> impl IntoElement {
    div().flex_none().text_xs().text_color(cx.theme().muted_foreground).child("Excluded")
}

impl Corkboard {
    pub(super) fn toggle_unplaced(&mut self, cx: &mut Context<Self>) {
        if self.manuscript.has_unplaced() {
            self.finish(cx);
            self.unplaced = !self.unplaced;
            self.reset_selection();
            self.rebuild(None, true, cx);
        }
    }

    pub fn reset_selection(&mut self) {
        self.selected_documents.clear();
        self.returning = None;
    }


    pub fn reveal(&mut self, scene: &Slug, cx: &mut Context<Self>) {
        self.reveal_item(ItemRef::Document(scene.clone()), cx);
    }

    pub fn reveal_section(&mut self, section: &Slug, cx: &mut Context<Self>) {
        self.reveal_item(ItemRef::Section(section.clone()), cx);
    }

    pub fn reveal_item(&mut self, item: ItemRef, cx: &mut Context<Self>) {
        self.unplaced = self.manuscript.is_unplaced(&item);
        self.lay_out(cx);
        let visible = if self.is_visible(&item) { Some(item) } else { self.visible_ancestor_of(&item) };
        self.select(visible.or_else(|| self.first_visible_item()), cx);
    }

    pub fn can_show_selected(&self) -> bool {
        self.selected.as_ref().is_some_and(|item| self.can_show_in_folder(item))
    }

    pub(super) fn can_show_in_folder(&self, item: &ItemRef) -> bool {
        let parent = match item {
            ItemRef::Document(id) => self.manuscript.document(id).filter(|row| row.document.is_some()).map(|row| &row.parent),
            ItemRef::Section(id) => self.manuscript.section(id).map(|row| &row.parent),
        };
        parent.is_some_and(|parent| self.manuscript.planning.filters.active() || self.group_by != GroupBy::Structure || self.layout != LayoutMode::Grid || parent != &self.manuscript.scope_id)
    }

    pub(super) fn show_in_folder(&mut self, item: &ItemRef, cx: &mut Context<Self>) {
        if self.can_show_in_folder(item) {
            self.finish(cx);
            cx.emit(StoryEvent::ShowInFolder(item.clone()));
        }
    }

    pub fn use_contents(&mut self, cx: &mut Context<Self>) {
        self.show_structure(LayoutMode::Grid, cx);
    }

    /// Show documents from every folder, grouped by their parent.
    pub fn show_all_cards(&mut self, cx: &mut Context<Self>) {
        self.show_structure(LayoutMode::Columns, cx);
    }

    fn show_structure(&mut self, layout: LayoutMode, cx: &mut Context<Self>) {
        self.finish(cx);
        self.unplaced = false;
        self.group_by = GroupBy::Structure;
        self.layout = layout;
        self.rebuild(None, true, cx);
        cx.emit(StoryEvent::StateChanged);
    }
}
