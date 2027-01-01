//! Create documents, rename items, change IDs, move and delete the binder
//! selection. See [`super::sections`] for manuscript section actions.

use gpui_kit::component::WindowExt as _;
use gpui_kit::component::button::ButtonVariant;
use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::templates::Kind;
use longhand_core::story::RecordKind;

use super::{ChangeItemId, DeleteItem, Doc, MoveItemDown, MoveItemUp, NewScene, RenameItem, Workspace};
use crate::binder::BinderRef;
use crate::manuscript::{ItemRef, ManuscriptDoc};
use crate::manuscript::corkboard::{reorder::{CardMove, Siblings}};

impl Workspace {
    /// Prefer the folder open in Draft, then the active document's parent.
    /// A binder menu always targets its own row (docs/spec/workspace.md#ui-005).
    fn draft_folder(&self, cx: &App) -> Option<Slug> {
        if self.context_row.is_some() {
            return None;
        }
        let open = self.pane.open.as_ref()?;
        let Doc::Manuscript(ManuscriptDoc::Reading(view)) = &open.doc else { return None };
        let levels = self.project.levels();
        if let BinderRef::Section(id) = &open.target
            && self.project.structure.section(id).is_some_and(|s| !s.is_file(levels) && s.role(levels).allows(longhand_core::structure::SectionRole::Scene))
        {
            return Some(id.clone());
        }
        let active = view.read(cx).active_document()?;
        self.project.document_parent(active).map(|s| s.id.clone())
    }

    fn draft_folder_in_active_book(&self, cx: &App) -> Option<Slug> {
        self.draft_folder(cx).filter(|folder| {
            self.project.manuscripts().next().is_none()
                || self.project.manuscript_of(folder).is_some_and(|book| Some(&book.id) == self.active_book(cx).as_ref())
        })
    }

    pub(super) fn creates_scene_immediately(&self, cx: &App) -> bool {
        self.draft_folder_in_active_book(cx).is_some_and(|folder| crate::manuscript::single_scene_template(&self.project, &folder))
    }

    pub(super) fn on_new_scene(&mut self, _: &NewScene, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(folder) = self.draft_folder_in_active_book(cx) {
            let title = self
                .project
                .structure
                .section(&folder)
                .map_or_else(|| longhand_core::scene::UNTITLED.to_owned(), |s| s.title.clone());
            let near = folder.clone();
            self.pick_new_template(Kind::Scene, Some(&near), window, cx, move |ws, choice, window, cx| {
                let pov = ws.project.initial_pov(&folder, choice.as_ref());
                let result = ws.project.create_document(longhand_core::structure::SectionRole::Scene,
                    &title, Some(&folder), None, "", |meta| { meta.template = choice; meta.pov = pov; });
                ws.created_document(result, window, cx);
            });
            return;
        }
        self.add_in_manuscript(super::items::NewItem::Scene, window, cx);
    }

    pub(super) fn on_rename(&mut self, _: &RenameItem, window: &mut Window, cx: &mut Context<Self>) {
        match self.target(cx) {
            Some(BinderRef::Document(id)) => {
                let Some(scene) = self.project.document(&id) else { return };
                let meta = self.pane.pending_meta.get(&id).unwrap_or(scene.meta());
                let title = crate::scene_title::field_text(&meta.title).to_owned();
                let word = self
                    .project
                    .document_level(&id)
                    .map_or_else(|| "scene".to_owned(), |l| l.lower());
                self.prompt(format!("Rename {word}"), "Title (optional)", title, "Rename", move |this, title, _, cx| {
                    this.save_now(cx);
                    this.project.rename_document(&id, crate::scene_title::stored(&title)).map_err(|e| e.to_string())?;
                    this.structure_changed(cx);
                    Ok(())
                }, window, cx);
            }
            Some(BinderRef::Section(id)) => self.rename_section(id, window, cx),
            Some(BinderRef::Entity(id)) => self.rename_entity(id, window, cx),
            Some(BinderRef::EntityType(id)) => {
                // The type editor has the name fields.
                self.open_entity_type(id, true, window, cx);
            }
            Some(BinderRef::Event(id)) => self.rename_entity(id, window, cx),
            Some(BinderRef::Fact(id)) => self.rename_record(RecordKind::Fact, id, window, cx),
            Some(BinderRef::Thread(id)) => self.rename_record(RecordKind::Thread, id, window, cx),
            Some(BinderRef::Calendar(id)) => self.rename_calendar(id, window, cx),
            Some(BinderRef::Note(path) | BinderRef::NoteFolder(path)) => self.rename_note(path, window, cx),
            Some(BinderRef::Research(path) | BinderRef::ResearchFolder(path)) => {
                if let Some(path) = longhand_core::note::NotePath::page_path(&path) { self.rename_note(path, window, cx); }
            }
            _ => {}
        }
    }

