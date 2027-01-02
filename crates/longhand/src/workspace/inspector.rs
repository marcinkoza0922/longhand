//! The inspector in the workspace: what it shows for the open document or
//! entity (or the story view's selection), and the edits and requests that
//! come back from it (`docs/design/ui/README.md#layout`).

use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::entity::Reference;

use super::{Doc, SaveState, Workspace};
use crate::binder::BinderRef;
use crate::inspector::{EntityInfo, InspectorEvent, DocumentInfo, SectionInfo, Subject};

impl Workspace {
    pub(super) fn clear_review_hover(&mut self, cx: &mut App) {
        if let Some(editor) = self.review_hover.take().and_then(|(_, weak)| weak.upgrade()) {
            editor.update(cx, |editor, cx| editor.highlight_review(None, false, cx));
        }
    }

    pub(super) fn clear_review_selection(&mut self, cx: &mut App) {
        if let Some(editor) = self.review_selection.take().and_then(|weak| weak.upgrade()) {
            editor.update(cx, |editor, cx| editor.highlight_review(None, true, cx));
        }
    }

    fn highlight_review(&mut self, target: &crate::inspector::ReviewTarget, key: Option<&longhand_core::review::ReviewKey>, cx: &mut App) {
        use crate::inspector::ReviewTarget;
        let Some(editor) = self.annotated_editor(cx).or_else(|| self.prose_editor(cx)) else { return };
        let range = match target {
            ReviewTarget::Annotation(id) => editor.read(cx).annotations().range(id),
            ReviewTarget::Passage(id, ix) => editor.read(cx).issue_passages().iter()
                .find(|p| &p.finding == id && p.passage == *ix)
                .and_then(|p| p.range.clone()),
            ReviewTarget::Prose(range) => Some(range.clone()),
        };
        editor.update(cx, |editor, cx| editor.highlight_review(range, key.is_none(), cx));
        if let Some(key) = key {
            self.review_hover = Some((key.clone(), editor.downgrade()));
        } else {
            self.review_selection = Some(editor.downgrade());
        }
    }

    /// Accept a valid goal or time before replacing the inspector, or on an
    /// explicit save. Background autosaves must leave the draft alone.
    pub(super) fn accept_inspector_draft(&mut self, cx: &mut Context<Self>) -> bool {
        if self.aside {
            return false;
        }
        let Some(meta) = self.inspector.update(cx, |inspector, cx| {
            inspector.accept_title(cx);
            inspector.accept_draft()
        }) else { return false };
        self.pane.pending_meta.insert(meta.id.clone(), meta);
        self.inspector_dirty = true;
        true
    }

    /// Resolve the clicked mark against the active source, including linked checks.
    pub(super) fn review_mark(&mut self,mark:&crate::editor::ReviewMark,window:&mut Window,cx:&mut Context<Self>){
        use crate::editor::ReviewMark;
        use longhand_core::review::{Document,ReviewKey};
        let doc=if let Some((id,_))=self.annotated_document(cx){
            Document::Scene(id)
        }else{match self.inspected(){
            Some(BinderRef::Document(id))=>Document::Scene(id),
            Some(BinderRef::Entity(id))=>Document::Entry(id),
            _=>return,
        }};
        let key=match mark{
            ReviewMark::Annotation(id)=>match doc{
                Document::Scene(scene)=>ReviewKey::Scene(scene,id.clone()),
                Document::Entry(entry)=>ReviewKey::Entry(entry,id.clone()),
            },
            ReviewMark::Issue(id)=>ReviewKey::Issue(id.clone()),
            ReviewMark::Check(check)=>{
                let Some(row)=self.story_doc.feedback.rows.iter().find(|r|r.diagnostic.as_ref()==Some(check) && r.summary.locations.iter().any(|l|l.document==doc && l.field.is_none())) else{return};
                row.linked.as_ref().unwrap_or(row).summary.key.clone()
            }
        };
        if !self.inspector_shown(){self.set_inspector_shown(true,window,cx);}
        self.refresh_inspector(window,cx);
        self.inspector.update(cx,|i,cx|i.reveal_review(&key,cx));
    }

