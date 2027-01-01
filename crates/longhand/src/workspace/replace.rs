//! Replace in Project (`docs/design/editor/find-replace.md#replace`):
//! replacing the selected match, and every match after asking.
//!
//! The open document is changed through its editor, so the change is a
//! step to undo there and its annotations move exactly (a sheet's fields
//! and a record are saved, changed through the project and reopened).
//! Other documents are changed through `longhand-core`
//! ([`longhand_core::Project::replace_text`]), which moves their
//! annotations as an edit in the app would.
//! Replace all commits what was there first,
//! then the replacement as one commit of its own.

mod confirm;

use gpui_kit::*;
use longhand_core::note::NotePath;
use longhand_core::search::{self, DocRef, Field, Replacement};

use super::{Doc, OpenDoc, Workspace};
use crate::binder::BinderRef;
use crate::manuscript::ManuscriptDoc;
use crate::search_panel::short_count;

/// What kinds of document a replacement changed, for what follows.
#[derive(Default)]
struct Changed {
    scenes: bool,
    sections: bool,
    codex: bool,
    story: bool,
    notes: bool,
}

impl Changed {
    fn add(&mut self, doc: &DocRef) {
        match doc {
            DocRef::Scene(_) => self.scenes = true,
            DocRef::Section(_) => self.sections = true,
            DocRef::Entity(_) => self.codex = true,
            DocRef::Event(_) | DocRef::Fact(_) | DocRef::Thread(_) => self.story = true,
            DocRef::Note(_) | DocRef::NoteFolder(_) => self.notes = true,
        }
    }
}

impl Workspace {
    /// Replace the listed match at `index`, then select the next.
    pub(super) fn replace_one(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let panel = self.search.panel.clone();
        let (query, with, areas, entire_project) = {
            let panel = panel.read(cx);
            (panel.compiled(cx), panel.replacement(cx), panel.areas(), panel.entire_project())
        };
        let Ok(Some(query)) = query else { return };
        let Some((doc, field, range)) =
            panel.read(cx).results().hit(index).map(|(d, h)| (d.doc.clone(), h.field.clone(), h.range.clone()))
        else {
            return;
        };
        // The match as the document is now (the results may be stale).
        let corpus = self.search_corpus(areas, entire_project, cx);
        let text = corpus.doc(&doc).and_then(|d| d.text(&field)).unwrap_or_default();
        if !query.find(text).contains(&range) {
            self.report("That match changed since the search; searching again.".into(), cx);
            return self.run_search(cx);
        }
        let found = text.get(range.clone()).unwrap_or_default().to_owned();
        let edit = Replacement { with: query.replacement(text, &range, &with), field, range, found };
        match self.apply_search_edits(&doc, &[edit], window, cx) {
            Ok(_) => {
                let mut changed = Changed::default();
                changed.add(&doc);
                let this = cx.entity().downgrade();
                cx.defer(move |cx| {
                    this.update(cx, |ws, cx| {
                        if changed.scenes {
                            ws.save_documents_in_other_pane(cx);
                        }
                        ws.after_replacing(&changed, cx);
                        ws.schedule_commit(cx);
                        ws.run_search(cx);
                    })
                    .ok();
                });
                panel.update(cx, |panel, _| panel.resume_after(index));
            }
            Err(e) => {
                self.report(e.into(), cx);
                self.run_search(cx);
            }
        }
    }

