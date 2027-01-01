//! Reviewing manuscript occurrences after saving a Codex edit (hitting Save,
//! renaming in the binder, or accepting an agent suggestion). Only the writer's
//! confirmation reaches the manuscript, and dismissing the modal with `x` or
//! `Escape` returns to editing the Codex entry without saving.

use std::cell::Cell;
use std::collections::BTreeMap;
use std::rc::Rc;

use gpui_kit::component::WindowExt as _;
use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::mentions::rename::{EntrySnapshot, Review};
use longhand_core::search::{Options, Scope};

use super::{Doc, SaveState, Workspace};
use crate::binder::BinderRef;
use crate::bottom_panel::Tab;
use crate::sheet::EntitySheet;
use view::Preview;

mod rows;
mod view;

/// Continuation run after a deferred Codex save finishes (e.g. quitting or
/// switching to another document once the writer confirms the rename review).
pub(super) type AfterCodexSave = Box<dyn FnOnce(&mut Window, &mut App) + 'static>;

/// Baseline captured when a Codex entry enters Edit mode.
pub(super) struct EditBaseline {
    snapshot: EntrySnapshot,
}

impl Workspace {
    /// Capture the current entry + linker snapshot before an immediate change
    /// (binder rename, accepted agent suggestion).
    pub(super) fn capture_codex_snapshot(&self, id: &Slug) -> Option<EntrySnapshot> {
        let meta = self.project.entity(id)?.meta().clone();
        Some(EntrySnapshot { meta, linker: (*self.linker).clone() })
    }

    /// Record the starting snapshot when a Codex entry enters Edit mode (unless
    /// a baseline for this edit session is already held).
    pub(super) fn begin_codex_edit(&mut self, id: &Slug) {
        if self.edit_baselines.contains_key(id) {
            return;
        }
        if let Some(snapshot) = self.capture_codex_snapshot(id) {
            self.edit_baselines.insert(id.clone(), EditBaseline { snapshot });
        }
    }

    /// Called when the writer hits Save (`Save` button, `Ctrl+S`, or `Ctrl+E`)
    /// while editing a Codex entry. Checks for affected manuscript occurrences
    /// against the *unsaved* draft first: if any exist, opens the review modal
    /// without saving to disk or leaving Edit mode.
    pub(super) fn request_codex_save(
        &mut self,
        sheet: &Entity<EntitySheet>,
        id: &Slug,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.request_codex_save_then(sheet, id, None, window, cx);
    }

    /// Same as [`Self::request_codex_save`], running `after_save` once the
    /// Codex entry is saved (either immediately when no manuscript occurrences
    /// are affected, or after the writer resolves the rename review dialog).
    /// Dismissing the review dialog with `x`/`Escape` skips `after_save`.
    pub(super) fn request_codex_save_then(
        &mut self,
        sheet: &Entity<EntitySheet>,
        id: &Slug,
        after_save: Option<AfterCodexSave>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.pane.target() == Some(&BinderRef::Entity(id.clone())) && self.check_missing(cx) {
            return self.ask_to_leave(move |window, cx| {
                if let Some(then) = after_save { then(window, cx); }
            }, window, cx);
        }
        if matches!(self.save_state_for_entity(id), Some(SaveState::Conflict)) {
            return;
        }
        let mut candidate_meta = sheet.read(cx).meta(cx);
        if let Some(entity) = self.project.entity(id) {
            candidate_meta.source_hashes = entity.meta().source_hashes.clone();
        }
        let alias_renames = sheet.read(cx).alias_renames(cx);
        let baseline = self.edit_baselines.get(id).map(|b| b.snapshot.clone());
        if let Some(snapshot) = baseline {
            // Save any edited document in the other pane first so the preview
            // reflects its current text, without touching this Codex entry.
            if self.pane.target() == Some(&BinderRef::Entity(id.clone())) {
                self.in_other_pane(cx, |ws, cx| {
                    if !matches!(ws.pane.open.as_ref().map(|o| &o.doc), Some(Doc::Entity(_))) {
                        ws.save_now(cx);
                    }
                });
            }
            if let Some(review) = Review::capture_draft(&self.project, id, &snapshot, candidate_meta, &alias_renames)
                && !review.hits.is_empty()
            {
                self.open_codex_review_dialog(review, snapshot, alias_renames, true, after_save, window, cx);
                return;
            }
        }
        if self.complete_deferred_codex_save(id, window, cx)
            && let Some(after) = after_save
        {
            window.defer(cx, move |window, cx| after(window, cx));
        }
    }

