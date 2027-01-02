//! The workspace's stack of binder changes. Moves and deletes are separate
//! from the text editor's undo, even when they affect the open document.

use gpui_kit::*;
use longhand_core::note::NotePath;
use longhand_core::structure::STRUCTURE_FILE;
use longhand_core::vcs::binder::Edit;
use longhand_core::{Error, Result as CoreResult};

use super::Workspace;
use crate::binder::BinderRef;

actions!(workspace, [UndoBinder]);

pub(super) struct Change {
    item: BinderRef,
    pub(super) message: SharedString,
    undo: Undo,
}

enum Undo {
    VisibleBreak(longhand_core::Slug),
    Files(Edit),
    Split { edit: Edit, second: longhand_core::Slug, cursor: usize },
    Attachments { page: NotePath, owner: uuid::Uuid, before: Vec<uuid::Uuid>, after: Vec<uuid::Uuid> },
    NoteMove { from: NotePath, to: NotePath, expected: [u8; 32] },
}

/// Captured before the operation. The removed files and the file rewritten
/// in place (the order, or an entry's group) need different checks.
pub(super) struct Pending {
    item: BinderRef,
    message: SharedString,
    removed: Option<Edit>,
    rewriting: Option<Edit>,
}

impl Workspace {
    pub(super) fn capture_item_settings(
        &self,
        item: &BinderRef,
        renamed: bool,
        upgrade: bool,
    ) -> CoreResult<Pending> {
        let mut change = self.capture_change(item, "Changed settings for", false)?;
        let order = change.rewriting.as_mut().expect("item settings always change the structure");
        let root = self.project.root();
        if renamed && matches!(item, BinderRef::Document(_)) {
            order.include(Edit::rewriting(root, self.file_of(item)?)?);
        }
        if upgrade && self.project.manifest.format >= longhand_core::manifest::COLLATION_FORMAT {
            order.include(Edit::rewriting(root, longhand_core::manifest::MANIFEST_FILE.to_owned())?);
        }
        Ok(change)
    }

    pub(super) fn record_visible_break(&mut self, id: &longhand_core::Slug, cx: &mut Context<Self>) {
        let item = BinderRef::Document(id.clone());
        let title = self.title_of(&item).unwrap_or_else(|| id.to_string());
        self.push_change(Change {
            item,
            message: format!("Changed the break before “{title}”").into(),
            undo: Undo::VisibleBreak(id.clone()),
        }, cx);
    }

    pub(super) fn toggle_visible_break(&mut self, id: &longhand_core::Slug) -> CoreResult<()> {
        let scene = self.project.document(id).ok_or_else(|| Error::Invalid("Scene unavailable.".into()))?;
        let mut meta = scene.meta().clone();
        meta.visible_break = !meta.visible_break;
        self.project.set_document_meta(meta)
    }

    fn file_of(&self, item: &BinderRef) -> CoreResult<String> {
        self.history_item(item).map(|doc| doc.path).ok_or_else(|| Error::Invalid("No file for this item.".into()))
    }

    pub(super) fn capture_top_level(&self, title: &str, cx: &App) -> CoreResult<Pending> {
        let root = self.project.root();
        let mut order = Edit::rewriting(root, STRUCTURE_FILE.to_owned())?;
        if self.project.manuscripts().next().is_none() {
            order.include(Edit::rewriting(root, longhand_core::manifest::MANIFEST_FILE.to_owned())?);
        }
        Ok(Pending {
            item: self.target(cx).unwrap_or(crate::binder::MANUSCRIPT),
            message: format!("Added “{title}”").into(),
            removed: None,
            rewriting: Some(order),
        })
    }

