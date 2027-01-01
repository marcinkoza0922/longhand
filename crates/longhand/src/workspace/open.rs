//! Open and close documents and views in the editor area. Keep the active
//! editor up to date when the Codex or dictionary changes.

use std::rc::Rc;

use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::story::{Event, Fact, RecordKind, Thread};

use super::{Doc, OpenDoc, SaveState, Workspace};
use crate::binder::BinderRef;
use crate::codex as codex_data;
use crate::editor::{Links, ProseEditor, ProseEditorEvent};

/// Position belongs to this request, including a retry after a save prompt.
#[derive(Clone)]
pub(super) enum Arrival {
    Remember(bool),
    Beginning(Option<BinderRef>),
}

impl Workspace {
    /// Open a manuscript document at the requested cursor position.
    pub(super) fn open_document_at(&mut self, document_id: &Slug, at: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.leave_place(cx);
        self.open_document(document_id.clone(), true, window, cx);
        // Not if the open document couldn't be left.
        if self.open_document_id() == Some(document_id)
            && let Some(editor) = self.prose_editor(cx)
        {
            editor.update(cx, |editor, cx| editor.set_cursor(at, window, cx));
        }
    }

    pub(super) fn open_beginning(&mut self, target: BinderRef, window: &mut Window, cx: &mut Context<Self>) {
        let arrival = Arrival::Beginning(self.pane.reading.clone());
        match target {
            BinderRef::Document(id) => self.visit_document(id, arrival, window, cx),
            BinderRef::Note(path) => self.visit_note(path, arrival, window, cx),
            BinderRef::Entity(id) => self.visit_entity(id, arrival, window, cx),
            BinderRef::Section(_) | BinderRef::Manuscript(_) | BinderRef::View(_) | BinderRef::EntityType(_)
            | BinderRef::Group(_) | BinderRef::NoteFolder(_) | BinderRef::Research(_) | BinderRef::ResearchFolder(_)
            | BinderRef::Calendar(_) | BinderRef::Event(_) | BinderRef::Fact(_) | BinderRef::Thread(_)
            | BinderRef::Issue(_) | BinderRef::Manual | BinderRef::Settings | BinderRef::History | BinderRef::Import => {}
        }
    }

    pub(super) fn prepare_visit(
        &mut self,
        target: &BinderRef,
        arrival: &Arrival,
        retry: impl FnOnce(&mut Self, Arrival, &mut Window, &mut Context<Self>) + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let beginning = matches!(arrival, Arrival::Beginning(_));
        if !beginning && self.show_open(target, window, cx) {
            self.finish_visit(arrival, window, cx);
            return false;
        }
        let request = arrival.clone();
        if !self.may_open(move |ws, window, cx| retry(ws, request, window, cx), window, cx) {
            return false;
        }
        if beginning && self.show_open(target, window, cx) {
            self.finish_visit(arrival, window, cx);
            return false;
        }
        !self.resume(target, arrival, window, cx)
    }

    pub(super) fn install_visit(&mut self, open: OpenDoc, arrival: Arrival, window: &mut Window, cx: &mut Context<Self>) {
        if matches!(arrival, Arrival::Remember(_)) && let Some(body) = open.prose(cx) {
            self.restore_cursor(&open.target, &body, window, cx);
        }
        self.set_open(open, cx);
        self.finish_visit(&arrival, window, cx);
    }

    pub(super) fn finish_visit(&mut self, arrival: &Arrival, window: &mut Window, cx: &mut Context<Self>) {
        if let Arrival::Beginning(reading) = arrival {
            let Some(open) = &self.pane.open else { return };
            if let Some(body) = open.prose(cx) {
                body.update(cx, |body, cx| body.go_to_beginning(window, cx));
            }
            if let Some(sheet) = open.sheet() {
                sheet.update(cx, |sheet, cx| sheet.go_to_beginning(cx));
            }
            self.pane.reading = reading.clone();
            cx.notify();
        }
        if !matches!(arrival, Arrival::Remember(false)) {
            self.focus_open(window, cx);
        }
    }

    /// The editor for a manuscript document opened on its own.
    pub(crate) fn document_editor(&self) -> Option<&Entity<ProseEditor>> {
        let Doc::Document(editor) = &self.pane.open.as_ref()?.doc else { return None };
        Some(editor)
    }

