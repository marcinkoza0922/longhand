//! The story bible in the workspace: entity sheets, entity types and the
//! inspector (`docs/design/file-formats/entity-sheets.md`,
//! `docs/design/ui/README.md#layout`).

use gpui_kit::component::WindowExt as _;
use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::entity::{Provenance, Reference};
use longhand_core::story::RecordKind;

use super::{
    Doc, EditEntityType, MarkConfirmed, NewEntity, NewEntityType, OpenDoc, SaveState, Workspace,
};
use crate::binder::BinderRef;
use crate::inspector::{EntityInfo, InspectorEvent, SceneInfo, Subject};
use crate::picker::{Picker, PickerItem};
use crate::sheet::{EntitySheet, EntitySheetEvent};
use crate::type_editor::{TypeEditor, TypeEditorEvent};

impl Workspace {
    // ---- Opening --------------------------------------------------------

    pub(super) fn open_entity(&mut self, id: Slug, focus: bool, window: &mut Window, cx: &mut Context<Self>) {
        let target = BinderRef::Entity(id.clone());
        if self.is_open(&target) {
            return;
        }
        self.save_now(cx);
        let Some(entity) = self.project.entity(&id) else { return };
        let (meta, prose) = (entity.meta().clone(), entity.prose().to_owned());
        let ty = self.project.entity_type(&meta.kind).cloned();
        let (cards, view, links) = (self.cards.clone(), self.view_mode, self.links(Some(id.clone())));
        let checker = self.checker.clone();
        let sheet = cx.new(|cx| {
            let sheet = EntitySheet::new(meta, &prose, ty, cards, view, window, cx);
            sheet.body().update(cx, |body, cx| {
                body.set_links(Some(links), cx);
                body.set_checker(checker, cx);
            });
            sheet
        });
        let subscription = cx.subscribe_in(&sheet, window, |this, _, event, window, cx| match event {
            EntitySheetEvent::Changed => this.schedule_save(window, cx),
            EntitySheetEvent::SelectionChanged => cx.notify(),
            EntitySheetEvent::OpenEntity(id) => this.open_entity(id.clone(), true, window, cx),
            EntitySheetEvent::AddToDictionary(word) => this.add_to_dictionary(word, cx),
            EntitySheetEvent::MarkUpToDate(id) => {
                this.mark_up_to_date(longhand_core::story::RecordRef::Entity(id.clone()), cx)
            }
        });
        if focus {
            sheet.update(cx, |sheet, cx| sheet.focus(window, cx));
        }
        self.set_open(OpenDoc { target, doc: Doc::Entity(sheet), _subscription: subscription }, cx);
    }

    pub(super) fn open_entity_type(&mut self, id: Slug, focus: bool, window: &mut Window, cx: &mut Context<Self>) {
        let target = BinderRef::EntityType(id.clone());
        if self.is_open(&target) {
            if focus {
                self.on_focus_editor(&super::FocusEditor, window, cx);
            }
            return;
        }
        self.save_now(cx);
        let Some(ty) = self.project.entity_type(&id).cloned() else { return };
        let count = self.project.entities_of(&id).len();
        let types = self.type_names();
        let editor = cx.new(|cx| {
            let mut editor = TypeEditor::new(id, ty, count, window, cx);
            editor.set_types(types, cx);
            editor
        });
        let subscription = cx.subscribe_in(&editor, window, |this, _, event, window, cx| match event {
            TypeEditorEvent::Changed => this.schedule_save(window, cx),
        });
        if focus {
            editor.update(cx, |editor, cx| editor.focus(window, cx));
        }
        self.set_open(OpenDoc { target, doc: Doc::Type(editor), _subscription: subscription }, cx);
    }

    /// Entity types as `(id, name)`, for reference targets.
    pub(super) fn type_names(&self) -> Vec<(Slug, String)> {
        self.project.entity_types().map(|(id, ty)| (id.clone(), ty.name.clone())).collect()
    }

    /// Open the entity sheet again from the project, after a change made
    /// outside it (an id refactor) left its form out of date.
    fn reopen_sheet(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(BinderRef::Entity(id)) = self.open.as_ref().map(|open| open.target.clone()) else { return };
        let cursor = self.prose_editor(cx).map_or(0, |editor| editor.read(cx).cursor(cx));
        self.close_open(cx);
        if self.project.entity(&id).is_some() {
            self.open_entity(id, false, window, cx);
            if let Some(editor) = self.prose_editor(cx) {
                editor.update(cx, |editor, cx| editor.set_cursor(cursor, window, cx));
            }
        }
    }

