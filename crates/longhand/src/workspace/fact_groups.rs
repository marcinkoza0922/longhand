//! Workspace handlers for Codex `Facts` & `Knowledge` sheet controls,
//! batch Fact Group creation, and splitting compound facts into groups.

use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::story::Fact;
use longhand_core::story::records::{Change, CharacterStates};

use super::{Doc, Workspace};
use crate::picker::{Picked, Picker, PickerItem};
use crate::sheet::SheetKnowledge;

mod dialogs;

impl Workspace {
    /// Recompute [`SheetKnowledge`] for any open Codex entity sheet in either pane.
    pub(super) fn refresh_sheet_knowledge(&self, cx: &mut Context<Self>) {
        for pane in self.panes() {
            let Some(open) = &pane.open else { continue };
            let Doc::Entity(sheet) = &open.doc else { continue };
            let (id, point) = {
                let s = sheet.read(cx);
                (s.id().clone(), s.preview_point().cloned())
            };
            let knowledge = SheetKnowledge::build(&self.project, &id, point.as_ref());
            sheet.update(cx, |s, cx| s.set_knowledge(knowledge, cx));
        }
    }

    /// Link an existing or newly created fact to `entity` via `Fact.subjects`.
    pub(super) fn add_subject_fact(&mut self, entity: Slug, window: &mut Window, cx: &mut Context<Self>) {
        let mut facts: Vec<(Slug, String, String)> = self
            .project
            .records::<Fact>()
            .values()
            .filter(|f| !f.subjects.contains(&entity))
            .map(|f| {
                let detail = f
                    .group
                    .as_ref()
                    .and_then(|g| self.project.fact_group(g))
                    .map_or_else(|| "Fact".to_owned(), |g| g.name.clone());
                (f.id.clone(), f.statement.clone(), detail)
            })
            .collect();
        facts.sort_by_key(|(_, s, _)| s.to_lowercase());
        let items: Vec<PickerItem> = facts
            .iter()
            .map(|(_, statement, detail)| PickerItem::new(statement.clone()).detail(detail.clone()))
            .collect();
        let this = cx.entity().downgrade();
        Picker::open_or_create(
            "Link or create a fact…",
            items,
            "New fact",
            move |picked, _window, cx| {
                this.update(cx, |ws, cx| match picked {
                    Picked::Item(ix) => {
                        let Some((fact_id, _, _)) = facts.get(ix) else { return };
                        ws.link_subject_fact(&entity, fact_id, cx);
                    }
                    Picked::New(statement) => {
                        match ws.project.create_record::<Fact>(&statement) {
                            Ok(fact_id) => ws.link_subject_fact(&entity, &fact_id, cx),
                            Err(e) => ws.report_error(e, cx),
                        }
                    }
                })
                .ok(); // gone with its window
            },
            window,
            cx,
        );
    }

    fn link_subject_fact(&mut self, entity: &Slug, fact_id: &Slug, cx: &mut Context<Self>) {
        let Some(mut fact) = self.project.record::<Fact>(fact_id).cloned() else { return };
        if !fact.subjects.contains(entity) {
            fact.subjects.push(entity.clone());
            match self.project.save_record(fact) {
                Ok(()) => {
                    self.story_changed(cx);
                    self.schedule_commit(cx);
                }
                Err(e) => self.report_error(e, cx),
            }
        }
    }

    /// Unlink `fact_id` from `entity` (`Fact.subjects`).
    pub(super) fn remove_subject_fact(&mut self, entity: &Slug, fact_id: &Slug, cx: &mut Context<Self>) {
        let Some(mut fact) = self.project.record::<Fact>(fact_id).cloned() else { return };
        let before = fact.subjects.len();
        fact.subjects.retain(|s| s != entity);
        if fact.subjects.len() != before {
            match self.project.save_record(fact) {
                Ok(()) => {
                    self.story_changed(cx);
                    self.schedule_commit(cx);
                }
                Err(e) => self.report_error(e, cx),
            }
        }
    }

