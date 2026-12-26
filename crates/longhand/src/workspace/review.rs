//! The bottom panel in the workspace (`docs/design/ui/README.md#layout`): its
//! place under the editor, the Review tab's items (proposals, suggestions
//! and comments by agents and Harper, and stale records), accepting and rejecting
//! proposals, and the status bar's count of them.

use std::rc::Rc;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{Sizable as _, WindowExt as _};
use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::project::Stored;
use longhand_core::story::{Event, Fact, Thread};
use longhand_core::annotation::{AUTHOR_HUMAN, Kind};
use longhand_core::record_suggestion::{RecordSuggestion, RecordSuggestionState, Target};

use super::{SaveState, Workspace};
use crate::binder::BinderRef;
use crate::bottom_panel::{BottomPanel, BottomPanelEvent, NoteItem, ProposalItem, ReviewItem, Tab};
use crate::editor::annotations::{author_label, excerpt, time_label};

mod planning;

actions!(
    workspace,
    [
        /// Show or hide the bottom panel (Review, Diagnostics, History).
        ToggleBottomPanel,
        /// Show the bottom panel and move the keyboard to it.
        FocusBottomPanel,
        /// Proposals, and comments and suggestions from agents, to review.
        ShowReview,
        /// The open document's spelling and grammar issues, as a list.
        ShowDiagnostics,
        /// Accept the proposal selected in Review: write it over its record.
        AcceptProposal,
        /// Reject the proposal selected in Review: delete it.
        RejectProposal,
        /// Go to the next proposal, comment or suggestion to review.
        NextReviewItem,
        /// Go to the previous proposal, comment or suggestion to review.
        PreviousReviewItem,
    ]
);

/// How much of the annotated text a Review row quotes.
const QUOTE_CHARS: usize = 80;

impl Workspace {
    /// Proposals or annotations changed (on disk or in the app): refresh
    /// what the Review panel shows. Called by the folder watcher.
    pub(crate) fn review_changed(&mut self, cx: &mut Context<Self>) {
        self.review_dirty = true;
        self.beside_dirty = true;
        cx.notify();
    }

    /// Bring the bottom panel up to date before drawing: the editor whose
    /// diagnostics it lists, and Review's items if they're stale (the
    /// status bar counts proposals even while the panel is hidden).
    pub(super) fn sync_bottom_panel(&mut self, cx: &mut Context<Self>) {
        let editor = self.prose_editor(cx);
        let current = self.annotated_scene(cx).map(|(id, _)| id);
        self.bottom_panel.update(cx, |panel, cx| {
            panel.set_editor(editor, cx);
            panel.set_highlight_scene(current, cx);
        });
        if self.review_dirty {
            self.refresh_review(cx);
        }
    }

    fn refresh_review(&mut self, cx: &mut Context<Self>) {
        self.review_dirty = false;
        let (proposals, problems) = self.project.proposals();
        let mut items: Vec<ReviewItem> = proposals.iter().map(|p| ReviewItem::Proposal(self.proposal_item(p))).collect();
        items.extend(self.review_finding_items().into_iter().map(ReviewItem::Finding));
        let mut highlights = Vec::new();
        items.extend(self.note_items(cx, &mut highlights).into_iter().map(ReviewItem::Note));
        items.extend(self.stale_items().into_iter().map(ReviewItem::Stale));
        let root = self.project.root().to_path_buf();
        let problems = problems
            .into_iter()
            .map(|p| format!("{}: {}", p.path.strip_prefix(&root).unwrap_or(&p.path).display(), p.message))
            .collect();
        self.bottom_panel.update(cx, |panel, cx| {
            panel.set_highlights(highlights, cx);
            panel.set_review(items, problems, cx);
        });
    }

    /// A story record's name, kind and binder item, for a proposal row.
    fn record_target<R: Stored>(&self, id: &Slug) -> (String, String, Option<BinderRef>) {
        let record = self.project.record::<R>(id);
        let name = record.map_or_else(|| id.to_string(), |r| r.title().to_owned());
        (name, R::KIND.label().to_owned(), record.map(|_| BinderRef::story(R::KIND, id.clone())))
    }