    /// The entity the bible actions apply to: the binder's selection, or
    /// the open sheet.
    fn target_entity(&self, cx: &App) -> Option<Slug> {
        match self.target(cx) {
            Some(BinderRef::Entity(id)) => Some(id),
            _ => match self.open.as_ref().map(|open| &open.target) {
                Some(BinderRef::Entity(id)) => Some(id.clone()),
                _ => None,
            },
        }
    }

    /// The entity type the bible actions apply to.
    fn target_type(&self, cx: &App) -> Option<Slug> {
        let of_entity = |id: &Slug| self.project.entity(id).map(|e| e.meta().kind.clone());
        match self.target(cx) {
            Some(BinderRef::EntityType(id)) => Some(id),
            Some(BinderRef::Entity(id)) => of_entity(&id),
            _ => match self.open.as_ref().map(|open| &open.target) {
                Some(BinderRef::Entity(id)) => of_entity(id),
                Some(BinderRef::EntityType(id)) => Some(id.clone()),
                _ => None,
            },
        }
    }

    // ---- Creating -------------------------------------------------------

    pub(super) fn on_new_entity(&mut self, _: &NewEntity, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(kind) = self.target_type(cx) {
            return self.ask_entity_name(kind, window, cx);
        }
        // Nothing says which type: ask.
        let (types, items): (Vec<Slug>, Vec<PickerItem>) = self
            .project
            .entity_types()
            .map(|(id, ty)| (id.clone(), PickerItem::new(ty.name.clone())))
            .unzip();
        if types.is_empty() {
            return self.report("Create an entity type first (New entity type…).".into(), cx);
        }
        let this = cx.entity().downgrade();
        Picker::open(
            "New entity of type…",
            items,
            move |ix, window, cx| {
                let kind = types[ix].clone();
                this.update(cx, |ws, cx| ws.ask_entity_name(kind, window, cx)).ok();
            },
            window,
            cx,
        );
    }

    fn ask_entity_name(&mut self, kind: Slug, window: &mut Window, cx: &mut Context<Self>) {
        let type_name = self.project.entity_type(&kind).map_or(kind.to_string(), |t| t.name.to_lowercase());
        let title = format!("New {type_name}");
        self.prompt(title, "Name", String::new(), "Create", move |this, name, window, cx| {
            let id = this.project.create_entity(&kind, name.trim()).map_err(|e| e.to_string())?;
            this.bible_changed(cx);
            this.schedule_commit(cx);
            this.open_entity(id, false, window, cx);
            // After the dialog has closed and put focus back.
            cx.spawn_in(window, async move |this, cx| {
                this.update_in(cx, |this, window, cx| {
                    if let Some(Doc::Entity(sheet)) = this.open.as_ref().map(|open| &open.doc) {
                        sheet.update(cx, |sheet, cx| sheet.focus(window, cx));
                    }
                })
                .ok();
            })
            .detach();
            Ok(())
        }, window, cx);
    }

    pub(super) fn on_new_entity_type(&mut self, _: &NewEntityType, window: &mut Window, cx: &mut Context<Self>) {
        let detail = "Name, singular (for example “Ship” or “Spell”)";
        self.prompt("New entity type", detail, String::new(), "Create", |this, name, window, cx| {
            let id = this.project.create_entity_type(name.trim()).map_err(|e| e.to_string())?;
            this.bible_changed(cx);
            this.schedule_commit(cx);
            this.open_entity_type(id, false, window, cx);
            cx.spawn_in(window, async move |this, cx| {
                this.update_in(cx, |this, window, cx| this.on_focus_editor(&super::FocusEditor, window, cx)).ok();
            })
            .detach();
            Ok(())
        }, window, cx);
    }

    pub(super) fn on_edit_entity_type(&mut self, _: &EditEntityType, window: &mut Window, cx: &mut Context<Self>) {
        match self.target_type(cx) {
            Some(kind) => self.open_entity_type(kind, true, window, cx),
            None => self.report("Select an entity or an entity type.".into(), cx),
        }
    }

    // ---- Changing -------------------------------------------------------

