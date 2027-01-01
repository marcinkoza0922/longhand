//! Staleness tracking for story records and Codex entries: computing stale
//! counts for the binder, Review, entity sheets, and marking records up to
//! date.

use std::collections::HashMap;
use std::rc::Rc;

use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::story::RecordKind;
use longhand_core::story::records::RecordRef;
use longhand_core::story::stale::StaleReason;

use super::{Doc, Workspace, binder_ref, record_ref};
use crate::binder::BinderRef;
use crate::story::issues_view::StaleItem;
use crate::inspector::StaleDocument;

impl Workspace {
    /// Recompute the stale records; if the set changed, the binder's marks,
    /// the inspector, Review and the open entity sheet follow. Cheap enough
    /// to call after every save (a hash per source document).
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
                RecordRef::Event(id) => self
                    .project
                    .entity(id)
                    .map(|e| BinderRef::EntityType(e.meta().kind.clone()))
                    .or(Some(BinderRef::View(crate::binder::StoryView::Timeline))),
                RecordRef::Fact(_) => Some(BinderRef::View(crate::binder::StoryView::Knowledge)),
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
        let stale = self.stale_documents(&RecordRef::Entity(sheet.read(cx).id().clone()));
        sheet.update(cx, |sheet, cx| sheet.set_stale(stale, cx));
    }

    /// The documents that make a record stale, by title.
    pub(in crate::workspace) fn stale_documents(&self, record: &RecordRef) -> Vec<StaleDocument> {
        let Some(stale) = self.stale.iter().find(|s| &s.record == record) else { return Vec::new() };
        (stale.scenes.iter())
            .map(|(id, reason)| StaleDocument {
                id: id.clone(),
                title: self.document_title(id),
                missing: *reason == StaleReason::Missing,
            })
            .collect()
    }

    pub(in crate::workspace) fn review_hashes(&self,record:&RecordRef)->Vec<(Slug, Option<String>, String)> {
        self.project.source_hashes_of(record).into_iter().flatten()
            .map(|(id,old)|(id.clone(),self.project.document_hash(id),old.clone())).collect()
    }

    /// Review's Stale section: each stale record, entities first, then
    /// events, facts and threads, each by id.
    pub(in crate::workspace) fn stale_items(&self) -> Vec<StaleItem> {
        (self.stale.iter())
            .map(|stale| {
                let (name, kind, target) = self.describe_record(&stale.record);
                StaleItem {
                    record: stale.record.clone(),
                    name,
                    kind,
                    target,
                    scenes: self.stale_documents(&stale.record),
                    hashes: self.review_hashes(&stale.record),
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