    fn apply_replacement_plan(&mut self, plan: confirm::Plan, window: &mut Window, cx: &mut Context<Self>) {
        let mut changed = Changed::default();
        let (mut made, mut docs, mut all_scenes) = (0, 0, true);
        let mut failed = Vec::new();
        let mut planned = plan.documents;
        // Rename note folders after notes, and deepest folders first, so
        // earlier renames never invalidate later paths.
        planned.sort_by_key(|(doc, ..)| match doc {
            DocRef::NoteFolder(path) => (1, std::cmp::Reverse(path.matches('/').count())),
            DocRef::Scene(_)
            | DocRef::Section(_)
            | DocRef::Entity(_)
            | DocRef::Event(_)
            | DocRef::Fact(_)
            | DocRef::Thread(_)
            | DocRef::Note(_) => (0, std::cmp::Reverse(0)),
        });
        for (doc, title, edits) in planned {
            match self.apply_search_edits(&doc, &edits, window, cx) {
                Ok(n) => {
                    made += n;
                    docs += 1;
                    all_scenes &= matches!(doc, DocRef::Scene(_));
                    changed.add(&doc);
                }
                Err(e) => failed.push(format!("{title}: {e}")),
            }
        }
        let message = (made > 0).then(|| {
            let count = short_count(made, docs, all_scenes);
            format!("Replace “{}” with “{}”: {count}", plan.pattern, plan.with)
        });
        // Document editors move annotation anchors and mark their Draft child dirty
        // through queued input events. Save after those events, before History.
        let this = cx.entity().downgrade();
        cx.defer(move |cx| {
            this.update(cx, |ws, cx| ws.finish_replacing(changed, message, failed, cx)).ok();
        });
    }

    fn finish_replacing(
        &mut self,
        changed: Changed,
        message: Option<String>,
        failed: Vec<String>,
        cx: &mut Context<Self>,
    ) {
        self.save_now(cx);
        if changed.scenes {
            self.save_documents_in_other_pane(cx);
        }
        self.after_replacing(&changed, cx);
        if !self.pane.is_saved() || self.beside_unsaved() {
            return self.report("Some replacements could not be saved. Check the open documents.".into(), cx);
        }
        if message.is_some() {
            self.commit(message, cx);
        }
        match failed.as_slice() {
            [] => self.notice = None,
            [one] => self.report(format!("Not replaced in {one}").into(), cx),
            [first, rest @ ..] => {
                self.report(format!("Not replaced in {} documents: {first}; …", rest.len() + 1).into(), cx)
            }
        }
        self.run_search(cx);
    }