    /// Show the open item's context in the inspector, or the item selected
    /// in the open story view.
    pub(super) fn refresh_inspector(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // A new selection in a planning view can change the subject without
        // opening a different document.
        if self.inspected() != self.inspector.read(cx).subject().item_ref()
            && self.accept_inspector_draft(cx)
        {
            self.schedule_save(window, cx);
        }
        self.inspector_dirty = false;
        let subject = match self.inspected() {
            Some(BinderRef::Section(id)) => self.project.structure.section(&id).map_or(Subject::None, |sec| {
                let mut inherited_threads = Vec::new();
                for ancestor in self.project.structure.ancestors(&sec.id) {
                    for t in &ancestor.threads {
                        if !sec.threads.contains(t) && !inherited_threads.contains(t) {
                            inherited_threads.push(t.clone());
                        }
                    }
                }
                let all_threads = self
                    .project
                    .records::<longhand_core::story::Thread>()
                    .values()
                    .map(|t| (t.id.clone(), t.title.clone()))
                    .collect();
                let inherited_author = self.project.inherited_author_for_section(&sec.id);
                Subject::Section(SectionInfo {
                    item: self.project.item_settings(&sec.id).map(Box::new),
                    id: sec.id.clone(),
                    level: self.project.level_name(sec),
                    words: self.project.section_word_count(&sec.id),
                    synopsis: sec.synopsis.clone(),
                    author: sec.author.clone(),
                    inherited_author,
                    threads: sec.threads.clone(),
                    inherited_threads,
                    all_threads,
                })
            }),
            Some(BinderRef::Document(id)) => self.document_info(&id, cx).map_or(Subject::None, Subject::Document),
            Some(BinderRef::Entity(id)) if self.project.entity(&id).is_some() => Subject::Entity(self.entity_info(&id)),
            Some(target @ (BinderRef::Event(_) | BinderRef::Fact(_) | BinderRef::Thread(_))) => {
                self.record_info(&target, cx).map_or(Subject::None, Subject::Record)
            }
            Some(BinderRef::Issue(id)) => self.issue_info(&id).map_or(Subject::None, Subject::Issue),
            _ => Subject::None,
        };
        let cards = match &subject {
            Subject::Document(info) => crate::codex::cards_for_document(&self.project, &self.cards, &info.meta.id),
            Subject::None
            | Subject::Section(_)
            | Subject::Entity(_)
            | Subject::Record(_)
            | Subject::Issue(_) => self.cards.clone(),
        };
        let annotations = self.annotation_list(cx);
        let doc=match &subject{
            Subject::Document(info)=>Some(longhand_core::review::Document::Scene(info.meta.id.clone())),
            Subject::Entity(info)=>Some(longhand_core::review::Document::Entry(info.id.clone())),
            Subject::None | Subject::Section(_) | Subject::Record(_) | Subject::Issue(_) => None,
        };
        let feedback:Vec<_>=self.story_doc.feedback.rows.iter().filter(|r|r.linked.is_none() && (r.summary.locations.iter().any(|loc|Some(&loc.document)==doc.as_ref()) || matches!((&subject,&r.summary.key),(Subject::Document(info),longhand_core::review::ReviewKey::Issue(id)) if info.findings.iter().any(|p|&p.finding==id)))).cloned().collect();
        let fields=if let Subject::Entity(info)=&subject {
            self.project.entity(&info.id).map(|e|self.project.entity_type_effective_fields(&e.meta().kind).into_iter().map(|f|f.key.clone()).collect()).unwrap_or_default()
        }else{Vec::new()};
        let status=doc.as_ref().and_then(|doc|self.checks.local_status(doc));
        let problems=self.story_doc.feedback.problems.clone();
        let document_review = if let Some(longhand_core::review::Document::Scene(id)) = &doc {
            self.project.document(id).map(|scene| {
                let editor = self.annotated_document(cx).filter(|(active, _)| active == id).map(|(_, editor)| editor);
                let prose = editor.as_ref().map_or(scene.prose(), |editor| editor.read(cx).text_str());
                self.project.review_state(id, prose)
            })
        } else { None };
        let comparisons=feedback.iter().filter_map(|r|r.proposal.as_ref()).map(|p|(p.reviewed.id.clone(),self.project.proposal_diff(&p.reviewed))).collect();
        if !self.inspector.read(cx).subject().same_identity(&subject) {
            self.clear_review_hover(cx);
            self.clear_review_selection(cx);
        }
        let related = self.related_material(&subject);
        self.inspector.update(cx, |inspector, cx| {
            inspector.set_related(related, cx);
            inspector.set_document_review(document_review);
            inspector.set_comparisons(comparisons);
            inspector.set_subject(subject, cards, window, cx);
            inspector.set_ignored_rows(self.story_doc.feedback.ignored.iter()
                .filter(|r|r.summary.locations.iter().any(|loc|Some(&loc.document)==doc.as_ref())).cloned().collect());
            inspector.set_feedback(feedback,annotations,fields,status,problems,cx);
        });
    }

