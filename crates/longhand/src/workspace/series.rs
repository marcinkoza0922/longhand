//! Resolve the selected manuscript once, before a picker or preview changes
//! the selection. Creation and import share the same destination rules.

use gpui_kit::*;
use longhand_core::{Slug, manifest::Goals, structure::SectionRole};

use super::{NewManuscript, NewTopLevelFolder, Workspace};
use crate::binder::BinderRef;
use crate::picker::{Picker, PickerItem};

impl Workspace {
    pub(super) fn on_new_manuscript(&mut self, _: &NewManuscript, window: &mut Window, cx: &mut Context<Self>) {
        self.prompt_top_level(SectionRole::Manuscript, window, cx);
    }

    pub(super) fn on_new_top_level_folder(&mut self, _: &NewTopLevelFolder, window: &mut Window, cx: &mut Context<Self>) {
        self.prompt(
            "New folder",
            "Title *",
            String::new(),
            "Create",
            move |ws, title, window, cx| {
                let title = title.trim();
                if title.is_empty() {
                    return Err("Give the folder a title.".into());
                }
                let id = ws.project.new_folder(title, None, None, None).map_err(|e| e.to_string())?;
                ws.reveal_new_root(id, window, cx);
                Ok(())
            },
            window,
            cx,
        );
    }

    pub(super) fn prompt_top_level(&mut self, role: SectionRole, window: &mut Window, cx: &mut Context<Self>) {
        let (heading, hint) = if role == SectionRole::Manuscript {
            ("New manuscript", "All manuscripts share the Codex and export separately.")
        } else {
            ("New top-level folder", "Use the folder’s + menu to add manuscripts.")
        };
        let first = if self.project.manuscripts().next().is_none() {
            format!("Your current draft will stay together as “{}”. ", self.project.title())
        } else {
            String::new()
        };
        self.prompt(
            heading,
            format!("{first}{hint}\n\nTitle *"),
            String::new(),
            "Create",
            move |ws, title, window, cx| {
                let title = title.trim();
                if title.is_empty() {
                    return Err("Enter a title.".into());
                }
                ws.save_both(cx)?;
                let change = ws.capture_top_level(title, cx).map_err(|e| e.to_string())?;
                let id = ws.project.add_top_level(role, title).map_err(|e| e.to_string())?;
                ws.reveal_new_root(id, window, cx);
                ws.record_change(change, cx);
                Ok(())
            },
            window,
            cx,
        );
    }

    pub(super) fn reveal_new_root(&mut self, id: Slug, window: &mut Window, cx: &mut Context<Self>) {
        self.binder_reveal = Default::default();
        if !self.binder_filter.read(cx).value().is_empty() {
            self.binder_filter.update(cx, |input, cx| input.set_value("", window, cx));
        }
        self.structure_changed(cx);
        self.select_in_binder(&BinderRef::Section(id.clone()), cx);
        self.open_section(id, true, window, cx);
    }

    pub(super) fn open_book(&self) -> Option<&Slug> {
        let target = self.pane.target()?;
        if let BinderRef::Document(id) = target {
            return self.project.document_manuscript(id).map(|s| &s.id);
        }
        let BinderRef::Section(id) = target else { return None };
        self.project.manuscript_of(id).map(|s| &s.id)
    }

    pub(super) fn active_goals(&self) -> Goals {
        self.project.book_goals(self.open_book())
    }

    pub(super) fn active_book(&self, cx: &App) -> Option<Slug> {
        // The all-works view may have a remembered card, but no manuscript
        // was chosen for the next import or new document.
        if self.command_row(cx).is_none() && matches!(self.pane.target(), Some(BinderRef::Manuscript(_))) {
            return None;
        }
        self.target_section(cx)
            .and_then(|id| self.project.manuscript_of(&id).map(|s| s.id.clone()))
            .or_else(|| self.open_book().cloned())
    }

    pub(super) fn with_destination(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        then: impl FnOnce(&mut Self, Option<Slug>, &mut Window, &mut Context<Self>) + 'static,
    ) {
        if self.project.manuscripts().next().is_none() {
            return then(self, None, window, cx);
        }
        if let Some(book) = self.active_book(cx) {
            return then(self, Some(book), window, cx);
        }
        let (ids, items): (Vec<_>, Vec<_>) = self
            .project
            .manuscripts()
            .map(|s| (s.id.clone(), PickerItem::new(s.title.clone()).detail(s.id.to_string())))
            .unzip();
        match ids.as_slice() {
            [] => return self.report("Add a manuscript to Project first.".into(), cx),
            [only] => return then(self, Some(only.clone()), window, cx),
            _ => {}
        }
        let this = cx.entity().downgrade();
        Picker::open(
            "Choose a manuscript",
            items,
            move |index, window, cx| {
                let Some(id) = ids.get(index) else { return };
                this.update(cx, |ws, cx| {
                    if ws.project.manuscript(id).is_some() {
                        then(ws, Some(id.clone()), window, cx);
                    } else {
                        ws.report("That manuscript no longer exists.".into(), cx);
                    }
                })
                .ok(); // closed with its window
            },
            window,
            cx,
        );
    }
}
