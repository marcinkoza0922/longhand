//! Fill the inspector from the same two orders used in the knowledge matrix.

use std::collections::HashSet;

use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::scene::DocumentMeta;
use longhand_core::story::continuity::{Answer, Continuity, Position};
use longhand_core::story::knowledge::Order;
use longhand_core::story::records::{Anchor, Event, Fact, KnowledgeState, READER, RecordRef};
use longhand_core::story::timeline::Timeline;

use super::Workspace;
use crate::binder::BinderRef;
use crate::inspector::Link;
use crate::inspector::continuity::{AnachronismRow, FactRow, DocumentContinuity, StateRow};

impl Workspace {
    pub(super) fn document_continuity(
        &self,
        meta: &DocumentMeta,
        timeline: &Timeline,
        reading: &[Slug],
        cached_orders: Option<&Continuity>,
    ) -> DocumentContinuity {
        let anachronisms: Vec<AnachronismRow> =
            longhand_core::entity::document_anachronisms(&self.project, timeline, reading, &meta.id)
                .into_iter()
                .map(|a| AnachronismRow { entity: a.entity, matched: a.matched, reason: a.reason })
                .collect();
        let facts = self.project.records::<Fact>();
        if facts.is_empty() {
            return DocumentContinuity { anachronisms, ..DocumentContinuity::default() };
        }
        let owned_orders;
        let orders = match cached_orders {
            Some(orders) => orders,
            None => {
                owned_orders = Continuity::new(&self.project, timeline);
                &owned_orders
            }
        };
        let pov = meta.pov.as_ref().map(Slug::as_str);
        let character = pov.and_then(|who| Some((who, orders.position(&meta.id, who)?)));
        let reader = orders.position(&meta.id, READER);
        // Only show an explanatory caveat when ordering falls back or is incomplete;
        // the normal rule ("POV follows story time, reader follows manuscript order")
        // lives in the section header tooltip.
        let summary = match (character.map(|(_, position)| position.order()), reader.is_some()) {
            (Some(Order::Story), true) => "",
            (Some(Order::Reading), true) => "Undated. Both follow manuscript order.",
            (None, true) => "Choose a POV to compare with the reader.",
            (Some(_), false) => "Unplaced. Only the POV has a position in story time.",
            (None, false) => "Place this scene in the manuscript to see what the reader knows.",
        };
        let mentioned: HashSet<Slug> = self.project.mentions().entities_in(&meta.id).into_iter().map(|(id, _)| id).collect();

        let mut rows = Vec::new();
        for fact in facts.values() {
            let mut states = Vec::new();
            if let Some((who, position)) = character {
                states.push(self.state_row(position, fact, who));
            }
            if let Some(position) = reader {
                states.push(self.state_row(position, fact, READER));
            }
            let stale: Vec<String> = self
                .stale_documents(&RecordRef::Fact(fact.id.clone()))
                .into_iter()
                .map(|s| {
                    let action = if s.missing { "deleted" } else { "changed" };
                    format!("“{}” {action}", self.document_label(&s.id))
                })
                .collect();
            let statement = Self::fact_statement(fact);
            // Each state links its evidence. List any other sources once.
            let sources = fact
                .source_hashes
                .keys()
                .map(|id| self.evidence_document(id))
                .filter(|link| !states.iter().any(|state| state.anchors.contains(link)))
                .collect();
            let tracked = fact.source_hashes.contains_key(&meta.id);
            let changes = states.iter().any(|s| s.here || s.answer == Answer::Conflict);
            let has_active_state = states.iter().any(|s| is_active_answer(s.answer) || s.unplaced > 0);
            let involves_scene = fact.subjects.is_empty()
                || meta.pov.as_ref().is_some_and(|p| fact.subjects.contains(p))
                || fact.subjects.iter().any(|s| mentioned.contains(s))
                || pov.is_some_and(|p| fact.states.iter().any(|st| st.who == p));
            let relevant = changes || !stale.is_empty() || tracked || (involves_scene && has_active_state);

            rows.push(FactRow {
                id: fact.id.clone(),
                statement,
                states,
                stale,
                sources,
                tracked,
                relevant,
            });
        }
        // Surface relevant facts (reveals, conflicts, stale, tracked, active)
        // before background facts. Keep ID order within each group so the list
        // doesn't jump while typing.
        rows.sort_by_key(|row| {
            let changes = row.states.iter().any(|s| s.here || s.answer == Answer::Conflict);
            let unknown = row.states.iter().all(|s| s.answer == Answer::Unknown);
            (!row.relevant, !changes, row.stale.is_empty(), !row.tracked, unknown)
        });
        DocumentContinuity { summary: summary.into(), facts: rows, anachronisms }
    }

