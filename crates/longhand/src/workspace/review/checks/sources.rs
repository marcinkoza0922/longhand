//! Capture live and saved sources and merge automatic checks into review rows.
use super::super::feedback::{derived, finish};
use super::*;
use crate::editor::ProseEditor;
use crate::story::issues_view::{Group, Row};
use longhand_core::{
    entity::FieldKind,
    language::DiagnosticKind,
    review::{Availability, Kind, Location, Outcome, ReviewKey},
    story::stale::prose_hash,
};
use std::collections::HashSet;

impl Workspace {
    pub(in crate::workspace) fn refresh_checks(
        &mut self,
        model: Model,
        positions: HashMap<Document, usize>,
        live: &HashMap<Document, Entity<ProseEditor>>,
        cx: &mut Context<Self>,
    ) {
        self.checks.base = model;
        self.checks.live = live.keys().cloned().collect();
        for slot in self.checks.slots.values_mut() {
            slot.rows.clear();
        }
        self.checks.positions = positions;
        self.checks.pending.clear();
        let mut seen = HashSet::new();
        let mut docs: Vec<_> = self.checks.positions.keys().cloned().collect();
        docs.sort_by_key(|doc| self.checks.positions.get(doc));
        for doc in docs {
            let scoped = self.in_check_scope(&doc);
            if !scoped && !live.contains_key(&doc) {
                continue;
            }
            let checker = match &doc {
                Document::Scene(id) => self.scene_checker(id),
                Document::Entry(_) => self.checker.clone(),
            };
            let Some(checker) = checker else { continue };
            let editor = live.get(&doc).map(|e| e.read(cx));
            let text = editor.map(ProseEditor::text_str).or_else(|| match &doc {
                Document::Scene(id) => self.project.document(id).map(|s| s.prose()),
                Document::Entry(id) => self.project.entity(id).map(|e| e.prose()),
            });
            let Some(text) = text else { continue };
            let result = editor.and_then(|e| e.current_diagnostics(&checker));
            self.checks.capture(
                &mut seen,
                (doc.clone(), TextSlot::Notes),
                text,
                &checker,
                result,
                scoped,
            );
            if let Document::Entry(id) = &doc
                && let Some(entry) = self.project.entity(id)
            {
                let sheet = self.panes().find_map(|p| {
                    let Doc::Entity(sheet) = &p.open.as_ref()?.doc else {
                        return None;
                    };
                    let sheet = sheet.read(cx);
                    (sheet.id() == id).then_some(sheet)
                });
                let meta = sheet.map_or_else(|| entry.meta().clone(), |s| s.meta(cx));
                for field in self.project.entity_type_effective_fields(&meta.kind) {
                    if field.kind != FieldKind::Longtext && field.key != "summary" {
                        continue;
                    }
                    let Some(value) = meta.field(&field.key) else { continue };
                    let Some(text) = value.as_str() else { continue };
                    self.checks.capture(
                        &mut seen,
                        (doc.clone(), TextSlot::Field(field.key.clone())),
                        text,
                        &checker,
                        None,
                        scoped || sheet.is_some(),
                    );
                }
            }
        }
        let active: HashSet<_> = seen.iter().map(|k| k.0.clone()).collect();
        let positions = &self.checks.positions;
        self.checks
            .slots
            .retain(|key, _| positions.contains_key(&key.0) && (seen.contains(key) || !active.contains(&key.0)));
        self.publish_checks(cx);
        self.schedule_checks(cx);
    }

    fn in_check_scope(&self, doc: &Document) -> bool {
        if let Some(Scope::Section(section)) = &self.checks.scope {
            let Document::Scene(id) = doc else { return false };
            return self.project.structure.section_of(id).is_some_and(|s| {
                &s.id == section || self.project.structure.ancestors(&s.id).iter().any(|a| &a.id == section)
            });
        }
        self.checks.in_scope(doc)
    }

