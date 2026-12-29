//! Structured edits run in one workspace update, outside the prose undo stack.

use gpui_kit::*;
use longhand_core::items::Section;
use longhand_core::note::{NotePath, web::{Bookmark, Excerpt, Source}};
use longhand_core::{Error, Result};

use super::{CopyBookmarkSource, NoteDoc, OpenBookmarkSource, Workspace};
use crate::editor::SceneEditor;
use crate::workspace::Doc;

#[cfg(test)]
pub(crate) struct AfterBookmarkWrite(pub fn(&std::path::Path));
#[cfg(test)]
impl Global for AfterBookmarkWrite {}

#[cfg(test)]
pub(crate) struct FailBookmarkWrite;
#[cfg(test)]
impl Global for FailBookmarkWrite {}

pub enum Change {
    Source(Source),
    Add(String),
    Delete(String),
}

/// Keep the proposal on failure. A successful submission consumes its origin,
/// even when it was a no-op.
#[derive(Clone)]
pub struct Origin {
    pub(super) owner: WeakEntity<Workspace>,
    generation: u64,
    path: NotePath,
    editor: Entity<SceneEditor>,
    revision: u64,
    page: Bookmark,
    submitted: std::rc::Rc<std::cell::Cell<bool>>,
}

impl Origin {
    pub(super) fn published(&self) -> bool {
        self.submitted.get()
    }

    pub(super) fn excerpt(&self, id: &str) -> Option<&Excerpt> {
        self.page.excerpts().iter().find(|entry| entry.id == id)
    }

    pub(super) fn has_excerpts(&self) -> bool {
        !self.page.excerpts().is_empty()
    }

    pub(in crate::workspace) fn show_excerpts(&self, window: &mut Window, cx: &mut App) {
        self.owner.update(cx, |ws, cx| {
            if ws.check_origin(self, cx.entity_id(), cx).is_ok() && self.has_excerpts() {
                ws.show_excerpts(window, cx);
            }
        }).ok(); // Window closed.
    }

    pub(super) fn source(&self) -> &Source {
        self.page.source()
    }

    pub(in crate::workspace) fn edit(&self, window: &mut Window, cx: &mut App) {
        self.owner.update(cx, |ws, cx| {
            match ws.check_origin(self, cx.entity_id(), cx) {
                Ok(_) => super::web_form::edit_source(self.clone(), window, cx),
                Err(error) => ws.report(error.to_string().into(), cx),
            }
        }).ok(); // Window closed.
    }

    pub(in crate::workspace) fn run_source(&self, open: bool, window: &mut Window, cx: &mut App) {
        self.owner.update(cx, |ws, cx| ws.use_source(self, open, window, cx)).ok(); // The window may have closed.
    }
    fn live_address(&self, cx: &App) -> Option<longhand_core::web::WebAddress> {
        let workspace = self.owner.upgrade()?;
        workspace.read(cx).checked_bookmark_source(self, workspace.entity_id(), cx)
    }
}

fn stale() -> Error {
    Error::Invalid("The page changed. Reopen it before saving these details.".into())
}

impl Workspace {
    pub(crate) fn is_web_page(&self, editor: EntityId, generation: u64, cx: &App) -> bool {
        !self.in_reading_mode() && self.web_generation.get() == generation
            && self.prose_editor(cx).is_some_and(|e| e.entity_id() == editor)
    }

    pub fn create_bookmark(&mut self, section: Section, folder: Option<&NotePath>, title: &str, source: &Source, cx: &mut Context<Self>) -> Result<NotePath> {
        let path = self.project.create_bookmark(section, folder, title, source)?;
        self.record_local_save();
        self.notes_changed(cx);
        Ok(path)
    }

    pub fn bookmark_origin(&self, cx: &Context<Self>) -> Option<Origin> {
        self.source_origin(cx, cx.weak_entity())
    }

    pub(super) fn source_origin(&self, cx: &App, owner: WeakEntity<Workspace>) -> Option<Origin> {
        let open = self.pane.open.as_ref()?;
        let Doc::Note(NoteDoc::Text(editor)) = &open.doc else { return None };
        let path = open.note_path()?;
        let body = editor.read(cx);
        Some(Origin {
            owner,
            generation: self.web_generation.get(),
            path: path.clone(),
            editor: editor.clone(),
            revision: body.bookmark_revision()?,
            page: body.page_base.as_ref()?.bookmark()?.clone(),
            submitted: Default::default(),
        })
    }

    fn checked_bookmark_source(&self, origin: &Origin, id: EntityId, cx: &App) -> Option<longhand_core::web::WebAddress> {
        self.check_origin(origin, id, cx).ok()?;
        longhand_core::web::WebAddress::parse(&origin.page.source().url).ok()
    }

