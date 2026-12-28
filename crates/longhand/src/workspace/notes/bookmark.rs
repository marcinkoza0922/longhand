//! Structured edits run in one workspace update, outside the prose undo stack.
#![cfg_attr(not(test), expect(dead_code, reason = "the web reference dialogs are delivered in later phases"))]

use gpui_kit::*;
use longhand_core::items::Section;
use longhand_core::note::{NotePath, web::{Bookmark, Excerpt, Source}};
use longhand_core::{Error, Result};

use super::{NoteDoc, Workspace};
use crate::editor::SceneEditor;
use crate::workspace::Doc;

pub enum Change {
    Source(Source),
    Add(String),
    Delete(String),
}

/// Keep the proposal on failure. A successful submission consumes its origin,
/// even when it was a no-op.
pub struct Origin {
    workspace: EntityId,
    generation: u64,
    path: NotePath,
    editor: Entity<SceneEditor>,
    revision: u64,
    page: Bookmark,
    submitted: bool,
}

fn stale() -> Error {
    Error::Invalid("The page changed. Reopen it before saving these details.".into())
}

impl Workspace {
    pub fn create_bookmark(&mut self, section: Section, folder: Option<&NotePath>, title: &str, source: &Source, cx: &mut Context<Self>) -> Result<NotePath> {
        let path = self.project.create_bookmark(section, folder, title, source)?;
        self.record_local_save();
        self.notes_changed(cx);
        Ok(path)
    }

    pub fn bookmark_origin(&self, cx: &Context<Self>) -> Option<Origin> {
        let open = self.pane.open.as_ref()?;
        let Doc::Note(NoteDoc::Text(editor)) = &open.doc else { return None };
        let path = open.note_path()?;
        let body = editor.read(cx);
        Some(Origin {
            workspace: cx.entity_id(),
            generation: self.web_generation.get(),
            path: path.clone(),
            editor: editor.clone(),
            revision: body.bookmark_revision()?,
            page: body.page_base.as_ref()?.bookmark()?.clone(),
            submitted: false,
        })
    }

    fn check_origin(&self, origin: &Origin, cx: &Context<Self>) -> Result<String> {
        let body = origin.editor.read(cx);
        let base = body.page_base.as_ref().ok_or_else(stale)?;
        if origin.submitted || origin.workspace != cx.entity_id()
            || !self.is_web_page(origin.editor.entity_id(), origin.generation, cx)
            || self.open_note_path() != Some(&origin.path)
            || body.bookmark_revision() != Some(origin.revision)
            || base.bookmark().is_none_or(|page| page.header() != origin.page.header())
        {
            return Err(stale());
        }
        let expected = base.to_text();
        self.project.check_bookmark(&origin.path, &expected)?;
        Ok(expected)
    }

    pub fn save_bookmark(&mut self, origin: &mut Origin, change: &Change, cx: &mut Context<Self>) -> Result<()> {
        self.check_origin(origin, cx)?;
        let page = &origin.page;
        let revised = match change {
            Change::Source(source) => page.with_source(source)?,
            Change::Add(text) => page.with_excerpt(&Excerpt {
                id: uuid::Uuid::new_v4().to_string(),
                text: text.clone(),
                source: page.source().clone(),
            })?,
            Change::Delete(id) => page.without_excerpt(id)?,
        };
        if revised.header() != page.header() {
            return self.publish_bookmark_change(origin, change, &revised, cx);
        }
        origin.submitted = true;
        Ok(())
    }

    fn publish_bookmark_change(&mut self, origin: &mut Origin, change: &Change, revised: &Bookmark, cx: &mut Context<Self>) -> Result<()> {
        if !self.save_to_leave(cx) {
            return Err(Error::Invalid("Couldn't save the observations. Check the file and retry.".into()));
        }
        let expected = self.check_origin(origin, cx)?;
        if self.project.note(&origin.path).is_none_or(|note| note.prose() != origin.editor.read(cx).text_str()) {
            return Err(stale());
        }
        if !matches!(change, Change::Add(_))
            && let Err(error) = self.checkpoint_bookmark(&origin.path.to_project(), &expected, cx)
        {
            self.schedule_commit(cx);
            return Err(error);
        }
        if self.check_origin(origin, cx)? != expected {
            return Err(stale());
        }
        self.project.write_bookmark(&origin.path, &expected, revised)?;
        // A later error must never replay a published addition or deletion.
        origin.submitted = true;
        let saved = self.project.note(&origin.path).expect("the successful write cached the page");
        let published = saved.to_text();
        origin.editor.update(cx, |editor, cx| {
            editor.page_base = Some(saved.clone());
            cx.notify();
        });
        self.record_local_save();
        self.search_changed(cx);
        self.schedule_commit(cx);
        cx.notify();
        self.verify_publication(&origin.path, &published)
    }

    fn verify_publication(&mut self, path: &NotePath, published: &str) -> Result<()> {
        if let Err(error) = self.project.check_bookmark(path, published) {
            // Keep the editor's base at the version we wrote. A refresh can
            // now distinguish it from the competing file and retain dirty text.
            self.pane.save_state = super::super::SaveState::Conflict;
            return Err(Error::Invalid(format!(
                "The page was saved, but couldn't be verified. Reload it before retrying. {error}"
            )));
        }
        Ok(())
    }
}
