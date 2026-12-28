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

use gpui_kit::component::WindowExt as _;
use gpui_kit::*;
use longhand_core::note::NotePath;
use longhand_core::search::{self, DocRef, Field, Replacement};

use super::{Doc, Workspace};
use crate::binder::BinderRef;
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

struct Plan {
    corpus: search::Corpus,
    edits: Vec<(DocRef, Vec<Replacement>)>,
    protected: usize,
    pattern: String,
    with: String,
}

impl Plan {
    fn title(&self) -> String {
        let editable = self.edits.iter().map(|(_, changes)| changes.len()).sum();
        let all_scenes = self.edits.iter().all(|(doc, _)| matches!(doc, DocRef::Scene(_)));
        let count = short_count(editable, self.edits.len(), all_scenes);
        let matches = if editable == 1 { "match" } else { "matches" };
        let (count, rest) = count.split_once(" in ").unwrap_or((&count, ""));
        format!("Replace {count} {matches} in {rest}?")
    }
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
        let Some(current) = corpus.doc(&doc) else { return self.run_search(cx) };
        if current.protected(&field, &range) {
            return self.report(search::PROTECTED.into(), cx);
        }
        let text = current.text(&field).unwrap_or_default();
        if !field.matches(&query, text).contains(&range) {
            self.report("That match changed since the search; searching again.".into(), cx);
            return self.run_search(cx);
        }
        let Some(edit) = current.replacement(&field, range, &query, &with) else {
            return self.report(search::PROTECTED.into(), cx);
        };
        match self.apply_replacements(&doc, &[edit], window, cx) {
            Ok(0) => panel.update(cx, |panel, _| panel.resume_after(index)),
            Ok(_) => {
                let mut changed = Changed::default();
                changed.add(&doc);
                self.after_replacing(&changed, cx);
                self.schedule_commit(cx);
                panel.update(cx, |panel, _| panel.resume_after(index));
            }
            Err(e) => self.report(e.into(), cx),
        }
        self.run_search(cx);
    }

    fn replacement_plan(&mut self, cx: &mut Context<Self>) -> Option<Plan> {
        let panel = self.search.panel.read(cx);
        let query = panel.compiled(cx).ok()??;
        let with = panel.replacement(cx);
        let areas = panel.areas();
        let entire = panel.entire_project();
        let corpus = self.search_corpus(areas, entire, cx);
        let mut edits = Vec::new();
        let mut protected = 0;
        for doc in &corpus.docs {
            if entire && !areas.research && matches!(&doc.target, DocRef::Note(path) | DocRef::NoteFolder(path) if path.starts_with("research/")) {
                continue;
            }
            let (mut changes, skipped) = search::plan_matches(doc, &query, &with);
            protected += skipped;
            changes.retain(|edit| edit.found != edit.with);
            if !changes.is_empty() {
                edits.push((doc.target.clone(), changes));
            }
        }
        if edits.is_empty() {
            self.report(if protected > 0 { search::PROTECTED } else { "No editable matches." }.into(), cx);
            return None;
        }
        Some(Plan { corpus, edits, protected, pattern: query.pattern().to_owned(), with })
    }

    #[cfg(test)]
    pub(super) fn replacement_title(&mut self, cx: &mut Context<Self>) -> Option<String> {
        self.replacement_plan(cx).map(|plan| plan.title())
    }

    /// Ask, then replace every match.
    pub(super) fn confirm_replace_all(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(plan) = self.replacement_plan(cx) else { return };
        let title = plan.title();
        let mut description = format!(
            "“{}” becomes “{}”. Longhand saves the changes together in History. You can also undo the changes \
             in the open document in one step.",
            plan.pattern,
            plan.with
        );
        if plan.protected > 0 {
            description.push(' ');
            description.push_str(search::PROTECTED);
        }
        let this = cx.entity().downgrade();
        let confirmed = std::rc::Rc::new(plan.edits);
        window.open_alert_dialog(cx, move |alert, _, _| {
            let this = this.clone();
            let confirmed = confirmed.clone();
            alert.confirm().title(title.clone()).description(description.clone()).ok_text("Replace all").on_ok(
                move |_, window, cx| {
                    this.update(cx, |this, cx| this.replace_confirmed(Some(&confirmed), window, cx)).ok();
                    true
                },
            )
        });
    }

    /// Replace every match in the search's scope, save, and commit it as
    /// one checkpoint ("Replace “Calder” with “Kader”: 42 in 17 scenes").
    #[cfg(test)]
    pub(super) fn replace_all(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.replace_confirmed(None, window, cx);
    }

    fn replace_confirmed(&mut self, confirmed: Option<&[(DocRef, Vec<Replacement>)]>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Plan { corpus, edits: mut planned, pattern, with, .. }) = self.replacement_plan(cx) else { return };
        if confirmed.is_some_and(|edits| edits != planned) {
            return self.report("The matches changed. Review them and choose Replace all again.".into(), cx);
        }
        // What was there before is a commit of its own, so this one is
        // only the replacement.
        if self.in_other_pane(cx, |ws, cx| {
            matches!(ws.pane.open.as_ref().map(|open| &open.doc), Some(Doc::Note(_))) && !ws.save_to_leave(cx)
        }) == Some(true) {
            return self.report("Save the page beside this one before replacing text.".into(), cx);
        }
        if !self.commit_first("Nothing was replaced", cx) {
            return;
        }
        let mut changed = Changed::default();
        let (mut made, mut docs, mut all_scenes) = (0, 0, true);
        let mut failed = Vec::new();
        // Rename note folders after notes, and deepest folders first, so
        // earlier renames never invalidate later paths.
        planned.sort_by_key(|(doc, _)| match doc {
            DocRef::NoteFolder(path) => (1, std::cmp::Reverse(path.matches('/').count())),
            DocRef::Scene(_)
            | DocRef::Section(_)
            | DocRef::Entity(_)
            | DocRef::Event(_)
            | DocRef::Fact(_)
            | DocRef::Thread(_)
            | DocRef::Note(_) => (0, std::cmp::Reverse(0)),
        });
        for (doc, edits) in planned {
            match self.apply_replacements(&doc, &edits, window, cx) {
                Ok(0) => continue,
                Ok(n) => {
                    made += n;
                    docs += 1;
                    all_scenes &= matches!(doc, DocRef::Scene(_));
                    changed.add(&doc);
                }
                Err(e) => failed.push(format!("{}: {e}", corpus.doc(&doc).map_or("", |d| d.title.as_str()))),
            }
        }
        self.in_other_pane(cx, |ws, cx| ws.save_now(cx));
        self.save_now(cx);
        self.after_replacing(&changed, cx);
        if made > 0 {
            let count = short_count(made, docs, all_scenes);
            self.commit(Some(format!("Replace “{pattern}” with “{with}”: {count}")), cx);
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

    /// Make `edits` in `doc`: through the editor if it's the open
    /// document's prose, otherwise through the project. Returns how many
    /// were made.
    pub(super) fn apply_replacements(
        &mut self,
        doc: &DocRef,
        edits: &[Replacement],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<usize, String> {
        if self.suggesting_in(doc, cx) || self.in_other_pane(cx, |ws, cx| ws.suggesting_in(doc, cx)) == Some(true) {
            return Err("Switch to Editing to replace text.".into());
        }
        if !self.open_is(doc) {
            if matches!(doc, DocRef::Note(_))
                && let Some(result) = self.in_other_pane(cx, |ws, cx| {
                    ws.open_is(doc).then(|| ws.apply_replacements(doc, edits, window, cx))
                }).flatten()
            {
                return result;
            }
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
        if let DocRef::Note(path) = doc {
            let current = self.open_search_doc(cx).ok_or("The page is no longer open.")?;
            current.check_page_edits(edits)?;
            let path = NotePath::page_path(path).ok_or("Invalid page path.")?;
            self.project.check_note_on_disk(&path).map_err(|e| e.to_string())?;
        }
        let (prose, fields): (Vec<&Replacement>, Vec<&Replacement>) =
            edits.iter().filter(|edit| edit.found != edit.with).partition(|e| e.field == Field::Prose);
        let count = prose.len() + fields.len();
        if !fields.is_empty() {
            // A sheet's fields, a note's, a record's, or a scene's title:
            // saved, changed in the project, and shown again.
            if !self.save_to_leave(cx) {
                return Err("Couldn't save the open document.".into());
            }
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
            // A text page follows its rename in place. Reopening a repaired
            // page here would hide its header and shift the remaining ranges.
            if !matches!(self.pane.open.as_ref().map(|open| &open.doc), Some(Doc::Note(super::doc::NoteDoc::Text(_)))) {
                let focused = self.prose_editor(cx).is_some_and(|editor| editor.read(cx).is_focused(window, cx));
                self.reopen(focused, window, cx);
            }
        }
        if !prose.is_empty() {
            let editor = self.prose_editor(cx).ok_or("the open document has no prose")?;
            let edits: Vec<_> = prose.iter().map(|e| (e.range.clone(), e.found.clone(), e.with.clone())).collect();
            let done = editor.update(cx, |editor, cx| editor.replace_matches(&edits, window, cx));
            if !done {
                return Err("the text changed since the search".into());
            }
        }
        Ok(count)
    }

    fn suggesting_in(&self, doc: &DocRef, cx: &App) -> bool {
        if let DocRef::Scene(id) = doc
            && let Some(Doc::Manuscript(crate::manuscript::ManuscriptDoc::Reading(view))) =
                self.pane.open.as_ref().map(|open| &open.doc)
        {
            return view.read(cx).mounted_editor(id).is_some_and(|e| e.read(cx).suggesting());
        }
        self.open_is(doc) && self.prose_editor(cx).is_some_and(|e| e.read(cx).suggesting())
    }

    /// Whether `doc` is the open document.
    fn open_is(&self, doc: &DocRef) -> bool {
        let Some(open) = &self.pane.open else { return false };
        match (doc, &open.target, &open.doc) {
            (DocRef::Scene(a), BinderRef::Scene(b), Doc::Scene(_))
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
        if changed.notes {
            self.refresh_binder(cx);
        }
        self.inspector_dirty = true;
        self.review_changed(cx);
    }
}

impl Workspace {
    /// A checked selection from Review mentions. A scene beside the sheet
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
            let result = if self.is_beside(&BinderRef::Scene(id.clone())) {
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
