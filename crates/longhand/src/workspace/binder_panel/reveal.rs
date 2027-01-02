//! The binder's arrival cue after undo and explicit reveal through a filter.

use gpui_kit::*;

use crate::arrival::Arrival;
use crate::binder::BinderRef;
use crate::manuscript::ItemRef;
use crate::workspace::{ClearBinderFilter, Workspace};

#[derive(Default)]
pub(in crate::workspace) struct Reveal {
    pub(in crate::workspace) hidden: Option<BinderRef>,
    pub(super) arrival: Arrival<SharedString>,
}

impl Workspace {
    pub(in crate::workspace) fn on_clear_binder_filter(
        &mut self, _: &ClearBinderFilter, window: &mut Window, cx: &mut Context<Self>,
    ) {
        let reveal = self.binder_reveal.hidden.take();
        let typing = self.binder_filter.focus_handle(cx).is_focused(window);
        self.binder_filter.update(cx, |input, cx| input.set_value("", window, cx));
        self.refresh_binder(cx);
        if let Some(item) = reveal {
            self.select_in_binder(&item, cx);
            self.flash_binder_row(&item, cx);
        } else if typing || self.binder.read(cx).selected_item().is_none() {
            self.select_open_in_binder(cx);
        }
        self.binder.update(cx, |tree, cx| tree.focus(window, cx));
    }

    fn flash_binder_row(&mut self, item: &BinderRef, cx: &mut Context<Self>) {
        let id = item.id();
        if self.binder.read(cx).selected_item().is_some_and(|row| row.id == id) {
            self.binder_reveal.arrival.flash(id, |ws| &mut ws.binder_reveal.arrival, cx);
        }
    }

    pub(in crate::workspace) fn flash_restored_item(&mut self, item: &BinderRef, cx: &mut Context<Self>) {
        if self.show_binder && !self.in_focus_mode() {
            self.flash_binder_row(item, cx);
            return;
        }
        let Some(doc) = self.manuscript() else { return };
        let item = if let BinderRef::Document(id) = item {
            ItemRef::Document(id.clone())
        } else if let BinderRef::Section(id) = item {
            ItemRef::Section(id.clone())
        } else {
            return;
        };
        doc.flash_item(&item, cx);
    }

    pub(super) fn binder_tint(&mut self, cx: &App) -> Option<(SharedString, Hsla)> {
        let target = self.binder_reveal.arrival.target()?;
        if self.binder.read(cx).selected_item().is_none_or(|row| &row.id != target) {
            self.binder_reveal.arrival.clear();
        }
        self.binder_reveal.arrival.snapshot(cx).map(|(target, color)| (target.clone(), color))
    }
}