    /// Open a document, show a type's schema, or select a group in the binder.
    #[cfg(test)]
    pub(crate) fn open_item_for_perf(&mut self, item: BinderRef, focus: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.open_item(item, focus, window, cx);
    }

    /// Open a document, show a type's schema, or select a group in the binder.
    pub(super) fn open_item(&mut self, item: BinderRef, focus: bool, window: &mut Window, cx: &mut Context<Self>) {
        match item {
            BinderRef::Document(id) => self.open_document(id, focus, window, cx),
            BinderRef::Entity(id) => self.open_entity(id, focus, window, cx),
            BinderRef::EntityType(id) => self.open_entity_type(id, false, window, cx),
            BinderRef::View(view) => self.open_view(view, focus, window, cx),
            BinderRef::Manuscript(view) => self.open_manuscript(view, focus, window, cx),
            BinderRef::Issue(id) => self.open_issue(id, focus, window, cx),
            BinderRef::Event(id) => self.open_entity(id, focus, window, cx),
            BinderRef::Fact(id) => self.open_record(RecordKind::Fact, id, focus, window, cx),
            BinderRef::Thread(id) => self.open_record(RecordKind::Thread, id, focus, window, cx),
            BinderRef::Calendar(id) => self.open_calendar(id, focus, window, cx),
            BinderRef::Manual => self.open_manual(None, focus, window, cx),
            BinderRef::Settings => self.open_settings(None, focus, window, cx),
            BinderRef::History => self.open_history(focus, window, cx),
            BinderRef::Import => {}
            BinderRef::Research(path) => self.open_research(path, focus, window, cx),
            BinderRef::Note(path) => self.open_note(path, focus, window, cx),
            BinderRef::Section(id) => self.open_section(id, focus, window, cx),
            other @ (BinderRef::Group(_) | BinderRef::ResearchFolder(_) | BinderRef::NoteFolder(_)) => {
                self.show_binder = true;
                self.select_in_binder(&other, cx);
                if focus {
                    self.binder.update(cx, |tree, cx| tree.focus(window, cx));
                }
                cx.notify();
            }
        }
    }

    /// Whether an item still exists in the project.
    pub(super) fn exists(&self, item: &BinderRef) -> bool {
        match item {
            BinderRef::Document(id) => self.project.document(id).is_some(),
            BinderRef::Entity(id) => self.project.entity(id).is_some(),
            BinderRef::EntityType(id) => self.project.entity_type(id).is_some(),
            BinderRef::Section(id) => self.project.structure.section(id).is_some(),
            BinderRef::Group(_) => false,
            BinderRef::View(_) | BinderRef::Manuscript(_) => true,
            BinderRef::Calendar(id) => self.project.calendars().get(id).is_some(),
            BinderRef::Event(id) => self.project.entity(id).is_some() || self.project.record::<Event>(id).is_some(),
            BinderRef::Fact(id) => self.project.record::<Fact>(id).is_some(),
            BinderRef::Thread(id) => self.project.record::<Thread>(id).is_some(),
            BinderRef::Issue(id) => self.project.issue(id).is_some(),
            BinderRef::Manual | BinderRef::Settings | BinderRef::History => true,
            // The split view's manuscript isn't kept.
            BinderRef::Import => false,
            BinderRef::Note(path) => self.project.note(path).is_some(),
            BinderRef::Research(path) => matches!(self.project.research().get(path).or_else(|| self.project.note_files().get(path)), Some(longhand_core::research::Entry::File { .. })),
            BinderRef::ResearchFolder(path) => matches!(self.project.research().get(path), Some(longhand_core::research::Entry::Folder)),
            BinderRef::NoteFolder(path) => self.project.has_note_folder(path),
        }
    }

    /// The project's folder.
    pub(crate) fn root(&self) -> &std::path::Path {
        self.project.root()
    }

    /// The open manuscript document's live text.
    #[cfg(test)]
    pub(crate) fn scene_text(&self, cx: &App) -> String {
        self.document_editor().map(|editor| editor.read(cx).text(cx)).unwrap_or_default()
    }

    pub(super) fn is_open(&self, item: &BinderRef) -> bool {
        self.pane.target() == Some(item)
    }

    pub(super) fn open_document(&mut self, id: Slug, focus: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.visit_document(id, Arrival::Remember(focus), window, cx);
    }

