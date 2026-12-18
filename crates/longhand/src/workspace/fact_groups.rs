//! Workspace handlers for Codex `Facts` & `Knowledge` sheet controls,
//! lazy Codex field-to-fact promotion, and structured fact creation.

use gpui_kit::component::WindowExt as _;
use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::story::records::{Change, CharacterStates};
use longhand_core::story::{Fact, FactObject, FactStructure, RecordKind, SpanAnchor, is_self_known_for};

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

    /// Open a picker of untracked canonical Codex field values so the writer can
    /// lazily promote one into a tracked fact from the Knowledge Matrix.
    pub(super) fn open_promote_field_fact_picker(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mut candidates: Vec<_> = self
            .project
            .all_canonical_field_facts()
            .into_iter()
            .filter(|c| c.fact_id.is_none())
            .collect();
        candidates.sort_by_key(|c| c.statement.to_lowercase());
        let items: Vec<PickerItem> = candidates
            .iter()
            .map(|c| PickerItem::new(c.statement.clone()).detail(format!("{} · {}", c.entity_name, c.label)))
            .collect();
        let this = cx.entity().downgrade();
        let this_builder = cx.entity().downgrade();
        let picker = Picker::open_or_create(
            "Track a Codex field in the Knowledge Matrix…",
            items,
            "New fact",
            move |picked, window, cx| {
                this.update(cx, |ws, cx| match picked {
                    Picked::Item(ix) => {
                        let Some(cand) = candidates.get(ix) else { return };
                        let already = ws.project.field_fact_for(&cand.entity, &cand.key, cand.change_from.as_ref()).is_some();
                        match ws.project.find_or_create_field_fact(&cand.entity, &cand.key, cand.change_from.clone()) {
                            Ok(_) => {
                                if !already {
                                    ws.story_changed(cx);
                                    ws.schedule_commit(cx);
                                }
                            }
                            Err(e) => ws.report_error(e, cx),
                        }
                    }
                    Picked::New(statement) => match ws.project.create_record::<Fact>(&statement) {
                        Ok(fact_id) => {
                            ws.story_changed(cx);
                            ws.schedule_commit(cx);
                            ws.open_record(RecordKind::Fact, fact_id, true, window, cx);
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
            picker.set_create_hint("All canonical Codex fields appear above. Type a statement to create a custom fact.");
            picker.set_create_prompt(move |query, window, cx| {
                window.close_dialog(cx);
                let ws_defer = this_builder.clone();
                let init = FactBuilderInit { initial_text: query, open_after_create: true, ..FactBuilderInit::default() };
                window.defer(cx, move |window, cx| {
                    ws_defer.update(cx, |ws, cx| ws.open_fact_builder(init, window, cx)).ok();
                });
            });
        });
    }

    /// Link an existing or newly created fact to `entity` via `Fact.subjects`.
    pub(super) fn add_subject_fact(&mut self, entity: Slug, window: &mut Window, cx: &mut Context<Self>) {
        let mut facts: Vec<(Slug, String, String)> = self
            .project
            .records::<Fact>()
            .values()
            .filter(|f| !f.subjects.contains(&entity))
            .map(|f| (f.id.clone(), f.statement.clone(), self.fact_picker_detail(f)))
            .collect();
        facts.sort_by_key(|(_, s, _)| s.to_lowercase());
        let items: Vec<PickerItem> = facts
            .iter()
            .map(|(_, statement, detail)| PickerItem::new(statement.clone()).detail(detail.clone()))
            .collect();
        let this = cx.entity().downgrade();
        let this_builder = cx.entity().downgrade();
        let entity_for_builder = entity.clone();
        let picker = Picker::open_or_create(
            "Link or create a fact…",
            items,
            "New fact",
            move |picked, _window, cx| {
                this.update(cx, |ws, cx| match picked {
                    Picked::Item(ix) => {
                        let Some((fact_id, _, _)) = facts.get(ix) else { return };
                        ws.link_subject_fact(&entity, fact_id, cx);
                    }
                    Picked::New(statement) => match ws.project.create_record::<Fact>(&statement) {
                        Ok(fact_id) => ws.link_subject_fact(&entity, &fact_id, cx),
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
                    subject: Some(entity_for_builder.clone()),
                    initial_text: query,
                    ..FactBuilderInit::default()
                };
                window.defer(cx, move |window, cx| {
                    ws_defer.update(cx, |ws, cx| ws.open_fact_builder(init, window, cx)).ok();
                });
            });
        });
    }

    /// Create a structured fact inline from a categorized Codex section.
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
                        ws.open_knowledge_change_dialog(entity.clone(), fact_id, window, cx);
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