    pub(super) fn capture_change(&self, item: &BinderRef, verb: &str, remove: bool) -> CoreResult<Pending> {
        let root = self.project.root();
        let name = self.title_of(item).unwrap_or_else(|| item.id().to_string());
        let message = format!("{verb} “{name}”").into();
        let mut rewriting = None;
        let mut removed = None;
        if matches!(item, BinderRef::Section(_) | BinderRef::Document(_)) {
            let mut order = Edit::rewriting(root, STRUCTURE_FILE.to_owned())?;
            let section = if let BinderRef::Document(id) = item {
                self.project.structure.section_of(id).filter(|s| s.is_file(self.project.levels())).map(|s| &s.id)
            } else if let BinderRef::Section(id) = item {
                Some(id)
            } else {
                None
            };
            if (remove && self.project.book_settings(section).is_some())
                || self.project.manifest.format < longhand_core::manifest::COLLATION_FORMAT
            {
                order.include(Edit::rewriting(root, longhand_core::manifest::MANIFEST_FILE.to_owned())?);
            }
            rewriting = Some(order);
        } else if !remove {
            rewriting = Some(Edit::rewriting(root, self.file_of(item)?)?);
        }
        if remove && !matches!(item, BinderRef::Section(_)) {
            let mut folders = Vec::new();
            let mut paths = if let BinderRef::NoteFolder(path) = item {
                folders.push(path.to_project());
                folders.extend(
                    self.project.note_folders().into_iter().filter(|p| p.is_in(path)).map(NotePath::to_project),
                );
                self.project.files_at_note(path)?
            } else {
                let mut paths = vec![self.file_of(item)?];
                if let BinderRef::Document(id) = item {
                    let annotations = self.project.annotations_path(id);
                    if annotations.exists() || annotations.is_symlink() {
                        paths.push(
                            annotations.strip_prefix(root).expect("project annotations").to_string_lossy().into_owned(),
                        );
                    }
                }
                paths
            };
            // Deletion and conversion to the Codex remove page identities too.
            // Undo must reconnect relations and restore the page's attachments.
            if let BinderRef::Note(path) | BinderRef::NoteFolder(path) = item {
                let index = longhand_core::items::records::Index::read(root)?;
                index.check()?;
                for (id, record) in index.iter() {
                    if record.storage.is_none()
                        && record.path.note_path().is_some_and(|p| &p == path || p.is_in(path))
                    {
                        paths.push(format!("item-links/{id}.toml"));
                    }
                }
            }
            removed = Some(Edit::deleting(root, paths, folders)?);
        }
        Ok(Pending { item: item.clone(), message, removed, rewriting })
    }

    pub(super) fn before_move(&mut self, item: &BinderRef, cx: &mut Context<Self>) -> Option<Pending> {
        if !matches!(item, BinderRef::Document(_) | BinderRef::Section(_) | BinderRef::Entity(_)) {
            return None;
        }
        self.capture_change(item, "Moved", false).map_err(|e| self.report_error(e, cx)).ok()
    }

    /// Capture an item whose file will move to a new path (e.g. changing a
    /// Codex entry's type/subtype), without requiring a prior git snapshot.
    pub(super) fn before_file_move(&mut self, item: &BinderRef, cx: &mut Context<Self>) -> Option<Pending> {
        let root = self.project.root();
        let name = self.title_of(item).unwrap_or_else(|| item.id().to_string());
        let message = format!("Moved “{name}”").into();
        let removed = self
            .file_of(item)
            .and_then(|path| Edit::rewriting(root, path))
            .map_err(|e| self.report_error(e, cx))
            .ok()?;
        Some(Pending { item: item.clone(), message, removed: Some(removed), rewriting: None })
    }

    pub(super) fn before_removal(&mut self, item: &BinderRef, moving: bool, cx: &mut Context<Self>) -> Option<Pending> {
        let verb = if moving { "Moved" } else { "Deleted" };
        self.capture_change(item, verb, true)
            .map_err(|e| {
                self.report(format!("Nothing was {}. {e}", verb.to_lowercase()).into(), cx);
            })
            .ok()
    }

    pub(super) fn record_change(&mut self, change: Pending, cx: &mut Context<Self>) {
        self.finish_change(change, None, cx);
    }

    pub(super) fn finish_change(&mut self, change: Pending, created: Option<&BinderRef>, cx: &mut Context<Self>) {
        let Pending { item, message, removed, mut rewriting } = change;
        let root = self.project.root();
        if let Some(edit) = &mut rewriting
            && let Err(e) = edit.rewritten(root)
        {
            return self.report_error(e, cx);
        }
        let mut edit = match (removed, rewriting) {
            (Some(mut edit), Some(order)) => {
                edit.include(order);
                edit
            }
            (Some(edit), None) | (None, Some(edit)) => edit,
            (None, None) => return,
        };
        if let Some(new) = created
            && let Err(e) = self.file_of(new).and_then(|path| edit.created(root, path))
        {
            return self.report_error(e, cx);
        }
        if !edit.is_empty() {
            self.push_change(Change { item, message, undo: Undo::Files(edit) }, cx);
        }
    }

    pub(super) fn record_detach(&mut self, page: &NotePath, owner: uuid::Uuid, before: Vec<uuid::Uuid>, cx: &mut Context<Self>) {
        let Ok(after) = self.project.attachments(page) else { return };
        self.push_change(Change {
            item: BinderRef::Note(page.clone()),
            message: "Removed attachment".into(),
            undo: Undo::Attachments { page: page.clone(), owner, before, after },
        }, cx);
    }

    pub(super) fn record_note_move(&mut self, from: &NotePath, to: &NotePath, cx: &mut Context<Self>) {
        if from == to {
            return;
        }
        let item = if self.project.has_note_folder(to) {
            BinderRef::folder(from.clone())
        } else if self.project.note(to).is_some() {
            BinderRef::Note(from.clone())
        } else {
            BinderRef::Research(from.to_project())
        };
        let message = format!("Moved “{}”", from.name()).into();
        let expected = match self.project.note_move_fingerprint(to) {
            Ok(hash) => hash,
            Err(e) => return self.report(format!("{message}, but undo is unavailable. {e}").into(), cx),
        };
        let undo = Undo::NoteMove { from: from.clone(), to: to.clone(), expected };
        self.push_change(Change { item, message, undo }, cx);
    }