    pub(super) fn visit_document(&mut self, id: Slug, arrival: Arrival, window: &mut Window, cx: &mut Context<Self>) {
        let target = BinderRef::Document(id.clone());
        let again = id.clone();
        if !self.prepare_visit(&target, &arrival, move |this, arrival, window, cx| {
            this.visit_document(again, arrival, window, cx);
        }, window, cx) {
            return;
        }
        let Some(document) = self.project.document(&id) else { return };
        let links = self.links_for_document(&id);
        let annotations = self.project.annotations(&id);
        let checker = self.scene_checker(&id);
        let passages = self.project.document_passages(&id);
        let issue_cards = Rc::new(self.issue_cards(&passages));
        let meta = self.pane.pending_meta.get(&id).unwrap_or(document.meta());
        let title = meta.title.clone();
        let parent_title = self.project.document_parent(&id).map(|s| s.title.clone());
        let styles = longhand_core::draft::effective_styles(&self.project.manifest.styles);
        let has_languages = self.language_field().is_some();
        let workspace = cx.weak_entity();
        let editor = cx.new(|cx| {
            ProseEditor::new_with(document.prose(), crate::editor::ProseKind::Formatted, window, cx, |editor, window, cx| {
                editor.drafting = Some((workspace, cx.entity_id()));
                editor.share_palette(self.palette.clone(), cx);
                editor.set_styles(&styles, cx);
                editor.set_project_root(Some(self.project.root().to_owned()), cx);
                editor.set_links(Some(links), cx);
                editor.set_annotations(annotations, cx);
                editor.set_issues(passages, issue_cards, cx);
                editor.sync_title(&title, parent_title.as_deref(), window, cx);
                editor.set_has_languages(has_languages);
                editor.set_checker(checker, cx);
            })
        });
        let subscription = cx.subscribe_in(&editor, window, |this, editor, event: &ProseEditorEvent, window, cx| {
            if event.is_request() {
                this.lead_from(editor.entity_id(), window, cx);
            }
            match event {
                ProseEditorEvent::TitleChanged(title) => {
                    if let Some(id) = this.open_document_id()
                        && let Some(document) = this.project.document(id)
                    {
                        let mut meta = this.pane.pending_meta.get(id).unwrap_or(document.meta()).clone();
                        meta.title.clone_from(title);
                        this.document_meta_edited(&meta, window, cx);
                        this.inspector_dirty = true;
                    }
                }
                ProseEditorEvent::Changed => {
                    if this.review_hover.as_ref().is_some_and(|(_, weak)| weak.upgrade().as_ref() == Some(editor)) {
                        this.inspector.update(cx, |inspector, cx| inspector.end_preview(cx));
                    }
                    let id = this.panes().find_map(|p| {
                        let open=p.open.as_ref()?;
                        matches!(&open.doc,Doc::Document(e) if e==editor).then(||open.document_id().cloned()).flatten()
                    });
                    if let Some(id)=id {this.invalidate_checks(&longhand_core::review::Document::Scene(id),cx);}
                    // A programmatic edit can reach the other pane without
                    // moving focus. Don't schedule its save on the lead.
                    if this.is_doc_beside(editor.entity_id()) {
                        this.in_other_pane(cx, |ws, cx| ws.save_now(cx));
                        return;
                    }
                    let started = this.scene_prose_changed(cx);
                    let words_changed = this.shown_document_words.get() != Some(editor.read(cx).words());
                    // A second edit can change the cut without changing the word count.
                    let split_changed = cx.try_global::<crate::menus::MenuToggles>()
                        .is_some_and(|menus| menus.split.enabled != this.split_place(cx).is_some());
                    this.schedule_save_prose(started || words_changed || split_changed, window, cx);
                }
                ProseEditorEvent::DiagnosticsChanged => {this.review_dirty=true;cx.notify();}
                ProseEditorEvent::AnnotationsChanged => this.editor_annotations_changed(window, cx),
                ProseEditorEvent::SelectionChanged => cx.notify(),
                ProseEditorEvent::OpenEntity { id, to_side } => this.open_linked(id, *to_side, window, cx),
                ProseEditorEvent::Review(mark)=>this.review_mark(mark,window,cx),
                ProseEditorEvent::Issue(request) => this.on_issue_request(request, window, cx),
                ProseEditorEvent::Create(create) => this.create_for(create, window, cx),
                ProseEditorEvent::AddAlias(id, name) => this.add_alias(id, name, window, cx),
                ProseEditorEvent::AddToDictionary(word) => this.add_to_dictionary(word, cx),
                ProseEditorEvent::AddToLanguageLexicon(word) => {
                    this.add_word_to_language_lexicon(word, window, cx)
                }
                ProseEditorEvent::IgnoreHere { issue, quote, revision } => {
                    let id = this.panes().find_map(|p| {
                        let open = p.open.as_ref()?;
                        matches!(&open.doc,Doc::Document(e) if e==editor).then(||open.document_id().cloned()).flatten()
                    });
                    if let Some(id) = id {
                        this.ignore_here(longhand_core::review::Document::Scene(id), issue, quote, revision, cx);
                    }
                }
                ProseEditorEvent::IgnoreDiagnostic { rule, text } => this.ignore_diagnostic(rule, text, cx),
                ProseEditorEvent::Focused
                | ProseEditorEvent::HeightChanged
                | ProseEditorEvent::BoundaryUp
                | ProseEditorEvent::BoundaryDown => {}
            }
        });
        cx.subscribe_in(&editor, window, |this, _, event: &crate::editor::draft::StyleEdit, window, cx| {
            if this.project.manifest.styles.get(&event.id) != event.before.as_ref() {
                return this.report("The style changed elsewhere. Kept the newer definition.".into(), cx);
            }
            match this.project.update_style(&event.id, event.after.clone()) {
                Err(e) => this.report_error(e, cx),
                Ok(()) => {
                    this.refresh_styles(cx);
                    this.schedule_save(window, cx);
                }
            }
        })
        .detach();
        cx.subscribe_in(&editor, window, |this, editor, event: &crate::editor::draft::Request, window, cx| {
            this.lead_from(editor.entity_id(), window, cx);
            this.draft_dialog(editor.clone(), event.0, window, cx);
        })
        .detach();
        self.install_visit(OpenDoc { target, doc: Doc::Document(editor), _subscription: subscription }, arrival, window, cx);
    }

