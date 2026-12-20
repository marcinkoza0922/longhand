//! What the workspace shows of the project's findings outside their view
//! (`docs/design/ui/views/findings.md`): the passages and cards in the open
//! scene's editor, and a finding, or a scene's findings, in the inspector.
//! The commands on findings are in `findings`.

use std::collections::BTreeMap;
use std::rc::Rc;

use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::finding::{PlacedFinding, ScenePassage};
use longhand_core::story::RecordRef;

use super::Workspace;
use super::story_info::binder_ref;
use crate::bottom_panel::FindingItem;
use crate::editor::annotations::{author_label, excerpt};
use crate::editor::findings::{CardPassage, FindingCard};
use crate::inspector::{FindingInfo, Link, PassagePlace, PassageRow, ScenePassageRow};

impl Workspace {
    /// Give the dropdown its count and the open scene's editor the findings
    /// in it, as the project has them now. An editor with edits that aren't
    /// saved keeps its own places for the passages it knows; a passage new
    /// to it is found in its text.
    pub(super) fn sync_findings(&mut self, cx: &mut Context<Self>) {
        let open = self.project.open_findings();
        self.story_doc.set_open_findings(open, cx);
        let (Some(editor), Some(id)) = (self.annotated_editor(), self.open_scene_id().cloned()) else { return };
        let mut passages = self.project.scene_passages(&id);
        let editor_ref = editor.read(cx);
        let text = editor_ref.text_str();
        if self.project.scene(&id).is_some_and(|scene| scene.prose() != text) {
            for passage in &mut passages {
                let live = editor_ref.finding_passages().iter().find(|p| p.is_same(passage));
                passage.range = match live {
                    Some(live) => live.range.clone(),
                    None => (self.project.finding(&passage.finding))
                        .and_then(|f| f.finding().passages.get(passage.passage))
                        .and_then(|p| p.locate(text)),
                };
            }
        }
        let cards = self.finding_cards(&passages);
        editor.update(cx, |editor, cx| {
            editor.set_findings(passages, Rc::new(cards), cx);
        });
    }

    /// What the cards over the open findings among these passages say.
    pub(super) fn finding_cards(&self, passages: &[ScenePassage]) -> BTreeMap<Slug, FindingCard> {
        let findings = passages.iter().filter_map(|p| self.project.finding(&p.finding));
        (findings.map(PlacedFinding::finding).filter(|f| f.status.is_open()))
            .map(|finding| {
                let passages = (finding.passages.iter())
                    .map(|p| CardPassage { scene: self.scene_title(&p.scene), note: p.note.clone() })
                    .collect();
                (finding.id.clone(), FindingCard { kind: finding.kind, summary: finding.summary.clone(), passages })
            })
            .collect()
    }

    pub(super) fn finding_info(&self, id: &Slug) -> Option<FindingInfo> {
        let placed = self.project.finding(id)?;
        let finding = placed.finding();
        let passages = (0..finding.passages.len()).filter_map(|ix| self.passage_info(placed, ix)).collect();
        let records = (finding.records.iter())
            .map(|key| match RecordRef::parse_key(key).map(|r| binder_ref(&r)) {
                Some(target) => match self.title_of(&target) {
                    Some(title) => Link::to(target, title),
                    None => Link::text(format!("{key} (missing)")),
                },
                None => Link::text(key.clone()),
            })
            .collect();
        Some(FindingInfo {
            id: id.clone(),
            kind: finding.kind,
            summary: finding.summary.clone(),
            check: finding.check.as_ref().map(|c| {
                let state = if c.changed(&self.project) { " · Check changed or removed" } else { "" };
                let body = self.project.editorial_checks().get(&c.id)
                    .map_or("This check is no longer available.", |check| check.instructions());
                format!("{} ({}){state}\n{body}", c.name, c.id)
            }),
            evidence: finding.evidence.clone(),
            uncertain: finding.uncertain,
            status: finding.status,
            reason: finding.reason.clone(),
            author: author_label(&finding.author),
            created: self.shown_date(&finding.created),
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

    fn passage_info(&self, placed: &PlacedFinding, ix: usize) -> Option<PassageRow> {
        let passage = placed.finding().passages.get(ix)?;
        let scene = self.project.scene(&passage.scene);
        let place = match (scene, placed.range(ix)) {
            (None, _) => PassagePlace::NoScene,
            (Some(_), None) => PassagePlace::Orphaned,
            (Some(_), Some(_)) => PassagePlace::Placed,
        };
        let now = scene.zip(placed.range(ix)).and_then(|(scene, range)| scene.prose().get(range.clone()));
        Some(PassageRow {
            scene: self.scene_title(&passage.scene),
            quote: now.unwrap_or(&passage.found).to_owned(),
            note: passage.note.clone(),
            changed: placed.passage_changed(ix),
            place,
        })
    }

    /// The open findings for a scene's inspector: their passages in it, and
    /// those whose scene was deleted, which can be placed in any.
    pub(super) fn scene_findings(&self, scene: &Slug) -> Vec<ScenePassageRow> {
        let mut rows = Vec::new();
        for placed in self.project.findings().into_iter().filter(|f| f.finding().status.is_open()) {
            let finding = placed.finding();
            for (ix, passage) in finding.passages.iter().enumerate() {
                if &passage.scene != scene && self.project.scene(&passage.scene).is_some() {
                    continue;
                }
                let Some(row) = self.passage_info(placed, ix) else { continue };
                rows.push(ScenePassageRow {
                    finding: finding.id.clone(),
                    passage: ix,
                    kind: finding.kind,
                    summary: finding.summary.clone(),
                    row,
                });
            }
        }
        rows
    }

    /// Open story findings formatted for the unified Review tab in the bottom panel.
    pub(super) fn review_finding_items(&self) -> Vec<FindingItem> {
        self.project
            .findings()
            .iter()
            .filter(|placed| placed.finding().status.is_open())
            .map(|placed| {
                let f = placed.finding();
                let mut scene_names: Vec<String> = Vec::new();
                let mut passages = Vec::new();
                for p in &f.passages {
                    let title = self.scene_title(&p.scene);
                    if !scene_names.contains(&title) {
                        scene_names.push(title.clone());
                    }
                    passages.push((title, excerpt(&p.quote, 80)));
                }
                FindingItem {
                    id: f.id.clone(),
                    kind: f.kind.label().to_owned(),
                    summary: f.summary.clone(),
                    author: author_label(&f.author),
                    scenes: scene_names.join(", "),
                    changed: placed.changed(),
                    passages,
                }
            })
            .collect()
    }
}
