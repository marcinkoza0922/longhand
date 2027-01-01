//! Workspace-owned, revision-checked proofreading. Only one background check
//! is in flight. The next slot is chosen after returning to the UI executor.
mod actions;
mod sources;

use super::*;
use crate::editor::diagnostics::{Lint, validated};
use crate::story::issues_view::{Checking, Model, Scope};
use crate::workspace::Doc;
use longhand_core::{
    language::{Checker, Diagnostic, Profile},
    manifest::StyleSettings,
    review::{Document, TextSlot},
};
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::sync::Arc;

type Key = (Document, TextSlot);

#[derive(Default)]
pub(in crate::workspace) struct Checks {
    pub(in crate::workspace) undo: Option<(Document, String)>,
    profile: Option<Arc<Profile>>,
    styles: Vec<(StyleSettings, Arc<Checker>)>,
    base: Model,
    positions: HashMap<Document, usize>,
    slots: BTreeMap<Key, Slot>,
    live: std::collections::HashSet<Document>,
    scope: Option<Scope>,
    stopped: bool,
    pending: VecDeque<Key>,
    task: Option<Task<()>>,
    generation: u64,
}

struct Slot {
    revision: String,
    text: Arc<str>,
    checker: Arc<Checker>,
    result: Option<Result<Vec<Diagnostic>, String>>,
    rows: Vec<Rc<crate::story::issues_view::Row>>,
}

impl Checks {
    pub(in crate::workspace) fn local_status(&self,doc:&Document)->Option<String>{
        let mut pending=false;
        for ((source,_),slot) in &self.slots {
            if source!=doc {continue;}
            match &slot.result{
                Some(Err(error))=>return Some(format!("Check failed · {error}")),
                None=>pending=true,
                Some(Ok(_))=>{}
            }
        }
        pending.then(||if self.stopped {"Checking stopped · Partial results".into()}else{"Checking…".into()})
    }

    fn complete(
        &mut self,
        generation: u64,
        key: &Key,
        text: &Arc<str>,
        checker: &Arc<Checker>,
        result: Result<Vec<Diagnostic>, String>,
    ) {
        if self.generation != generation {
            return;
        }
        if let Some(slot) = self.slots.get_mut(key)
            && Arc::ptr_eq(&slot.text, text)
            && Arc::ptr_eq(&slot.checker, checker)
            && slot.result.is_none()
        {
            slot.result = Some(result);
        }
    }

    fn retry_failures(&mut self) {
        for slot in self.slots.values_mut() {
            if matches!(slot.result, Some(Err(_))) {
                slot.result = None;
            }
        }
    }

    fn cancel(&mut self) {
        self.generation += 1;
        self.task = None;
        self.pending.clear();
    }

    fn in_scope(&self, doc: &Document) -> bool {
        match &self.scope {
            None => false,
            Some(Scope::Project) => true,
            Some(Scope::Document(id)) => id == doc,
            Some(Scope::Codex) => matches!(doc, Document::Entry(_)),
            Some(Scope::Section(_)) => false,
        }
    }
}

impl Workspace {
    pub(in crate::workspace) fn scene_checker(&self, id: &Slug) -> Option<Arc<Checker>> {
        let style = self.project.manuscript_style_for_document(id);
        self.checks
            .styles
            .iter()
            .find(|(s, _)| s == &style)
            .map(|(_, c)| c.clone())
    }

    pub(in crate::workspace) fn language_changed(&mut self, cx: &mut Context<Self>) {
        let profile = Arc::new(self.project.language_profile());
        let mut styles = vec![self.project.effective_style(None)];
        for book in self.project.manuscripts() {
            let style = self.project.effective_style(Some(&book.id));
            if !styles.contains(&style) {
                styles.push(style);
            }
        }
        if self.checks.profile.as_ref() == Some(&profile)
            && styles
                .iter()
                .all(|s| self.checks.styles.iter().any(|(old, _)| old == s))
            && self.building_checker.is_none()
        {
            self.update_editor_checkers(cx);
            return;
        }
        let mut existing = std::mem::take(&mut self.checks.styles);
        if self.checks.profile.as_ref() != Some(&profile) {
            existing.clear();
            self.checks.slots.clear();
        }
        self.checks.profile = Some(profile.clone());
        self.checks.cancel();
        self.checker = None;
        self.review_dirty = true;
        let task = cx.background_spawn(async move {
            styles
                .into_iter()
                .map(|style| {
                    let checker = existing
                        .iter()
                        .find(|(old, _)| old == &style)
                        .map_or_else(|| Arc::new(profile.build(&style)), |(_, c)| c.clone());
                    (style, checker)
                })
                .collect::<Vec<_>>()
        });
        self.building_checker = Some(cx.spawn(async move |this, cx| {
            let styles = task.await;
            this.update(cx, |ws, cx| {
                ws.building_checker = None;
                ws.checker = styles.first().map(|(_, c)| c.clone());
                ws.checks.styles = styles;
                ws.update_editor_checkers(cx);
                ws.review_changed(cx);
            })
            .ok();
        }));
    }

