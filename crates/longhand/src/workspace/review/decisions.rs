//! Route keyed page requests through the workspace's checked saves and editors.

use super::*;
use crate::binder::StoryView;
use crate::picker::{Picker, PickerItem};
use crate::story::issues_view::{Event, IssuesView, Row};
use crate::workspace::Doc;
use longhand_core::{
    issue::IssueStatus,
    review::{Document, Kind, Outcome, ReviewKey},
};

impl Workspace {
    pub(in crate::workspace) fn issues(&self) -> Option<Entity<IssuesView>> {
        match &self.pane.open.as_ref()?.doc {
            Doc::Issues(view) => Some(view.clone()),
            Doc::Scene(_)
            | Doc::Entity(_)
            | Doc::Note(_)
            | Doc::Research(_)
            | Doc::Timeline(_)
            | Doc::Knowledge(_)
            | Doc::Record(_)
            | Doc::Calendar(_)
            | Doc::Manual(_)
            | Doc::History(_)
            | Doc::Progress(_)
            | Doc::Manuscript(_)
            | Doc::Import(_) => None,
        }
    }

    pub(in crate::workspace) fn review_selection(
        &self,
        window: &Window,
        cx: &App,
    ) -> Option<Rc<Row>> {
        let view = self.issues()?;
        let page = view.read(cx);
        page.focused_preview(window, cx)
            .then(|| page.row().cloned())
            .flatten()
    }

    pub(in crate::workspace) fn on_issue_event(
        &mut self,
        view: &Entity<IssuesView>,
        event: &Event,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Event::Preview(key) = event {
            let page = view.read(cx);
            let Some(row) = page.row().filter(|row| &row.summary.key == key) else { return };
            let source = page.preview_location().and_then(|loc| self.preview_source(row, loc, cx));
            view.update(cx, |page, cx| page.set_preview(source, cx));
            if !matches!(key, ReviewKey::Record(_)) { return; }
            if let Some(p) = view
                .read(cx)
                .row()
                .and_then(|r| r.proposal.as_ref())
                .filter(|p| &ReviewKey::Record(p.reviewed.id.clone()) == key)
            {
                let diff = self.project.proposal_diff(&p.reviewed);
                view.update(cx, |page, cx| page.set_comparison(key, diff, cx));
            }
            return;
        }
        self.lead_from(view.entity_id(), window, cx);
        if !self.is_open(&BinderRef::View(StoryView::Issues)) {
            return;
        }
        match event {
            Event::Preview(_) => {}
            Event::Jump(row, ix, side) => self.jump_to_feedback(row, *ix, *side, window, cx),
            Event::Decide(row, accept) => self.decide_feedback(row, *accept, window, cx),
            Event::Dismiss(id) => self.ask_to_dismiss(id.clone(), window, cx),
            Event::Delete(id) => self.ask_to_delete_finding(id.clone(), window, cx),
            Event::MarkCurrent(row) => self.mark_review_current(row,cx),
            Event::Back => {
                if self.can_travel(true, cx) {
                    self.travel(true, true, window, cx);
                } else {
                    self.on_focus_binder(&crate::workspace::FocusBinder, window, cx);
                }
            }
            Event::Changed => {self.sync_checks(cx); self.persist_ui_state(cx); cx.notify();}
            Event::Check(stopped) => self.control_checks(*stopped,cx),
            Event::Proofread(row, action) => self.proofread(row,action,window,cx),
            Event::Compare(record) => self.review_record_sources(record,window,cx),
            Event::Retry => {
                self.refresh_from_disk(window, cx);
                self.review_changed(cx);
            }
            Event::AddLocation(id) => self.pick_source(Some(id.clone()), window, cx),
            Event::SuggestFor(row) => self.suggest_for_issue(row, window, cx),
            Event::Reply(key) => self.reply_feedback(key.clone(), window, cx),
            Event::Link(key) => {
                let key = key.clone();
                if view
                    .read(cx)
                    .row()
                    .is_some_and(|r| r.summary.issue.is_some())
                {
                    self.link_feedback(&key, None, cx);
                    return;
                }
                let issues: Vec<_> = self
                    .project
                    .findings()
                    .into_iter()
                    .map(|p| p.finding())
                    .filter(|i| i.status.is_open())
                    .collect();
                let items = issues
                    .iter()
                    .map(|i| PickerItem::new(i.summary.clone()))
                    .collect();
                let ids: Vec<_> = issues.iter().map(|i| i.id.clone()).collect();
                let workspace = cx.entity().downgrade();
                Picker::open(
                    "Link to issue…",
                    items,
                    move |ix, _, cx| {
                        if let Some(id) = ids.get(ix) {
                            workspace
                                .update(cx, |this, cx| {
                                    this.link_feedback(&key, Some(id.clone()), cx)
                                })
                                .ok();
                        }
                    },
                    window,
                    cx,
                );
            }
        }
    }