    fn save_state_for_entity(&self, id: &Slug) -> Option<&SaveState> {
        let target = BinderRef::Entity(id.clone());
        if self.pane.target() == Some(&target) {
            Some(&self.pane.save_state)
        } else if self.is_beside(&target) {
            self.beside.as_ref().map(|p| &p.save_state)
        } else {
            None
        }
    }

    /// Persist an edited Codex entry, clear its edit baseline, and switch the
    /// sheet back to View mode once the save succeeds. Returns `true` if saved.
    pub(super) fn complete_deferred_codex_save(
        &mut self,
        id: &Slug,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let target = BinderRef::Entity(id.clone());
        if self.pane.target() == Some(&target) {
            self.save_open_entry(window, cx)
        } else if self.is_beside(&target) {
            self.in_other_pane(cx, |ws, cx| ws.save_open_entry(window, cx)).unwrap_or(false)
        } else {
            false
        }
    }

    fn save_open_entry(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        self.save_now(cx);
        if !self.pane.is_saved() {
            return false;
        }
        self.focus_open(window, cx);
        true
    }

    /// Called when a Codex sheet leaves Edit mode programmatically:
    /// compares the edit-start snapshot against the saved Codex entry and opens
    /// the review dialog automatically if any linked occurrences were affected.
    pub(super) fn finish_codex_edit(
        &mut self,
        id: &Slug,
        alias_renames: BTreeMap<String, String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(baseline) = self.edit_baselines.remove(id) else {
            return;
        };
        self.maybe_open_codex_review(id, baseline.snapshot, alias_renames, window, cx);
    }

    /// Open the Update manuscript dialog if `snapshot → current` affects at
    /// least one linked occurrence in the manuscript.
    pub(super) fn maybe_open_codex_review(
        &mut self,
        id: &Slug,
        snapshot: EntrySnapshot,
        alias_renames: BTreeMap<String, String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Err(e) = self.save_both(cx) {
            return self.report(e.into(), cx);
        }
        self.refresh_from_disk(window, cx);
        self.refresh_beside(window, cx);
        let Some(review) = Review::capture(&self.project, id, &snapshot, &alias_renames) else {
            return;
        };
        if review.hits.is_empty() {
            return;
        }
        self.open_codex_review_dialog(review, snapshot, alias_renames, false, None, window, cx);
    }

    #[expect(clippy::too_many_arguments, reason = "review dialog options from workspace save and rename flows")]
    pub(super) fn open_codex_review_dialog(
        &mut self,
        review: Review,
        snapshot: EntrySnapshot,
        alias_renames: BTreeMap<String, String>,
        defer_save: bool,
        after_save: Option<AfterCodexSave>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let active = self.mention_book(cx);
        let workspace = cx.entity().downgrade();
        let entry_name = review.entry_name.clone();
        let handled = Rc::new(Cell::new(false));
        let preview = cx.new(|cx| {
            Preview::new(
                workspace.clone(),
                &self.project,
                review,
                snapshot,
                alias_renames,
                active.as_ref(),
                defer_save,
                after_save,
                handled.clone(),
                cx,
            )
        });
        let first = Cell::new(true);
        window.open_dialog(cx, move |dialog, window, cx| {
            if first.replace(false) {
                preview.read(cx).focus.clone().focus(window, cx);
            }
            let handled = handled.clone();
            let workspace = workspace.clone();
            dialog
                .title(format!("Update manuscript for “{entry_name}”"))
                .w(px(880.).min(window.viewport_size().width - px(28.)))
                .on_close(move |_, window, cx| {
                    if defer_save && !handled.get() {
                        workspace.update(cx, |ws, cx| ws.focus_open(window, cx)).ok();
                    }
                })
                .child(preview.clone())
        });
    }

