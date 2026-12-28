//! Local Review groups. The workspace supplies the project snapshot and live
//! scene ranges. The inspector only orders the items visible in its document.

use super::{AnnotationList, AnnotationRow, PassagePlace, ScenePassageRow};
use crate::story::issues_view::Row;
use longhand_core::{
    annotation::Kind as Mark,
    language::DiagnosticKind,
    review::{Availability, Document, Kind, Outcome, ReviewKey},
};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(super) enum Fold {
    Comments,
    Suggestions,
    Issues,
    Draft,
    Spelling,
    Grammar,
    Unplaced,
    Stale,
    Previous,
    Cuts,
    Resolved,
}

#[derive(Clone)]
pub(super) struct Item {
    pub key: ReviewKey,
    pub saved: Option<Rc<Row>>,
    pub mark: Option<AnnotationRow>,
    pub passages: Vec<ScenePassageRow>,
    pub location: Option<usize>,
    order: (usize, usize),
}

pub(super) type Groups = BTreeMap<Fold, Vec<Item>>;

fn classify(row: &Row, lost: bool) -> Fold {
    if row.summary.outcome != Outcome::Open {
        return Fold::Resolved;
    }
    if lost {
        return Fold::Unplaced;
    }
    if row.stale.is_some() {
        return Fold::Stale;
    }
    if let Some(check) = &row.diagnostic {
        return match check.kind {
            DiagnosticKind::Spelling => Fold::Spelling,
            DiagnosticKind::Grammar | DiagnosticKind::Punctuation | DiagnosticKind::Style | DiagnosticKind::Other => {
                Fold::Grammar
            }
        };
    }
    match row.summary.kind {
        Kind::Comment => Fold::Comments,
        Kind::Suggestion => Fold::Suggestions,
        Kind::Issue => Fold::Issues,
        Kind::PreviousEdit => Fold::Previous,
    }
}

pub(super) fn group(
    doc: &Document,
    field: Option<&str>,
    fields: &[String],
    rows: &[Rc<Row>],
    notes: Option<&AnnotationList>,
    passages: &[ScenePassageRow],
) -> Groups {
    let mut groups = Groups::new();
    let mut seen = HashSet::new();
    let mut live = HashMap::new();
    if let (Document::Scene(scene), Some(list)) = (doc, notes) {
        for mark in list
            .open
            .iter()
            .chain(&list.orphaned)
            .chain(&list.closed)
            .chain(&list.revisions)
            .chain(&list.cuts)
        {
            live.insert(ReviewKey::Scene(scene.clone(), mark.id.clone()), mark);
        }
    }
    let mut findings: HashMap<_, Vec<_>> = HashMap::new();
    for p in passages {
        findings
            .entry(ReviewKey::Issue(p.finding.clone()))
            .or_default()
            .push(p.clone());
    }
    for row in rows {
        let key = &row.summary.key;
        if row.linked.is_some() || !seen.insert(key) {
            continue;
        }
        let mut local = row
            .summary
            .locations
            .iter()
            .enumerate()
            .filter(|(_, loc)| &loc.document == doc && field.is_none_or(|f| loc.field.as_deref() == Some(f)))
            .peekable();
        let passages = findings.remove(key).unwrap_or_default();
        if local.peek().is_none() && passages.is_empty() {
            continue;
        }
        let mut lost = false;
        let mut order = (usize::MAX, usize::MAX);
        let mut location = None;
        for (ix, loc) in local {
            lost |= loc.availability == Availability::Unplaced;
            let rank = loc.field.as_ref().map_or(0, |name| {
                fields.iter().position(|f| f == name).map_or(usize::MAX, |i| i + 1)
            });
            let pos = (rank, loc.range.as_ref().map_or(usize::MAX, |r| r.start));
            if location.is_none() || pos < order {
                order = pos;
                location = Some(ix);
            }
        }
        if !passages.is_empty() {
            lost = passages.iter().any(|p| p.row.place == PassagePlace::Orphaned);
            order = (0, passages.iter().filter_map(|p| p.offset).min().unwrap_or(usize::MAX));
        }
        let mark = live.remove(key);
        if let Some(mark) = mark {
            order = (0, mark.offset.unwrap_or(usize::MAX));
            lost = mark.offset.is_none();
        } else if notes.is_some() && matches!(key, ReviewKey::Scene(..)) {
            // The editor has removed this annotation since the last snapshot.
            continue;
        }
        let fold = if let Some(mark) = mark {
            mark_fold(mark)
        } else {
            classify(row, lost)
        };
        groups.entry(fold).or_default().push(Item {
            key: key.clone(),
            saved: Some(row.clone()),
            mark: mark.cloned(),
            passages,
            location,
            order,
        });
    }
    // Draft marks, link overrides and cuts have no Issues row. Keep their
    // editor order, including ties, even before a new comment is indexed.
    if let (Document::Scene(scene), Some(list)) = (doc, notes) {
        for mark in list
            .open
            .iter()
            .chain(&list.orphaned)
            .chain(&list.closed)
            .chain(&list.revisions)
            .chain(&list.cuts)
        {
            let key = ReviewKey::Scene(scene.clone(), mark.id.clone());
            if live.remove(&key).is_none() {
                continue;
            }
            groups.entry(mark_fold(mark)).or_default().push(Item {
                key,
                mark: Some(mark.clone()),
                saved: None,
                passages: Vec::new(),
                location: None,
                order: (0, mark.offset.unwrap_or(usize::MAX)),
            });
        }
    }
    for (fold, items) in &mut groups {
        if *fold != Fold::Cuts {
            items.sort_by_key(|item| item.order);
        }
    }
    groups
}

fn mark_fold(mark: &AnnotationRow) -> Fold {
    if matches!(mark.kind, Mark::Cut | Mark::SceneVersion) {
        return Fold::Cuts;
    }
    if !mark.status.is_open() {
        return Fold::Resolved;
    }
    if mark.offset.is_none() {
        return Fold::Unplaced;
    }
    match mark.kind {
        Mark::Comment => Fold::Comments,
        Mark::Suggestion => Fold::Suggestions,
        Mark::Revision => Fold::Previous,
        Mark::Todo | Mark::Provisional => Fold::Draft,
        Mark::Link
        | Mark::NoLink
        | Mark::NextTime
        | Mark::ReaderHighlight
        | Mark::Other(_)
        | Mark::Cut
        | Mark::SceneVersion => Fold::Unplaced,
    }
}

#[cfg(test)]
mod tests;
