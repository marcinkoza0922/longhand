//! The Codex in the workspace: entity sheets and entity types
//! (`docs/design/file-formats/entity-sheets.md`). The inspector, which shows
//! entities beside the prose, is `inspector`.

use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::entity::Provenance;
use longhand_core::story::RecordKind;

use super::{
    Doc, EditEntityType, MarkConfirmed, NewEntity, NewEntityType, OpenDoc, Workspace,
};
use crate::binder::{BinderRef, CODEX};
use crate::sheet::{EntitySheet, EntitySheetEvent};
use crate::type_editor::TypeUsage;

mod delete_entity;
mod delete_type;
mod subtypes;

fn has_appearance_field(ty: Option<&longhand_core::entity::EntityType>) -> bool {
    ty.is_some_and(|ty| {
        ty.fields.iter().any(|f| {
            matches!(f.kind, longhand_core::entity::FieldKind::Appearance | longhand_core::entity::FieldKind::AppearanceTable)
        })
    })
}

impl Workspace {
    // ---- Opening --------------------------------------------------------

    pub(super) fn open_entity(&mut self, id: Slug, focus: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.visit_entity(id, super::open::Arrival::Remember(focus), window, cx);
    }

    pub(super) fn visit_entity(&mut self, id: Slug, arrival: super::open::Arrival, window: &mut Window, cx: &mut Context<Self>) {
        let target = BinderRef::Entity(id.clone());
        let again = id.clone();
        if !self.prepare_visit(&target, &arrival, move |this, arrival, window, cx| {
            this.visit_entity(again, arrival, window, cx);
        }, window, cx) {
            return;
        }
        let Some(entity) = self.project.entity(&id) else { return };
        let (meta, prose) = (entity.meta().clone(), entity.prose().to_owned());
        let ty = self.project.resolved_entity_type(&meta.kind);
        let (cards, links) = (self.cards.clone(), self.links(Some(id.clone())));
        let checker = self.checker.clone();
        let has_appearance = has_appearance_field(ty.as_ref());
        let story_cache = self.story_cache();
        let sheet = cx.new(|cx| {
            let mut sheet = EntitySheet::new(
                meta,
                &prose,
                ty,
                cards,
                |body, cx| {
                    body.set_links(Some(links), cx);
                    body.set_has_languages(self.language_field().is_some());
                    if let Some(notes) = self.project.entry_annotations(&id) {
                        body.set_ignored(notes.ignored().to_vec(), cx);
                    }
                    body.set_checker(checker, cx);
                },
                window,
                cx,
            );
            sheet.update_targets(&self.project, cx);
            sheet.set_type_family(&self.project, window, cx);
            sheet.set_knowledge(
                crate::sheet::SheetKnowledge::build_with(
                    &self.project,
                    &id,
                    None,
                    &story_cache.timeline,
                    &story_cache.reading,
                ),
                cx,
            );
            sheet.set_travel(
                crate::sheet::SheetTravel::build_with(
                    &self.project,
                    &id,
                    None,
                    &story_cache.timeline,
                    &story_cache.reading,
                ),
                cx,
            );
            if has_appearance {
                let appearance_meta = sheet.meta(cx);
                sheet.set_appearance_table(self.project.appearance_table_for_entity(&appearance_meta), cx);
            }
            sheet.set_review_counts(Default::default(),cx);
            sheet.set_view_mode(cx);
            sheet
        });
        let subscription = cx.subscribe_in(&sheet, window, |this, sheet, event, window, cx| {
            if event.is_request() {
                this.lead_from(sheet.entity_id(), window, cx);
            }
            match event {
                EntitySheetEvent::ReviewMark(mark)=>this.review_mark(mark,window,cx),
                EntitySheetEvent::Review(field)=>this.show_entry_review(field.clone(),window,cx),
                EntitySheetEvent::Feedback(action,key)=>{this.entry_feedback(*action,Some(key.clone()),window,cx);}
                EntitySheetEvent::Issue(request)=>this.on_issue_request(request,window,cx),
                EntitySheetEvent::FeedbackChanged=>this.review_changed(cx),
                EntitySheetEvent::Changed => {
                    this.invalidate_checks(&longhand_core::review::Document::Entry(sheet.read(cx).id().clone()),cx);
                    this.review_dirty=true;
                    if has_appearance_field(sheet.read(cx).entity_type()) {
                        let meta = sheet.read(cx).meta(cx);
                        let table = this.project.appearance_table_for_entity(&meta);
                        sheet.update(cx, |s, cx| s.set_appearance_table(table, cx));
                    }
                    this.mark_unsaved(cx);
                }
                EntitySheetEvent::EditStarted => {
                    let entity_id = sheet.read(cx).id().clone();
                    this.begin_codex_edit(&entity_id);
                }
                EntitySheetEvent::SaveRequested => {
                    let entity_id = sheet.read(cx).id().clone();
                    let sheet = sheet.clone();
                    this.request_codex_save(&sheet, &entity_id, window, cx);
                }
                EntitySheetEvent::EditFinished => {
                    let entity_id = sheet.read(cx).id().clone();
                    let alias_renames = sheet.read(cx).alias_renames(cx);
                    if this.pane.target() == Some(&BinderRef::Entity(entity_id.clone())) {
                        this.save_now(cx);
                    } else if this.is_beside(&BinderRef::Entity(entity_id.clone())) {
                        this.in_other_pane(cx, |ws, cx| ws.save_now(cx));
                    }
                    this.finish_codex_edit(&entity_id, alias_renames, window, cx);
                }
                EntitySheetEvent::DiagnosticsChanged => {this.review_dirty=true;cx.notify();}
                EntitySheetEvent::SelectionChanged => cx.notify(),
                EntitySheetEvent::OpenEntity { id, to_side } => this.open_linked(id, *to_side, window, cx),
                EntitySheetEvent::OpenManuscript(item) => this.go_to(item.clone(), false, window, cx),
                EntitySheetEvent::AddToDictionary(word) => this.add_to_dictionary(word, cx),
                EntitySheetEvent::AddToLanguageLexicon(word) => this.add_word_to_language_lexicon(word, window, cx),
                EntitySheetEvent::IgnoreHere { issue, quote, revision } => this.ignore_here(
                    longhand_core::review::Document::Entry(sheet.read(cx).id().clone()), issue, quote, revision, cx),
                EntitySheetEvent::IgnoreDiagnostic { rule, text } => this.ignore_diagnostic(rule, text, cx),
                EntitySheetEvent::AddAlias(id, name) => this.add_alias(id, name, window, cx),
                EntitySheetEvent::Create(create) => this.create_for(create, window, cx),
                EntitySheetEvent::ChooseDate(ix) => this.choose_field_date(sheet, *ix, window, cx),
                EntitySheetEvent::MarkUpToDate(id) => {
                    this.mark_up_to_date(longhand_core::story::RecordRef::Entity(id.clone()), cx)
                }
                EntitySheetEvent::ChangeType(new_kind) => {
                    let entity_id = sheet.read(cx).id().clone();
                    this.move_to_type(&entity_id, new_kind.clone(), window, cx);
                }
                EntitySheetEvent::PreviewAt(point) => this.preview_sheet_at(sheet, point.clone(), cx),
                EntitySheetEvent::OpenFact(fact_id) => this.open_record(RecordKind::Fact, fact_id.clone(), true, window, cx),
                EntitySheetEvent::EditFact(fact_id) => {
                    let init = super::fact_groups::FactBuilderInit {
                        edit_fact: Some(fact_id.clone()),
                        ..super::fact_groups::FactBuilderInit::default()
                    };
                    this.open_fact_builder(init, window, cx);
                }
                EntitySheetEvent::RemoveSubjectFact { entity, fact } => {
                    this.remove_subject_fact(entity, fact, window, cx);
                }
                EntitySheetEvent::SetKnowledge { entity, fact } => {
                    this.set_entity_knowledge(entity.clone(), fact.clone(), window, cx);
                }
                EntitySheetEvent::TrackFieldFact { entity, key, change_from } => {
                    this.promote_field_fact(entity.clone(), key.clone(), change_from.clone(), window, cx);
                }
                EntitySheetEvent::OpenFactBuilder { entity, category, as_knowledge } => {
                    let init = super::fact_groups::FactBuilderInit {
                        subject: if *as_knowledge { None } else { entity.clone() },
                        category: category.clone(),
                        for_knowledge_of: if *as_knowledge { entity.clone() } else { None },
                        ..super::fact_groups::FactBuilderInit::default()
                    };
                    this.open_fact_builder(init, window, cx);
                }
                EntitySheetEvent::EndOrChangeFact { entity, fact } => {
                    this.open_end_or_change_fact_dialog(entity.clone(), fact.clone(), window, cx);
                }
                EntitySheetEvent::DeleteFact(fact_id) => {
                    this.delete_structured_fact(fact_id.clone(), window, cx);
                }
                EntitySheetEvent::QuickAddRoute { from, to, kind, name, length } => {
                    let mut route = longhand_core::world::Route::new(
                        Slug::new("route").expect("route slug"),
                        from.clone(),
                        to.clone(),
                        *kind,
                        Some(length.clone()),
                    );
                    route.name.clone_from(name);
                    match this.project.create_route(route) {
                        Ok(_) => {
                            this.commit(None, cx);
                            this.refresh_sheet_knowledge(cx);
                        }
                        Err(e) => this.report(e.to_string().into(), cx),
                    }
                }
                EntitySheetEvent::DeleteRoute(route_id) => match this.project.delete_route(route_id) {
                    Ok(()) => {
                        this.commit(None, cx);
                        this.refresh_sheet_knowledge(cx);
                    }
                    Err(e) => this.report(e.to_string().into(), cx),
                },
                EntitySheetEvent::OpenWorldSettings => this.open_novel_settings(Some("Units & Travel"), None, window, cx),
                EntitySheetEvent::EditAppearance { field_index } => this.edit_appearance(sheet.clone(), *field_index, window, cx),
                EntitySheetEvent::EditAppearanceTable { field_index } => this.edit_appearance_table(sheet.clone(), *field_index, window, cx),
                EntitySheetEvent::EditLexicon { field_index } => this.edit_lexicon(sheet.clone(), *field_index, window, cx),
            }
        });
        self.install_visit(OpenDoc { target, doc: Doc::Entity(sheet), _subscription: subscription }, arrival, window, cx);
    }