    pub(super) fn document_info(&self, id: &Slug, cx: &App) -> Option<DocumentInfo> {
        let scene = self.project.document(id)?;
        // Edits not written yet are what the writer sees.
        let meta = self.pane.pending_meta.get(id).unwrap_or(scene.meta()).clone();
        let story = self.document_story(id, &meta);
        // Ambiguous names, grouped by name, in the order they first occur.
        // Reuse the open editor's already-computed mentions when inspecting it.
        let mut ambiguous: Vec<(String, Vec<Slug>, usize)> = Vec::new();
        let mut push_ambiguous = |names: &[longhand_core::mentions::Ambiguous], found: &[longhand_core::mentions::AmbiguousMention]| {
            for item in found {
                let Some(name) = names.get(item.name) else { continue };
                match ambiguous.iter_mut().find(|(n, _, _)| n == &name.name) {
                    Some((_, _, count)) => *count += 1,
                    None => ambiguous.push((name.name.clone(), name.entities.clone(), 1)),
                }
            }
        };
        let reused = match self.pane.open.as_ref().map(|open| (&open.target, &open.doc)) {
            Some((BinderRef::Document(open), Doc::Document(editor))) if open == id => {
                if let Some((names, found)) = editor.read(cx).ambiguous_mentions() {
                    push_ambiguous(names, found);
                    true
                } else {
                    false
                }
            }
            _ => false,
        };
        if !reused {
            let linker = self.project.linker();
            let overrides = self.project.saved_annotations(id).link_overrides();
            let found = linker.find_ambiguous_with(scene.prose(), &overrides);
            push_ambiguous(linker.ambiguous(), &found);
        }
        let item = self.project.document_settings(id).map(Box::new);
        let inherited_author = self.project.inherited_author_for_document(id);
        let location_slug = Slug::new("location").ok();
        let mut locations: Vec<(Slug, String)> = self
            .cards
            .values()
            .filter(|c| location_slug.as_ref().is_some_and(|loc| c.matches_type(loc)))
            .map(|c| (c.id.clone(), c.name.clone()))
            .collect();
        locations.sort_by_cached_key(|(_, name)| name.to_lowercase());
        Some(DocumentInfo {
            meta,
            item,
            mentions: self.project.mentions().entities_in(id),
            ambiguous,
            time: story.time,
            inherited_author,
            locations,
            threads: story.threads,
            inherited_threads: story.inherited_threads,
            event_threads: story.event_threads,
            depicted: story.depicted,
            based_on: story.based_on,
            continuity: story.continuity,
            findings: self.document_issues(id,cx),
            scenes: story.scenes,
            calendars: self.cards.calendars.clone(),
        })
    }