    /// Re-open the draft review dialog for an entity whose save is deferred.
    pub(super) fn refresh_deferred_codex_review(
        &mut self,
        id: &Slug,
        after_save: Option<AfterCodexSave>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let target = BinderRef::Entity(id.clone());
        let sheet = if self.pane.target() == Some(&target) {
            match self.pane.open.as_ref().map(|o| &o.doc) {
                Some(Doc::Entity(s)) => Some(s.clone()),
                _ => None,
            }
        } else if self.is_beside(&target) {
            match self.beside.as_ref().and_then(|p| p.open.as_ref()).map(|o| &o.doc) {
                Some(Doc::Entity(s)) => Some(s.clone()),
                _ => None,
            }
        } else {
            None
        };
        if let Some(sheet) = sheet {
            self.request_codex_save_then(&sheet, id, after_save, window, cx);
        }
    }

    /// The sheet often replaced the document that identified the active
    /// manuscript. Fall back to the other pane, then recent documents.
    fn mention_book(&self, cx: &App) -> Option<Slug> {
        self.active_book(cx)
            .or_else(|| {
                self.beside
                    .iter()
                    .filter_map(|p| p.target().cloned())
                    .chain(self.recent_items.iter().filter_map(|s| BinderRef::parse(s)))
                    .find_map(|item| {
                        let book = if let BinderRef::Document(id) = item {
                            self.project.document_manuscript(&id)
                        } else if let BinderRef::Section(id) = item {
                            self.project.manuscript_of(&id)
                        } else {
                            None
                        };
                        book.map(|b| b.id.clone())
                    })
            })
            .or_else(|| self.project.manuscripts().next().map(|b| b.id.clone()))
    }

    pub(super) fn apply_mentions_for_save(
        &mut self,
        review: &Review,
        choices: &BTreeMap<usize, String>,
        defer_save: bool,
        id: &Slug,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        if !defer_save {
            return self.apply_mentions(review, choices, window, cx);
        }
        // Save any edited non-entity document in the other pane first, without
        // touching the deferred Codex entry so `review.plan` checks it cleanly.
        self.in_other_pane(cx, |ws, cx| {
            if !matches!(ws.pane.open.as_ref().map(|o| &o.doc), Some(Doc::Entity(_))) {
                ws.save_now(cx);
            }
        });
        self.refresh_from_disk(window, cx);
        self.refresh_beside(window, cx);
        let batch = review.plan(&self.project, choices).map_err(|e| e.to_string())?;
        if !self.commit_first("No mentions changed", cx) {
            return Err("Couldn’t checkpoint the project. No mentions changed.".into());
        }
        if !self.complete_deferred_codex_save(id, window, cx) {
            return Err("Couldn’t save the Codex entry. No mentions changed.".into());
        }
        let count = self.replace_mentions(batch, &review.entry_name, window, cx)?;
        self.report_info(format!("Updated {} · {count}", review.entry_name).into(), None, cx);
        Ok(())
    }

    pub(super) fn apply_mentions(
        &mut self,
        review: &Review,
        choices: &BTreeMap<usize, String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        self.save_both(cx)?;
        self.refresh_from_disk(window, cx);
        self.refresh_beside(window, cx);
        if !self.commit_first("No mentions changed", cx) {
            return Err("Couldn’t checkpoint the project. No mentions changed.".into());
        }
        let batch = review.plan(&self.project, choices).map_err(|e| e.to_string())?;
        let count = self.replace_mentions(batch, &review.entry_name, window, cx)?;
        self.report_info(format!("Updated {} · {count}", review.entry_name).into(), None, cx);
        Ok(())
    }

    pub(super) fn find_old_text(&mut self, query: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.show_bottom_panel_at(Tab::Search, window, cx);
        self.search.panel.update(cx, |panel, cx| {
            panel.set_options(Options::default(), cx);
            panel.set_scope(Scope::Everything, cx);
            panel.set_query(query, window, cx);
            panel.focus_query(window, cx);
        });
        self.run_search(cx);
    }
}