    /// A document or section may have moved, gone or changed its ID. Update
    /// pickers in both panes and follow rewritten IDs on saved sheets.
    pub(super) fn refresh_sheet_targets(&self, cx: &mut Context<Self>) {
        use super::doc::NoteDoc;
        for pane in self.panes() {
            let Some(open) = &pane.open else { continue };
            let (sheet, values) = match (&open.target, &open.doc) {
                (BinderRef::Entity(id), Doc::Entity(s)) => (s, self.project.entity(id).map(|e| &e.meta().extra)),
                (BinderRef::Note(path), Doc::Note(NoteDoc::Fields { sheet, .. })) => {
                    (sheet, self.project.note(path).and_then(|n| n.meta()).map(|m| &m.extra))
                }
                _ => continue,
            };
            sheet.update(cx, |sheet, cx| {
                if let Some(values) = values.filter(|_| pane.is_saved()) {
                    sheet.sync_links(values, cx);
                }
                sheet.update_targets(&self.project, cx);
            });
        }
    }

    /// Resolve an open Codex or typed-note sheet at `point` for its "View as of…" banner.
    pub(super) fn preview_sheet_at(
        &self,
        sheet: &Entity<EntitySheet>,
        point: Option<longhand_core::entity::StoryPoint>,
        cx: &mut Context<Self>,
    ) {
        let preview = point.map(|pt| {
            let meta = sheet.read(cx).meta(cx);
            let resolved = longhand_core::entity::resolve_entity_at(&self.project, &meta, &pt);
            let label = match &pt {
                longhand_core::entity::StoryPoint::Event(id) => self
                    .project
                    .record::<longhand_core::story::Event>(id)
                    .map_or_else(|| id.to_string(), |e| e.title.clone()),
                longhand_core::entity::StoryPoint::Scene(id) => self
                    .project
                    .document(id)
                    .map_or_else(|| id.to_string(), |s| s.meta().title.clone()),
                longhand_core::entity::StoryPoint::Tick(t) => format!("tick {t}"),
                longhand_core::entity::StoryPoint::Date { at, calendar } => self
                    .project
                    .calendars()
                    .span(at, calendar.as_ref())
                    .map_or_else(|_| at.clone(), |span| self.project.calendars().format(&span, calendar.as_ref())),
            };
            (label, pt, resolved)
        });
        let point_ref = preview.as_ref().map(|(_, pt, _)| pt.clone());
        sheet.update(cx, |sheet, cx| {
            sheet.set_preview(preview, cx);
            let knowledge = crate::sheet::SheetKnowledge::build(&self.project, sheet.id(), point_ref.as_ref());
            sheet.set_knowledge(knowledge, cx);
            let travel = crate::sheet::SheetTravel::build(&self.project, sheet.id(), point_ref.as_ref());
            sheet.set_travel(travel, cx);
        });
    }