    /// Follow a link to an entry, here or in the other pane.
    pub(super) fn open_linked(&mut self, id: &Slug, to_side: bool, window: &mut Window, cx: &mut Context<Self>) {
        if to_side {
            self.open_to_side(BinderRef::Entity(id.clone()), window, cx);
        } else {
            self.open_entity(id.clone(), true, window, cx);
        }
    }

    pub(super) fn on_next_document(&mut self, _: &super::NextScene, window: &mut Window, cx: &mut Context<Self>) {
        self.step_open_document(true, window, cx);
    }

    pub(super) fn on_previous_document(&mut self, _: &super::PreviousScene, window: &mut Window, cx: &mut Context<Self>) {
        self.step_open_document(false, window, cx);
    }

    /// Step to the next or previous document in manuscript order,
    /// keeping keyboard focus in the prose.
    fn step_open_document(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.pane.reading.is_some() {
            return self.edit_adjacent(forward, window, cx);
        }
        let Some(current) = self.open_document_id().cloned() else {
            return self.report_info("Open a manuscript document first.".into(), None, cx);
        };
        if self.project.structure.section_of(&current).is_none() {
            return self.report_info("This document isn’t in the manuscript order.".into(), None, cx);
        }
        let (before, after) = self.project.document_neighbours(&current);
        let next = if forward { after } else { before };
        match next.cloned() {
            Some(id) => self.open_document(id, true, window, cx),
            None => {
                let msg = if forward { "This is the last document." } else { "This is the first document." };
                self.report_info(msg.into(), None, cx);
            }
        }
    }

    /// Make `item` the open document; the previous one must be saved
    /// ([`Self::may_open`]).
    pub(super) fn set_open(&mut self, item: OpenDoc, cx: &mut Context<Self>) {
        self.pane.navigation.invalidate();
        self.review_dirty = true;
        let target = item.target.clone();
        self.leave_place(cx);
        self.pane.reading = None;
        self.pane.pending_save = None;
        self.pane.save_state = SaveState::Saved;
        self.shown_document_words.set(None);
        // What the view being closed remembers (the manual's place, a story
        // view's modes), for when it opens again.
        self.view_states = self.current_view_states(cx);
        if let Some(replaced) = self.pane.open.replace(item) {
            if let Some(path) = replaced.note_path() {
                self.project.reparse_note(path);
            }
            self.keep_left(replaced, cx);
        }
        self.arrive();
        self.pane.story_selection = None;
        self.pane.inspector_anyway = false;
        self.push_sheet_staleness(cx);
        if self.aside {
            self.sync_marks(cx);
            // Nothing follows the pane that doesn't lead.
            return cx.notify();
        }
        self.sync_focus_mode(cx);
        self.leave_inspector();
        self.select_in_binder(&target, cx);
        if target == BinderRef::Import {
            self.persist_ui_state(cx);
        } else {
            // Opening something else closes the split view: its import is
            // dropped, unless it is in the other pane.
            if !self.is_beside(&BinderRef::Import) {
                self.import = None;
            }
            self.remember_item(&target, cx);
        }
        cx.notify();
    }