    pub(in crate::workspace) fn reply_feedback(
        &mut self,
        key: ReviewKey,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.ask_feedback(
            "Reply",
            "Reply*".into(),
            String::new(),
            "Reply",
            Rc::new(|_| div().into_any_element()),
            Rc::new(move |ws, body, _, cx| {
                ws.save_review_sources(cx)?;
                ws.project
                    .reply(&key, "human", &body)
                    .map_err(|e| e.to_string())?;
                ws.feedback_saved(cx);
                Ok(())
            }),
            window,
            cx,
        );
    }

    fn link_feedback(&mut self, key: &ReviewKey, id: Option<Slug>, cx: &mut Context<Self>) {
        if let Err(e) = self.save_review_sources(cx) {
            return self.report(e.into(), cx);
        }
        match self.project.link_suggestion(key, id) {
            Ok(()) => self.feedback_saved(cx),
            Err(e) => self.report_error(e, cx),
        }
    }

    pub(super) fn feedback_saved(&mut self, cx: &mut Context<Self>) {
        self.refresh_open_doc(cx);
        self.review_changed(cx);
        self.inspector_dirty = true;
        self.schedule_commit(cx);
    }

    pub(in crate::workspace) fn mark_review_current(&mut self,row:&Row,cx:&mut Context<Self>){
                if let Some(stale)=&row.stale && self.save_for_continuity(cx) {
                    if self.review_hashes(&stale.record)==stale.hashes {
                        self.mark_up_to_date(stale.record.clone(),cx);
                    } else {
                        self.review_changed(cx);
                        self.report("The sources changed. Review them again.".into(),cx);
                    }
                }
    }