    pub(super) fn on_change_id(&mut self, _: &ChangeItemId, window: &mut Window, cx: &mut Context<Self>) {
        let parse = |s: &str| Slug::new(s.trim()).map_err(|e| e.to_string());
        match self.target(cx) {
            Some(BinderRef::Document(id)) => {
                let detail = "Scene ID (lowercase letters, digits and hyphens; also the file name)";
                self.prompt("Change scene ID", detail, id.to_string(), "Change ID", move |this, new, _, cx| {
                    let new = parse(&new)?;
                    this.change_document_id(&id, &new, cx).map_err(|e| e.to_string())
                }, window, cx);
            }
            Some(BinderRef::Section(id)) => self.change_section_id(id, window, cx),
            Some(BinderRef::Entity(id)) => self.change_entity_id(id, window, cx),
            Some(BinderRef::Event(id)) => self.change_entity_id(id, window, cx),
            Some(BinderRef::Fact(id)) => self.change_record_id(RecordKind::Fact, id, window, cx),
            Some(BinderRef::Thread(id)) => self.change_record_id(RecordKind::Thread, id, window, cx),
            Some(BinderRef::Calendar(id)) => self.change_calendar_id(id, window, cx),
            _ => {}
        }
    }

    pub(super) fn change_document_id(&mut self, id: &Slug, new: &Slug, cx: &mut Context<Self>) -> longhand_core::Result<()> {
        self.before_rename(cx)?;
        self.project.change_document_id(id, new)?;
        if let Some(open) = &mut self.pane.open
            && open.target == BinderRef::Document(id.clone())
        {
            open.target = BinderRef::Document(new.clone());
        }
        self.documents_moved(|item| (item == &BinderRef::Document(id.clone())).then(|| BinderRef::Document(new.clone())));
        self.inspector_dirty = true;
        self.persist_ui_state(cx);
        self.structure_changed(cx);
        self.select_in_binder(&BinderRef::Document(new.clone()), cx);
        self.commit_id_change(id, &BinderRef::Document(new.clone()), cx);
        Ok(())
    }

    pub(super) fn on_move_up(&mut self, _: &MoveItemUp, window: &mut Window, cx: &mut Context<Self>) {
        self.step(true, window, cx);
    }

    pub(super) fn on_move_down(&mut self, _: &MoveItemDown, window: &mut Window, cx: &mut Context<Self>) {
        self.step(false, window, cx);
    }

    fn step(&mut self, up: bool, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(selection) = self.planning_selection(window, cx) {
            let Some((item, siblings)) = selection else { return };
            let Some(target) = siblings.neighbor(up) else { return };
            self.move_block(&item, &siblings, target, !up, window, cx);
            return;
        }
        let Some(item) = self.target(cx) else { return };
        let mut order = self.project.structure.clone();
        let moved = if let BinderRef::Document(id) = &item {
            order.step_document(id, up, self.project.levels())
        } else if let BinderRef::Section(id) = &item {
            order.step_section(id, up, self.project.levels())
        } else {
            return;
        };
        if moved {
            self.preview_move(&item, Ok(order), window, cx);
        }
    }

    pub(super) fn on_delete(&mut self, _: &DeleteItem, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(item) = self.target(cx).filter(|item| self.can_delete(item)) {
            self.ask_to_delete(item, window, cx);
        }
    }