    /// Close the open document, dropping edits that weren't saved.
    pub(super) fn close_open(&mut self, cx: &mut Context<Self>) {
        self.review_dirty = true;
        self.pane.reading = None;
        self.pane.pending_save = None;
        self.pane.missing = None;
        self.pane.pending_meta.clear();
        if let Some(path) = self.pane.open.take().as_ref().and_then(OpenDoc::note_path) {
            self.project.reparse_note(path);
        }
        self.import = None;
        self.pane.story_selection = None;
        self.pane.save_state = SaveState::Saved;
        self.shown_document_words.set(None);
        self.leave_inspector();
        cx.notify();
    }

    /// Another document is open: the inspector is about that one, and one
    /// opened with nothing to inspect isn't kept.
    fn leave_inspector(&mut self) {
        self.inspector_dirty = true;
        self.pane.inspector_anyway = false;
        if let Some(before) = &mut self.focus_mode {
            before.inspector_anyway = false;
        }
    }

    /// Link settings for a prose editor; `exclude` is the entity whose
    /// sheet it shows.
    pub(super) fn links(&self, exclude: Option<Slug>) -> Links {
        Links { linker: self.linker.clone(), cards: self.cards.clone(), exclude }
    }

    /// Resolve timed Codex entries at the document's place in the story.
    pub(super) fn links_for_document(&self, document_id: &Slug) -> Links {
        Links { linker: self.linker.clone(), cards: codex_data::cards_for_document(&self.project, &self.cards, document_id), exclude: None }
    }

    /// After entities were added, removed or renamed: refresh links, cards,
    /// the binder and the inspector.
    pub(super) fn codex_changed(&mut self, cx: &mut Context<Self>) {
        self.clear_story_cache();
        self.linker = Rc::new(self.project.linker().clone());
        self.language_changed(cx);
        self.cards = codex_data::cards(&self.project);
        if let Some(open) = &self.pane.open {
            match &open.doc {
                Doc::Document(editor) => {
                    let links = if let BinderRef::Document(id) = &open.target {
                        self.links_for_document(id)
                    } else {
                        self.links(None)
                    };
                    editor.update(cx, |editor, cx| editor.set_links(Some(links), cx));
                }
                Doc::Entity(sheet) => {
                    let links = self.links(Some(sheet.read(cx).id().clone()));
                    let cards = self.cards.clone();
                    sheet.update(cx, |sheet, cx| {
                        sheet.set_cards(cards, cx);
                        sheet.body().update(cx, |body, cx| body.set_links(Some(links), cx));
                    });
                }
                Doc::Note(note) => self.update_note_links(note, cx),
                // Entity names show in the story views and sheets.
                Doc::Timeline(_)
                | Doc::Knowledge(_)
                | Doc::Issues(_)
                | Doc::Record(_)
                | Doc::Calendar(_)
                | Doc::Research(_) | Doc::Manual(_)
                | Doc::History(_)
                | Doc::Progress(_)
                | Doc::Manuscript(_)
                | Doc::Import(_) => self.story_changed(cx),
            }
        }
        self.refresh_open_appearance_tables(cx);
        self.inspector_dirty = true;
        self.review_dirty = true;
        self.update_stale(cx);
        self.refresh_binder(cx);
    }

    pub(super) fn add_to_dictionary(&mut self, word: &str, cx: &mut Context<Self>) {
        match self.project.add_to_dictionary(word) {
            Ok(()) => self.language_changed(cx),
            Err(e) => self.report_error(e, cx),
        }
    }

    pub(super) fn ignore_diagnostic(&mut self, rule: &str, text: &str, cx: &mut Context<Self>) {
        match self.project.ignore_diagnostic(rule, text) {
            Ok(()) => self.language_changed(cx),
            Err(e) => self.report_error(e, cx),
        }
    }
}