    pub(in crate::workspace) fn jump_to_feedback(
        &mut self,
        row: &Row,
        ix: Option<usize>,
        side: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let loc = ix.and_then(|ix| row.summary.locations.get(ix));
        if let Some(p) = &row.proposal {
            if p.preview && !side {
                return self.preview_proposal(&p.reviewed, window, cx);
            }
            if p.planning && (side || p.target.is_none()) {
                return self.plan_selection(&p.reviewed.id, window, cx);
            }
        }
        let target = loc
            .map(|l| match &l.document {
                Document::Scene(id) => BinderRef::Scene(id.clone()),
                Document::Entry(id) => BinderRef::Entity(id.clone()),
            })
            .or_else(|| row.proposal.as_ref()?.target.clone())
            .or_else(|| row.stale.as_ref()?.target.clone());
        let Some(target) = target else {
            return;
        };
        self.pane.places.visited();
        if side {
            self.open_to_side(target.clone(), window, cx);
        } else {
            self.open_item(target.clone(), true, window, cx);
        }
        if !self.is_open(&target) {
            return;
        }
        if !self.inspector_shown(cx){self.set_inspector_shown(true,window,cx);}
        self.refresh_inspector(window,cx);
        self.inspector.update(cx,|inspector,cx|inspector.reveal_review(&row.summary.key,cx));
        if let Some(loc) = loc
            && let Some(Doc::Entity(sheet)) = self.pane.open.as_ref().map(|o| &o.doc)
        {
            sheet.update(cx,|sheet,cx|sheet.reveal_feedback(loc.field.as_deref(),loc.range.clone(),window,cx));
        }
        match &row.summary.key {
            ReviewKey::Scene(_, id) => {
                if let Some(editor) = self.annotated_editor(cx) {
                    let placed = editor.update(cx, |e, cx| e.reveal_annotation(id, window, cx));
                    if !placed {
                        self.inspector.update(cx, |inspector, cx| inspector.show_review_tab(cx));
                        self.report(
                            "Select the text and choose Place at selection in Review.".into(),
                            cx,
                        );
                    }
                }
            }
            ReviewKey::Issue(id) if matches!(target, BinderRef::Scene(_)) => {
                if let Some(editor) = self.annotated_editor(cx)
                    && let Some(ix) = ix
                {
                    let shown = editor.update(cx, |e, cx| e.reveal_passage(id, ix, window, cx));
                    if !shown {
                        self.report(
                            "Select the text and choose Place at selection in Review.".into(),
                            cx,
                        );
                    }
                }
            }
            ReviewKey::Language { revision, slot:longhand_core::review::TextSlot::Notes, .. } => {
                if let Some(editor) = self.prose_editor(cx) {
                    editor.update(cx, |e, cx| {
                        if &longhand_core::story::stale::prose_hash(&e.text(cx)) == revision
                            && let Some(index) = e
                                .diagnostics()
                                .iter()
                                .position(|d| Some(d) == row.diagnostic.as_ref())
                        {
                            e.reveal_diagnostic(index, window, cx);
                        } else if &longhand_core::story::stale::prose_hash(&e.text(cx)) == revision && let Some(range) = loc.and_then(|l|l.range.clone()) {
                            e.set_cursor(range.start,window,cx);
                        }
                    });
                }
            }
            ReviewKey::Language { .. } | ReviewKey::Entry(..)
            | ReviewKey::Issue(_)
            | ReviewKey::Record(_)
            | ReviewKey::Stale(_) => {}
        }
    }