    /// Add or update what `entity` knows about a fact (picking/creating one if `fact` is `None`).
    pub(super) fn set_entity_knowledge(
        &mut self,
        entity: Slug,
        fact: Option<Slug>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(fact_id) = fact {
            self.open_knowledge_change_dialog(entity, fact_id, window, cx);
            return;
        }
        let mut facts: Vec<(Slug, String, String)> = self
            .project
            .records::<Fact>()
            .values()
            .map(|f| {
                let detail = f
                    .group
                    .as_ref()
                    .and_then(|g| self.project.fact_group(g))
                    .map_or_else(|| "Fact".to_owned(), |g| g.name.clone());
                (f.id.clone(), f.statement.clone(), detail)
            })
            .collect();
        facts.sort_by_key(|(_, s, _)| s.to_lowercase());
        let items: Vec<PickerItem> = facts
            .iter()
            .map(|(_, statement, detail)| PickerItem::new(statement.clone()).detail(detail.clone()))
            .collect();
        let this = cx.entity().downgrade();
        Picker::open_or_create(
            "Choose or create a fact…",
            items,
            "New fact",
            move |picked, window, cx| {
                this.update(cx, |ws, cx| match picked {
                    Picked::Item(ix) => {
                        let Some((fact_id, _, _)) = facts.get(ix) else { return };
                        ws.open_knowledge_change_dialog(entity.clone(), fact_id.clone(), window, cx);
                    }
                    Picked::New(statement) => match ws.project.create_record::<Fact>(&statement) {
                        Ok(fact_id) => {
                            ws.story_changed(cx);
                            ws.open_knowledge_change_dialog(entity.clone(), fact_id, window, cx);
                        }
                        Err(e) => ws.report_error(e, cx),
                    },
                })
                .ok(); // gone with its window
            },
            window,
            cx,
        );
    }

    /// Open the Fact Group dialog pre-filled with a compound fact's clauses.
    pub(super) fn split_fact_into_group(&mut self, fact_id: &Slug, window: &mut Window, cx: &mut Context<Self>) {
        let Some(fact) = self.project.record::<Fact>(fact_id).cloned() else { return };
        let initial_lines = suggest_split_lines(&fact.statement);
        self.open_fact_group_dialog_with(
            None,
            Some(fact.id.clone()),
            String::new(),
            initial_lines.join("\n"),
            window,
            cx,
        );
    }

    pub(super) fn apply_knowledge_change(
        &mut self,
        entity: &Slug,
        fact_id: &Slug,
        change: Change,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        let Some(mut fact) = self.project.record::<Fact>(fact_id).cloned() else {
            return Err(format!("There's no fact {fact_id}."));
        };

        let who = entity.as_str();
        if let Some(person) = fact.states.iter_mut().find(|s| s.who == who) {
            if let Some(existing) = person.changes.iter_mut().find(|c| c.anchor() == change.anchor()) {
                *existing = change;
            } else {
                person.changes.push(change);
            }
        } else {
            let at = fact
                .states
                .iter()
                .position(|s| s.who == longhand_core::story::records::READER)
                .unwrap_or(fact.states.len());
            fact.states.insert(at, CharacterStates { who: who.to_owned(), changes: vec![change], extra: toml::Table::new() });
        }

        self.project.save_record(fact).map_err(|e| e.to_string())?;
        self.story_changed(cx);
        self.schedule_commit(cx);
        Ok(())
    }
}

/// Split a compound fact statement on sentence boundaries or semicolons as a
/// starting suggestion for a Fact Group.
fn suggest_split_lines(statement: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut current = String::new();
    let chars: Vec<char> = statement.chars().collect();
    for (i, &ch) in chars.iter().enumerate() {
        if ch == ';' {
            let trimmed = current.trim();
            if !trimmed.is_empty() {
                parts.push(trimmed.to_owned());
            }
            current.clear();
            continue;
        }
        current.push(ch);
        if matches!(ch, '.' | '!' | '?') && chars.get(i + 1).is_some_and(|n| n.is_whitespace()) {
            let trimmed = current.trim();
            if !trimmed.is_empty() {
                parts.push(trimmed.to_owned());
            }
            current.clear();
        }
    }
    let trimmed = current.trim();
    if !trimmed.is_empty() {
        parts.push(trimmed.to_owned());
    }
    if parts.is_empty() { vec![statement.trim().to_owned()] } else { parts }
}