    pub(super) fn publish_checks(&mut self, cx: &mut Context<Self>) {
        let mut model = self.checks.base.clone();
        let mut incomplete = HashSet::new();
        let mut errors = Vec::new();
        let mut total = 0;
        let mut documents = HashSet::new();
        let has_languages = self.language_field().is_some();
        let mut slots = std::mem::take(&mut self.checks.slots);
        for (key, slot) in &mut slots {
            let doc = key.0.clone();
            let scoped = self.in_check_scope(&doc);
            if !scoped && !self.checks.live.contains(&doc) {
                continue;
            }
            if scoped && documents.insert(doc.clone()) {
                total += 1;
            }
            match &slot.result {
                Some(Ok(found)) => {
                    if slot.rows.is_empty() {
                        for diagnostic in found {
                            let mut row = self.check_row(key, slot, diagnostic);
                            row.has_languages = has_languages;
                            let live = self.panes().filter_map(|p| p.open.as_ref()).find_map(|open| match (&doc, &open.doc) {
                                (Document::Scene(id), Doc::Document(editor)) if open.document_id() == Some(id) => Some(editor.read(cx).annotations()),
                                (Document::Entry(id), Doc::Entity(sheet)) if sheet.read(cx).id() == id => Some(sheet.read(cx).body().read(cx).annotations()),
                                _ => None,
                            });
                            let notes = live.or_else(|| match &doc {
                                Document::Scene(id) => Some(self.project.saved_annotations(id)),
                                Document::Entry(id) => self.project.entry_annotations(id),
                            });
                            row.ignored = notes.and_then(|n| n.ignored().iter()
                                .find(|i| i.matches(&key.1, &slot.text, diagnostic))).map(|i| i.id.clone());
                            finish(&mut slot.rows, row);
                        }
                    }
                }
                Some(Err(error)) if scoped => {
                    incomplete.insert(doc.clone());
                    let name = model
                        .scopes
                        .iter()
                        .find(|(s, _)| matches!(s,Scope::Document(d) if d==&doc))
                        .map_or("", |(_, name)| name.as_str());
                    errors.push(format!("{name} · {error}"));
                }
                None if scoped => {
                    incomplete.insert(doc);
                }
                Some(Err(_)) | None => {}
            }
        }
        for slot in slots.values() {
            for row in &slot.rows {
                if row.ignored.is_some() { model.ignored.push(row.clone()); }
                else { model.rows.push(row.clone()); }
            }
        }
        self.checks.slots = slots;
        for index in self.checks.base.rows.len()..model.rows.len() {
            let Some(check)=model.rows.get(index) else {continue};
            let Some(linked)=&check.linked else {continue};
            if linked.title==check.title {continue;}
            let message=check.title.clone();
            let key=linked.summary.key.clone();
            if let Some(suggestion)=model.rows.iter_mut().find(|r|r.summary.key==key){
                let suggestion=Rc::make_mut(suggestion);
                suggestion.search.push_str(&message);
                suggestion.evidence.push(message);
            }
        }
        if self.checks.scope.is_some() {
            model.checking = Some(Checking {
                done: total - incomplete.len(),
                total,
                stopped: self.checks.stopped,
                errors,
            });
        }
        let model = Rc::new(model);
        self.story_doc.feedback = model.clone();
        for pane in self.panes() {
            if let Some(Doc::Issues(view)) = pane.open.as_ref().map(|open| &open.doc) {
                view.update(cx, |view, cx| view.update_model(model.clone(), cx));
            }
        }
        if let Some(view) = self.progress_view() {
            view.update(cx, |view, cx| view.set_feedback(model.clone(), cx));
        }
        self.inspector_dirty = true;
        cx.notify();
    }

    fn check_row(&self, key: &Key, slot: &Slot, diagnostic: &Diagnostic) -> Row {
        let (doc, field) = key;
        let range = diagnostic.range.clone();
        let quote = slot.text.get(range.clone()).unwrap_or_default();
        let key = ReviewKey::Language {
            document: doc.clone(),
            slot: field.clone(),
            rule: diagnostic.rule.clone(),
            range: range.clone(),
            revision: slot.revision.clone(),
        };
        let loc = Location {
            id: None,
            document: doc.clone(),
            field: match field {
                TextSlot::Field(key) => Some(key.clone()),
                TextSlot::Notes => None,
            },
            range: Some(range),
            excerpt: quote.to_owned(),
            availability: Availability::Current,
        };
        let mut row = self.feedback_row(
            derived(key, diagnostic.message.clone(), vec![loc]),
            &self.checks.positions,
        );
        if matches!(doc, Document::Entry(_)) && field == &TextSlot::Notes {
            row.source.push_str(" › Notes");
            row.labels = vec![row.source.clone()];
        }
        row.group = if diagnostic.kind == DiagnosticKind::Spelling {
            Group::Spelling
        } else {
            Group::Grammar
        };
        row.kind = crate::editor::diagnostics::kind_label(diagnostic.kind).into();
        row.diagnostic = Some(diagnostic.clone());
        row.linked = self
            .checks
            .base
            .rows
            .iter()
            .find(|r| matches_change(r, doc, field, slot, diagnostic))
            .cloned();
        row
    }
}

fn matches_change(row: &Row, doc: &Document, field: &TextSlot, slot: &Slot, diagnostic: &Diagnostic) -> bool {
    if row.summary.kind != Kind::Suggestion || row.summary.outcome != Outcome::Open {
        return false;
    }
    let Some(note) = &row.note else { return false };
    let Some(loc) = row.summary.locations.first() else {
        return false;
    };
    if &loc.document != doc || loc.availability != Availability::Current {
        return false;
    }
    if matches!(doc, Document::Entry(_)) && note.entry.as_ref().and_then(|e| e.slot()).as_ref() != Some(field) {
        return false;
    }
    diagnostic.fixes.iter().any(|fix| {
        loc.range.as_ref() == Some(&fix.range)
            && note.replacement.as_ref() == Some(&fix.text)
            && note
                .anchor
                .as_ref()
                .is_some_and(|a| slot.text.get(fix.range.clone()) == Some(a.quote.as_str()))
    })
}

impl Checks {
    fn capture(
        &mut self,
        seen: &mut HashSet<Key>,
        key: Key,
        text: &str,
        checker: &Arc<Checker>,
        editor: Option<&[Diagnostic]>,
        scoped: bool,
    ) {
        seen.insert(key.clone());
        let slot = self.slots.entry(key.clone()).or_insert_with(|| Slot {
            text: Arc::from(text),
            revision: prose_hash(text),
            checker: checker.clone(),
            result: None,
            rows: Vec::new(),
        });
        if &*slot.text != text || !Arc::ptr_eq(&slot.checker, checker) {
            *slot = Slot {
                text: Arc::from(text),
                revision: prose_hash(text),
                checker: checker.clone(),
                result: None,
                rows: Vec::new(),
            };
        }
        if let Some(found) = editor {
            slot.result = Some(Ok(found.to_vec()));
        } else if text.trim().is_empty() {
            slot.result = Some(Ok(Vec::new()));
        } else if scoped && slot.result.is_none() {
            self.pending.push_back(key);
        }
    }
}