    pub(super) fn on_mark_confirmed(&mut self, _: &MarkConfirmed, _: &mut Window, cx: &mut Context<Self>) {
        match self.target(cx) {
            Some(BinderRef::Event(id)) => return self.mark_record_reviewed(RecordKind::Event, id, cx),
            Some(BinderRef::Fact(id)) => return self.mark_record_reviewed(RecordKind::Fact, id, cx),
            Some(BinderRef::Thread(id)) => return self.mark_record_reviewed(RecordKind::Thread, id, cx),
            _ => {}
        }
        let Some(id) = self.target_entity(cx) else {
            return self.report("Select an entity, event, fact or thread to mark as reviewed.".into(), cx);
        };
        let Some(current) = self.project.entity(&id).map(|e| e.meta().provenance) else { return };
        if current != Provenance::Agent {
            return self.report(format!("Nothing to confirm: {}.", current.label().to_lowercase()).into(), cx);
        }
        self.save_now(cx);
        match self.project.set_entity_provenance(&id, Provenance::Confirmed) {
            Ok(()) => {
                if let Some(Doc::Entity(sheet)) = self.open.as_ref().map(|open| &open.doc)
                    && sheet.read(cx).id() == &id
                {
                    sheet.update(cx, |sheet, cx| sheet.set_provenance(Provenance::Confirmed, cx));
                }
                self.notice = None;
                self.inspector_dirty = true;
                self.schedule_commit(cx);
                cx.notify();
            }
            Err(e) => self.report_error(e, cx),
        }
    }

    pub(super) fn rename_entity(&mut self, id: Slug, window: &mut Window, cx: &mut Context<Self>) {
        // An open sheet has the name field; editing it there keeps one
        // source of truth.
        if let Some(Doc::Entity(sheet)) = self.open.as_ref().map(|open| &open.doc)
            && sheet.read(cx).id() == &id
        {
            return sheet.update(cx, |sheet, cx| sheet.focus_name(window, cx));
        }
        let Some(name) = self.project.entity(&id).map(|e| e.meta().name.clone()) else { return };
        self.prompt("Rename entity", "Name", name, "Rename", move |this, name, _, cx| {
            let name = name.trim();
            if name.is_empty() {
                return Err("An entity needs a name.".into());
            }
            let entity = this.project.entity(&id).ok_or("The entity no longer exists.")?;
            let (mut meta, prose) = (entity.meta().clone(), entity.prose().to_owned());
            meta.name = name.to_owned();
            this.project.save_entity(meta, &prose).map_err(|e| e.to_string())?;
            this.bible_changed(cx);
            this.schedule_commit(cx);
            Ok(())
        }, window, cx);
    }

    pub(super) fn change_entity_id(&mut self, id: Slug, window: &mut Window, cx: &mut Context<Self>) {
        let detail = "Entity ID (lowercase letters, digits and hyphens; also the file name). \
                      Scenes and entities that refer to it are updated.";
        self.prompt("Change entity ID", detail, id.to_string(), "Change ID", move |this, new, window, cx| {
            let new = Slug::new(new.trim()).map_err(|e| e.to_string())?;
            this.save_now(cx);
            this.project.change_entity_id(&id, &new).map_err(|e| e.to_string())?;
            if let Some(open) = &mut this.open
                && open.target == BinderRef::Entity(id.clone())
            {
                open.target = BinderRef::Entity(new.clone());
            }
            // References in the open sheet's form changed on disk.
            this.reopen_sheet(window, cx);
            this.bible_changed(cx);
            this.select_in_binder(&BinderRef::Entity(new), cx);
            this.schedule_commit(cx);
            Ok(())
        }, window, cx);
    }

    pub(super) fn change_entity_type_id(&mut self, id: Slug, window: &mut Window, cx: &mut Context<Self>) {
        let detail = "Type ID (lowercase letters, digits and hyphens; also the file name). \
                      Its entities are updated.";
        self.prompt("Change entity type ID", detail, id.to_string(), "Change ID", move |this, new, window, cx| {
            let new = Slug::new(new.trim()).map_err(|e| e.to_string())?;
            this.save_now(cx);
            this.project.change_entity_type_id(&id, &new).map_err(|e| e.to_string())?;
            if let Some(open) = &mut this.open
                && open.target == BinderRef::EntityType(id.clone())
            {
                open.target = BinderRef::EntityType(new.clone());
                if let Doc::Type(editor) = &open.doc {
                    editor.update(cx, |editor, cx| editor.set_id(new.clone(), cx));
                }
            }
            this.reopen_sheet(window, cx);
            this.bible_changed(cx);
            this.select_in_binder(&BinderRef::EntityType(new), cx);
            this.schedule_commit(cx);
            Ok(())
        }, window, cx);
    }

