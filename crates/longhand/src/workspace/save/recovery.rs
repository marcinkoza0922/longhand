//! Preserve a dirty pane when its file disappears. Snapshot the saved metadata
//! before refresh removes it, but read the live edit when the writer chooses
//! Save a copy. See docs/spec/persistence.md#save-019.

use std::collections::{BTreeMap, BTreeSet};
use std::fs::File;
#[cfg(not(test))]
use std::io::Write as _;
use std::path::PathBuf;

use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::entity::EntityFile;
use longhand_core::note::Note;
use longhand_core::scene::{DocumentFile, DocumentMeta};
use longhand_core::story::records::to_toml;

use super::{Doc, SaveState, Workspace};
use crate::manuscript::ManuscriptDoc;
use crate::story::AnyRecord;

pub(in crate::workspace) struct Missing {
    pub(in crate::workspace) name: String,
    documents: BTreeMap<Slug, DocumentFile>,
    note: Option<Note>,
}

impl Workspace {
    fn edited_document_ids(&self, cx: &App) -> BTreeSet<Slug> {
        let mut ids = self.pane.pending_meta.keys().cloned().collect::<BTreeSet<_>>();
        if let Some(open) = &self.pane.open {
            ids.extend(open.document_id().cloned());
            if let Doc::Manuscript(ManuscriptDoc::Reading(view)) = &open.doc {
                ids.extend(view.read(cx).dirty_editors().into_iter().map(|(id, _)| id));
            }
        }
        ids
    }

    /// The watcher and the save timer can run in either order.
    pub(in crate::workspace) fn check_missing(&mut self, cx: &mut Context<Self>) -> bool {
        if self.pane.missing.is_some() {
            return true;
        }
        if self.pane.is_saved() && self.pane.pending_meta.is_empty() {
            return false;
        }
        let Some(open) = &self.pane.open else {
            return false;
        };
        if open
            .prose(cx)
            .is_some_and(|editor| editor.read(cx).has_typed_draft())
        {
            return false;
        }
        let document_ids = self.edited_document_ids(cx);
        let missing_document = document_ids.iter().find(|id| {
            self.project.document(id).is_none()
                || matches!(self.project.document_path(id).try_exists(), Ok(false))
        });
        let missing_file = matches!(
            open.doc,
            Doc::Entity(_) | Doc::Note(_) | Doc::Record(_) | Doc::Calendar(_)
        ) && (!self.exists(&open.target)
            || self.history_item(&open.target).is_some_and(|doc| {
                matches!(self.project.root().join(doc.path).try_exists(), Ok(false))
            }));
        if !missing_file && missing_document.is_none() {
            return false;
        }
        let name = self
            .title_of(&open.target)
            .unwrap_or_else(|| open.target.id().to_string());
        self.pane.missing = Some(Missing {
            name,
            documents: document_ids
                .into_iter()
                .filter_map(|id| self.project.document(&id).cloned().map(|file| (id, file)))
                .collect(),
            note: open
                .note_path()
                .and_then(|path| self.project.note(path))
                .cloned(),
        });
        self.pane.pending_save = None;
        self.pane.save_state = SaveState::Conflict;
        self.record_local_save();
        cx.notify();
        true
    }

    pub(in crate::workspace) fn save_recovery_copy(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        self.accept_inspector_draft(cx);
        match self.write_recovery(cx) {
            Ok(path) => {
                self.discard_edits(window, cx);
                self.report(format!("Saved a copy in {}", path.display()).into(), cx);
                true
            }
            Err(error) => {
                self.report(format!("Couldn’t save a copy. {error}").into(), cx);
                false
            }
        }
    }

    /// Keep the files together and outside the binder. A project archive
    /// includes this directory. A failed attempt leaves the pane intact.
    fn write_recovery(&self, cx: &App) -> Result<PathBuf, Box<dyn std::error::Error>> {
        let open = self.pane.open.as_ref().ok_or("The document closed.")?;
        let missing = self.pane.missing.as_ref().ok_or("The document changed.")?;
        let create = || tempfile::Builder::new()
            .prefix("Recovered-")
            .tempdir_in(self.project.root());
        #[cfg(test)]
        let dir = longhand_core::test_support::io(self.project.root(), longhand_core::test_support::Op::Directory, |_| create())?;
        #[cfg(not(test))]
        let dir = create()?;
        let write = |name: &str, text: &str| -> std::io::Result<()> {
            let path = dir.path().join(name);
            #[cfg(test)]
            {
                use longhand_core::test_support::{self, Op};
                let target = self.project.root().join(name);
                let mut file = test_support::io(&target, Op::Create, |_| File::create_new(path))?;
                test_support::write(&target, &mut file, text.as_bytes())
            }
            #[cfg(not(test))]
            {
                let mut file = File::create_new(path)?;
                file.write_all(text.as_bytes())?;
                file.sync_all()
            }
        };
        for id in self.edited_document_ids(cx) {
            let mut file = match missing.documents.get(&id).or_else(|| self.project.document(&id)) {
                Some(file) => file.clone(),
                None => DocumentFile::new(DocumentMeta::new(id.clone(), id.to_string()), "")?,
            };
            if let Some(meta) = self.pane.pending_meta.get(&id) {
                file.set_meta(meta.clone())?;
            }
            if let Some(editor) = open.editor_for_document(&id, cx) {
                let editor = editor.read(cx);
                let prose = editor.text_str();
                file.set_prose(prose);
                let annotations = editor.annotations().to_jsonl(prose);
                if !annotations.is_empty() {
                    write(&format!("{id}.jsonl"), &annotations)?;
                }
            }
            write(&format!("{id}.html"), &file.to_text())?;
        }
        match &open.doc {
            Doc::Entity(sheet) => {
                let sheet = sheet.read(cx);
                let file = EntityFile::new(sheet.meta(cx), sheet.prose(cx))?;
                write(&format!("{}.md", sheet.id()), &file.to_text())?;
            }
            Doc::Note(note) => {
                let path = open.note_path().ok_or("Missing note name.")?;
                let (fields, text) = note.content(cx);
                let base = missing
                    .note
                    .clone()
                    .unwrap_or_else(|| Note::parse(path, ""));
                write(
                    path.file_name(),
                    &base.edited(fields.as_ref(), &text)?.to_text(),
                )?;
            }
            Doc::Calendar(editor) => {
                let editor = editor.read(cx);
                write(&format!("{}.toml", editor.id()), &editor.text(cx))?;
            }
            Doc::Record(sheet) => {
                let (id, text) = match sheet.read(cx).record(cx) {
                    AnyRecord::Event(r) => (r.id.clone(), to_toml(&r)?),
                    AnyRecord::Fact(r) => (r.id.clone(), to_toml(&r)?),
                    AnyRecord::Thread(r) => (r.id.clone(), to_toml(&r)?),
                };
                write(&format!("{id}.toml"), &text)?;
            }
            Doc::Document(_)
            | Doc::Manuscript(_)
            | Doc::Timeline(_)
            | Doc::Knowledge(_)
            | Doc::Issues(_)
            | Doc::Research(_)
            | Doc::Manual(_)
            | Doc::History(_)
            | Doc::Progress(_)
            | Doc::Import(_) => {}
        }
        if dir.path().read_dir()?.next().is_none() {
            return Err("No edited files were available.".into());
        }
        Ok(dir.keep())
    }
}