    /// How many sheets use a type (directly or through subtypes).
    pub(super) fn type_usage(&self, id: &Slug) -> TypeUsage {
        TypeUsage { entities: self.project.entities_of(id).len() }
    }

    /// Open the entity sheet again from the project, after a change made
    /// outside it (an id refactor) left its form out of date.
    fn reopen_sheet(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(BinderRef::Entity(id)) = self.pane.open.as_ref().map(|open| open.target.clone()) else { return };
        let prev_mode = match self.pane.open.as_ref().map(|open| &open.doc) {
            Some(Doc::Entity(sheet)) => Some(sheet.read(cx).mode()),
            _ => None,
        };
        let cursor = self.prose_editor(cx).map_or(0, |editor| editor.read(cx).cursor(cx));
        self.close_open(cx);
        if self.project.entity(&id).is_some() {
            self.open_entity(id, false, window, cx);
            if let Some(Doc::Entity(sheet)) = self.pane.open.as_ref().map(|open| &open.doc) {
                if let Some(mode) = prev_mode {
                    sheet.update(cx, |sheet, cx| sheet.set_mode(mode, window, cx));
                }
                if !sheet.read(cx).is_view_mode() {
                    let body = sheet.read(cx).body().clone();
                    body.update(cx, |editor, cx| editor.set_cursor(cursor, window, cx));
                }
            }
        }
    }

