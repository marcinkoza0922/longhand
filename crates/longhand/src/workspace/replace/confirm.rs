//! The exact set of edits behind a Replace all confirmation.

use std::rc::Rc;

use gpui_kit::component::WindowExt as _;
use gpui_kit::*;
use longhand_core::search::{self, DocRef, Field, Options, Replacement, SearchIn};

use super::Workspace;
use crate::search_panel::short_count;

#[derive(PartialEq)]
pub(in crate::workspace) struct Plan {
    pub(super) pattern: String,
    pub(super) with: String,
    options: Options,
    areas: Option<SearchIn>,
    pub(super) documents: Vec<(DocRef, String, Vec<Replacement>)>,
    skipped: bool,
    history: bool,
}

impl Plan {
    pub(in crate::workspace) fn prompt(&self) -> (String, String) {
        let count = self.documents.iter().map(|(_, _, edits)| edits.len()).sum();
        let noun = if count == 1 { "match" } else { "matches" };
        let scenes = self.documents.iter().all(|(doc, ..)| matches!(doc, DocRef::Scene(_)));
        let counts = short_count(count, self.documents.len(), scenes);
        let (number, scope) = counts.split_once(" in ").expect("short_count includes a scope");
        let title = format!("Replace {number} {noun} in {scope}?");
        let mut detail = if self.with.is_empty() {
            format!("Delete matches for “{}”", self.pattern)
        } else {
            format!("“{}” becomes “{}”", self.pattern, self.with)
        };
        if let [(_, name, _)] = self.documents.as_slice()
            && !name.is_empty()
        {
            detail.push_str(&format!(" in “{name}”"));
        }
        detail.push('.');
        if self.skipped {
            detail.push_str(" Longhand will skip documents in Suggesting.");
        }
        let edits = || self.documents.iter().flat_map(|(_, _, edits)| edits);
        if !self.history {
            detail.push_str(" History is unavailable for this project.");
        } else if edits().any(|edit| edit.field != Field::Prose) {
            detail.push_str(" Use History to restore all changes, including titles and other fields.");
        } else {
            detail.push_str(" Longhand saves the changes together in History.");
        }
        if edits().any(|edit| edit.field == Field::Prose) {
            detail.push_str(" You can undo prose changes in each open editor in one step.");
        }
        (title, detail)
    }
}

impl Workspace {
    // The panel may still list the previous file or scope. Plan beyond the
    // display limit and compare actual edits, even when counts agree (docs/spec/editor.md#edit-024).
    pub(in crate::workspace) fn replacement_plan(&self, cx: &App) -> Option<Plan> {
        let panel = self.search.panel.read(cx);
        let query = panel.compiled(cx).ok()??;
        let with = panel.replacement(cx);
        let corpus = self.search_corpus(panel.areas(), panel.entire_project(), cx);
        let mut skipped = false;
        let mut documents = Vec::new();
        for doc in corpus.docs {
            if panel.entire_project()
                && !panel.areas().research
                && matches!(&doc.target, DocRef::Note(path) | DocRef::NoteFolder(path) if path.starts_with("research/"))
            {
                continue;
            }
            let edits = search::plan_doc(&doc, &query, &with);
            if edits.is_empty() {
                continue;
            }
            if self.suggesting_in(&doc.target, cx) {
                skipped = true;
            } else {
                documents.push((doc.target, doc.title, edits));
            }
        }
        Some(Plan {
            pattern: query.pattern().to_owned(),
            with,
            options: query.options(),
            areas: panel.entire_project().then(|| panel.areas()),
            documents,
            skipped,
            history: self.vcs.is_some(),
        })
    }

    pub(in crate::workspace) fn confirm_replace_all(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(plan) = self.replacement_plan(cx) else { return };
        if plan.documents.is_empty() {
            let message = if plan.skipped { "Switch to Editing to replace text." } else { "No editable matches." };
            self.run_search(cx);
            return self.report(message.into(), cx);
        }
        let (title, detail) = plan.prompt();
        let plan = Rc::new(plan);
        let this = cx.entity().downgrade();
        window.open_alert_dialog(cx, move |alert, _, _| {
            let this = this.clone();
            let plan = plan.clone();
            alert.confirm().title(title.clone()).description(detail.clone()).ok_text("Replace all").on_ok(
                move |_, window, cx| {
                    this.update(cx, |this, cx| this.replace_confirmed(&plan, window, cx)).ok();
                    true
                },
            )
        });
    }

    pub(in crate::workspace) fn replace_confirmed(
        &mut self,
        approved: &Plan,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Err(reason) = self.save_both(cx) {
            return self.report(reason.into(), cx);
        }
        let Some(plan) = self.replacement_plan(cx).filter(|plan| plan == approved) else {
            self.run_search(cx);
            return self.report("The matches changed. Review the results and try Replace all again.".into(), cx);
        };
        if self.commit_first("Nothing was replaced", cx) {
            self.apply_replacement_plan(plan, window, cx);
        }
    }

    #[cfg(test)]
    pub(in crate::workspace) fn replace_all(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let plan = self.replacement_plan(cx).expect("a valid search");
        self.replace_confirmed(&plan, window, cx);
    }
}