    pub(super) fn entity_info(&self, id: &Slug) -> EntityInfo {
        let structure = &self.project.structure;
        let mut mentioned_in = self.project.mentions().documents_mentioning(id);
        // Reading order; unplaced documents last.
        mentioned_in.sort_by_key(|(scene, _)| structure.position(scene).unwrap_or((usize::MAX, usize::MAX)));
        let mentioned_in = mentioned_in.into_iter().map(|(scene, n)| { let title = self.document_title(&scene); (scene, title, n) }).collect();
        let mut referenced_by: Vec<_> = self
            .project
            .references_to(id)
            .into_iter()
            .map(|reference| match reference {
                Reference::ScenePov(scene) => {
                    let label = format!("POV of {}", self.document_title(&scene));
                    (BinderRef::Document(scene), label, String::new())
                }
                Reference::SceneLocation(scene) => {
                    let label = format!("Location of {}", self.document_title(&scene));
                    (BinderRef::Document(scene), label, String::new())
                }
                Reference::EntityField { entity, field } => {
                    let name = self.project.entity(&entity).map_or(entity.to_string(), |e| e.meta().name.clone());
                    (BinderRef::Entity(entity), format!("{} of {name}", field.replace('_', " ")), String::new())
                }
            })
            .collect();
        let target = longhand_core::project::StoryTarget::Entity(id.clone());
        referenced_by.extend(self.story_references(&target));
        if self.project.entity(id).is_some_and(|e| self.project.is_event_entity(e)) {
            for r in self.story_references(&longhand_core::project::StoryTarget::Event(id.clone())) {
                if !referenced_by.contains(&r) {
                    referenced_by.push(r);
                }
            }
        }
        let stale = self.stale_documents(&longhand_core::story::RecordRef::Entity(id.clone()));
        let provenance = self
            .project
            .entity(id)
            .map_or(longhand_core::entity::Provenance::Human, |e| e.meta().provenance);
        EntityInfo { id: id.clone(), provenance, mentioned_in, referenced_by, stale }
    }

