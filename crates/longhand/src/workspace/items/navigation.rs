//! Binder controls for edition openings and generated contents.

use super::{Picker, PickerItem, Workspace};
use crate::workspace::{SetOpening, ToggleContents};
use gpui_kit::*;
use longhand_core::structure::Opening;

impl Workspace {
    pub(in crate::workspace) fn on_toggle_visible_break(
        &mut self, _: &crate::workspace::ToggleVisibleBreak, _: &mut Window, cx: &mut Context<Self>,
    ) {
        let Some(item @ crate::binder::BinderRef::Scene(_)) = self.target(cx) else { return };
        let crate::binder::BinderRef::Scene(id) = &item else { return };
        if self.project.structure.section_of(id).is_none() { return; }
        match self.toggle_visible_break(id) {
            Ok(()) => {
                self.structure_changed(cx);
                self.select_in_binder(&item, cx);
                self.record_visible_break(id, cx);
            }
            Err(error) => self.report_error(error, cx),
        }
    }

    pub(in crate::workspace) fn on_set_opening(&mut self, _: &SetOpening, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.target_section(cx) else { return };
        let Some(section) = self.project.structure.section(&id) else { return };
        let mut choices = [
            Opening::Edition, Opening::Continue, Opening::NewPage, Opening::Recto, Opening::RevealAfterPageTurn,
        ];
        choices.sort_by_key(|choice| *choice != section.opening);
        let options = choices.iter().map(|choice| {
            let item = PickerItem::new(choice.label());
            if *choice == section.opening { item.detail("Current") } else { item }
        }).collect();
        let this = cx.entity().downgrade();
        Picker::open(format!("Opening for “{}”", section.title), options, move |ix, _, cx| {
            let Some(opening) = choices.get(ix).copied() else { return };
            this.update(cx, |ws, cx| {
                let Some(section) = ws.project.structure.section(&id) else { return };
                ws.change_navigation(&id, opening, section.show_in_contents, cx);
            }).ok();
        }, window, cx);
    }

    pub(in crate::workspace) fn on_toggle_contents(&mut self, _: &ToggleContents, _: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.target_section(cx) else { return };
        let Some(section) = self.project.structure.section(&id) else { return };
        self.change_navigation(&id, section.opening, !section.show_in_contents, cx);
    }

    fn change_navigation(&mut self, id: &longhand_core::Slug, opening: Opening, show: bool, cx: &mut Context<Self>) {
        let Some(section) = self.project.structure.section(id) else { return };
        if section.opening == opening && section.show_in_contents == show { return; }
        let item = if let [scene] = section.scenes.as_slice() && section.is_file(self.project.levels()) {
            crate::binder::BinderRef::Scene(scene.clone())
        } else {
            crate::binder::BinderRef::Section(id.clone())
        };
        let change = match self.capture_change(&item, "Changed collation settings of", false) {
            Ok(change) => change,
            Err(error) => return self.report_error(error, cx),
        };
        match self.project.set_navigation(id, opening, show) {
            Ok(()) => {
                self.structure_changed(cx);
                self.select_in_binder(&item, cx);
                self.record_change(change, cx);
            }
            Err(error) => self.report_error(error, cx),
        }
    }
}
