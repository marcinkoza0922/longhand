//! Report, navigate and decide issues (`docs/design/ui/views/findings.md`).
//! See `issue_info` for the editor cards and inspector details.
//!
//! The project stores issue locations against saved prose. The editor moves
//! passages with each edit and saves their ranges with the document
//! (`Project::save_passages`).

use gpui_kit::*;
use longhand_core::issue::{IssueKind, IssueStatus, PlacedIssue, DocumentPassage};
use longhand_core::Slug;

use super::{Doc, SaveState, Workspace};
use crate::binder::BinderRef;
use crate::editor::annotations::excerpt;
use crate::editor::findings::IssueRequest;
use crate::inspector::IssueAction;
use crate::picker::{Picker, PickerItem};

/// How much of the selected text a prompt quotes.
const QUOTE_CHARS: usize = 60;

actions!(
    workspace,
    [
        /// Note a problem in the story about the selected text.
        NewFinding,
        /// Add the selected text to an open finding, as another passage of it.
        AddToFinding,
        /// The finding isn't a problem: agents won't raise it again.
        DismissFinding,
        /// The finding's problem is fixed.
        ResolveFinding,
        /// Open a dismissed or resolved finding again.
        ReopenFinding,
        DeleteFinding,
        /// Go to the next passage of an open finding, in this scene or a later one.
        NextFindingPassage,
        /// Go to the previous passage of an open finding, in this scene or an earlier one.
        PreviousFindingPassage,
        /// Show or hide the open findings' marks in the prose.
        ToggleFindingMarks,
    ]
);

impl Workspace {
    pub(super) fn finding_actions(div: Stateful<Div>, cx: &mut Context<Self>) -> Stateful<Div> {
        div.on_action(cx.listener(Self::on_new_issue))
            .on_action(cx.listener(Self::on_add_to_issue))
            .on_action(cx.listener(Self::on_dismiss_issue))
            .on_action(cx.listener(Self::on_resolve_issue))
            .on_action(cx.listener(Self::on_reopen_issue))
            .on_action(cx.listener(Self::on_delete_issue))
            .on_action(cx.listener(|this, _: &NextFindingPassage, window, cx| this.step_passage(true, window, cx)))
            .on_action(cx.listener(|this, _: &PreviousFindingPassage, window, cx| this.step_passage(false, window, cx)))
            .on_action(cx.listener(Self::on_toggle_issue_marks))
    }

    /// Refresh after creating, changing or deleting an issue.
    pub(super) fn issues_changed(&mut self, cx: &mut Context<Self>) {
        self.story_changed(cx);
        self.schedule_commit(cx);
    }

    pub(super) fn on_issue_request(&mut self, request: &IssueRequest, window: &mut Window, cx: &mut Context<Self>) {
        match request {
            IssueRequest::Dismiss(id) => self.ask_to_dismiss(id.clone(), window, cx),
            IssueRequest::Resolve(id) => self.set_issue_status(id, IssueStatus::Resolved, None, cx),
            IssueRequest::OpenPassage(id, ix) => self.open_passage(id, Some(*ix), window, cx),
        }
    }

    pub(super) fn on_issue_action(&mut self, action: &IssueAction, window: &mut Window, cx: &mut Context<Self>) {
        match action {
            IssueAction::Dismiss(id) => self.ask_to_dismiss(id.clone(), window, cx),
            IssueAction::Resolve(id) => self.set_issue_status(id, IssueStatus::Resolved, None, cx),
            IssueAction::Reopen(id) => self.set_issue_status(id, IssueStatus::Open, None, cx),
            IssueAction::Delete(id) => self.ask_to_delete_issue(id.clone(), window, cx),
            IssueAction::OpenPassage(id, ix) => self.open_passage(id, Some(*ix), window, cx),
            IssueAction::Place(id, ix) => self.place_issue_passage(id, *ix, cx),
        }
    }

    // ---- Going to passages ----------------------------------------------------------