    pub(super) fn fact_statement(fact: &Fact) -> String {
        if fact.truth { fact.statement.clone() } else { format!("False · {}", fact.statement) }
    }

    pub(super) fn continuity_name(&self, who: &str) -> String {
        if who == READER {
            return "Reader".into();
        }
        Slug::new(who)
            .ok()
            .and_then(|id| self.project.entity(&id))
            .map_or_else(|| format!("{who} (missing)"), |e| e.meta().name.clone())
    }

    fn evidence_document(&self, id: &Slug) -> Link {
        if self.project.document(id).is_some() {
            Link::to(BinderRef::Document(id.clone()), self.document_label(id))
        } else {
            Link::text(format!("{id} (missing)"))
        }
    }

    fn state_row(&self, position: Position<'_>, fact: &Fact, who: &str) -> StateRow {
        let e = position.evidence(fact, who);
        let mut detail = Vec::new();
        let mut anchors = Vec::new();
        if let Some(change) = e.change {
            if e.here {
                detail.push("Changes here".into());
            }
            if let Some(belief) = &change.belief {
                detail.push(belief.clone());
            }
            if let Some(source) = &change.source {
                let name = Slug::new(source)
                    .ok()
                    .and_then(|id| self.project.entity(&id))
                    .map_or(source, |entry| &entry.meta().name);
                detail.push(format!("From {name}"));
            }
            match change.anchor() {
                Some(Anchor::Start) => detail.push("From the start".into()),
                Some(Anchor::Scene(id)) => anchors.push(self.evidence_document(&id)),
                Some(Anchor::Event(id)) => {
                    if let Some(event) = self.project.record::<Event>(&id) {
                        anchors.push(Link::to(BinderRef::Event(id), event.title.clone()));
                        if let Some(scene) = e.scene {
                            anchors.push(self.evidence_document(scene));
                        } else {
                            anchors.extend(event.depicted_in.iter().map(|s| self.evidence_document(s)));
                        }
                    }
                }
                Some(Anchor::Date { at, calendar }) => {
                    let label = match self.project.calendars().span(&at, calendar.as_ref()) {
                        Ok(span) => self.project.calendars().format(&span, calendar.as_ref()),
                        Err(_) => at,
                    };
                    detail.push(format!("From {label}"));
                }
                None => {}
            }
        }
        StateRow {
            who: self.continuity_name(who),
            answer: e.answer,
            here: e.here,
            detail: detail.join(" · "),
            anchors,
            unplaced: e.unplaced,
        }
    }

    /// Only outstanding document or story edits affect the comparison. An
    /// unfinished note or type in another pane needn't stop a move.
    pub(super) fn save_for_continuity(&mut self, cx: &mut Context<Self>) -> bool {
        let save = |ws: &mut Self, cx: &mut Context<Self>| {
            let affects_story = matches!(
                ws.pane.target(),
                Some(
                    BinderRef::Document(_)
                        | BinderRef::Fact(_)
                        | BinderRef::Event(_)
                        | BinderRef::Calendar(_)
                        | BinderRef::Thread(_)
                        | BinderRef::Entity(_)
                )
            );
            if ws.pane.pending_meta.is_empty() && (!affects_story || matches!(ws.pane.save_state, super::SaveState::Saved)) {
                return true;
            }
            ws.save_to_leave(cx)
        };
        if !save(self, cx) || (self.beside_unsaved() && self.in_other_pane(cx, save) != Some(true)) {
            self.report("Resolve the unsaved edits before checking continuity.".into(), cx);
            return false;
        }
        true
    }

    pub(super) fn track_fact(&mut self, fact: &Slug, scene: &Slug, track: bool, cx: &mut Context<Self>) {
        if self.inspected_document().as_ref() != Some(scene) || !self.save_for_continuity(cx) {
            return;
        }
        match self.project.track_fact_source(fact, scene, track) {
            Ok(()) => {
                self.story_changed(cx);
                if track {
                    // Keep this version available for Review even if the
                    // next keystroke comes before the normal idle commit.
                    self.commit(None, cx);
                } else {
                    self.schedule_commit(cx);
                }
            }
            Err(e) => self.report_error(e, cx),
        }
    }
}

fn is_active_answer(answer: Answer) -> bool {
    matches!(
        answer,
        Answer::Conflict
            | Answer::State(
                KnowledgeState::Knows
                    | KnowledgeState::Suspects
                    | KnowledgeState::BelievesFalse
                    | KnowledgeState::Forgot
            )
    )
}
