//! One projection of saved roots for a document or the whole project.

use crate::annotation::{Annotation, Kind as NoteKind, SceneAnnotations, Status};
use crate::issue::IssueStatus;
use crate::record_suggestion::{Decision, RecordSuggestionState, Target};
use crate::review::{Availability, Document, EntryEvidence, Kind, Location, Outcome, ReviewKey, Summary};
use crate::{Problem, Project, Slug};
use std::ops::Range;

impl Project {
    pub fn review(&self, scope: Option<&Document>) -> (Vec<Summary>, Vec<Problem>) {
        let (records, problems) = self.record_suggestions();
        self.review_with_records(scope, &records, problems)
    }

    /// Project a single snapshot of the suggestions, also used for the displayed comparison.
    pub fn review_with_records(&self, scope: Option<&Document>, records: &[crate::record_suggestion::RecordSuggestion], mut problems: Vec<Problem>) -> (Vec<Summary>, Vec<Problem>) {
        let mut rows = Vec::new();
        for (id, notes) in &self.annotations {
            self.review_notes(&mut rows, &Document::Scene(id.clone()), notes, None);
        }
        for (id, file) in &self.entry_feedback {
            self.review_notes(&mut rows, &Document::Entry(id.clone()), &file.notes, None);
        }
        for placed in self.findings_by_id() {
            let issue = placed.finding();
            let mut locations: Vec<_> = placed
                .passages()
                .map(|(p, range)| Location {
                    id: Some(p.id.clone()),
                    document: Document::Scene(p.scene.clone()),
                    field: None,
                    range: range.cloned(),
                    excerpt: p.found.clone(),
                    availability: if self.scene(&p.scene).is_none() {
                        Availability::Missing
                    } else if range.is_none() {
                        Availability::Unplaced
                    } else if p.quote != p.found {
                        Availability::Changed
                    } else {
                        Availability::Current
                    },
                })
                .collect();
            for loc in &issue.entries {
                let range = loc.anchor.as_ref().and_then(|a| {
                    let source = self.slot_text(&loc.entry, &loc.evidence.slot()?).ok()?;
                    a.locate(&source)
                });
                let mut location = self.entry_location_state(&loc.entry, &loc.evidence, loc.anchor.as_ref(), range);
                location.id = Some(loc.id.clone());
                locations.push(location);
            }
            let availability = if self.problem_at(&self.finding_path(&issue.id)) {
                Availability::Unreadable
            } else {
                locations
                    .iter()
                    .map(|loc| loc.availability)
                    .find(|a| *a != Availability::Current)
                    .unwrap_or(Availability::Current)
            };
            rows.push(Summary {
                key: ReviewKey::Issue(issue.id.clone()),
                kind: Kind::Issue,
                outcome: match issue.status {
                    IssueStatus::Open => Outcome::Open,
                    IssueStatus::Resolved => Outcome::Resolved,
                    IssueStatus::Dismissed => Outcome::Dismissed,
                },
                author: issue.author.clone(),
                created: issue.created.clone(),
                decided_at: issue.status_changed.clone(),
                title: issue.summary.clone(),
                excerpt: locations.first().map_or_else(String::new, |l| l.excerpt.clone()),
                locations,
                issue: None,
                uncertain: issue.uncertain,
                replies: issue.replies.len(),
                record: None,
                availability,
            });
        }

        problems.extend(
            self.problems
                .iter()
                .filter(|p| {
                    p.path.parent().is_some_and(|dir| {
                        dir.ends_with("annotations") || dir.ends_with("entry-annotations") || dir.ends_with("issues")
                    })
                })
                .cloned(),
        );
        for record in records.iter().cloned() {
            let availability = match self.proposal_state(&record) {
                RecordSuggestionState::Current => Availability::Current,
                RecordSuggestionState::TargetChanged => Availability::Changed,
                RecordSuggestionState::TargetMissing => Availability::Missing,
            };
            let document = match &record.target {
                Target::Entity(id) | Target::Event(id) => Some(Document::Entry(id.clone())),
                Target::FieldValue { item, target, .. } if target == "scene" => Some(Document::Scene(item.clone())),
                Target::FieldValue { .. }
                | Target::Field { .. }
                | Target::DeleteTravel(_) | Target::EntityType(_)
                | Target::Fact(_)
                | Target::Thread(_)
                | Target::View(_) => None,
            };
            let mut locations: Vec<_> = document
                .into_iter()
                .map(|document| Location {
                    document,
                    id: None,
                    field: None,
                    range: None,
                    excerpt: String::new(),
                    availability,
                })
                .collect();
            if let Ok(keys) = self.entry_changes(&record)
                && let Some(entry) = record.entry_id()
            {
                locations.extend(keys.into_iter().map(|key| Location {
                    document: Document::Entry(entry.clone()),
                    id: None,
                    field: Some(key),
                    range: None,
                    excerpt: String::new(),
                    availability,
                }));
            }
            rows.push(Summary {
                key: ReviewKey::Record(record.id),
                kind: Kind::Suggestion,
                outcome: match record.status {
                    Decision::Open => Outcome::Open,
                    Decision::Accepted => Outcome::Accepted,
                    Decision::Rejected => Outcome::Rejected,
                },
                author: record.author,
                created: record.created,
                decided_at: record.decided_at,
                title: record.note,
                excerpt: String::new(),
                locations,
                issue: record.issue,
                uncertain: false,
                replies: 0,
                record: Some(record.target),
                availability,
            });
        }
        if let Some(scope) = scope {
            rows.retain(|r| r.locations.iter().any(|l| &l.document == scope));
        }
        (rows, problems)
    }