    /// Open the document and select the issue passage. Without an index,
    /// prefer the first located passage, falling back to the first recorded one.
    pub(super) fn open_passage(&mut self, id: &Slug, ix: Option<usize>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(placed) = self.project.issue(id) else { return };
        let count = placed.issue().passages.len();
        let ix = ix.or_else(|| (0..count).find(|ix| placed.range(*ix).is_some())).unwrap_or(0);
        let Some(scene) = placed.issue().passages.get(ix).map(|p| p.scene.clone()) else { return };
        if self.project.document(&scene).is_none() {
            return self.report(format!("The passage's scene, {scene}, was deleted.").into(), cx);
        }
        self.leave_place(cx);
        self.open_document(scene.clone(), true, window, cx);
        // Not if the open document couldn't be left.
        if self.open_document_id() != Some(&scene) {
            return;
        }
        let Some(editor) = self.annotated_editor(cx) else { return };
        let shown = editor.update(cx, |editor, cx| {
            editor.focus(window, cx);
            editor.reveal_passage(id, ix, window, cx)
        });
        if !shown {
            let message = "The passage's text is gone from the scene. Select where it belongs, then choose Place at \
                           selection in the inspector.";
            self.report(message.into(), cx);
        }
    }

    /// Visit the next or previous open issue passage from the cursor,
    /// wrapping at either end of reading order.
    fn step_passage(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        // The passages' places are those of the saved prose.
        self.save_now(cx);
        let passages = self.project.open_passages();
        if passages.is_empty() {
            return self.report("No open issues have a place in the text.".into(), cx);
        }
        let here = self.annotated_document(cx).map(|(document_id, editor)| (editor, document_id));
        let target = match here {
            None => None,
            Some((editor, document_id)) => {
                let editor = editor.read(cx);
                let cursor = editor.selection(cx).start;
                // On a passage already: the one beside it in the list, as
                // several can start at the same place.
                let on = editor.issue_for_command(cx).and_then(|(id, ix)| {
                    passages.iter().position(|(_, p)| {
                        p.finding == id && p.passage == ix && p.range.as_ref().is_some_and(|r| r.start == cursor)
                    })
                });
                let order = self.reading_order(&document_id);
                let before = |(at, passage): &(Slug, DocumentPassage)| {
                    let start = passage.range.as_ref().map_or(0, |r| r.start);
                    (self.reading_order(at), start) < (order, cursor)
                };
                match (on, forward) {
                    (Some(on), true) => passages.get(on + 1),
                    (Some(on), false) => on.checked_sub(1).and_then(|ix| passages.get(ix)),
                    (None, true) => passages.iter().find(|p| !before(p)),
                    (None, false) => passages.iter().rev().find(|p| before(p)),
                }
            }
        };
        let end = if forward { passages.first() } else { passages.last() };
        let Some((_, passage)) = target.or(end) else { return };
        self.open_passage(&passage.finding, Some(passage.passage), window, cx);
    }

    /// A document's place in reading order. Unplaced documents come last.
    fn reading_order(&self, document_id: &Slug) -> (usize, usize) {
        let unplaced = || self.project.unplaced_documents().into_iter().position(|id| id == document_id).unwrap_or(usize::MAX);
        self.project.structure.position(document_id).unwrap_or_else(|| (usize::MAX, unplaced()))
    }

    // ---- Which issue a command targets -----------------------------------------------

    /// Binder commands target their row. Otherwise prefer the focused
    /// editor's passage or Issues selection, then the binder selection,
    /// then the open pane's issue even if focus has moved away.
    pub(super) fn issue_target(&self, window: &Window, cx: &App) -> Option<Slug> {
        let issue_id = |item: BinderRef| if let BinderRef::Issue(id) = item { Some(id) } else { None };
        let in_open = |focused_only: bool| match self.pane.open.as_ref().map(|open| &open.doc)? {
            Doc::Document(editor) => {
                let editor = editor.read(cx);
                let ok = !focused_only || editor.is_focused(window, cx);
                editor.issue_for_command(cx).filter(|_| ok).map(|(id, _)| id)
            }
            Doc::Issues(view) => {
                let view = view.read(cx);
                let ok = !focused_only || view.focus_handle(cx).contains_focused(window, cx);
                view.selected().filter(|_| ok).and_then(issue_id)
            }
            Doc::Entity(_)
            | Doc::Note(_)
            | Doc::Timeline(_)
            | Doc::Knowledge(_)
            | Doc::Record(_)
            | Doc::Calendar(_)
            | Doc::Research(_) | Doc::Manual(_)
            | Doc::History(_)
            | Doc::Progress(_)
            | Doc::Manuscript(_)
            | Doc::Import(_) => None,
        };
        let in_binder = || self.command_row(cx).and_then(|id| BinderRef::parse(&id)).and_then(issue_id);
        if self.context_row.is_some() || self.binder_active {
            return in_binder();
        }
        in_open(true).or_else(in_binder).or_else(|| in_open(false))
    }

    fn issue_for(&mut self, what: &str, window: &Window, cx: &mut Context<Self>) -> Option<Slug> {
        let found = self.issue_target(window, cx);
        if found.is_none() {
            let message = format!("Select an issue to {what}, or put the cursor in a passage of one.");
            self.report(message.into(), cx);
        }
        found
    }