    /// The entity the Codex actions apply to: the binder's selection, or
    /// the open sheet.
    pub(super) fn target_entity(&self, cx: &App) -> Option<Slug> {
        match self.target(cx) {
            Some(BinderRef::Entity(id)) => Some(id),
            _ => None,
        }
    }

    /// The entity type the Codex actions apply to.
    pub(super) fn target_type(&self, cx: &App) -> Option<Slug> {
        let of_entity = |id: &Slug| self.project.entity(id).map(|e| e.meta().kind.clone());
        match self.target(cx) {
            Some(BinderRef::EntityType(id)) => Some(id),
            Some(BinderRef::Entity(id)) => of_entity(&id),
            _ => None,
        }
    }

    // ---- Creating -------------------------------------------------------

    pub(super) fn on_new_entity(&mut self, _: &NewEntity, window: &mut Window, cx: &mut Context<Self>) {
        // On the Codex's own row, any type, whatever is open: that is the way
        // to the types that aren't listed while they are empty.
        let on_codex = self.command_row(cx) == Some(CODEX.id());
        if let Some(kind) = self.target_type(cx).filter(|_| !on_codex) {
            return self.ask_entity_name(kind, window, cx);
        }
        // Nothing says which type: ask.
        self.pick_type("New entry of type…", super::create::Choices::Codex, window, cx, |this, kind, window, cx| {
            this.ask_entity_name(kind, window, cx);
        });
    }

    fn ask_entity_name(&mut self, kind: Slug, window: &mut Window, cx: &mut Context<Self>) {
        let type_name = self.project.entity_type(&kind).map_or(kind.to_string(), |t| t.name.to_lowercase());
        let title = format!("New {type_name}");
        self.prompt(title, "Name", String::new(), "Create", move |this, name, window, cx| {
            let id = this.project.create_entity(&kind, name.trim()).map_err(|e| e.to_string())?;
            this.last_type = Some(kind.clone());
            this.codex_changed(cx);
            this.schedule_commit(cx);
            this.open_entity(id, false, window, cx);
            if let Some(Doc::Entity(sheet)) = this.pane.open.as_ref().map(|open| &open.doc) {
                sheet.update(cx, |sheet, cx| sheet.set_mode(crate::sheet::SheetMode::Edit, window, cx));
            }
            // After the dialog has closed and put focus back.
            cx.spawn_in(window, async move |this, cx| {
                this.update_in(cx, |this, window, cx| this.focus_open(window, cx)).ok();
            })
            .detach();
            Ok(())
        }, window, cx);
    }

