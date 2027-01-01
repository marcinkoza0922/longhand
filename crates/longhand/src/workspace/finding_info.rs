//! Issue passages and cards in the editor, and issue details in the inspector.
//! See `docs/design/ui/views/findings.md` and the commands in `findings`.

use std::collections::BTreeMap;
use std::rc::Rc;

use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::issue::{PlacedIssue, DocumentPassage};
use longhand_core::story::RecordRef;

use super::Workspace;
use super::story_info::binder_ref;
use crate::editor::annotations::{author_label};
use crate::editor::findings::{CardPassage, IssueCard};
use crate::inspector::{IssueInfo, Link, PassagePlace, PassageRow, DocumentPassageRow};

impl Workspace {
    /// Refresh issue cards and passages in the active document. With unsaved
    /// edits, preserve live ranges and locate new passages in the current text.
    pub(super) fn sync_issues(&mut self, cx: &mut Context<Self>) {
        let Some((id, editor)) = self.annotated_document(cx) else { return };
        let mut passages = self.project.document_passages(&id);
        let editor_ref = editor.read(cx);
        let text = editor_ref.text_str();
        if self.project.document(&id).is_some_and(|scene| scene.prose() != text) {
            for passage in &mut passages {
                let live = editor_ref.issue_passages().iter().find(|p| p.is_same(passage));
                passage.range = match live {
                    Some(live) => live.range.clone(),
                    None => (self.project.issue(&passage.finding))
                        .and_then(|f| f.issue().passages.get(passage.passage))
                        .and_then(|p| p.locate(text)),
                };
            }
        }
        let cards = self.issue_cards(&passages);
        editor.update(cx, |editor, cx| {
            editor.set_issues(passages, Rc::new(cards), cx);
        });
    }

    /// Build a card for each open issue represented in these passages.
    pub(super) fn issue_cards(&self, passages: &[DocumentPassage]) -> BTreeMap<Slug, IssueCard> {
        let issues = passages.iter().filter_map(|p| self.project.issue(&p.finding));
        (issues.map(PlacedIssue::issue).filter(|f| f.status.is_open()))
            .map(|issue| {
                let passages = (issue.passages.iter())
                    .map(|p| CardPassage { scene: self.document_title(&p.scene), note: p.note.clone() })
                    .collect();
                (issue.id.clone(), IssueCard { kind: issue.kind, summary: issue.summary.clone(), passages })
            })
            .collect()
    }

    pub(super) fn issue_info(&self, id: &Slug) -> Option<IssueInfo> {
        let placed = self.project.issue(id)?;
        let issue = placed.issue();
        let passages = (0..issue.passages.len()).filter_map(|ix| self.passage_info(placed, ix)).collect();
        let records = (issue.records.iter())
            .map(|key| match RecordRef::parse_key(key).map(|r| binder_ref(&r)) {
                Some(target) => match self.title_of(&target) {
                    Some(title) => Link::to(target, title),
                    None => Link::text(format!("{key} (missing)")),
                },
                None => Link::text(key.clone()),
            })
            .collect();
        Some(IssueInfo {
            id: id.clone(),
            kind: issue.kind,
            summary: issue.summary.clone(),
            evidence: issue.evidence.clone(),
            uncertain: issue.uncertain,
            status: issue.status,
            reason: issue.reason.clone(),
            author: author_label(&issue.author),
            created: self.shown_date(&issue.created),
            passages,
            records,
        })
    }

    /// A record's timestamp as a date; as written if it isn't one.
    fn shown_date(&self, created: &str) -> String {
        match created.parse::<jiff::Timestamp>() {
            Ok(at) => at.to_zoned_datetime(self.writing.tz.clone()).strftime("%-d %B %Y").to_string(),
            Err(_) => created.to_owned(),
        }
    }

    fn passage_info(&self, placed: &PlacedIssue, ix: usize) -> Option<PassageRow> {
        let passage = placed.issue().passages.get(ix)?;
        let scene = self.project.document(&passage.scene);
        let place = match (scene, placed.range(ix)) {
            (None, _) => PassagePlace::NoScene,
            (Some(_), None) => PassagePlace::Orphaned,
            (Some(_), Some(_)) => PassagePlace::Placed,
        };
        let now = scene.zip(placed.range(ix)).and_then(|(scene, range)| scene.prose().get(range.clone()));
        Some(PassageRow {
            scene: self.document_title(&passage.scene),
            quote: now.unwrap_or(&passage.found).to_owned(),
            note: passage.note.clone(),
            changed: placed.passage_changed(ix),
            place,
        })
    }

    /// Include open issue passages in this document and any whose original
    /// document was deleted so the writer can place them here.
    pub(super) fn document_issues(&self, document_id: &Slug, cx:&App) -> Vec<DocumentPassageRow> {
        let live = self.annotated_document(cx).filter(|(id,_)|id==document_id).map(|(_,editor)|editor.read(cx));
        let mut rows = Vec::new();
        for placed in self.project.issues().into_iter().filter(|f| f.issue().status.is_open()) {
            let issue = placed.issue();
            for (ix, passage) in issue.passages.iter().enumerate() {
                if &passage.scene != document_id && self.project.document(&passage.scene).is_some() {
                    continue;
                }
                let Some(mut row) = self.passage_info(placed, ix) else { continue };
                let mut offset = placed.range(ix).map(|r|r.start);
                if let Some(editor)=live && let Some(local)=editor.issue_passages().iter().find(|p|p.finding==issue.id && p.passage==ix) {
                    offset=local.range.as_ref().map(|r|r.start);
                    if let Some(text)=local.range.as_ref().and_then(|r|editor.text_str().get(r.clone())){
                        row.quote=text.to_owned();
                        row.changed|=text!=passage.quote;
                        row.place=PassagePlace::Placed;
                    } else {
                        row.place=PassagePlace::Orphaned;
                    }
                }
                rows.push(DocumentPassageRow {
                    finding: issue.id.clone(),
                    passage: ix,
                    offset,
                    row,
                });
            }
        }
        rows
    }

}