    pub(in crate::workspace) fn decide_feedback(
        &mut self,
        row: &Row,
        accept: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = &row.summary.key;
        if let Some(p) = &row.proposal {
            if accept {
                self.accept_proposal(&p.reviewed, window, cx);
            } else {
                self.reject_proposal(&p.reviewed, cx);
            }
            return;
        }
        if let Err(e) = self.save_review_sources(cx) {
            return self.report(e.into(), cx);
        }
        if let ReviewKey::Issue(id) = key {
            return self.set_finding_status(
                id,
                if accept {
                    IssueStatus::Resolved
                } else {
                    IssueStatus::Open
                },
                None,
                cx,
            );
        }
        if let ReviewKey::Scene(scene, id) = key {
            if self.project.saved_annotations(scene).get(id) != row.note.as_ref()
                || accept && self.project.check_review_target(scene).is_err()
            {
                self.review_changed(cx);
                return self.report("The feedback changed. Review it again.".into(), cx);
            }
            if row.summary.kind == Kind::PreviousEdit {
                let notes = self.project.saved_annotations(scene);
                let expected = row.summary.locations.first().and_then(|location| location.range.clone());
                if expected.is_none() || notes.range(id) != expected || self.project.check_review_target(scene).is_err()
                    || row.summary.availability != longhand_core::review::Availability::Current
                {
                    self.review_changed(cx);
                    return self.report("The previous edit changed. Review it again.".into(), cx);
                }
                self.open_scene(scene.clone(), true, window, cx);
                if self.is_open(&BinderRef::Scene(scene.clone()))
                    && let Some(editor) = self.annotated_editor(cx)
                {
                    editor.update(cx, |editor, cx| {
                        if editor.annotations().get(id) == row.note.as_ref() && editor.annotations().range(id) == expected {
                            if accept {
                                editor.accept_revision_mark(id, cx);
                            } else {
                                editor.revert_revision_mark(id, window, cx);
                            }
                        }
                    });
                }
                return;
            }
            if accept && row.summary.kind == Kind::Suggestion {
                if self.project.saved_annotations(scene).suggestion_edit(id,self.project.scene(scene).map_or("",|s|s.prose())).is_err(){
                    self.review_changed(cx);
                    return self.report("The passage changed. Review it again.".into(),cx);
                }
                self.open_scene(scene.clone(), true, window, cx);
                if self.is_open(&BinderRef::Scene(scene.clone()))
                    && let Some(editor) = self.annotated_editor(cx)
                {
                    editor.update(cx, |e, cx| e.apply_suggestion(id, window, cx));
                }
                return;
            }
        }
        if let ReviewKey::Entry(entry, id) = key
            && self
                .project
                .entry_annotations(entry)
                .and_then(|notes| notes.get(id))
                != row.note.as_ref()
        {
            self.review_changed(cx);
            return self.report("The feedback changed. Review it again.".into(), cx);
        }
        let result = if row.summary.kind == Kind::Comment {
            self.project.resolve_thread(key, accept)
        } else {
            self.project.decide_suggestion(key, accept)
        };
        match result {
            Ok(()) => {
                if accept && row.summary.kind==Kind::Suggestion && matches!(key,ReviewKey::Entry(..)){
                    self.codex_changed(cx);
                }
                if accept && row.summary.kind==Kind::Suggestion
                    && let ReviewKey::Entry(id, _) = key
                    && self.is_open(&BinderRef::Entity(id.clone()))
                {
                    self.reopen(false, window, cx);
                }
                self.feedback_saved(cx);
            }
            Err(e) => {
                self.feedback_saved(cx);
                self.report_error(e, cx);
            }
        }
    }

    fn decide_selected(&mut self, accept: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(row) = self.review_selection(window, cx) else {
            return;
        };
        if row.summary.kind != Kind::Suggestion || row.summary.outcome != Outcome::Open {
            return;
        }
        if accept && !row.summary.can_accept() {
            return self.report(
                "Review the changed or missing source before accepting.".into(),
                cx,
            );
        }
        if !accept && !row.summary.can_reject() {
            return;
        }
        self.decide_feedback(&row, accept, window, cx);
    }

    pub(in crate::workspace) fn on_accept_suggestion(
        &mut self,
        _: &AcceptSuggestion,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.decide_selected(true, window, cx);
    }

    pub(in crate::workspace) fn on_reject_suggestion(
        &mut self,
        _: &RejectSuggestion,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.decide_selected(false, window, cx);
    }

    pub(in crate::workspace) fn on_show_diagnostics(
        &mut self,
        _: &ShowDiagnostics,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let doc = match self.inspected() {
            Some(BinderRef::Scene(id)) => Some(Document::Scene(id)),
            Some(BinderRef::Entity(id)) => Some(Document::Entry(id)),
            _ => None,
        };
        self.open_view(StoryView::Issues, true, window, cx);
        if let Some(doc) = doc
            && let Some(view) = self.issues()
        {
            view.update(cx, |page, cx| page.diagnostics(doc, window, cx));
        }
    }

    fn step_review(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.open_view(StoryView::Issues, true, window, cx);
        if let Some(view) = self.issues() {
            view.update(cx, |page, cx| page.step_open(forward, window, cx));
        }
    }

    pub(in crate::workspace) fn on_next_review_item(
        &mut self,
        _: &NextReviewItem,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.step_review(true, window, cx);
    }

    pub(in crate::workspace) fn on_previous_review_item(
        &mut self,
        _: &PreviousReviewItem,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.step_review(false, window, cx);
    }
}