    // ---- Deleting -------------------------------------------------------

    pub(super) fn delete_entity(&mut self, id: Slug, window: &mut Window, cx: &mut Context<Self>) {
        let Some(name) = self.project.entity(&id).map(|e| e.meta().name.clone()) else { return };
        let references = self.project.references_to(&id).len();
        let mut description = "Its file is removed from the project folder. A snapshot is committed first, \
                               so it stays in the project's history and can be restored."
            .to_owned();
        match references {
            0 => {}
            1 => description.push_str(" One scene or entity refers to it; that reference will point nowhere."),
            n => description.push_str(&format!(" {n} references to it will point nowhere.")),
        }
        let this = cx.entity().downgrade();
        window.open_alert_dialog(cx, move |alert, _, _| {
            let (this, id) = (this.clone(), id.clone());
            alert
                .confirm()
                .title(format!("Delete “{name}”?"))
                .description(description.clone())
                .ok_text("Delete")
                .on_ok(move |_, window, cx| {
                    this.update(cx, |this, cx| {
                        this.commit_blocking(None, cx);
                        if this.is_open(&BinderRef::Entity(id.clone())) {
                            this.close_open(cx);
                        }
                        match this.project.delete_entity(&id) {
                            Ok(()) => {
                                this.reopen_sheet(window, cx);
                                this.bible_changed(cx);
                                this.schedule_commit(cx);
                            }
                            Err(e) => this.report_error(e, cx),
                        }
                    })
                    .ok();
                    true
                })
        });
    }

    pub(super) fn delete_entity_type(&mut self, id: Slug, window: &mut Window, cx: &mut Context<Self>) {
        let Some(name) = self.project.entity_type(&id).map(|t| t.name.clone()) else { return };
        let count = self.project.entities_of(&id).len();
        if count > 0 {
            let plural = if count == 1 { "entity" } else { "entities" };
            return self.report(format!("“{name}” still has {count} {plural}; delete them first.").into(), cx);
        }
        let this = cx.entity().downgrade();
        window.open_alert_dialog(cx, move |alert, _, _| {
            let (this, id) = (this.clone(), id.clone());
            alert
                .confirm()
                .title(format!("Delete the entity type “{name}”?"))
                .description("It has no entities. A snapshot is committed first, so it can be restored.")
                .ok_text("Delete")
                .on_ok(move |_, _, cx| {
                    this.update(cx, |this, cx| {
                        this.commit_blocking(None, cx);
                        if this.is_open(&BinderRef::EntityType(id.clone())) {
                            this.close_open(cx);
                        }
                        match this.project.delete_entity_type(&id) {
                            Ok(()) => {
                                this.bible_changed(cx);
                                this.schedule_commit(cx);
                            }
                            Err(e) => this.report_error(e, cx),
                        }
                    })
                    .ok();
                    true
                })
        });
    }

    // ---- Inspector ------------------------------------------------------

    /// Show the open item's context in the inspector, or the item selected
    /// in the open story view.
    pub(super) fn refresh_inspector(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.inspector_dirty = false;
        let subject = match self.inspected() {
            Some(BinderRef::Scene(id)) => self.scene_info(&id, cx).map_or(Subject::None, Subject::Scene),
            Some(BinderRef::Entity(id)) if self.project.entity(&id).is_some() => Subject::Entity(self.entity_info(&id)),
            Some(target @ (BinderRef::Event(_) | BinderRef::Fact(_) | BinderRef::Thread(_))) => {
                self.record_info(&target).map_or(Subject::None, Subject::Record)
            }
            _ => Subject::None,
        };
        let cards = self.cards.clone();
        let annotations = self.annotation_list(cx);
        self.inspector.update(cx, |inspector, cx| {
            inspector.set_subject(subject, cards, window, cx);
            inspector.set_annotations(annotations, cx);
        });
    }

