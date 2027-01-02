//! Workspace handlers for Codex `Facts` & `Knowledge` sheet controls,
//! lazy Codex field-to-fact promotion, and structured fact creation.

use gpui_kit::component::WindowExt as _;
use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::story::records::{Anchor, Change, CharacterStates, READER};
#[cfg(test)]
use longhand_core::story::{FactObject, FactStructure};
use longhand_core::story::{Fact, FieldFactCandidate, RecordKind, SpanAnchor, is_self_known_for};

use super::{Doc, Workspace};
use crate::picker::{Picked, Picker, PickerItem};
use crate::sheet::SheetKnowledge;

mod builder;
mod dialogs;
mod transition;

pub(in crate::workspace) use builder::FactBuilderInit;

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
            let travel = crate::sheet::SheetTravel::build(&self.project, &id, point.as_ref());
            sheet.update(cx, |s, cx| {
                s.set_knowledge(knowledge, cx);
                s.set_travel(travel, cx);
            });
        }
    }

    /// Secondary label for a fact in pickers: its primary Codex entry so short
    /// statements stay clear.
    fn fact_picker_detail(&self, fact: &Fact) -> String {
        self.project
            .fact_primary_entity(fact)
            .and_then(|id| self.project.entity(id))
            .map_or_else(|| "Fact".to_owned(), |e| e.meta().name.clone())
    }

    /// Lazily promote a canonical Codex field value into a tracked [`Fact`]
    /// and open its fact sheet (or jump to the existing fact if already tracked).
    pub(super) fn promote_field_fact(
        &mut self,
        entity: Slug,
        key: String,
        change_from: Option<SpanAnchor>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let already_exists = self.project.field_fact_for(&entity, &key, change_from.as_ref()).is_some();
        match self.project.find_or_create_field_fact(&entity, &key, change_from) {
            Ok(fact_id) => {
                if !already_exists {
                    self.story_changed(cx);
                    self.schedule_commit(cx);
                }
                self.open_record(RecordKind::Fact, fact_id, true, window, cx);
            }
            Err(e) => self.report_error(e, cx),
        }
    }

    /// Selecting a saved row is navigation. A field or event requires a
    /// separate decision before writing to the project (docs/spec/story.md#story-013).
    pub(super) fn open_promote_field_fact_picker(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        enum MatrixFactPick {
            Existing(Slug),
            Field(Box<FieldFactCandidate>),
        }
        let mut choices = Vec::new();
        for cand in self.project.all_canonical_field_facts() {
            if cand.fact_id.is_some() {
                continue;
            }
            let item = PickerItem::new(format!("Create fact…  {}", cand.statement))
                .detail(format!("{} · {}", cand.entity_name, cand.label));
            choices.push((MatrixFactPick::Field(Box::new(cand)), item));
        }
        for fact in self.project.records::<Fact>().values() {
            let detail = format!("{} · in matrix", self.fact_picker_detail(fact));
            choices.push((MatrixFactPick::Existing(fact.id.clone()), PickerItem::new(fact.statement.clone()).detail(detail)));
        }
        if choices.is_empty() {
            self.report_info(
                "Add Codex entries, fields or events first to track them in the Knowledge Matrix.".into(),
                None,
                cx,
            );
            return;
        }
        choices.sort_by_cached_key(|(pick, item)| (matches!(pick, MatrixFactPick::Field(_)), item.label.to_lowercase()));
        let (choices, items): (Vec<_>, Vec<_>) = choices.into_iter().unzip();
        let this = cx.entity().downgrade();
        Picker::open(
            "Find a fact, Codex field or event…",
            items,
            move |ix, window, cx| {
                let Some(pick) = choices.into_iter().nth(ix) else { return };
                this.update(cx, |ws, cx| {
                    match pick {
                        MatrixFactPick::Existing(id) => ws.reveal_matrix_fact(&id, true, cx),
                        MatrixFactPick::Field(field) => Self::confirm_matrix_fact(*field, window, cx),
                    }
                })
                .ok(); // gone with its window
            },
            window,
            cx,
        );
    }

    fn confirm_matrix_fact(field: FieldFactCandidate, window: &mut Window, cx: &mut Context<Self>) {
        let this = cx.entity().downgrade();
        window.open_alert_dialog(cx, move |alert, _, _| {
            let this = this.clone();
            let field = field.clone();
            alert.confirm()
                .title("Create a fact in the Knowledge Matrix?")
                .description(field.statement.clone())
                .ok_text("Create fact")
                .on_ok(move |_, _, cx| {
                    this.update(cx, |ws, cx| ws.create_matrix_fact(&field, cx)).ok(); // gone with its window
                    true
                })
        });
    }

    fn create_matrix_fact(&mut self, field: &FieldFactCandidate, cx: &mut Context<Self>) {
        let from = field.change_from.as_ref();
        if let Some(existing) = self.project.field_fact_for(&field.entity, &field.key, from) {
            return self.reveal_matrix_fact(&existing.id, true, cx);
        }
        if !self.project.canonical_field_facts(&field.entity).contains(field) {
            return self.report("This Codex entry changed. Select the field or event again.".into(), cx);
        }
        match self.project.find_or_create_field_fact(&field.entity, &field.key, field.change_from.clone()) {
            Ok(id) => {
                self.story_changed(cx);
                self.schedule_commit(cx);
                self.reveal_matrix_fact(&id, false, cx);
            }
            Err(e) => self.report_error(e, cx),
        }
    }

    fn reveal_matrix_fact(&self, id: &Slug, explicit: bool, cx: &mut Context<Self>) {
        if let Some(Doc::Knowledge(view)) = self.pane.open.as_ref().map(|open| &open.doc) {
            view.update(cx, |v, cx| v.reveal(id, explicit, cx));
        }
    }

    /// Pick a character (or the Reader) from the Codex and open the knowledge
    /// dialog to set what they know about `fact_id`.
    pub(super) fn open_add_knowledge_character_picker(
        &mut self,
        fact_id: Slug,
        default_anchor: Option<Anchor>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(fact) = self.project.record::<Fact>(&fact_id).cloned() else { return };
        let char_slug = Slug::new("character").expect("character slug");
        let mut choices: Vec<(String, String, String)> = self
            .project
            .entities()
            .filter(|(_, e)| self.project.entity_type_is_or_subtype_of(&e.meta().kind, &char_slug))
            .map(|(id, e)| {
                let tracked = fact.states.iter().any(|s| s.who == id.as_str());
                let kind_name = self
                    .project
                    .entity_type(&e.meta().kind)
                    .map_or_else(|| "Character".to_owned(), |t| t.name.clone());
                let detail = if tracked { format!("{kind_name} · already tracked") } else { kind_name };
                (id.to_string(), e.meta().name.clone(), detail)
            })
            .collect();
        choices.sort_by_key(|(_, name, _)| name.to_lowercase());
        let reader_tracked = fact.states.iter().any(|s| s.who == READER);
        choices.push((
            READER.to_owned(),
            "Reader".to_owned(),
            if reader_tracked { "What the reader knows · already tracked".into() } else { "What the reader knows".into() },
        ));
        let items: Vec<PickerItem> = choices
            .iter()
            .map(|(_, name, detail)| PickerItem::new(name.clone()).detail(detail.clone()))
            .collect();
        let this = cx.entity().downgrade();
        Picker::open(
            format!("Add character for “{}”…", fact.statement),
            items,
            move |ix, window, cx| {
                let Some((who, _, _)) = choices.get(ix) else { return };
                let who = who.clone();
                let fact_id = fact_id.clone();
                let default_anchor = default_anchor.clone();
                let this = this.clone();
                window.defer(cx, move |window, cx| {
                    this.update(cx, |ws, cx| {
                        ws.open_knowledge_change_dialog(who, fact_id, default_anchor, window, cx);
                    })
                    .ok();
                });
            },
            window,
            cx,
        );
    }

    /// Create a freeform fact directly in an entry's "Other facts" area for
    /// details that don't fit the structured fields.
    #[cfg(test)]
    pub(super) fn quick_add_other_fact(&mut self, entity: Slug, statement: String, cx: &mut Context<Self>) {
        let statement = statement.trim();
        if statement.is_empty() {
            return;
        }
        match self.project.create_record::<Fact>(statement) {
            Ok(fact_id) => {
                if let Some(mut fact) = self.project.record::<Fact>(&fact_id).cloned() {
                    if !fact.subjects.contains(&entity) {
                        fact.subjects.push(entity);
                    }
                    if let Err(e) = self.project.save_record(fact) {
                        self.report_error(e, cx);
                        return;
                    }
                }
                self.story_changed(cx);
                self.schedule_commit(cx);
            }
            Err(e) => self.report_error(e, cx),
        }
    }

    /// Create a structured fact inline from a categorized Codex section.
    #[cfg(test)]
    pub(super) fn quick_add_structured_fact(
        &mut self,
        subject: Slug,
        predicate: Slug,
        object: FactObject,
        qualifier: Option<String>,
        cx: &mut Context<Self>,
    ) {
        let structure = FactStructure { predicate, subject, object, qualifier, quantity: None, custom_statement: false };
        match self.project.create_structured_fact(structure, None, None, true, &[]) {
            Ok(_) => {
                self.story_changed(cx);
                self.schedule_commit(cx);
            }
            Err(e) => self.report_error(e, cx),
        }
    }

    /// Delete a fact from a Codex structured section after confirming.
    pub(super) fn delete_structured_fact(&mut self, fact_id: Slug, window: &mut Window, cx: &mut Context<Self>) {
        let Some(fact) = self.project.record::<Fact>(&fact_id) else { return };
        let heading = format!("Delete the fact “{}”?", fact.statement);
        Self::confirm_delete(heading, "Knowledge states on this fact will also be removed.", window, cx, move |ws, _, cx| {
            if let Err(e) = ws.project.delete_record::<Fact>(&fact_id) {
                ws.report_error(e, cx);
            } else {
                ws.story_changed(cx);
                ws.schedule_commit(cx);
            }
        });
    }

    /// Remove an entry's "Other fact": delete it when it belongs solely to
    /// this entry, or unlink `entity` from `Fact.subjects` when shared.
    pub(super) fn remove_subject_fact(
        &mut self,
        entity: &Slug,
        fact_id: &Slug,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(mut fact) = self.project.record::<Fact>(fact_id).cloned() else { return };
        let solely_here = fact.structure.is_none()
            && fact.field.is_none()
            && fact.subjects.iter().all(|s| s == entity);
        if solely_here {
            if fact.states.is_empty() {
                if let Err(e) = self.project.delete_record::<Fact>(fact_id) {
                    self.report_error(e, cx);
                } else {
                    self.story_changed(cx);
                    self.schedule_commit(cx);
                }
            } else {
                self.delete_structured_fact(fact_id.clone(), window, cx);
            }
            return;
        }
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
            self.open_knowledge_change_dialog(entity.to_string(), fact_id, None, window, cx);
            return;
        }
        enum KnowledgePick {
            Existing(Slug),
            Field { entity: Slug, key: String, change_from: Option<SpanAnchor> },
        }
        let catalog = self.project.predicates();
        let mut choices: Vec<(KnowledgePick, String, String)> = self
            .project
            .records::<Fact>()
            .values()
            .filter(|f| !is_self_known_for(f, &entity, catalog))
            .map(|f| (KnowledgePick::Existing(f.id.clone()), f.statement.clone(), self.fact_picker_detail(f)))
            .collect();
        for cand in self.project.all_canonical_field_facts() {
            if cand.fact_id.is_some() {
                continue;
            }
            choices.push((
                KnowledgePick::Field { entity: cand.entity, key: cand.key, change_from: cand.change_from },
                cand.statement,
                format!("{} · {}", cand.entity_name, cand.label),
            ));
        }
        choices.sort_by_key(|(_, s, _)| s.to_lowercase());
        let items: Vec<PickerItem> = choices
            .iter()
            .map(|(_, statement, detail)| PickerItem::new(statement.clone()).detail(detail.clone()))
            .collect();
        let this = cx.entity().downgrade();
        let this_builder = cx.entity().downgrade();
        let entity_for_builder = entity.clone();
        let picker = Picker::open_or_create(
            "Choose a fact or Codex field…",
            items,
            "New fact",
            move |picked, window, cx| {
                this.update(cx, |ws, cx| match picked {
                    Picked::Item(ix) => {
                        let Some((pick, _, _)) = choices.get(ix) else { return };
                        let fact_id = match pick {
                            KnowledgePick::Existing(id) => id.clone(),
                            KnowledgePick::Field { entity: src, key, change_from } => {
                                let already = ws.project.field_fact_for(src, key, change_from.as_ref()).is_some();
                                match ws.project.find_or_create_field_fact(src, key, change_from.clone()) {
                                    Ok(id) => {
                                        if !already {
                                            ws.story_changed(cx);
                                            ws.schedule_commit(cx);
                                        }
                                        id
                                    }
                                    Err(e) => {
                                        ws.report_error(e, cx);
                                        return;
                                    }
                                }
                            }
                        };
                        ws.open_knowledge_change_dialog(entity.to_string(), fact_id, None, window, cx);
                    }
                    Picked::New(statement) => match ws.project.create_record::<Fact>(&statement) {
                        Ok(fact_id) => {
                            ws.story_changed(cx);
                            ws.open_knowledge_change_dialog(entity.to_string(), fact_id, None, window, cx);
                        }
                        Err(e) => ws.report_error(e, cx),
                    },
                })
                .ok(); // gone with its window
            },
            window,
            cx,
        );
        picker.update(cx, |picker, _| {
            picker.set_create_hint("Not listed? Type a statement, or choose New fact…");
            picker.set_create_prompt(move |query, window, cx| {
                window.close_dialog(cx);
                let ws_defer = this_builder.clone();
                let init = FactBuilderInit {
                    for_knowledge_of: Some(entity_for_builder.clone()),
                    initial_text: query,
                    ..FactBuilderInit::default()
                };
                window.defer(cx, move |window, cx| {
                    ws_defer.update(cx, |ws, cx| ws.open_fact_builder(init, window, cx)).ok();
                });
            });
        });
    }

    pub(super) fn apply_knowledge_change(
        &mut self,
        who: &str,
        fact_id: &Slug,
        change: Change,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        let Some(mut fact) = self.project.record::<Fact>(fact_id).cloned() else {
            return Err(format!("There's no fact {fact_id}."));
        };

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
                .position(|s| s.who == READER && who != READER)
                .unwrap_or(fact.states.len());
            fact.states.insert(at, CharacterStates { who: who.to_owned(), changes: vec![change], extra: toml::Table::new() });
        }

        self.project.save_record(fact).map_err(|e| e.to_string())?;
        self.story_changed(cx);
        self.schedule_commit(cx);
        Ok(())
    }
}
