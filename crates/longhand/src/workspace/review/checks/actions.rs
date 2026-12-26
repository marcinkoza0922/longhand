//! Checked actions on proofreading results.
use super::*;
use crate::story::issues_view::{Proofread, Row};
use longhand_core::{
    language::Fix,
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
                    page.update(cx, |page, cx| page.reveal_key(&linked.summary.key, window, cx));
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

    fn checked_source(&self, row: &Row) -> Result<String, String> {
        let changed = "The spelling or grammar result changed. Review it again.";
        let ReviewKey::Language {
            document,
            slot,
            revision,
            range,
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
        if cached.revision != *revision || !matches!(&cached.result,Some(Ok(found)) if found.contains(diagnostic)) {
            return Err(changed.into());
        }
        let target = match document {
            Document::Scene(id) => Target::Scene(id.clone(), range.clone()),
            Document::Entry(id) => Target::EntryText(id.clone(), slot.clone(), range.clone()),
        };
        let source = self.project.review_source(&target).map_err(|e| e.to_string())?;
        if prose_hash(&source) != *revision || source.get(range.clone()).is_none() {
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
            Proofread::Dictionary => self.add_to_dictionary(word, cx),
            Proofread::Lexicon => self.add_word_to_language_lexicon(word, window, cx),
            Proofread::Ignore => self.ignore_diagnostic(rule, word, cx),
            Proofread::Apply(fix) => {
                if !row.diagnostic.as_ref().is_some_and(|d| d.fixes.contains(fix)) {
                    return Err("Review the fix again.".into());
                }
                let target = match document {
                    Document::Scene(id) => BinderRef::Scene(id.clone()),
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
            Proofread::Suggest(fix) => self.suggest_checks(document, [(row, fix)].into_iter(), cx)?,
            Proofread::Batch(count) => {
                let rows = self.story_doc.feedback.clone();
                let fixes = rows
                    .rows
                    .iter()
                    .filter_map(|r| {
                        let ReviewKey::Language { document: doc, .. } = &r.summary.key else {
                            return None;
                        };
                        if doc != document || r.linked.is_some() {
                            return None;
                        }
                        Some((r.as_ref(), r.diagnostic.as_ref()?.fixes.first()?))
                    })
                    .collect::<Vec<_>>();
                if fixes.len() != *count {
                    return Err("The results changed. Review the count again.".into());
                }
                self.suggest_checks(document, fixes.into_iter(), cx)?;
            }
            Proofread::Review => {}
        }
        Ok(())
    }

    fn suggest_checks<'a>(
        &mut self,
        doc: &Document,
        rows: impl Iterator<Item = (&'a Row, &'a Fix)>,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        let mut fixes = Vec::new();
        for (row, fix) in rows {
            self.checked_source(row)?;
            let ReviewKey::Language { slot, .. } = &row.summary.key else {
                return Err("Missing target.".into());
            };
            fixes.push((
                slot.clone(),
                row.diagnostic.clone().ok_or("Missing result.")?,
                fix.clone(),
            ));
        }
        let added = self.project.suggest_fixes(doc, &fixes).map_err(|e| e.to_string())?;
        self.feedback_saved(cx);
        self.report(format!("Added {added} suggestions.").into(), cx);
        Ok(())
    }
}