    /// A document can be mounted in either or both panes. Keep each editor's
    /// undo history and anchors in sync with the same confirmed edits.
    fn apply_search_edits(
        &mut self,
        doc: &DocRef,
        edits: &[Replacement],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<usize, String> {
        let DocRef::Scene(id) = doc else {
            return self.apply_replacements(doc, edits, window, cx);
        };
        let editors: Vec<_> = self.panes().filter_map(|pane| pane.open.as_ref()?.editor_for_document(id, cx)).collect();
        let Some(first) = editors.first() else {
            return self.project.replace_text(doc, edits).map_err(|e| e.to_string());
        };
        if editors.iter().any(|editor| editor.read(cx).suggesting()) {
            return Err("Switch to Editing to replace text.".into());
        }
        let prose: Vec<_> = edits
            .iter()
            .filter(|e| e.field == Field::Prose)
            .map(|e| (e.range.clone(), e.found.clone(), e.with.clone()))
            .collect();
        let fields: Vec<_> = edits.iter().filter(|e| e.field != Field::Prose).cloned().collect();
        let text = first.read(cx).text_str();
        if editors.iter().any(|editor| editor.read(cx).text_str() != text)
            || prose.iter().any(|(range, found, _)| text.get(range.clone()) != Some(found.as_str()))
        {
            return Err("The scene changed since the search.".into());
        }
        if !fields.is_empty() {
            self.save_now(cx);
            self.project.replace_text(doc, &fields).map_err(|e| e.to_string())?;
        }
        if !prose.is_empty() {
            for editor in editors {
                if !editor.update(cx, |ed, cx| ed.replace_matches(&prose, window, cx)) {
                    return Err("The scene changed since the search.".into());
                }
            }
        }
        Ok(edits.len())
    }

    /// Sheet and note edits, and the synchronous Review mentions workflow.
    fn apply_replacements(
        &mut self,
        doc: &DocRef,
        edits: &[Replacement],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<usize, String> {
        if self.suggesting_in(doc, cx) {
            return Err("Switch to Editing to replace text.".into());
        }
        if !self.open_is(doc) {
            let old_note = match doc {
                DocRef::Note(path) | DocRef::NoteFolder(path) => NotePath::page_path(path),
                DocRef::Scene(_)
                | DocRef::Section(_)
                | DocRef::Entity(_)
                | DocRef::Event(_)
                | DocRef::Fact(_)
                | DocRef::Thread(_) => None,
            };
            let n = self.project.replace_text(doc, edits).map_err(|e| e.to_string())?;
            if let Some(old) = old_note
                && let Some(new_path) = renamed_note_path(doc, &old, edits)
            {
                self.note_moved(&old, &new_path, cx);
            }
            return Ok(n);
        }
        let (prose, fields): (Vec<&Replacement>, Vec<&Replacement>) =
            edits.iter().partition(|e| e.field == Field::Prose);
        if !fields.is_empty() {
            // Save before replacing fields or a document title in the project,
            // then refresh the editor.
            self.save_now(cx);
            let old_note = match doc {
                DocRef::Note(path) => NotePath::page_path(path),
                DocRef::Scene(_)
                | DocRef::Section(_)
                | DocRef::Entity(_)
                | DocRef::Event(_)
                | DocRef::Fact(_)
                | DocRef::Thread(_)
                | DocRef::NoteFolder(_) => None,
            };
            let fields: Vec<Replacement> = fields.into_iter().cloned().collect();
            self.project.replace_text(doc, &fields).map_err(|e| e.to_string())?;
            if let Some(old) = old_note
                && let Some(new_path) = renamed_note_path(doc, &old, &fields)
            {
                self.note_moved(&old, &new_path, cx);
            }
            let focused = self.prose_editor(cx).is_some_and(|editor| editor.read(cx).is_focused(window, cx));
            self.reopen(focused, window, cx);
        }
        if !prose.is_empty() {
            let editor = self.prose_editor(cx).ok_or("the open document has no prose")?;
            let edits: Vec<_> = prose.iter().map(|e| (e.range.clone(), e.found.clone(), e.with.clone())).collect();
            let done = editor.update(cx, |editor, cx| editor.replace_matches(&edits, window, cx));
            if !done {
                return Err("the text changed since the search".into());
            }
        }
        Ok(edits.len())
    }

    fn save_documents_in_other_pane(&mut self, cx: &mut Context<Self>) {
        self.in_other_pane(cx, |ws, cx| {
            if ws.open_document_id().is_some() || matches!(ws.manuscript(), Some(ManuscriptDoc::Reading(_))) {
                ws.save_now(cx);
            }
        });
    }

    fn suggesting_in(&self, doc: &DocRef, cx: &App) -> bool {
        self.panes().filter_map(|pane| pane.open.as_ref()).any(|open| {
            let editor = if let DocRef::Scene(id) = doc {
                open.editor_for_document(id, cx)
            } else {
                Self::matches_doc(open, doc).then(|| open.prose(cx)).flatten()
            };
            editor.is_some_and(|e| e.read(cx).suggesting())
        })
    }

    fn open_is(&self, doc: &DocRef) -> bool {
        self.pane.open.as_ref().is_some_and(|open| Self::matches_doc(open, doc))
    }

    fn matches_doc(open: &OpenDoc, doc: &DocRef) -> bool {
        match (doc, &open.target, &open.doc) {
            (DocRef::Scene(a), BinderRef::Document(b), Doc::Document(_))
            | (DocRef::Entity(a), BinderRef::Entity(b), Doc::Entity(_))
            | (DocRef::Event(a), BinderRef::Event(b), Doc::Record(_))
            | (DocRef::Fact(a), BinderRef::Fact(b), Doc::Record(_))
            | (DocRef::Thread(a), BinderRef::Thread(b), Doc::Record(_)) => a == b,
            (DocRef::Note(a), BinderRef::Note(b), Doc::Note(_)) => *a == b.to_project(),
            _ => false,
        }
    }

    /// Bring everything that shows the documents up to date.
    fn after_replacing(&mut self, changed: &Changed, cx: &mut Context<Self>) {
        if changed.codex {
            self.codex_changed(cx);
        }
        if changed.story {
            self.story_changed(cx);
        }
        if changed.sections {
            self.structure_changed(cx);
        } else if changed.scenes {
            self.update_stale(cx);
            self.refresh_binder(cx);
        }
        if changed.scenes || changed.sections {
            for open in self.panes().filter_map(|pane| pane.open.as_ref()) {
                if let Doc::Manuscript(ManuscriptDoc::Reading(view)) = &open.doc {
                    view.update(cx, |v, cx| v.project_changed(&self.project, cx));
                }
            }
        }
        if changed.notes {
            self.refresh_binder(cx);
        }
        self.inspector_dirty = true;
        self.review_changed(cx);
    }
}

impl Workspace {
    /// A checked selection from Review mentions. A document beside the sheet
    /// has a live editor too. Save it in place without changing focus.
    pub(super) fn replace_mentions(
        &mut self,
        edits: Vec<(longhand_core::Slug, Vec<Replacement>)>,
        name: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<String, String> {
        let mut made = 0;
        let mut scenes = 0;
        let mut failure = None;
        for (id, changes) in edits {
            let mut apply = |ws: &mut Self, cx: &mut Context<Self>| {
                let doc = DocRef::Scene(id.clone());
                let n = ws.apply_replacements(&doc, &changes, window, cx)?;
                if ws.open_is(&doc) && !ws.save_to_leave(cx) {
                    return Err("couldn't save the edited scene".to_owned());
                }
                Ok(n)
            };
            let result = if self.is_beside(&BinderRef::Document(id.clone())) {
                self.in_other_pane(cx, apply).expect("a scene is open beside the lead")
            } else {
                apply(self, cx)
            };
            match result {
                Ok(n) => {
                    made += n;
                    scenes += 1;
                }
                Err(e) => {
                    failure = Some(format!("Stopped at “{id}”. {e}"));
                    break;
                }
            }
        }
        self.after_replacing(&Changed { scenes: true, ..Changed::default() }, cx);
        let count = short_count(made, scenes, true);
        if made > 0 && !self.commit_blocking(Some(format!("Update mentions of “{name}”: {count}")), cx) {
            return Err(format!("Updated {count}, but the checkpoint failed. Check History before continuing."));
        }
        if let Some(e) = failure {
            return Err(format!("Updated {count}. {e}"));
        }
        Ok(count)
    }
}

/// Compute the destination [`NotePath`] when `edits` rename a note or note folder.
fn renamed_note_path(doc: &DocRef, old: &NotePath, edits: &[Replacement]) -> Option<NotePath> {
    let name_edits: Vec<&Replacement> = edits.iter().filter(|e| e.field == Field::Name).collect();
    if name_edits.is_empty() {
        return None;
    }
    let is_folder = matches!(doc, DocRef::NoteFolder(_));
    let mut name = if is_folder { old.file_name().to_owned() } else { old.name().to_owned() };
    search::apply(&mut name, &name_edits).ok()?;
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return None;
    }
    let ext = old.file_name().strip_prefix(old.name()).unwrap_or("");
    let file_name = if is_folder { trimmed.to_owned() } else { format!("{trimmed}{ext}") };
    let project_path = match old.parent() {
        Some(parent) => format!("{}/{file_name}", parent.to_project()),
        None => format!("{}/{file_name}", old.section().directory()),
    };
    NotePath::page_path(&project_path)
}
