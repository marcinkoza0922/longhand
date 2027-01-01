//! Checked actions on proofreading results.
use super::*;
use crate::story::issues_view::{Proofread, Row};
use longhand_core::{
    review::{ReviewKey, Target},
    story::stale::prose_hash,
};

impl Workspace {
    pub(in crate::workspace) fn proofread(
        &mut self,
        row: &Row,
        action: &Proofread,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Proofread::Review = action {
            if let Some(linked) = &row.linked {
                self.open_view(crate::binder::StoryView::Issues, true, window, cx);
                if let Some(page) = self.issues() {
                    page.update(cx, |page, cx| {
                        page.reveal_key(&linked.summary.key, window, cx)
                    });
                }
            }
            return;
        }
        if let Err(err) = self
            .save_review_sources(cx)
            .and_then(|()| self.apply_check(row, action, window, cx))
        {
            self.review_changed(cx);
            self.report(err.into(), cx);
        }
    }

    pub(in crate::workspace) fn ignore_here(
        &mut self,
        doc: Document,
        issue: &Diagnostic,
        quote: &str,
        revision: &str,
        cx: &mut Context<Self>,
    ) {
        let result = self.save_review_sources(cx).and_then(|()| {
            let target = match &doc {
                Document::Scene(id) => Target::Scene(id.clone(), issue.range.clone()),
                Document::Entry(id) => {
                    Target::EntryText(id.clone(), TextSlot::Notes, issue.range.clone())
                }
            };
            let source = self
                .project
                .review_source(&target)
                .map_err(|e| e.to_string())?;
            if prose_hash(&source) != revision || source.get(issue.range.clone()) != Some(quote) {
                return Err("The passage changed. Review the issue again.".into());
            }
            self.change_decision(&doc, &TextSlot::Notes, &source, issue, None, cx)
        });
        if let Err(error) = result {
            self.report(error.into(), cx);
            self.review_changed(cx);
        }
    }

    fn change_decision(
        &mut self,
        doc: &Document,
        slot: &TextSlot,
        text: &str,
        issue: &Diagnostic,
        stop: Option<&str>,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        let mut notes = match doc {
            Document::Scene(id) => self.project.annotations(id),
            Document::Entry(id) => self
                .project
                .entry_annotations(id)
                .cloned()
                .unwrap_or_default(),
        };
        let quote = text
            .get(issue.range.clone())
            .ok_or("The passage changed.")?;
        if let Some(id) = stop {
            if !notes
                .ignored()
                .iter()
                .any(|i| i.id == id && i.matches(slot, text, issue))
            {
                return Err("The issue changed. Review it again.".into());
            }
            notes.stop_ignoring(id);
        } else if !notes.ignore(slot, text, issue, quote) {
            return Ok(());
        }
        let decisions = notes.ignored().to_vec();
        self.project
            .save_proofreading(doc, decisions.clone())
            .map_err(|e| e.to_string())?;
        self.checks.undo = if stop.is_none() {
            decisions.last().map(|i| (doc.clone(), i.id.clone()))
        } else {
            None
        };
        if stop.is_none() {
            self.report_info("Ignored here".into(), None, cx);
        }
        self.sync_decisions(doc, decisions, cx);
        Ok(())
    }

    pub(in crate::workspace) fn undo_ignore(&mut self, cx: &mut Context<Self>) {
        let Some((doc, id)) = self.checks.undo.take() else {
            return;
        };
        let mut notes = match &doc {
            Document::Scene(id) => self.project.annotations(id),
            Document::Entry(id) => self
                .project
                .entry_annotations(id)
                .cloned()
                .unwrap_or_default(),
        };
        notes.stop_ignoring(&id);
        let decisions = notes.ignored().to_vec();
        if let Err(e) = self.project.save_proofreading(&doc, decisions.clone()) {
            return self.report_error(e, cx);
        }
        self.info = None;
        self.sync_decisions(&doc, decisions, cx);
    }