    fn problem_at(&self, path: &std::path::Path) -> bool {
        self.problems.iter().any(|p| p.path == path)
    }

    pub fn live_review(&self, scene: &Slug, notes: &SceneAnnotations, text: &str) -> Vec<Summary> {
        let mut rows = Vec::new();
        self.review_notes(&mut rows, &Document::Scene(scene.clone()), notes, Some(text));
        rows
    }

    fn review_notes(&self, rows: &mut Vec<Summary>, doc: &Document, notes: &SceneAnnotations, live: Option<&str>) {
        for (a, range) in notes.iter().filter(|(a, _)| !a.is_reply()) {
            let kind = match a.kind {
                NoteKind::Comment => Kind::Comment,
                NoteKind::Suggestion => Kind::Suggestion,
                NoteKind::Revision => Kind::PreviousEdit,
                NoteKind::Link
                | NoteKind::NoLink
                | NoteKind::NextTime
                | NoteKind::Cut
                | NoteKind::SceneVersion
                | NoteKind::ReaderHighlight
                | NoteKind::Todo
                | NoteKind::Provisional
                | NoteKind::Other(_) => continue,
            };
            let (key, mut location, path) = match doc {
                Document::Scene(id) => {
                    let source = live.or_else(|| self.scene(id).map(|s| s.prose()));
                    let availability = self.text_state(notes, a, source, range);
                    (
                        ReviewKey::Scene(id.clone(), a.id.clone()),
                        Location {
                            document: doc.clone(),
                            id: None,
                            field: None,
                            range: range.cloned(),
                            excerpt: excerpt(a),
                            availability,
                        },
                        self.annotations_path(id),
                    )
                }
                Document::Entry(id) => {
                    let Some(evidence) = &a.entry else { continue };
                    let mut loc = self.entry_location_state(id, evidence, a.anchor.as_ref(), range.cloned());
                    if let Some(slot) = evidence.slot() {
                        let text = self.slot_text(id, &slot).ok();
                        loc.availability = self.text_state(notes, a, text.as_deref(), range);
                    }
                    (ReviewKey::Entry(id.clone(), a.id.clone()), loc, self.entry_feedback_path(id))
                }
            };
            if self.problem_at(&path) && location.availability != Availability::Missing {
                location.availability = Availability::Unreadable;
            }
            rows.push(Summary {
                key,
                kind,
                outcome: match a.status {
                    Status::Open => Outcome::Open,
                    Status::Resolved => Outcome::Resolved,
                    Status::Applied => Outcome::Accepted,
                    Status::Rejected => Outcome::Rejected,
                },
                author: a.author.clone(),
                created: a.created.clone(),
                decided_at: a.decided_at.clone(),
                title: a.body.clone(),
                excerpt: location.excerpt.clone(),
                availability: location.availability,
                locations: vec![location],
                issue: a.issue.clone(),
                uncertain: false,
                replies: notes.replies(&a.id).count(),
                record: None,
            });
        }
    }

    fn text_state(
        &self,
        notes: &SceneAnnotations,
        a: &Annotation,
        source: Option<&str>,
        range: Option<&Range<usize>>,
    ) -> Availability {
        let Some(source) = source else { return Availability::Missing };
        let Some(range) = range else { return Availability::Unplaced };
        if a.kind == NoteKind::Suggestion && a.status.is_open() && notes.suggestion_edit(&a.id, source).is_err()
            || a.anchor.as_ref().is_some_and(|anchor| source.get(range.clone()) != Some(anchor.quote.as_str()))
        {
            return Availability::Changed;
        }
        Availability::Current
    }

    fn entry_location_state(
        &self,
        id: &Slug,
        evidence: &EntryEvidence,
        anchor: Option<&crate::annotation::Anchor>,
        range: Option<Range<usize>>,
    ) -> Location {
        let field = match evidence {
            EntryEvidence::Field { key, .. } => Some(key.clone()),
            EntryEvidence::Notes | EntryEvidence::Entry { .. } => None,
        };
        let excerpt = match evidence {
            EntryEvidence::Field { observed: Some(value), .. } => value.clone(),
            EntryEvidence::Entry { .. } | EntryEvidence::Notes | EntryEvidence::Field { .. } => {
                anchor.map_or_else(String::new, |a| a.quote.clone())
            }
        };
        let availability = if let Some(slot) = evidence.slot() {
            match self.slot_text(id, &slot) {
                Err(_) => Availability::Missing,
                Ok(_) if range.is_none() => Availability::Unplaced,
                Ok(text) if range.as_ref().and_then(|r| text.get(r.clone())) != anchor.map(|a| a.quote.as_str()) => {
                    Availability::Changed
                }
                Ok(_) => Availability::Current,
            }
        } else {
            match self.entry_evidence(id, field.as_deref()) {
                Ok(current) if &current == evidence => Availability::Current,
                Ok(_) => Availability::Changed,
                Err(_) => Availability::Missing,
            }
        };
        Location { id: None, document: Document::Entry(id.clone()), field, range, excerpt, availability }
    }
}

fn excerpt(a: &Annotation) -> String {
    a.expected.as_ref().or(a.anchor.as_ref()).map_or_else(String::new, |anchor| anchor.quote.clone())
}