    /// Write scene metadata edited in the inspector. Part of saving. Times
    /// and threads change the story, so the views follow. What can't be
    /// written stays pending, for the next save or Keep mine.
    pub(super) fn save_pending_meta(&mut self, cx: &mut Context<Self>) {
        let mut saved = false;
        for (id, meta) in std::mem::take(&mut self.pane.pending_meta) {
            // Deleted since, or under another id.
            if self.project.document(&id).is_none() {
                continue;
            }
            match self.project.set_document_meta(meta.clone()) {
                Ok(()) => {
                    saved = true;
                    continue;
                }
                Err(longhand_core::Error::ChangedOnDisk(_)) => self.pane.save_state = SaveState::Conflict,
                Err(e) => self.pane.save_state = SaveState::Failed(e.to_string().into()),
            }
            self.pane.pending_meta.insert(id, meta);
        }
        if saved {
            self.story_changed(cx);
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
            InspectorEvent::ItemChanged { before, after } => {
                if let Err(error) = self.apply_item_settings(before, after, cx) {
                    self.report(error.into(), cx);
                    self.inspector_dirty = true;
                }
            }
            InspectorEvent::OpenRelated(link) => self.open_material(link, window, cx),
            InspectorEvent::RemoveRelated(link) => self.remove_related(link, cx),
            InspectorEvent::DocumentMetaChanged(meta) => {
                if self.inspected_document().as_ref() == Some(&meta.id) {
                    if self.planning.filters.missing_synopsis && self.inspector.read(cx).editing_synopsis(window, cx) {
                        self.planning.editing_synopsis = Some(crate::manuscript::ItemRef::Document(meta.id.clone()));
                    }
                    self.document_meta_edited(meta, window, cx);
                }
            }
            InspectorEvent::PlanningDocumentMetaChanged(view, meta) => {
                if self.inspected_document().as_ref() == Some(&meta.id) {
                    self.edit_document_metadata(std::iter::once(meta.as_ref()), Some(*view), window, cx);
                }
            }
            InspectorEvent::SectionSynopsisChanged { section, synopsis } => {
                if self.planning.filters.missing_synopsis && self.inspector.read(cx).editing_synopsis(window, cx) {
                    self.planning.editing_synopsis = Some(crate::manuscript::ItemRef::Section(section.clone()));
                }
                self.section_synopsis_edited(section, synopsis, cx);
            }
            InspectorEvent::SectionAuthorChanged { section, author } => {
                if let Err(e) = self.project.set_section_author(section, author.clone()) {
                    self.report_error(e, cx);
                } else {
                    self.inspector_dirty = true;
                    self.refresh_open_view(cx);
                    self.schedule_commit(cx);
                }
            }
            InspectorEvent::SectionThreadsChanged { section, threads } => {
                if let Err(e) = self.project.set_section_threads(section, threads.clone()) {
                    self.report_error(e, cx);
                } else {
                    self.story_changed(cx);
                    self.schedule_commit(cx);
                }
            }
            InspectorEvent::TabChanged(_) | InspectorEvent::SectionsChanged => {
                self.persist_ui_state(cx)
            }
            InspectorEvent::ChooseTime => self.choose_scene_time(window, cx),
            InspectorEvent::ReviewFact(id) => self.review_fact(id, window, cx),
            InspectorEvent::TrackFact { fact, scene, track } => self.track_fact(fact, scene, *track, cx),
            InspectorEvent::MarkUpToDate(target) => {
                if let Some(record) = super::story_info::record_ref(target) {
                    self.mark_up_to_date(record, cx);
                }
            }
            InspectorEvent::Create(create) => self.create_for(create, window, cx),
            InspectorEvent::Open(target) => self.go_to(target.clone(), false, window, cx),
            InspectorEvent::Proofread(row,action)=>{
                self.proofread(row,action,window,cx);
                if self.inspector.read(cx).contains_focus(window,cx){self.focus_open(window,cx);}
            }
            InspectorEvent::ReviewPreview(target) => {
                self.clear_review_hover(cx);
                if let Some((key, target)) = target {
                    self.highlight_review(target, Some(key), cx);
                }
                cx.notify();
            }
            InspectorEvent::ReviewSelection(target) => {
                self.clear_review_selection(cx);
                if let Some(target) = target {
                    self.highlight_review(target, None, cx);
                }
            }
            InspectorEvent::RevealAnnotation(id) => {
                if let Some(editor) = self.annotated_editor(cx) {
                    editor.update(cx, |editor, cx| {
                        if let Some(range) = editor.annotations().range(id) {
                            editor.reveal_annotation_range(range, window, cx);
                        }
                    });
                }
            }
            InspectorEvent::RevealPassage(id, ix) => {
                if let Some(editor) = self.annotated_editor(cx) {
                    editor.update(cx, |editor, cx| {
                        editor.select_passage(id, *ix, window, cx);
                    });
                }
            }
            InspectorEvent::Jump(row,ix)=>self.jump_to_feedback(row,Some(*ix),false,window,cx),
            InspectorEvent::PlaceEntry(key)=>self.place_entry_feedback(key,cx),
            InspectorEvent::MarkCurrent(row)=>self.mark_review_current(row,cx),
            InspectorEvent::Decide(row,accept)=>{
                self.decide_feedback(row,*accept,window,cx);
                if self.inspector.read(cx).contains_focus(window,cx){self.focus_open(window,cx);}
            }
            InspectorEvent::Reply(key)=>self.reply_feedback(key.clone(),window,cx),
            InspectorEvent::ShowInIssues(key)=>{
                self.open_view(crate::binder::StoryView::Issues,true,window,cx);
                if let Some(page)=self.issues(){page.update(cx,|page,cx|page.reveal_key(key,window,cx));}
            }
            InspectorEvent::Issue(action) => self.on_issue_action(action, window, cx),
            InspectorEvent::Annotation(request) => self.on_annotation_request(request, window, cx),
        }
    }
}