    fn on_dismiss_issue(&mut self, _: &DismissFinding, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(id) = self.issue_for("dismiss", window, cx) {
            self.ask_to_dismiss(id, window, cx);
        }
    }

    fn on_resolve_issue(&mut self, _: &ResolveFinding, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(id) = self.issue_for("resolve", window, cx) {
            self.set_issue_status(&id, IssueStatus::Resolved, None, cx);
        }
    }

    fn on_reopen_issue(&mut self, _: &ReopenFinding, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(id) = self.issue_for("reopen", window, cx) {
            self.set_issue_status(&id, IssueStatus::Open, None, cx);
        }
    }

    fn on_delete_issue(&mut self, _: &DeleteFinding, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(id) = self.issue_for("delete", window, cx) {
            self.ask_to_delete_issue(id, window, cx);
        }
    }

    // ---- Changing them ------------------------------------------------------------------

    pub(super) fn ask_to_dismiss(&mut self, id: Slug, window: &mut Window, cx: &mut Context<Self>) {
        let Some(summary) = self.project.issue(&id).map(|f| f.issue().summary.clone()) else { return };
        let detail = format!("“{}” isn't a problem. Why not? (optional; agents read it)", excerpt(&summary, QUOTE_CHARS));
        self.prompt("Dismiss the issue", detail, String::new(), "Dismiss", move |this, reason, _, cx| {
            let reason = Some(reason.trim()).filter(|r| !r.is_empty());
            this.set_issue_status(&id, IssueStatus::Dismissed, reason, cx);
            Ok(())
        }, window, cx);
    }

    pub(super) fn set_issue_status(&mut self, id: &Slug, status: IssueStatus, reason: Option<&str>, cx: &mut Context<Self>) {
        // Its passages' text as the writer has it now.
        self.save_now(cx);
        let now = self.writing.clock.now(cx);
        match self.project.set_issue_status_at(id, status, reason, now) {
            Ok(()) => {
                let done = match status {
                    IssueStatus::Open => "Reopened",
                    IssueStatus::Dismissed => "Dismissed",
                    IssueStatus::Resolved => "Resolved",
                };
                let summary = self.project.issue(id).map(|f| excerpt(&f.issue().summary, QUOTE_CHARS));
                self.issues_changed(cx);
                if status==IssueStatus::Open && let Some(page)=self.issues(){
                    self.refresh_feedback(cx);
                    page.update(cx,|page,cx|page.select_reopened(id,cx));
                }
                self.report_info(format!("{done} “{}”.", summary.unwrap_or_default()).into(), None, cx);
            }
            Err(e) => self.report_error(e, cx),
        }
    }

    pub(super) fn ask_to_delete_issue(&mut self, id: Slug, window: &mut Window, cx: &mut Context<Self>) {
        let Some(summary) = self.project.issue(&id).map(|f| excerpt(&f.issue().summary, QUOTE_CHARS)) else { return };
        let title = format!("Delete the issue “{summary}”?");
        let detail = "This deletes the issue, its locations and discussion. Linked suggestions stay available. You can recover a committed copy through History.";
        Self::confirm_delete(title, detail, window, cx, move |ws, _, cx| ws.delete_issue(&id, cx));
    }

    fn delete_issue(&mut self, id: &Slug, cx: &mut Context<Self>) {
        let Some(change) = self.commit_before_deleting(&BinderRef::Issue(id.clone()), cx) else { return };
        match self.project.delete_issue(id) {
            Ok(()) => {
                self.issues_changed(cx);
                self.record_change(change, cx);
            }
            Err(e) => self.report_error(e, cx),
        }
    }

    fn place_issue_passage(&mut self, id: &Slug, ix: usize, cx: &mut Context<Self>) {
        let Some((document_id, range, _)) = self.selected_passage("Select the text to attach the passage to first.", cx) else {
            return;
        };
        match self.project.place_passage(id, ix, &document_id, range) {
            Ok(()) => {
                self.notice = None;
                self.issues_changed(cx);
            }
            Err(e) => self.report_error(e, cx),
        }
    }

    // ---- From the selection -------------------------------------------------------------