    fn sync_decisions(
        &mut self,
        doc: &Document,
        decisions: Vec<longhand_core::annotation::Ignored>,
        cx: &mut Context<Self>,
    ) {
        for open in self.panes().filter_map(|p| p.open.as_ref()) {
            if let (
                Document::Scene(id),
                Doc::Manuscript(crate::manuscript::ManuscriptDoc::Reading(view)),
            ) = (doc, &open.doc)
            {
                for (_, editor) in view
                    .read(cx)
                    .mounted_editors()
                    .filter(|(scene, _)| *scene == id)
                    .map(|(id, e)| (id.clone(), e.clone()))
                    .collect::<Vec<_>>()
                {
                    editor.update(cx, |e, cx| e.set_ignored(decisions.clone(), cx));
                }
            }
            let same = match doc {
                Document::Scene(id) => open.document_id() == Some(id),
                Document::Entry(id) => matches!(&open.doc, Doc::Entity(s) if s.read(cx).id() == id),
            };
            if same && let Some(editor) = open.prose(cx) {
                editor.update(cx, |e, cx| e.set_ignored(decisions.clone(), cx));
            }
        }
        for (key, cached) in &mut self.checks.slots {
            if &key.0 == doc {
                cached.rows.clear();
            }
        }
        self.publish_checks(cx);
        self.review_changed(cx);
        self.schedule_commit(cx);
    }

    fn checked_source(&self, row: &Row) -> Result<String, String> {
        let changed = "The spelling or grammar result changed. Review it again.";
        let ReviewKey::Language {
            document,
            slot,
            revision,
            range,
            rule,
            ..
        } = &row.summary.key
        else {
            return Err(changed.into());
        };
        let cached = self
            .checks
            .slots
            .get(&(document.clone(), slot.clone()))
            .ok_or(changed)?;
        let diagnostic = row.diagnostic.as_ref().ok_or(changed)?;
        if diagnostic.range != *range
            || diagnostic.rule != *rule
            || cached.revision != *revision
            || !matches!(&cached.result,Some(Ok(found)) if found.contains(diagnostic))
        {
            return Err(changed.into());
        }
        let target = match document {
            Document::Scene(id) => Target::Scene(id.clone(), range.clone()),
            Document::Entry(id) => Target::EntryText(id.clone(), slot.clone(), range.clone()),
        };
        let source = self
            .project
            .review_source(&target)
            .map_err(|e| e.to_string())?;
        if prose_hash(&source) != *revision
            || source.get(range.clone())
                != row.summary.locations.first().map(|l| l.excerpt.as_str())
        {
            return Err(changed.into());
        }
        Ok(source)
    }

    fn apply_check(
        &mut self,
        row: &Row,
        action: &Proofread,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        let source = self.checked_source(row)?;
        let ReviewKey::Language {
            document,
            slot,
            range,
            rule,
            ..
        } = &row.summary.key
        else {
            return Err("Missing target.".into());
        };
        let word = source.get(range.clone()).ok_or("The passage changed.")?;
        match action {
            Proofread::Here | Proofread::Stop => {
                if matches!(action, Proofread::Stop) != row.ignored.is_some() {
                    return Err("The issue changed. Review it again.".into());
                }
                let issue = row.diagnostic.as_ref().ok_or("Missing issue.")?;
                self.change_decision(document, slot, &source, issue, row.ignored.as_deref(), cx)?;
            }
            Proofread::Dictionary => self.add_to_dictionary(word, cx),
            Proofread::Lexicon => self.add_word_to_language_lexicon(word, window, cx),
            Proofread::Ignore => self.ignore_diagnostic(rule, word, cx),
            Proofread::Apply(fix) => {
                if !row
                    .diagnostic
                    .as_ref()
                    .is_some_and(|d| d.fixes.contains(fix))
                {
                    return Err("Review the fix again.".into());
                }
                let target = match document {
                    Document::Scene(id) => BinderRef::Document(id.clone()),
                    Document::Entry(id) => BinderRef::Entity(id.clone()),
                };
                self.open_item(target.clone(), true, window, cx);
                if !self.is_open(&target) {
                    return Err("Open the source to apply this fix.".into());
                }
                if let Some(Doc::Entity(sheet)) = self.pane.open.as_ref().map(|o| &o.doc) {
                    sheet.update(cx, |s, cx| match slot {
                        TextSlot::Notes => s.set_mode(crate::sheet::SheetMode::Edit, window, cx),
                        TextSlot::Field(key) => s.focus_feedback_field(Some(key), window, cx),
                    });
                }
                let applied = match slot {
                    TextSlot::Notes => self.prose_editor(cx).is_some_and(|editor| {
                        editor.update(cx, |e, cx| {
                            if e.text_str() != source {
                                return false;
                            }
                            e.apply_fix(fix, window, cx);
                            true
                        })
                    }),
                    TextSlot::Field(key) => {
                        matches!(self.pane.open.as_ref().map(|o|&o.doc),Some(Doc::Entity(sheet)) if sheet.update(cx,|s,cx|s.fix_field(key,&source,fix,window,cx)))
                    }
                };
                if !applied {
                    return Err("The source changed. Review the fix again.".into());
                }
                self.review_changed(cx);
            }
            Proofread::Review => {}
        }
        Ok(())
    }
}
