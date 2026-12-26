//! Findings in the workspace (`docs/design/ui/views/findings.md`): the
//! commands on one (dismiss, resolve, reopen, delete, go to its passages)
//! and noting a new one from the selection. What the editor and the
//! inspector show of them is in `finding_info`.
//!
//! The project holds the findings, placed in the prose as last saved. While
//! a scene is open its editor moves their passages with every edit, and
//! saving the scene gives them back (`Project::save_passages`).

use gpui_kit::*;
use longhand_core::annotation::AUTHOR_HUMAN;
use longhand_core::issue::{IssueKind, IssueStatus, MAX_SUMMARY, PlacedIssue, ScenePassage};
use longhand_core::Slug;

use super::{Doc, SaveState, Workspace};
use crate::binder::BinderRef;
use crate::editor::annotations::excerpt;
use crate::editor::findings::FindingRequest;
use crate::inspector::FindingAction;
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
        div.on_action(cx.listener(Self::on_new_finding))
            .on_action(cx.listener(Self::on_add_to_finding))
            .on_action(cx.listener(Self::on_dismiss_finding))
            .on_action(cx.listener(Self::on_resolve_finding))
            .on_action(cx.listener(Self::on_reopen_finding))
            .on_action(cx.listener(Self::on_delete_finding))
            .on_action(cx.listener(|this, _: &NextFindingPassage, window, cx| this.step_passage(true, window, cx)))
            .on_action(cx.listener(|this, _: &PreviousFindingPassage, window, cx| this.step_passage(false, window, cx)))
            .on_action(cx.listener(Self::on_toggle_finding_marks))
    }

    /// After a finding was made, changed or deleted in the app.
    pub(super) fn findings_changed(&mut self, cx: &mut Context<Self>) {
        self.refresh_review_mode_marks(None, cx);
        self.story_changed(cx);
        self.schedule_commit(cx);
    }

    pub(super) fn on_finding_request(&mut self, request: &FindingRequest, window: &mut Window, cx: &mut Context<Self>) {
        match request {
            FindingRequest::Dismiss(id) => self.ask_to_dismiss(id.clone(), window, cx),
            FindingRequest::Resolve(id) => self.set_finding_status(id, IssueStatus::Resolved, None, cx),
            FindingRequest::OpenPassage(id, ix) => self.open_passage(id, Some(*ix), window, cx),
        }
    }

    pub(super) fn on_finding_action(&mut self, action: &FindingAction, window: &mut Window, cx: &mut Context<Self>) {
        match action {
            FindingAction::Dismiss(id) => self.ask_to_dismiss(id.clone(), window, cx),
            FindingAction::Resolve(id) => self.set_finding_status(id, IssueStatus::Resolved, None, cx),
            FindingAction::Reopen(id) => self.set_finding_status(id, IssueStatus::Open, None, cx),
            FindingAction::Delete(id) => self.ask_to_delete_finding(id.clone(), window, cx),
            FindingAction::OpenPassage(id, ix) => self.open_passage(id, Some(*ix), window, cx),
            FindingAction::Place(id, ix) => self.place_finding_passage(id, *ix, cx),
        }
    }

    // ---- Going to passages ----------------------------------------------------------

    /// Open the scene of a finding's passage (`None`: the first that has a
    /// place) with the passage selected and the keyboard in the editor.
    pub(super) fn open_passage(&mut self, id: &Slug, ix: Option<usize>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(placed) = self.project.finding(id) else { return };
        let count = placed.finding().passages.len();
        let ix = ix.or_else(|| (0..count).find(|ix| placed.range(*ix).is_some())).unwrap_or(0);
        let Some(scene) = placed.finding().passages.get(ix).map(|p| p.scene.clone()) else { return };
        if self.project.scene(&scene).is_none() {
            return self.report(format!("The passage's scene, {scene}, was deleted.").into(), cx);
        }
        self.leave_place(cx);
        self.open_scene(scene.clone(), true, window, cx);
        // Not if the open document couldn't be left.
        if self.open_scene_id() != Some(&scene) {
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

    /// The next or previous passage of an open finding, in reading order,
    /// from the cursor; past the last, the first again.
    fn step_passage(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        // The passages' places are those of the saved prose.
        self.save_now(cx);
        let passages = self.project.open_passages();
        if passages.is_empty() {
            return self.report("No open findings have a place in the text.".into(), cx);
        }
        let here = self.annotated_scene(cx).map(|(scene, editor)| (editor, scene));
        let target = match here {
            None => None,
            Some((editor, scene)) => {
                let editor = editor.read(cx);
                let cursor = editor.selection(cx).start;
                // On a passage already: the one beside it in the list, as
                // several can start at the same place.
                let on = editor.finding_for_command(cx).and_then(|(id, ix)| {
                    passages.iter().position(|(_, p)| {
                        p.finding == id && p.passage == ix && p.range.as_ref().is_some_and(|r| r.start == cursor)
                    })
                });
                let order = self.reading_order(&scene);
                let before = |(at, passage): &(Slug, ScenePassage)| {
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

    /// A scene's place in reading order; unplaced scenes come last.
    fn reading_order(&self, scene: &Slug) -> (usize, usize) {
        let unplaced = || self.project.unplaced_scenes().into_iter().position(|id| id == scene).unwrap_or(usize::MAX);
        self.project.structure.position(scene).unwrap_or_else(|| (usize::MAX, unplaced()))
    }

    // ---- The finding a command is about -----------------------------------------------

    /// The finding at the keyboard: the passage under the cursor in the
    /// editor, or the Findings view's selection. With the keyboard
    /// elsewhere, the binder's selection, then what is open.
    pub(super) fn finding_target(&self, window: &Window, cx: &App) -> Option<Slug> {
        let finding_id = |item: BinderRef| if let BinderRef::Finding(id) = item { Some(id) } else { None };
        let in_open = |focused_only: bool| match self.pane.open.as_ref().map(|open| &open.doc)? {
            Doc::Scene(editor) => {
                let editor = editor.read(cx);
                let ok = !focused_only || editor.is_focused(window, cx);
                editor.finding_for_command(cx).filter(|_| ok).map(|(id, _)| id)
            }
            Doc::Issues(view) => {
                let view = view.read(cx);
                let ok = !focused_only || view.focus_handle(cx).contains_focused(window, cx);
                view.selected().filter(|_| ok).and_then(finding_id)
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
        let in_binder = || self.command_row(cx).and_then(|id| BinderRef::parse(&id)).and_then(finding_id);
        if self.context_row.is_some() || self.binder_active {
            return in_binder();
        }
        in_open(true).or_else(in_binder).or_else(|| in_open(false))
    }

    fn finding_for(&mut self, what: &str, window: &Window, cx: &mut Context<Self>) -> Option<Slug> {
        let found = self.finding_target(window, cx);
        if found.is_none() {
            let message = format!("Select a finding to {what}, or put the cursor in a passage of one.");
            self.report(message.into(), cx);
        }
        found
    }

    fn on_dismiss_finding(&mut self, _: &DismissFinding, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(id) = self.finding_for("dismiss", window, cx) {
            self.ask_to_dismiss(id, window, cx);
        }
    }

    fn on_resolve_finding(&mut self, _: &ResolveFinding, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(id) = self.finding_for("resolve", window, cx) {
            self.set_finding_status(&id, IssueStatus::Resolved, None, cx);
        }
    }

    fn on_reopen_finding(&mut self, _: &ReopenFinding, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(id) = self.finding_for("reopen", window, cx) {
            self.set_finding_status(&id, IssueStatus::Open, None, cx);
        }
    }

    fn on_delete_finding(&mut self, _: &DeleteFinding, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(id) = self.finding_for("delete", window, cx) {
            self.ask_to_delete_finding(id, window, cx);
        }
    }

    // ---- Changing them ------------------------------------------------------------------

    pub(super) fn ask_to_dismiss(&mut self, id: Slug, window: &mut Window, cx: &mut Context<Self>) {
        let Some(summary) = self.project.finding(&id).map(|f| f.finding().summary.clone()) else { return };
        let detail = format!("“{}” isn't a problem. Why not? (optional; agents read it)", excerpt(&summary, QUOTE_CHARS));
        self.prompt("Dismiss the finding", detail, String::new(), "Dismiss", move |this, reason, _, cx| {
            let reason = Some(reason.trim()).filter(|r| !r.is_empty());
            this.set_finding_status(&id, IssueStatus::Dismissed, reason, cx);
            Ok(())
        }, window, cx);
    }

    pub(super) fn set_finding_status(&mut self, id: &Slug, status: IssueStatus, reason: Option<&str>, cx: &mut Context<Self>) {
        // Its passages' text as the writer has it now.
        self.save_now(cx);
        let pass = self.active_pass().map(|p| p.id.clone());
        let now = self.writing.clock.now(cx);
        match self.project.set_finding_status_in_pass(id, status, reason, pass.as_ref(), now) {
            Ok(()) => {
                let done = match status {
                    IssueStatus::Open => "Reopened",
                    IssueStatus::Dismissed => "Dismissed",
                    IssueStatus::Resolved => "Resolved",
                };
                let summary = self.project.finding(id).map(|f| excerpt(&f.finding().summary, QUOTE_CHARS));
                self.findings_changed(cx);
                if status==IssueStatus::Open && let Some(page)=self.issues(){
                    self.refresh_feedback(cx);
                    page.update(cx,|page,cx|page.select_reopened(id,cx));
                }
                self.report_info(format!("{done} “{}”.", summary.unwrap_or_default()).into(), None, cx);
            }
            Err(e) => self.report_error(e, cx),
        }
    }

    pub(super) fn ask_to_delete_finding(&mut self, id: Slug, window: &mut Window, cx: &mut Context<Self>) {
        let Some(summary) = self.project.finding(&id).map(|f| excerpt(&f.finding().summary, QUOTE_CHARS)) else { return };
        let title = format!("Delete the issue “{summary}”?");
        let detail = "This deletes the issue, its locations and discussion. Linked suggestions stay available. You can recover a committed copy through History.";
        Self::confirm_delete(title, detail, window, cx, move |ws, _, cx| ws.delete_finding(&id, cx));
    }

    fn delete_finding(&mut self, id: &Slug, cx: &mut Context<Self>) {
        let Some(change) = self.commit_before_deleting(&BinderRef::Finding(id.clone()), cx) else { return };
        match self.project.delete_finding(id) {
            Ok(()) => {
                self.findings_changed(cx);
                self.record_change(change, cx);
            }
            Err(e) => self.report_error(e, cx),
        }
    }

    fn place_finding_passage(&mut self, id: &Slug, ix: usize, cx: &mut Context<Self>) {
        let Some((scene, range, _)) = self.selected_passage("Select the text to attach the passage to first.", cx) else {
            return;
        };
        match self.project.place_passage(id, ix, &scene, range) {
            Ok(()) => {
                self.notice = None;
                self.findings_changed(cx);
            }
            Err(e) => self.report_error(e, cx),
        }
    }

    // ---- From the selection -------------------------------------------------------------

    /// The text selected in the open scene, saved so that the project has
    /// it at the same place; else a note in the status bar.
    pub(super) fn selected_passage(
        &mut self,
        nothing_selected: &'static str,
        cx: &mut Context<Self>,
    ) -> Option<(Slug, std::ops::Range<usize>, String)> {
        let Some((scene, editor)) = self.annotated_scene(cx) else {
            self.report("Findings are about scenes: open one and select some text first.".into(), cx);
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
        Some((scene, range, quote))
    }

    /// Whether the scene still says `quote` at `range` (it can have changed
    /// on disk while a dialog was open).
    pub(super) fn still_there(&self, scene: &Slug, range: &std::ops::Range<usize>, quote: &str) -> Result<(), String> {
        match self.project.scene(scene).and_then(|s| s.prose().get(range.clone())) == Some(quote) {
            true => Ok(()),
            false => Err("The scene changed meanwhile: select the text again.".into()),
        }
    }

    /// A finding is about some text of a scene. With no scene open (in the
    /// Findings view), go to one first.
    fn pick_scene_for_finding(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (scenes, items) = self.scene_items();
        let this = cx.entity().downgrade();
        let pick = move |ix: usize, window: &mut Window, cx: &mut App| {
            let Some(scene) = scenes.get(ix).cloned() else { return };
            let opened = this.update(cx, |this, cx| {
                this.open_scene(scene, true, window, cx);
                let next = crate::keys::tooltip("New finding from selection…", &NewFinding, cx);
                this.report_info(format!("Select the text the finding is about, then choose {next}").into(), None, cx);
            });
            opened.ok(); // gone with its window
        };
        Picker::open("A finding about which scene?", items, pick, window, cx);
    }

    pub(super) fn on_new_finding(&mut self, _: &NewFinding, window: &mut Window, cx: &mut Context<Self>) {
        if self.in_review_mode() {
            return self.review_mode_new_finding(window, cx);
        }
        if self.annotated_editor(cx).is_none() {
            return self.pick_scene_for_finding(window, cx);
        }
        let Some((scene, range, quote)) = self.selected_passage("Select the text the finding is about.", cx) else {
            return;
        };
        let items = IssueKind::ALL.map(|kind| PickerItem::new(kind.label()).detail(kind.meaning())).into();
        let this = cx.entity().downgrade();
        let pick = move |ix: usize, window: &mut Window, cx: &mut App| {
            let Some(kind) = IssueKind::ALL.get(ix).copied() else { return };
            let (scene, range, quote) = (scene.clone(), range.clone(), quote.clone());
            this.update(cx, |this, cx| this.ask_for_summary(kind, scene, range, quote, window, cx)).ok();
        };
        Picker::open("What kind of problem is it?", items, pick, window, cx);
    }

    fn ask_for_summary(
        &mut self,
        kind: IssueKind,
        scene: Slug,
        range: std::ops::Range<usize>,
        quote: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let title = format!("New finding: {}", kind.label().to_lowercase());
        let detail = format!("What is wrong with “{}”?", excerpt(&quote, QUOTE_CHARS));
        self.prompt_text(title, detail, String::new(), "Add", move |this, summary, _, cx| {
            let summary = summary.trim();
            if summary.is_empty() {
                return Err("A finding needs a summary: what is wrong.".into());
            }
            if summary.chars().count() > MAX_SUMMARY {
                return Err(format!("Keep it under {MAX_SUMMARY} characters."));
            }
            this.still_there(&scene, &range, &quote)?;
            let passage = (scene.clone(), range.clone(), String::new());
            (this.project.create_finding(kind, summary, AUTHOR_HUMAN, &[passage], Vec::new()))
                .map_err(|e| e.to_string())?;
            this.findings_changed(cx);
            Ok(())
        }, window, cx);
    }

    /// "Add selection to finding…": pick an open one; the first is made.
    fn on_add_to_finding(&mut self, _: &AddToFinding, window: &mut Window, cx: &mut Context<Self>) {
        if self.in_review_mode() {
            return self.review_mode_add_to_finding(window, cx);
        }
        let Some((scene, range, quote)) = self.selected_passage("Select the text to add to a finding.", cx) else {
            return;
        };
        let (ids, items): (Vec<Slug>, Vec<PickerItem>) = (self.project.findings().into_iter())
            .map(PlacedIssue::finding)
            .filter(|f| f.status.is_open())
            .map(|f| (f.id.clone(), PickerItem::new(f.summary.clone()).detail(f.kind.label())))
            .unzip();
        if ids.is_empty() {
            return self.on_new_finding(&NewFinding, window, cx);
        }
        let this = cx.entity().downgrade();
        let pick = move |ix: usize, _: &mut Window, cx: &mut App| {
            let Some(id) = ids.get(ix) else { return };
            this.update(cx, |this, cx| {
                let added = this.still_there(&scene, &range, &quote).and_then(|()| {
                    this.project.add_passage(id, &scene, range.clone(), "").map_err(|e| e.to_string())
                });
                match added {
                    Ok(()) => this.findings_changed(cx),
                    Err(message) => this.report(message.into(), cx),
                }
            })
            .ok(); // gone with its window
        };
        Picker::open("Add the selection to which finding?", items, pick, window, cx);
    }

    fn on_toggle_finding_marks(&mut self, _: &ToggleFindingMarks, _: &mut Window, cx: &mut Context<Self>) {
        self.toggle_marks(|m| &mut m.hide_findings, cx);
        let message = match self.marks.hide_findings {
            true => "Findings are hidden in the prose.",
            false => "Findings are shown in the prose.",
        };
        self.report_info(message.into(), None, cx);
    }
}