    fn proposal_item(&self, p: &RecordSuggestion) -> ProposalItem {
        let (record, kind, target) = match &p.target {
            Target::Entity(id) => {
                let entity = self.project.entity(id);
                let name = entity.map_or_else(|| id.to_string(), |e| e.meta().name.clone());
                let kind = entity
                    .and_then(|e| self.project.entity_type(&e.meta().kind))
                    .map_or_else(|| "Entry".to_owned(), |t| t.name.clone());
                (name, kind, entity.map(|_| BinderRef::Entity(id.clone())))
            }
            Target::EntityType(id) => {
                let ty = self.project.entity_type(id);
                let name = ty.map_or_else(|| id.to_string(), |t| t.name.clone());
                (name, "Type".to_owned(), ty.map(|_| BinderRef::EntityType(id.clone())))
            }
            Target::Event(id) => self.record_target::<Event>(id),
            Target::Fact(id) => self.record_target::<Fact>(id),
            Target::Thread(id) => self.record_target::<Thread>(id),
            Target::View(id) => (id.to_string(),"Custom view".into(),None),
            Target::Field {target,key} => (format!("{target} · {key}"),"Planning field".into(),None),
            Target::FieldValue {target,item,key} => (format!("{target} · {item} · {key}"),"Assessment".into(),BinderRef::of_proposal(&p.target)),
        };
        ProposalItem {
            id: p.id.clone(),
            record,
            kind,
            author: author_label(&p.author),
            created: time_label(&p.created),
            task: p.task.clone(),
            note: p.explanation(),
            planning: p.planning(),
            preview: matches!(p.target,Target::View(_)),
            state: self.project.proposal_state(p),
            is_type: matches!(p.target, Target::EntityType(_)),
            target,
            diff: Rc::new(self.project.proposal_diff(p)),
        }
    }

    /// Open comments and suggestions not written by the writer, in reading
    /// order: scenes as the manuscript orders them (unplaced ones last),
    /// and in each, by place in the text (orphans last). The open scene's
    /// come live from its editor.
    fn note_items(&self, cx: &App, highlights: &mut Vec<crate::bottom_panel::Highlight>) -> Vec<NoteItem> {
        let live = self.annotated_scene(cx).map(|(id, editor)| {
            let editor = editor.read(cx);
            (id, editor.annotations().clone(), editor.text(cx))
        });
        let mut unplaced: Vec<Slug> = self.project.unplaced_scenes().into_iter().cloned().collect();
        unplaced.sort();
        let scenes: Vec<Slug> = self.project.structure.scenes().cloned().chain(unplaced).collect();
        let mut out = Vec::new();
        for scene in scenes {
            let saved;
            let (annotations, text) = match &live {
                Some((id, annotations, text)) if *id == scene => (annotations, text.as_str()),
                _ => {
                    saved = self.project.annotations(&scene);
                    (&saved, self.project.scene(&scene).map_or("", |s| s.prose()))
                }
            };
            let title = self.scene_title(&scene);
            let mut notes: Vec<(usize, NoteItem)> = Vec::new();
            for (a, range) in annotations.iter() {
                if a.kind == Kind::ReaderHighlight {
                    let quote = range.and_then(|r| text.get(r.clone()))
                        .or_else(|| a.anchor.as_ref().map(|q| q.quote.as_str())).unwrap_or_default();
                    highlights.push(crate::bottom_panel::Highlight {
                        color: a.highlight_color(), scene: scene.clone(), title: title.clone(),
                        id: a.id.clone(), quote: excerpt(quote, QUOTE_CHARS), placed: range.is_some(),
                    });
                    continue;
                }
                let note = matches!(a.kind, Kind::Comment | Kind::Suggestion) && !a.is_reply();
                let writers = a.author.is_empty() || a.author == AUTHOR_HUMAN;
                if !note || writers || !a.status.is_open() || (a.anchor.is_none() && range.is_none()) {
                    continue;
                }
                let quote = range
                    .and_then(|r| text.get(r.clone()))
                    .map(str::to_owned)
                    .or_else(|| a.anchor.as_ref().map(|q| q.quote.clone()))
                    .unwrap_or_default();
                let item = NoteItem {
                    scene: scene.clone(),
                    scene_title: title.clone(),
                    id: a.id.clone(),
                    suggestion: a.kind == Kind::Suggestion,
                    author: author_label(&a.author),
                    created: time_label(&a.created),
                    quote: excerpt(&quote, QUOTE_CHARS),
                    body: a.body.clone(),
                    replacement: (a.kind == Kind::Suggestion).then(|| a.replacement.clone().unwrap_or_default()),
                    replies: annotations.replies(&a.id).count(),
                    placed: range.is_some(),
                };
                notes.push((range.map_or(usize::MAX, |r| r.start), item));
            }
            notes.sort_by_key(|(at, _)| *at);
            out.extend(notes.into_iter().map(|(_, note)| note));
        }
        out
    }