    pub(in crate::workspace) fn update_editor_checkers(&self, cx: &mut Context<Self>) {
        let languages = self.language_field().is_some();
        for open in self.panes().filter_map(|p| p.open.as_ref()) {
            let update = |editor: &Entity<crate::editor::ProseEditor>, checker, cx: &mut Context<Self>| {
                editor.update(cx, |e, cx| {
                    e.set_has_languages(languages);
                    e.set_checker(checker, cx);
                });
            };
            if let Doc::Manuscript(crate::manuscript::ManuscriptDoc::Reading(view)) = &open.doc {
                let editors: Vec<_> = view
                    .read(cx)
                    .mounted_editors()
                    .map(|(id, e)| (self.scene_checker(id), e.clone()))
                    .collect();
                for (checker, editor) in editors {
                    update(&editor, checker, cx);
                }
            } else if let Some(editor) = open.prose(cx) {
                let checker = match open.document_id() {
                    Some(id) => self.scene_checker(id),
                    None => self.checker.clone(),
                };
                update(&editor, checker, cx);
            }
        }
    }

    pub(in crate::workspace) fn invalidate_checks(&mut self, doc: &Document, cx: &mut Context<Self>) {
        let mut changed = false;
        for ((id, _), slot) in &mut self.checks.slots {
            if id == doc && slot.result.is_some() {
                slot.result = None;
                slot.rows.clear();
                changed = true;
            }
        }
        if changed {
            self.publish_checks(cx);
        }
    }

    pub(super) fn sync_checks(&mut self, cx: &mut Context<Self>) {
        let page = self.panes().find_map(|pane| {
            let Doc::Issues(view) = &pane.open.as_ref()?.doc else {
                return None;
            };
            Some(view.read(cx).scope().clone())
        });
        let scope = if self.progress_view().is_some() {
            Some(Scope::Project)
        } else {
            page
        };
        if self.checks.scope != scope {
            self.checks.scope = scope;
            self.checks.cancel();
            self.checks.stopped = false;
            self.review_dirty = true;
        }
    }

    pub(in crate::workspace) fn control_checks(&mut self, stopped: bool, cx: &mut Context<Self>) {
        self.sync_checks(cx);
        self.checks.stopped = stopped;
        self.checks.cancel();
        if !stopped {
            self.checks.retry_failures();
        }
        self.review_changed(cx);
    }

    fn schedule_checks(&mut self, cx: &mut Context<Self>) {
        let checks = &mut self.checks;
        if checks.stopped || checks.task.is_some() || checks.pending.is_empty() {
            return;
        }
        let generation = checks.generation;
        checks.task = Some(cx.spawn(async move |this, cx| {
            loop {
                let Ok(Some((key, text, checker))) = this.update(cx, |ws, cx| {
                    let checks = &mut ws.checks;
                    if checks.generation != generation {
                        return None;
                    }
                    while let Some(key) = checks.pending.pop_front() {
                        if let Some(slot) = checks.slots.get(&key)
                            && slot.result.is_none()
                        {
                            return Some((key, slot.text.clone(), slot.checker.clone()));
                        }
                    }
                    checks.task = None;
                    ws.publish_checks(cx);
                    None
                }) else {
                    break;
                };
                let source = text.clone();
                let worker = checker.clone();
                let result = cx.background_spawn(async move { lint(&*worker, &source) }).await;
                let Ok(()) = this.update(cx, |ws, cx| {
                    let checks = &mut ws.checks;
                    if checks.generation != generation {
                        return;
                    }
                    checks.complete(generation, &key, &text, &checker, result);
                    if checks.pending.len().is_multiple_of(8) && !checks.pending.is_empty() {
                        ws.publish_checks(cx);
                    }
                }) else {
                    break;
                };
            }
        }));
    }
}

fn lint(checker: &dyn Lint, text: &str) -> Result<Vec<Diagnostic>, String> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| validated(checker.check(text), text)))
        .map_err(|_| "The spelling and grammar check failed.".into())
}

#[cfg(test)]
mod tests {
    use super::{Arc, Checker, Checks, Diagnostic, Document, Lint, Slot, TextSlot, lint};
    use longhand_core::{Slug, manifest::LanguageSettings};

    struct Failing;
    impl Lint for Failing {
        fn check(&self, _: &str) -> Vec<Diagnostic> {
            panic!("checker failure")
        }
    }

    #[test]
    fn cancelled_and_old_answers_cannot_overwrite_current_results() {
        let mut checks = Checks::default();
        let key = (Document::Scene(Slug::new("scene").unwrap()), TextSlot::Notes);
        let checker = Arc::new(Checker::new(&LanguageSettings::default(), []));
        let text: Arc<str> = Arc::from("The first draft.");
        checks.slots.insert(
            key.clone(),
            Slot {
                revision: "first".into(),
                text: text.clone(),
                checker: checker.clone(),
                result: None,
                rows: Vec::new(),
            },
        );
        checks.cancel();
        checks.complete(0, &key, &text, &checker, Ok(Vec::new()));
        assert!(checks.slots[&key].result.is_none());
        let old = text;
        let text: Arc<str> = Arc::from("The next draft.");
        checks.slots.get_mut(&key).unwrap().text = text.clone();
        checks.complete(1, &key, &old, &checker, Ok(Vec::new()));
        assert!(checks.slots[&key].result.is_none());
        checks.complete(1, &key, &text, &checker, lint(&Failing, &text));
        assert!(matches!(checks.slots[&key].result, Some(Err(_))));
        checks.retry_failures();
        checks.complete(1, &key, &text, &checker, Ok(Vec::new()));
        checks.complete(1, &key, &text, &checker, Err("Late answer".into()));
        assert!(matches!(checks.slots[&key].result, Some(Ok(_))));
    }
}