    pub(super) fn record_combination(&mut self, item: BinderRef, message: String, edit: Edit, cx: &mut Context<Self>) {
        self.push_change(Change { item, message: message.into(), undo: Undo::Files(edit) }, cx);
    }

    pub(super) fn record_split(
        &mut self, item: BinderRef, message: String, edit: Edit,
        second: longhand_core::Slug, cursor: usize, cx: &mut Context<Self>,
    ) {
        let undo = Undo::Split { edit, second, cursor };
        self.push_change(Change { item, message: message.into(), undo }, cx);
    }

    // docs/spec/editor.md#edit-021 — the input bubbles Undo when its own history runs out.
    pub(super) fn on_prose_undo(
        &mut self, _: &component::input::Undo, window: &mut Window, cx: &mut Context<Self>,
    ) {
        if let Some(Change { undo: Undo::Split { second, .. }, .. }) = self.binder_undo.last()
            && let Some((id, editor)) = self.annotated_document(cx)
            && id == *second && editor.read(cx).is_focused(window, cx)
        {
            self.on_undo_binder(&UndoBinder, window, cx);
        } else {
            cx.propagate();
        }
    }

    fn push_change(&mut self, change: Change, cx: &mut Context<Self>) {
        let message = change.message.clone();
        self.binder_undo.push(change);
        self.report_info(message, None, cx);
    }

    pub(super) fn on_undo_binder(&mut self, _: &UndoBinder, window: &mut Window, cx: &mut Context<Self>) {
        if self.binder_undo.is_empty() {
            return self.report("No binder changes to undo.".into(), cx);
        }
        if !self.save_all_to_leave(cx) {
            return self.report("Nothing was undone. There are unsaved edits.".into(), cx);
        }
        if !self.commit_first("Nothing was undone", cx) {
            return;
        }
        let Some(change) = self.binder_undo.pop() else { return };
        let result = match &change.undo {
            Undo::VisibleBreak(id) => self.toggle_visible_break(id),
            Undo::Files(edit) | Undo::Split { edit, .. } => edit.restore(self.project.root()),
            Undo::Attachments { page, owner, before, after } => self.project.restore_attachments(page, *owner, before, after),
            Undo::NoteMove { from, to, expected } => {
                self.project.undo_note_move(to, from, expected).map(|()| self.note_moved(to, from, cx))
            }
        };
        if let Err(e) = result {
            self.binder_undo.push(change);
            return self.report(format!("Couldn't undo the binder change. {e}").into(), cx);
        }
        self.refresh_from_disk(window, cx);
        if let Undo::Split { cursor, .. } = &change.undo
            && let BinderRef::Document(id) = &change.item
        {
            if let Some(crate::manuscript::ManuscriptDoc::Reading(view)) = self.manuscript().cloned()
                && view.read(cx).contains_document(id)
            {
                self.mount_inline_editor(&view, id, Some(*cursor), window, cx);
            } else {
                self.open_document(id.clone(), true, window, cx);
                if let Some((active, editor)) = self.annotated_document(cx) && active == *id {
                    editor.update(cx, |editor, cx| editor.set_cursor(*cursor, window, cx));
                }
            }
        }
        let mut selection = change.item;
        if let BinderRef::Document(scene) = &selection
            && self.manuscript().is_some_and(|doc| doc.is_corkboard_or_outline())
        {
            self.reveal_created_document(scene, cx);
            self.pane.story_selection = self.view_selection(cx);
            // After stepping up, the restored document can be represented by its
            // folder. Selecting the hidden document would open prose and steal focus.
            if matches!(self.manuscript(), Some(crate::manuscript::ManuscriptDoc::Corkboard(_)))
                && let Some(visible) = &self.pane.story_selection
            {
                selection = visible.clone();
            }
        }
        self.select_in_binder(&selection, cx);
        self.binder_reveal.hidden = (self.binder.read(cx).selected_item().is_none()
            && !self.binder_filter.read(cx).value().is_empty())
            .then(|| selection.clone());
        let message = format!("Undid: {}", change.message);
        let commit = match &change.undo {
            Undo::NoteMove { from, to, .. } => longhand_core::vcs::history::move_message(&message, &to.to_project(), &from.to_project()),
            Undo::VisibleBreak(_) | Undo::Files(_) | Undo::Split { .. } | Undo::Attachments { .. } => message.clone(),
        };
        if self.commit_blocking(Some(commit), cx) {
            self.report_info(message.into(), None, cx);
        } else {
            self.report("Undone, but the change couldn't be committed.".into(), cx);
        }
        // A blocking commit can take longer than the cue itself.
        if matches!(change.undo, Undo::Files(_) | Undo::Split { .. } | Undo::NoteMove { .. }) {
            self.flash_restored_item(&selection, cx);
        }
    }
}