    // ---- Events and actions -----------------------------------------------

    pub(super) fn on_bottom_panel_event(
        &mut self,
        _: &Entity<BottomPanel>,
        event: &BottomPanelEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            BottomPanelEvent::JumpHighlight(scene, id) => {
                self.open_scene(scene.clone(), true, window, cx);
                if self.is_open(&BinderRef::Scene(scene.clone())) {
                    self.jump_to_annotation(id, window, cx);
                }
            }
            BottomPanelEvent::EditHighlight(scene, id, color) => self.edit_listed_highlight(scene, id, *color, cx),
            BottomPanelEvent::Activate(item) => self.activate_review_item(item, window, cx),
            BottomPanelEvent::SelectPlans(id) => self.plan_selection(id,window,cx),
            BottomPanelEvent::Accept(id) => self.accept_proposal(id.clone(), window, cx),
            BottomPanelEvent::Reject(id) => self.reject_proposal(id, cx),
        }
    }

    /// A note: open its scene at it (where Apply and Reject work, with
    /// undo). A proposal: open its record, keeping the keyboard in Review.
    fn activate_review_item(&mut self, item: &ReviewItem, window: &mut Window, cx: &mut Context<Self>) {
        match item {
            ReviewItem::Finding(finding) => {
                self.open_item(BinderRef::Finding(finding.id.clone()), true, window, cx);
            }
            ReviewItem::Note(note) => {
                if self.project.scene(&note.scene).is_none() {
                    return self.review_changed(cx);
                }
                self.open_scene(note.scene.clone(), true, window, cx);
                // Not if the open document's unsaved edits kept it open.
                if self.is_open(&BinderRef::Scene(note.scene.clone())) {
                    self.jump_to_annotation(&note.id, window, cx);
                }
            }
            ReviewItem::Proposal(p) if p.preview => {
                if let Ok(proposal) = self.project.proposal(&p.id) { self.preview_proposal(&proposal,window,cx); }
            }
            ReviewItem::Proposal(p) if p.planning && p.target.is_none() => self.plan_selection(&p.id,window,cx),
            ReviewItem::Proposal(proposal) => match &proposal.target {
                Some(target) => self.open_item(target.clone(), false, window, cx),
                None => self.report("The original was deleted.".into(), cx),
            },
            ReviewItem::Diagnostic(d) => {
                if let Some(editor) = self.prose_editor(cx) {
                    let index = d.index;
                    editor.update(cx, |editor, cx| {
                        if index < editor.diagnostics().len() {
                            editor.focus(window, cx);
                            editor.reveal_diagnostic(index, window, cx);
                        }
                    });
                }
            }
            // Like a proposal: the keyboard stays in Review, to step on.
            ReviewItem::Stale(stale) => match &stale.target {
                Some(target) => self.open_item(target.clone(), false, window, cx),
                None => self.review_changed(cx),
            },
        }
    }

    /// Accept a proposal. Unsaved edits to its record are saved first (and
    /// if they can't be, nothing happens); if the record changed since the
    /// proposal was made, ask first. What it replaces is committed first.
    fn accept_proposal(&mut self, id: String, window: &mut Window, cx: &mut Context<Self>) {
        let Ok(proposal) = self.project.proposal(&id) else {
            self.report("That proposal is gone.".into(), cx);
            return self.review_changed(cx);
        };
        if proposal.planning() { return self.decide_plans(&[proposal],true,cx); }
        let Some(target) = BinderRef::of_proposal(&proposal.target) else { return };
        if self.is_open(&target) && !self.save_open_record(cx) {
            return;
        }
        match self.project.proposal_state(&proposal) {
            RecordSuggestionState::TargetMissing => {
                self.report("The original was deleted. You can only reject this proposal.".into(), cx)
            }
            RecordSuggestionState::Current => self.finish_accept(&id, &target, window, cx),
            RecordSuggestionState::TargetChanged => {
                let name = self.title_of(&target).unwrap_or_else(|| target.id().to_string());
                let history = if self.vcs.is_some() {
                    "Longhand saves the current version in History first."
                } else {
                    "This project has no version history. You cannot recover those edits."
                };
                let description = format!("Accepting this proposal replaces any edits made since it was submitted. {history}");
                let this = cx.entity().downgrade();
                window.open_alert_dialog(cx, move |alert, _, _| {
                    let (this, id, target) = (this.clone(), id.clone(), target.clone());
                    alert
                        .confirm()
                        .title(format!("“{name}” changed since this was proposed"))
                        .description(description.clone())
                        .ok_text("Replace current version")
                        .on_ok(move |_, window, cx| {
                            this.update(cx, |this, cx| this.finish_accept(&id, &target, window, cx)).ok();
                            true
                        })
                });
            }
        }
    }

    /// Save the open document (the proposal's record); `false`, with a note
    /// in the status bar, if it can't be saved.
    fn save_open_record(&mut self, cx: &mut Context<Self>) -> bool {
        self.save_now(cx);
        if matches!(self.pane.save_state, SaveState::Saved) {
            return true;
        }
        let name = self.pane.open.as_ref().and_then(|open| self.title_of(&open.target)).unwrap_or_default();
        self.report(format!("“{name}” has edits that can't be saved; resolve them before accepting a change to it.").into(), cx);
        false
    }

    fn finish_accept(&mut self, id: &str, target: &BinderRef, window: &mut Window, cx: &mut Context<Self>) {
        // The record may have been edited while the dialog was open.
        let open = self.is_open(target);
        if open && !self.save_open_record(cx) {
            return;
        }
        let name = self.title_of(target).unwrap_or_else(|| target.id().to_string());
        if !self.commit_first(&format!("The change to “{name}” wasn't accepted"), cx) {
            return;
        }
        let snapshot = if let BinderRef::Entity(entity_id) = target {
            self.capture_codex_snapshot(entity_id)
        } else {
            None
        };
        match self.project.accept_proposal(id) {
            Ok(()) => {
                self.notice = None;
                if open {
                    // Keeps the cursor, and the keyboard where it was.
                    let focused = self.prose_editor(cx).is_some_and(|editor| editor.read(cx).is_focused(window, cx));
                    self.reopen(focused, window, cx);
                }
                self.codex_changed(cx);
                self.schedule_commit(cx);
                if let (BinderRef::Entity(entity_id), Some(snapshot)) = (target, snapshot) {
                    self.maybe_open_codex_review(entity_id, snapshot, std::collections::BTreeMap::new(), window, cx);
                }
            }
            Err(e) => self.report_error(e, cx),
        }
        self.review_changed(cx);
    }

    fn reject_proposal(&mut self, id: &str, cx: &mut Context<Self>) {
        match self.project.reject_proposal(id) {
            Ok(()) => {
                self.notice = None;
                self.schedule_commit(cx);
            }
            Err(e) => self.report_error(e, cx),
        }
        self.review_changed(cx);
    }

    /// The proposal selected in Review, or a note in the status bar.
    fn selected_proposal(&mut self, cx: &mut Context<Self>) -> Option<String> {
        self.sync_bottom_panel(cx);
        match self.bottom_panel.read(cx).selected_review() {
            Some(ReviewItem::Proposal(p)) => Some(p.id.clone()),
            _ => {
                self.report("Select a proposal in Project review first.".into(), cx);
                None
            }
        }
    }

    pub(super) fn on_accept_proposal(&mut self, _: &AcceptProposal, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(id) = self.selected_proposal(cx) {
            self.accept_proposal(id, window, cx);
        }
    }

    pub(super) fn on_reject_proposal(&mut self, _: &RejectProposal, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(id) = self.selected_proposal(cx) {
            self.reject_proposal(&id, cx);
        }
    }

    pub(super) fn on_toggle_bottom_panel(&mut self, _: &ToggleBottomPanel, window: &mut Window, cx: &mut Context<Self>) {
        self.set_bottom_panel_shown(!self.show_bottom_panel, window, cx);
    }

    /// Show or hide the bottom panel. The keyboard doesn't stay in a hidden one.
    pub(super) fn set_bottom_panel_shown(&mut self, shown: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.show_bottom_panel = shown;
        if self.show_bottom_panel {
            self.history_changed(cx);
        }
        if !self.show_bottom_panel && self.bottom_panel.read(cx).focus_handle(cx).contains_focused(window, cx) {
            self.on_focus_editor(&super::FocusEditor, window, cx);
        }
        self.persist_ui_state(cx);
        cx.notify();
    }

    pub(super) fn on_focus_bottom_panel(&mut self, _: &FocusBottomPanel, window: &mut Window, cx: &mut Context<Self>) {
        let tab = self.bottom_panel.read(cx).tab();
        self.show_bottom_panel_at(tab, window, cx);
    }

    pub(super) fn on_show_review(&mut self, _: &ShowReview, window: &mut Window, cx: &mut Context<Self>) {
        self.show_bottom_panel_at(Tab::Review, window, cx);
    }

    pub(super) fn on_show_diagnostics(&mut self, _: &ShowDiagnostics, window: &mut Window, cx: &mut Context<Self>) {
        self.show_bottom_panel_at(Tab::Review, window, cx);
        self.bottom_panel.update(cx, |panel, cx| panel.select_first_diagnostic(cx));
    }

    /// Show the panel at a tab, with the keyboard in it.
    pub(super) fn show_bottom_panel_at(&mut self, tab: Tab, window: &mut Window, cx: &mut Context<Self>) {
        self.show_bottom_panel = true;
        self.sync_bottom_panel(cx);
        self.bottom_panel.update(cx, |panel, cx| {
            panel.set_tab(tab, cx);
            panel.focus(window, cx);
        });
        self.persist_ui_state(cx);
        cx.notify();
    }

    pub(super) fn on_next_review_item(&mut self, _: &NextReviewItem, window: &mut Window, cx: &mut Context<Self>) {
        self.step_review(true, window, cx);
    }

    pub(super) fn on_previous_review_item(&mut self, _: &PreviousReviewItem, window: &mut Window, cx: &mut Context<Self>) {
        self.step_review(false, window, cx);
    }

    /// Go to the next (or previous) Review item: a note opens in its scene;
    /// a proposal is shown in the panel, with the keyboard there to accept
    /// or reject it; a stale record opens.
    fn step_review(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.sync_bottom_panel(cx);
        let item = self.bottom_panel.update(cx, |panel, cx| {
            panel.set_tab(Tab::Review, cx);
            panel.step_review(forward, cx)
        });
        match item {
            None => self.report("Nothing to review.".into(), cx),
            Some(ReviewItem::Proposal(_)) => self.show_bottom_panel_at(Tab::Review, window, cx),
            Some(item @ (ReviewItem::Finding(_) | ReviewItem::Note(_) | ReviewItem::Diagnostic(_))) => {
                self.activate_review_item(&item, window, cx);
            }
            // Opened with the keyboard in it, as a note's scene is.
            Some(ReviewItem::Stale(stale)) => match stale.target {
                Some(target) => self.open_item(target, true, window, cx),
                None => self.review_changed(cx),
            },
        }
    }

    // ---- Rendering ----------------------------------------------------------

    /// "2 proposals" in the status bar, if there are any; clicking it opens
    /// Review.
    pub(super) fn render_proposal_count(&self, cx: &App) -> Option<impl IntoElement + use<>> {
        let count = self.bottom_panel.read(cx).proposal_count();
        if count == 0 {
            return None;
        }
        let label = if count == 1 { "1 proposal".to_owned() } else { format!("{count} proposals") };
        Some(
            div().debug_selector(|| "proposal-count".into()).child(
                Button::new("proposal-count")
                    .ghost()
                    .xsmall()
                    .label(label)
                    .tooltip(crate::keys::tooltip("Open proposals in Project review", &ShowReview, cx))
                    .on_click(|_, window, cx| window.dispatch_action(ShowReview.boxed_clone(), cx)),
            ),
        )
    }
}