    /// Save before returning the selected passage so its byte range matches
    /// the project's copy of the document.
    pub(super) fn selected_passage(
        &mut self,
        nothing_selected: &'static str,
        cx: &mut Context<Self>,
    ) -> Option<(Slug, std::ops::Range<usize>, String)> {
        let Some((document_id, editor)) = self.annotated_document(cx) else {
            self.report("Open a scene and select text, or choose a Codex entry.".into(), cx);
            return None;
        };
        let range = editor.read(cx).annotation_range(cx);
        let text = editor.read(cx).text(cx);
        let Some((range, quote)) = range.and_then(|r| Some((r.clone(), text.get(r)?.to_owned()))) else {
            self.report(nothing_selected.into(), cx);
            return None;
        };
        self.save_now(cx);
        if !matches!(self.pane.save_state, SaveState::Saved) {
            self.report("The scene couldn't be saved, so nothing can be noted about it yet.".into(), cx);
            return None;
        }
        Some((document_id, range, quote))
    }

    /// Check that the document still contains `quote` at `range`. The file
    /// could have changed while a dialog was open.
    pub(super) fn still_there(&self, document_id: &Slug, range: &std::ops::Range<usize>, quote: &str) -> Result<(), String> {
        match self.project.document(document_id).and_then(|s| s.prose().get(range.clone())) == Some(quote) {
            true => Ok(()),
            false => Err("The scene changed meanwhile: select the text again.".into()),
        }
    }

    pub(super) fn on_new_issue(&mut self, _: &NewFinding, window: &mut Window, cx: &mut Context<Self>) {
        if self.entry_feedback(crate::sheet::FeedbackAction::Report,None,window,cx){return;}
        if self.annotated_editor(cx).is_none() {
            return self.pick_source(None,window,cx);
        }
        let Some((document_id, range, quote)) = self.selected_passage("Select the text the issue is about.", cx) else {
            return;
        };
        let items = IssueKind::ALL.map(|kind| PickerItem::new(kind.label()).detail(kind.meaning())).into();
        let this = cx.entity().downgrade();
        let pick = move |ix: usize, window: &mut Window, cx: &mut App| {
            let Some(kind) = IssueKind::ALL.get(ix).copied() else { return };
            let (document_id, range, quote) = (document_id.clone(), range.clone(), quote.clone());
            this.update(cx, |this, cx| this.ask_for_summary(kind, document_id, range, quote, window, cx)).ok();
        };
        Picker::open("What kind of problem is it?", items, pick, window, cx);
    }

    fn ask_for_summary(
        &mut self,
        kind: IssueKind,
        document_id: Slug,
        range: std::ops::Range<usize>,
        quote: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.report_passage(kind,document_id,range,quote,window,cx);
    }

    /// Choose an open issue or start a new one when none are open.
    pub(super) fn on_add_to_issue(&mut self, _: &AddToFinding, window: &mut Window, cx: &mut Context<Self>) {
        if self.entry_feedback(crate::sheet::FeedbackAction::Add,None,window,cx){return;}
        let Some((document_id, range, quote)) = self.selected_passage("Select the text to add to an issue.", cx) else {
            return;
        };
        if let Some((id,expected))=self.pending_location.clone() && expected==document_id{
            return self.link_location(id,longhand_core::review::Target::Scene(document_id,range),window,cx);
        }
        let (ids, items): (Vec<Slug>, Vec<PickerItem>) = (self.project.issues().into_iter())
            .map(PlacedIssue::issue)
            .filter(|f| f.status.is_open())
            .map(|f| (f.id.clone(), PickerItem::new(f.summary.clone()).detail(f.kind.label())))
            .unzip();
        if ids.is_empty() {
            return self.on_new_issue(&NewFinding, window, cx);
        }
        let this = cx.entity().downgrade();
        let pick = move |ix: usize, _: &mut Window, cx: &mut App| {
            let Some(id) = ids.get(ix) else { return };
            this.update(cx, |this, cx| {
                let added = this.still_there(&document_id, &range, &quote).and_then(|()| {
                    this.project.add_passage(id, &document_id, range.clone(), "").map_err(|e| e.to_string())
                });
                match added {
                    Ok(()) => this.issues_changed(cx),
                    Err(message) => this.report(message.into(), cx),
                }
            })
            .ok(); // gone with its window
        };
        Picker::open("Add the selection to which issue?", items, pick, window, cx);
    }

    fn on_toggle_issue_marks(&mut self, _: &ToggleFindingMarks, _: &mut Window, cx: &mut Context<Self>) {
        self.toggle_marks(|m| &mut m.hide_findings, cx);
        let message = match self.marks.hide_findings {
            true => "Issues are hidden in the prose.",
            false => "Issues are shown in the prose.",
        };
        self.report_info(message.into(), None, cx);
    }
}