    pub(super) fn on_edit_entity_type(&mut self, _: &EditEntityType, window: &mut Window, cx: &mut Context<Self>) {
        match self.target_type(cx) {
            Some(kind) => self.open_entity_type(kind, false, window, cx),
            None => self.report("Select an entry or a type in the Codex.".into(), cx),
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
            return self.report("Select an agent-created entry, event, fact or thread to approve.".into(), cx);
        };
        let Some(current) = self.project.entity(&id).map(|e| e.meta().provenance) else { return };
        if current != Provenance::Agent {
            return self.report(format!("Nothing to review: {}.", current.label().to_lowercase()).into(), cx);
        }
        self.save_now(cx);
        match self.project.set_entity_provenance(&id, Provenance::Confirmed) {
            Ok(()) => {
                if let Some(Doc::Entity(sheet)) = self.pane.open.as_ref().map(|open| &open.doc)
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
        if let Some(Doc::Entity(sheet)) = self.pane.open.as_ref().map(|open| &open.doc)
            && sheet.read(cx).id() == &id
        {
            return sheet.update(cx, |sheet, cx| sheet.focus_name(window, cx));
        }
        let Some(name) = self.project.entity(&id).map(|e| e.meta().name.clone()) else { return };
        self.prompt("Rename entry", "Name", name, "Rename", move |this, name, window, cx| {
            let name = name.trim();
            if name.is_empty() {
                return Err("An entry needs a name.".into());
            }
            let snapshot = this.capture_codex_snapshot(&id);
            let entity = this.project.entity(&id).ok_or("The entry no longer exists.")?;
            let (mut meta, prose) = (entity.meta().clone(), entity.prose().to_owned());
            let prev = meta.name.clone();
            let ty = this.project.resolved_entity_type(&meta.kind);
            meta.name = name.to_owned();
            longhand_core::entity::sync_parts_from_name(&mut meta, ty.as_ref(), &prev);
            this.project.save_entity(meta, &prose).map_err(|e| e.to_string())?;
            this.codex_changed(cx);
            this.schedule_commit(cx);
            if let Some(snapshot) = snapshot {
                let id_for_review = id.clone();
                let ws = cx.entity().downgrade();
                // Defer until the Rename prompt dialog finishes closing.
                window.defer(cx, move |window, cx| {
                    ws.update(cx, |this, cx| {
                        this.maybe_open_codex_review(
                            &id_for_review,
                            snapshot,
                            std::collections::BTreeMap::new(),
                            window,
                            cx,
                        );
                    })
                    .ok();
                });
            }
            Ok(())
        }, window, cx);
    }

    pub(super) fn change_entity_id(&mut self, id: Slug, window: &mut Window, cx: &mut Context<Self>) {
        let detail = "Entry ID (lowercase letters, digits and hyphens; also the file name). \
                      Scenes and entries that refer to it are updated.";
        self.prompt("Change entry ID", detail, id.to_string(), "Change ID", move |this, new, window, cx| {
            let new = Slug::new(new.trim()).map_err(|e| e.to_string())?;
            this.before_rename(cx).map_err(|e| e.to_string())?;
            this.project.change_entity_id(&id, &new).map_err(|e| e.to_string())?;
            if let Some(open) = &mut this.pane.open
                && open.target == BinderRef::Entity(id.clone())
            {
                open.target = BinderRef::Entity(new.clone());
            }
            this.documents_moved(|item| (item == &BinderRef::Entity(id.clone())).then(|| BinderRef::Entity(new.clone())));
            // References in the open sheet or record form changed on disk.
            if matches!(this.pane.open.as_ref().map(|open| &open.doc), Some(Doc::Record(_))) {
                this.reopen(false, window, cx);
            } else {
                this.reopen_sheet(window, cx);
            }
            this.codex_changed(cx);
            let target = BinderRef::Entity(new);
            if matches!(this.pane.open.as_ref().map(|open| &open.target), Some(t) if t == &target) {
                this.select_in_binder(&target, cx);
            }
            this.commit_id_change(&id, &target, cx);
            Ok(())
        }, window, cx);
    }
}