    /// All binder deletions offer the same way back. Keep the target in the
    /// callback because the selection can change while the dialog is open.
    pub(super) fn confirm_delete(
        title: String,
        description: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
        delete: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + Clone + 'static,
    ) {
        let this = cx.entity().downgrade();
        let description = format!("{description} Use Undo in the status bar to restore it.");
        window.open_alert_dialog(cx, move |alert, _, _| {
            let (this, delete) = (this.clone(), delete.clone());
            alert
                .confirm()
                .title(title.clone())
                .description(description.clone())
                .ok_text("Delete")
                .ok_variant(ButtonVariant::Danger)
                .on_ok(move |_, window, cx| {
                    // Return focus immediately so Ctrl+Z works even during
                    // the dialog's exit animation. Don't close it twice.
                    window.close_dialog(cx);
                    this.update(cx, |ws, cx| delete(ws, window, cx)).ok(); // gone with its window
                    false
                })
        });
    }

    /// Ask whether to delete `item`, then delete it. If it has edits that
    /// can't be saved, which the history wouldn't have, ask about those first.
    pub(super) fn ask_to_delete(&mut self, item: BinderRef, window: &mut Window, cx: &mut Context<Self>) {
        if !self.save_to_delete(&item, cx) {
            let this = cx.entity().downgrade();
            // Once the dialog that asks has closed: closing it closes
            // whichever is on top.
            let then = move |window: &mut Window, cx: &mut App| {
                window.defer(cx, move |window, cx| {
                    this.update(cx, |this, cx| this.ask_to_delete(item, window, cx)).ok();
                });
            };
            return self.ask_to_leave(then, window, cx);
        }
        match item {
            BinderRef::Document(id) => {
                let live_prose = match self.pane.open.as_ref().map(|open| (&open.target, &open.doc)) {
                    Some((BinderRef::Document(open), Doc::Document(editor))) if open == &id => Some(editor.read(cx).text(cx)),
                    _ => None,
                };
                if self.project.is_blank_document(&id, self.pane.pending_meta.get(&id), live_prose.as_deref()) {
                    return self.delete_document(&id, cx);
                }
                let title = format!("Delete the scene “{}”?", self.document_label(&id));
                let detail = "Longhand saves the scene and its annotations in project history before removing them.";
                Self::confirm_delete(title, detail, window, cx, move |ws, _, cx| ws.delete_document(&id, cx));
            }
            BinderRef::Section(id) => {
                if self.project.is_blank_section(&id) {
                    return self.delete_section_now(&id, cx);
                }
                self.ask_to_delete_section(id, window, cx);
            }
            BinderRef::Entity(id) => self.delete_entity(id, window, cx),
            BinderRef::EntityType(id) => self.delete_entity_type(id, window, cx),
            BinderRef::Event(id) => self.delete_entity(id, window, cx),
            BinderRef::Fact(id) => self.delete_record(RecordKind::Fact, id, window, cx),
            BinderRef::Thread(id) => self.delete_record(RecordKind::Thread, id, window, cx),
            BinderRef::Calendar(id) => self.delete_calendar(id, window, cx),
            BinderRef::Issue(id) => self.ask_to_delete_issue(id, window, cx),
            BinderRef::Note(path) | BinderRef::NoteFolder(path) => self.ask_to_delete_note(path, window, cx),
            BinderRef::Research(path) => self.ask_to_remove_research(path, false, window, cx),
            BinderRef::ResearchFolder(path) => self.ask_to_remove_research(path, true, window, cx),
            // Nothing that can be deleted.
            | BinderRef::Group(_) | BinderRef::View(_) | BinderRef::Manuscript(_) | BinderRef::Manual | BinderRef::Settings | BinderRef::History | BinderRef::Import => {}
        }
    }

    pub(super) fn delete_document(&mut self, id: &Slug, cx: &mut Context<Self>) {
        // Checkpoint first so History can restore the document.
        let Some(change) = self.commit_before_deleting(&BinderRef::Document(id.clone()), cx) else { return };
        if self.open_document_id() == Some(id) {
            self.close_open(cx);
        }
        match self.project.delete_document(id) {
            Ok(()) => {
                self.structure_changed(cx);
                self.record_change(change, cx);
            }
            Err(e) => self.report_error(e, cx),
        }
    }

