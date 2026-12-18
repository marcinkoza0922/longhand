//! Staleness tracking for story records and Codex entries: computing stale
//! counts for the binder, Review, entity sheets, and marking records up to
//! date.

use std::collections::HashMap;
use std::rc::Rc;

use gpui_kit::*;
use longhand_core::story::records::RecordRef;
use longhand_core::story::stale::StaleReason;
use longhand_core::story::{Fact, RecordKind};

use super::{Doc, Workspace, binder_ref, record_ref};
use crate::binder::BinderRef;
use crate::bottom_panel::StaleItem;
use crate::inspector::StaleScene;

impl Workspace {
    /// Recompute the stale records; if the set changed, the binder's marks,
    /// the inspector, Review and the open entity sheet follow. Cheap enough
    /// to call after every save (a hash per source scene).
    pub(in crate::workspace) fn update_stale(&mut self, cx: &mut Context<Self>) {
        let stale = self.project.stale_records();
        if stale == self.stale {
            return;
        }
        let mut ids: HashMap<SharedString, usize> = HashMap::new();
        for record in stale.iter().map(|s| &s.record) {
            ids.insert(binder_ref(record).id(), 1);
            // Its group in the binder counts it, to show when collapsed.
            let group = match record {
                RecordRef::Entity(id) => match self.project.entity(id) {
                    Some(e) => Some(BinderRef::EntityType(e.meta().kind.clone())),
                    None => continue,
                },
                RecordRef::Event(_) => Some(crate::binder::EVENTS),
                RecordRef::Fact(id) => {
                    if let Some(fact) = self.project.record::<Fact>(id) {
                        let entity = if let Some(gid) = &fact.group {
                            *ids.entry(BinderRef::FactGroup(gid.clone()).id()).or_default() += 1;
                            self.project.fact_group_primary_entity(gid)
                        } else {
                            self.project.fact_primary_entity(fact).cloned()
                        };
                        if let Some(eid) = entity {
                            *ids.entry(BinderRef::FactEntity(eid.clone()).id()).or_default() += 1;
                            if let Some(e) = self.project.entity(&eid) {
                                let kind = e.meta().kind.clone();
                                *ids.entry(BinderRef::FactType(kind.clone()).id()).or_default() += 1;
                                for ancestor in self.project.entity_type_ancestors(&kind) {
                                    *ids.entry(BinderRef::FactType(ancestor).id()).or_default() += 1;
                                }
                            }
                        }
                    }
                    Some(crate::binder::FACTS)
                }
                RecordRef::Thread(_) => None,
            };
            if let Some(group) = group {
                *ids.entry(group.id()).or_default() += 1;
                *ids.entry(crate::binder::CODEX.id()).or_default() += 1;
            }
        }
        self.stale_ids = Rc::new(ids);
        self.stale = stale;
        self.beside_dirty = true;
        self.inspector_dirty = true;
        self.review_dirty = true;
        self.push_sheet_staleness(cx);
        cx.notify();
    }

    /// Tell the open entity sheet whether it's stale.
    pub(in crate::workspace) fn push_sheet_staleness(&mut self, cx: &mut Context<Self>) {
        let Some(Doc::Entity(sheet)) = self.pane.open.as_ref().map(|open| &open.doc) else { return };
        let sheet = sheet.clone();
        let stale = self.stale_scenes(&RecordRef::Entity(sheet.read(cx).id().clone()));
        sheet.update(cx, |sheet, cx| sheet.set_stale(stale, cx));
    }

    /// The scenes that make a record stale, by title.
    pub(in crate::workspace) fn stale_scenes(&self, record: &RecordRef) -> Vec<StaleScene> {
        let Some(stale) = self.stale.iter().find(|s| &s.record == record) else { return Vec::new() };
        (stale.scenes.iter())
            .map(|(id, reason)| StaleScene {
                id: id.clone(),
                title: self.scene_title(id),
                missing: *reason == StaleReason::Missing,
            })
            .collect()
    }

    /// Review's Stale section: each stale record, entities first, then
    /// events, facts and threads, each by id.
    pub(in crate::workspace) fn stale_items(&self) -> Vec<StaleItem> {
        (self.stale.iter())
            .map(|stale| {
                let (name, kind, target) = self.describe_record(&stale.record);
                StaleItem {
                    key: binder_ref(&stale.record).id().to_string(),
                    name,
                    kind,
                    target,
                    scenes: self.stale_scenes(&stale.record),
                }
            })
            .collect()
    }

    /// A record's name, kind ("Event", or the entity's type) and binder
    /// item, if it exists.
    pub(super) fn describe_record(&self, record: &RecordRef) -> (String, String, Option<BinderRef>) {
        let target = binder_ref(record);
        let name = self.title_of(&target).unwrap_or_else(|| record.id().to_string());
        let kind = match record {
            RecordRef::Entity(id) => (self.project.entity(id))
                .and_then(|e| self.project.entity_type(&e.meta().kind))
                .map_or_else(|| "Entry".to_owned(), |t| t.name.clone()),
            RecordRef::Event(_) => RecordKind::Event.label().to_owned(),
            RecordRef::Fact(_) => RecordKind::Fact.label().to_owned(),
            RecordRef::Thread(_) => RecordKind::Thread.label().to_owned(),
        };
        (name, kind, self.exists(&target).then_some(target))
    }

    /// The record Mark up to date applies to: the binder's selection if it's
    /// a record, else what the inspector shows.
    pub(in crate::workspace) fn up_to_date_target(&self, cx: &App) -> Option<RecordRef> {
        let selected = self.target(cx);
        if self.context_row.is_some() || self.binder_active {
            return selected.as_ref().and_then(record_ref);
        }
        [selected, self.inspected()].into_iter().flatten().find_map(|item| record_ref(&item))
    }

    /// Restamp a stale record's sources
    /// (`docs/design/file-formats/story-records.md`, "Staleness"), saving
    /// the open document first.
    pub(in crate::workspace) fn mark_up_to_date(&mut self, record: RecordRef, cx: &mut Context<Self>) {
        let (name, ..) = self.describe_record(&record);
        if self.project.staleness(&record).is_none() {
            return self.report(format!("“{name}” is up to date.").into(), cx);
        }
        if !self.save_for_continuity(cx) {
            return;
        }
        match self.project.mark_up_to_date(&record) {
            Ok(()) => {
                self.notice = None;
                self.update_stale(cx);
                if matches!(record, RecordRef::Entity(_)) {
                    self.inspector_dirty = true;
                    cx.notify();
                } else {
                    self.story_changed(cx);
                }
                if matches!(record, RecordRef::Fact(_)) {
                    self.commit(None, cx);
                } else {
                    self.schedule_commit(cx);
                }
            }
            Err(e) => self.report_error(e, cx),
        }
    }
}
