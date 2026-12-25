//! Reviewing manuscript occurrences after finishing a Codex edit (hitting
//! Done, leaving Edit mode, renaming in the binder, or accepting an agent
//! proposal). Only the writer's confirmation reaches the manuscript.

use std::cell::Cell;
use std::collections::BTreeMap;

use gpui_kit::component::WindowExt as _;
use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::mentions::rename::{EntrySnapshot, Review};
use longhand_core::search::{Options, Scope};

use super::Workspace;
use crate::binder::BinderRef;
use crate::bottom_panel::Tab;
use view::Preview;

mod rows;
mod view;

/// Baseline captured when a Codex entry enters Edit mode.
pub(super) struct EditBaseline {
    snapshot: EntrySnapshot,
}

impl Workspace {
    /// Capture the current entry + linker snapshot before an immediate change
    /// (binder rename, accepted agent proposal).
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

    /// Called when the writer hits Done (or switches away from an edited sheet):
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
        self.open_codex_review_dialog(review, snapshot, alias_renames, window, cx);
    }

    fn open_codex_review_dialog(
        &mut self,
        review: Review,
        snapshot: EntrySnapshot,
        alias_renames: BTreeMap<String, String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let active = self.mention_book(cx);
        let workspace = cx.entity().downgrade();
        let entry_name = review.entry_name.clone();
        let preview =
            cx.new(|cx| Preview::new(workspace, &self.project, review, snapshot, alias_renames, active.as_ref(), cx));
        let first = Cell::new(true);
        window.open_dialog(cx, move |dialog, window, cx| {
            if first.replace(false) {
                preview.read(cx).focus.clone().focus(window, cx);
            }
            dialog
                .title(format!("Update manuscript for “{entry_name}”"))
                .w(px(880.).min(window.viewport_size().width - px(28.)))
                .child(preview.clone())
        });
    }

    /// The sheet often replaced the scene that identified the active
    /// manuscript. Fall back to the other pane, then recent documents.
    fn mention_book(&self, cx: &App) -> Option<Slug> {
        self.active_book(cx)
            .or_else(|| {
                self.beside
                    .iter()
                    .filter_map(|p| p.target().cloned())
                    .chain(self.recent_items.iter().filter_map(|s| BinderRef::parse(s)))
                    .find_map(|item| {
                        let book = if let BinderRef::Scene(id) = item {
                            self.project.scene_manuscript(&id)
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