    pub(super) fn check_origin(&self, origin: &Origin, id: EntityId, cx: &App) -> Result<String> {
        let body = origin.editor.read(cx);
        let base = body.page_base.as_ref().ok_or_else(stale)?;
        if origin.submitted.get() || origin.owner.entity_id() != id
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

    pub(in crate::workspace) fn has_source(&self, cx: &App) -> bool {
        !self.in_reading_mode() && self.prose_editor(cx).is_some_and(|editor| {
            let body = editor.read(cx);
            body.bookmark_revision().is_some() && body.page_base.as_ref().is_some_and(|base| base.bookmark().is_some())
        })
    }

    pub(in crate::workspace) fn open_source(&mut self, id: EntityId, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(origin) = self.bookmark_origin(cx).filter(|origin| origin.editor.entity_id() == id) {
            self.use_source(&origin, true, window, cx);
        }
    }

    pub(super) fn on_open_source(&mut self, _: &OpenBookmarkSource, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(origin) = self.bookmark_origin(cx) {
            self.use_source(&origin, true, window, cx);
        }
    }

    pub(super) fn on_copy_source(&mut self, _: &CopyBookmarkSource, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(origin) = self.bookmark_origin(cx) {
            self.use_source(&origin, false, window, cx);
        }
    }

    pub(in crate::workspace) fn use_source(&mut self, origin: &Origin, open: bool, window: &mut Window, cx: &mut Context<Self>) {
        let address = self.checked_bookmark_source(origin, cx.entity_id(), cx);
        let Some(address) = address else {
            self.report("The bookmark changed. Check the page and try again.".into(), cx);
            return;
        };
        if open {
            let origin = origin.clone();
            crate::editor::web::review::review_address(address, move |cx| origin.live_address(cx), window, cx);
        } else {
            cx.write_to_clipboard(ClipboardItem::new_string(address.supplied().to_owned()));
        }
    }

    pub fn save_bookmark(&mut self, origin: &mut Origin, change: &Change, cx: &mut Context<Self>) -> Result<Option<String>> {
        self.check_origin(origin, cx.entity_id(), cx)?;
        let page = &origin.page;
        let mut added = None;
        let revised = match change {
            Change::Source(source) => page.with_source(source)?,
            Change::Add(text) => {
                let id = uuid::Uuid::new_v4().to_string();
                added = Some(id.clone());
                page.with_excerpt(&Excerpt {
                    id,
                    text: text.replace("\r\n", "\n").replace('\r', "\n"),
                    source: page.source().clone(),
                })?
            }
            Change::Delete(id) => page.without_excerpt(id)?,
        };
        if revised.header() != page.header() {
            self.publish_bookmark_change(origin, change, &revised, cx)?;
        } else {
            origin.submitted.set(true);
        }

        Ok(added)
    }

    fn publish_bookmark_change(&mut self, origin: &mut Origin, change: &Change, revised: &Bookmark, cx: &mut Context<Self>) -> Result<()> {
        if !self.save_to_leave(cx) {
            return Err(Error::Invalid("Couldn't save the observations. Check the file and retry.".into()));
        }
        let expected = self.check_origin(origin, cx.entity_id(), cx)?;
        if self.project.note(&origin.path).is_none_or(|note| note.prose() != origin.editor.read(cx).text_str()) {
            return Err(stale());
        }
        if !matches!(change, Change::Add(_))
            && let Err(error) = self.checkpoint_bookmark(&origin.path.to_project(), &expected, cx)
        {
            self.schedule_commit(cx);
            return Err(error);
        }
        if self.check_origin(origin, cx.entity_id(), cx)? != expected {
            return Err(stale());
        }
        #[cfg(test)]
        if cx.has_global::<FailBookmarkWrite>() {
            cx.remove_global::<FailBookmarkWrite>();
            return Err(Error::Io {
                path: self.project.note_file(&origin.path),
                source: std::io::ErrorKind::StorageFull.into(),
            });
        }
        self.project.write_bookmark(&origin.path, &expected, revised)?;
        // A later error must never replay a published addition or deletion.
        origin.submitted.set(true);
        let saved = self.project.note(&origin.path).expect("the successful write cached the page");
        let published = saved.to_text();
        origin.editor.update(cx, |editor, cx| {
            editor.page_base = Some(saved.clone());
            cx.notify();
        });
        self.clear_source_match(cx);
        self.record_local_save();
        self.search_changed(cx);
        self.schedule_commit(cx);
        cx.notify();
        #[cfg(test)]
        if cx.has_global::<AfterBookmarkWrite>() {
            (cx.global::<AfterBookmarkWrite>().0)(&self.project.note_file(&origin.path));
        }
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