    pub(super) fn scene_info(&self, id: &Slug, cx: &App) -> Option<SceneInfo> {
        let scene = self.project.scene(id)?;
        let words = match self.open.as_ref().map(|open| (&open.target, &open.doc)) {
            Some((BinderRef::Scene(open), Doc::Scene(editor))) if open == id => editor.read(cx).words(),
            _ => self.project.scene_word_count(id),
        };
        // Edits not written yet are what the writer sees.
        let meta = match &self.pending_meta {
            Some(meta) if &meta.id == id => meta.clone(),
            _ => scene.meta().clone(),
        };
        let story = self.scene_story(id, &meta);
        // Ambiguous names, grouped by name, in the order they first occur.
        let linker = self.project.linker();
        let mut ambiguous: Vec<(String, Vec<Slug>, usize)> = Vec::new();
        let overrides = self.project.annotations(id).link_overrides();
        for found in linker.find_ambiguous_with(scene.prose(), &overrides) {
            let name = &linker.ambiguous()[found.name];
            match ambiguous.iter_mut().find(|(n, _, _)| n == &name.name) {
                Some((_, _, count)) => *count += 1,
                None => ambiguous.push((name.name.clone(), name.entities.clone(), 1)),
            }
        }
        Some(SceneInfo {
            meta,
            chapter: self.project.structure.chapter_of(id).map(|c| c.title.clone()),
            words,
            mentions: self.project.mentions().entities_in(id),
            ambiguous,
            time: story.time,
            threads: story.threads,
            event_threads: story.event_threads,
            depicted: story.depicted,
            based_on: story.based_on,
            scenes: story.scenes,
        })
    }

    pub(super) fn entity_info(&self, id: &Slug) -> EntityInfo {
        let structure = &self.project.structure;
        let mut mentioned_in = self.project.mentions().scenes_mentioning(id);
        // Reading order; unplaced scenes last.
        mentioned_in.sort_by_key(|(scene, _)| structure.position(scene).unwrap_or((usize::MAX, usize::MAX)));
        let mentioned_in = mentioned_in.into_iter().map(|(scene, n)| { let title = self.scene_title(&scene); (scene, title, n) }).collect();
        let mut referenced_by: Vec<_> = self
            .project
            .references_to(id)
            .into_iter()
            .map(|reference| match reference {
                Reference::ScenePov(scene) => {
                    let label = format!("POV of {}", self.scene_title(&scene));
                    (BinderRef::Scene(scene), label, String::new())
                }
                Reference::EntityField { entity, field } => {
                    let name = self.project.entity(&entity).map_or(entity.to_string(), |e| e.meta().name.clone());
                    (BinderRef::Entity(entity), format!("{} of {name}", field.replace('_', " ")), String::new())
                }
            })
            .collect();
        let target = longhand_core::project::StoryTarget::Entity(id.clone());
        referenced_by.extend(self.story_references(&target));
        let stale = self.stale_scenes(&longhand_core::story::RecordRef::Entity(id.clone()));
        EntityInfo { id: id.clone(), mentioned_in, referenced_by, stale }
    }

    /// Write scene metadata edited in the inspector. Part of saving. Times
    /// and threads change the story, so the views follow.
    pub(super) fn save_pending_meta(&mut self, cx: &mut Context<Self>) {
        let Some(meta) = self.pending_meta.take() else { return };
        if self.inspected_scene().as_ref() != Some(&meta.id) {
            return;
        }
        match self.project.set_scene_meta(meta) {
            Ok(()) => self.story_changed(cx),
            Err(longhand_core::Error::ChangedOnDisk(_)) => self.save_state = SaveState::Conflict,
            Err(e) => self.save_state = SaveState::Failed(e.to_string().into()),
        }
    }

    pub(super) fn on_inspector_event(
        &mut self,
        _: &Entity<crate::inspector::Inspector>,
        event: &InspectorEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            InspectorEvent::SceneMetaChanged(meta) => {
                if self.inspected_scene().as_ref() == Some(&meta.id) {
                    // A new time is resolved at once, beside the field.
                    let before = match &self.pending_meta {
                        Some(pending) if pending.id == meta.id => pending.time.clone(),
                        _ => self.project.scene(&meta.id).and_then(|s| s.meta().time.clone()),
                    };
                    if before != meta.time {
                        self.inspector_dirty = true;
                    }
                    // Every keystroke sends one; write after a pause, like prose.
                    self.pending_meta = Some(meta.clone());
                    self.schedule_save(window, cx);
                }
            }
            InspectorEvent::MarkUpToDate(target) => {
                if let Some(record) = super::story_info::record_ref(target) {
                    self.mark_up_to_date(record, cx);
                }
            }
            InspectorEvent::Open(target) => self.go_to(target.clone(), window, cx),
            InspectorEvent::Annotation(request) => self.on_annotation_request(request, window, cx),
        }
    }
}