    /// After any change to the manuscript's structure or titles.
    pub(super) fn structure_changed(&mut self, cx: &mut Context<Self>) {
        self.clear_story_cache();
        self.language_changed(cx);
        self.notice = None;
        self.refresh_sheet_targets(cx);
        // Close the folder view if the folder is gone.
        if let Some(section @ BinderRef::Section(_)) = self.pane.target()
            && !self.exists(section)
        {
            self.close_open(cx);
        }
        self.inspector_dirty = true;
        self.review_dirty = true;
        self.update_stale(cx);
        self.refresh_binder(cx);
        self.refresh_open_view(cx);
        self.refresh_progress(cx);
        self.schedule_commit(cx);
    }
}

impl Workspace {
    fn card_section(&self, item: &ItemRef) -> Option<Slug> {
        let order = &self.project.structure;
        match item {
            ItemRef::Document(id) => Some(order.section_of(id)?.id.clone()),
            ItemRef::Section(id) => Some(order.section(id)?.id.clone()),
        }
    }

    fn siblings(&self, scope: Option<&Slug>, sources: &[ItemRef]) -> Option<Siblings> {
        let order = &self.project.structure;
        let children = order.direct_children(scope).into_iter()
            .filter_map(|ix| order.sections.get(ix).map(|section| section.id.clone())).collect();
        let sources = sources.iter().map(|item| self.card_section(item)).collect::<Option<Vec<_>>>()?;
        Siblings::new(children, &sources)
    }

    /// A focused planning pane owns the move even when there is no eligible row.
    fn planning_selection(&self, window: &Window, cx: &App) -> Option<Option<(BinderRef, Siblings)>> {
        if self.context_row.is_some() { return None }
        let doc = self.manuscript()?;
        let sources = match doc {
            ManuscriptDoc::Corkboard(board) if board.read(cx).focus_handle(cx).is_focused(window) => {
                board.read(cx).move_sources()
            }
            ManuscriptDoc::Outline(outline) if outline.read(cx).focus_handle(cx).is_focused(window) => {
                outline.read(cx).move_sources()
            }
            ManuscriptDoc::Corkboard(_) | ManuscriptDoc::Outline(_) | ManuscriptDoc::Reading(_) | ManuscriptDoc::Threads(_) => return None,
        };
        Some(sources.and_then(|sources| {
            let id = self.card_section(sources.first()?)?;
            let parent = self.project.structure.section(&id)?.parent.as_ref();
            Some((doc.selected(cx)?, self.siblings(parent, &sources)?))
        }))
    }

    pub(super) fn can_step_planning(&self, up: bool, window: &Window, cx: &App) -> Option<bool> {
        self.planning_selection(window, cx)
            .map(|selection| selection.is_some_and(|(_, siblings)| siblings.neighbor(up).is_some()))
    }

    pub(super) fn reorder_cards(&mut self, movement: &CardMove, window: &mut Window, cx: &mut Context<Self>) {
        let Some(doc) = self.manuscript() else { return };
        let valid = match doc {
            ManuscriptDoc::Corkboard(board) => board.read(cx).can_reorder(movement),
            ManuscriptDoc::Outline(outline) => outline.read(cx).can_reorder(movement),
            ManuscriptDoc::Reading(_) | ManuscriptDoc::Threads(_) => false,
        };
        if !valid { return }
        let Some(siblings) = self.siblings(movement.parent.as_ref(), &movement.sources) else { return };
        let Some(target) = self.card_section(&movement.target) else { return };
        if !siblings.changes(&target, movement.after) { return }
        let Some(source) = movement.sources.first() else { return };
        let item = doc.selected(cx).filter(|item| movement.sources.iter().any(|s| s.to_binder() == *item))
            .unwrap_or_else(|| source.to_binder());
        self.move_block(&item, &siblings, &target, movement.after, window, cx);
    }

    fn move_block(&mut self, item: &BinderRef, siblings: &Siblings, target: &Slug, after: bool, window: &mut Window, cx: &mut Context<Self>) {
        let mut order = self.project.structure.clone();
        let mut moving = siblings.moving.iter();
        let proposed = (|| {
            while let Some(id) = if after { moving.next_back() } else { moving.next() } {
                order.move_section_beside(id, target, after, self.project.levels())?;
            }
            Ok(order)
        })();
        self.preview_move(item, proposed, window, cx);
    }
}
