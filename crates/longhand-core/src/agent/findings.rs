//! Findings made by agents (`docs/design/ui/views/findings.md`, "The
//! agent"): adding them with passages anchored to quotes, extending and
//! withdrawing the agent's own open ones, and refusing what the writer
//! already dismissed or an open finding already says.

use std::ops::Range;
use std::path::PathBuf;

use super::annotations::locate_quote;
use super::{Agent, invalid, no_scene};
use crate::annotation::AUTHOR_HUMAN;
use crate::finding::{FindingKind, FindingStatus, MAX_SUMMARY, PlacedFinding};
use crate::project::findings::no_finding;
use crate::story::records::RecordRef;
use crate::{Project, Result, Slug};

/// A passage of `add_finding` or `update_finding`, found by its quote as an
/// annotation is.
#[derive(Debug, Clone, PartialEq)]
pub struct PassageInput {
    pub scene: Slug,
    /// Exact text from the scene's prose.
    pub quote: String,
    /// 1-based paragraph the quote is in.
    pub paragraph: Option<usize>,
    /// 1-based occurrence of the quote (within `paragraph`, if given).
    pub occurrence: Option<usize>,
    /// What it contributes to the problem.
    pub note: String,
}

/// `add_finding`'s input.
#[derive(Debug, Clone, PartialEq)]
pub struct FindingInput {
    pub review: crate::editorial::Evidence,
    pub kind: FindingKind,
    pub summary: String,
    pub passages: Vec<PassageInput>,
    /// Binder ids: `event:mara-arrives`.
    pub records: Vec<String>,
}

/// `update_finding`'s input; what isn't given stays.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FindingUpdate {
    pub check: Option<Slug>,
    pub evidence: Option<Vec<String>>,
    pub uncertain: Option<bool>,
    pub summary: Option<String>,
    pub kind: Option<FindingKind>,
    pub add_passages: Vec<PassageInput>,
    /// Passage numbers as `list_findings` shows them, from 1.
    pub remove_passages: Vec<usize>,
    pub records: Option<Vec<String>>,
}

/// A passage input, located: scene, range and note.
type Located = (Slug, Range<usize>, String);

impl Project {
    /// Add an open finding by the agent. Fails if a quote is missing or
    /// ambiguous, if the writer dismissed the same finding and the text
    /// there hasn't changed, or if an open finding already covers it.
    /// Returns its id and its file.
    pub fn agent_add_finding(&mut self, agent: &Agent, input: FindingInput) -> Result<(Slug, PathBuf)> {
        let summary = checked_summary(&input.summary)?;
        if input.passages.is_empty() {
            return Err(invalid("give at least one passage: the scene and the exact quote where the problem shows"));
        }
        let records = self.checked_records(&input.records)?;
        let passages = self.locate_passages(&input.passages)?;
        self.check_not_raised(input.kind, input.review.check.as_ref(), &passages, None)?;
        let id = self.create_review_finding(input.kind, summary, &agent.author(), &passages, records, input.review)?;
        let path = self.relative(&self.finding_path(&id));
        Ok((id, path))
    }

    /// Change one of the agent's own open findings. Returns its file.
    pub fn agent_update_finding(&mut self, agent: &Agent, id: &Slug, update: FindingUpdate) -> Result<PathBuf> {
        self.own_open_finding(agent, id)?;
        if update == FindingUpdate::default() {
            return Err(invalid(
                "nothing to change: give summary, kind, check, evidence, uncertain, add_passages, remove_passages or records, or withdraw: true",
            ));
        }
        let summary = update.summary.as_deref().map(checked_summary).transpose()?.map(str::to_owned);
        let records = update.records.as_deref().map(|r| self.checked_records(r)).transpose()?;
        let added = self.locate_passages(&update.add_passages)?;
        let current = self.finding(id).ok_or_else(|| no_finding(id))?;
        let count = current.finding().passages.len();
        if let Some(n) = update.remove_passages.iter().find(|n| **n == 0 || **n > count) {
            return Err(invalid(format!(
                "finding {id} has no passage {n}; it has {count}, numbered from 1 as list_findings shows them"
            )));
        }
        let mut removed: Vec<usize> = update.remove_passages.iter().map(|n| n - 1).collect();
        removed.sort_unstable();
        removed.dedup();
        if removed.len() == count && added.is_empty() {
            return Err(invalid(
                "a finding needs at least one passage; add another, or withdraw the finding with withdraw: true",
            ));
        }
        // What it will cover, which a new kind can make a repeat too.
        let kind = update.kind.unwrap_or(current.finding().kind);
        let original = current.finding().check.as_ref();
        let revised = self.attribution(update.check.as_ref())?;
        let check = revised.as_ref().or(original).map(|c| &c.id);
        let mut covers = added.clone();
        if kind != current.finding().kind || original.map(|c| &c.id) != check {
            let kept = (current.passages().enumerate()).filter(|(ix, _)| !removed.contains(ix));
            covers.extend(kept.filter_map(|(_, (p, range))| Some((p.scene.clone(), range?.clone(), String::new()))));
        }
        self.check_not_raised(kind, check, &covers, Some(id))?;

        self.edit_finding(id, |project, placed| {
            project.own_open_finding(agent, id)?;
            for ix in removed.iter().rev() {
                placed.remove(*ix);
            }
            for (scene, range, note) in &added {
                placed.push(project.new_passage(scene, range.clone(), note)?, range.clone());
            }
            placed.edit(|finding| {
                finding.kind = kind;
                if let Some(check) = revised {
                    finding.check = Some(check);
                }
                if let Some(sources) = update.evidence {
                    finding.evidence = sources;
                }
                if let Some(uncertain) = update.uncertain {
                    finding.uncertain = uncertain;
                }
                if let Some(summary) = summary {
                    finding.summary = summary;
                }
                if let Some(records) = records {
                    finding.records = records;
                }
            });
            Ok(())
        })?;
        Ok(self.relative(&self.finding_path(id)))
    }

    /// Delete one of the agent's own open findings. Returns its file.
    pub fn agent_withdraw_finding(&mut self, agent: &Agent, id: &Slug) -> Result<PathBuf> {
        self.own_open_finding(agent, id)?;
        self.delete_finding(id)?;
        Ok(self.relative(&self.finding_path(id)))
    }

    /// Fail unless `id` is an open finding by this agent.
    fn own_open_finding(&self, agent: &Agent, id: &Slug) -> Result<()> {
        let finding = self
            .finding(id)
            .ok_or_else(|| invalid(format!("there's no finding {id}; list_findings shows the ids")))?
            .finding();
        if finding.author != agent.author() {
            let by = match finding.author.as_str() {
                AUTHOR_HUMAN | "" => "the writer",
                other => other,
            };
            return Err(invalid(format!(
                "{id} is by {by}; you can only change your own findings (yours are by {})",
                agent.author()
            )));
        }
        match finding.status {
            FindingStatus::Open => Ok(()),
            FindingStatus::Dismissed | FindingStatus::Resolved => Err(invalid(format!(
                "the writer {} {id}{}; only open findings can be changed",
                finding.status.key(),
                reason(finding.reason.as_deref())
            ))),
        }
    }

    fn locate_passages(&self, passages: &[PassageInput]) -> Result<Vec<Located>> {
        (passages.iter().enumerate())
            .map(|(n, p)| {
                let prose = self.scene(&p.scene).ok_or_else(|| no_scene(&p.scene))?.prose();
                if p.quote.trim().is_empty() {
                    return Err(invalid(format!(
                        "passage {} has no quote: give the exact text, copied from read_scene",
                        n + 1
                    )));
                }
                let range = locate_quote(prose, &p.quote, p.paragraph, p.occurrence)
                    .map_err(|e| invalid(format!("passage {}, in scene {}: {e}", n + 1, p.scene)))?;
                Ok((p.scene.clone(), range, p.note.clone()))
            })
            .collect()
    }

    /// The records a finding may name: ones that exist, as binder ids.
    fn checked_records(&self, records: &[String]) -> Result<Vec<String>> {
        let mut out = Vec::new();
        for record in records {
            let Some(target) = RecordRef::parse_key(record) else {
                return Err(invalid(format!(
                    "\"{record}\" isn't a record: write its kind and id, as in event:mara-arrives \
                     (kinds: entity, event, fact, thread)"
                )));
            };
            let exists = match &target {
                RecordRef::Entity(id) => self.entity(id).is_some(),
                RecordRef::Event(id) => self.record::<crate::story::Event>(id).is_some(),
                RecordRef::Fact(id) => self.record::<crate::story::Fact>(id).is_some(),
                RecordRef::Thread(id) => self.record::<crate::story::Thread>(id).is_some(),
            };
            if !exists {
                return Err(invalid(format!("there's no record {}", target.key())));
            }
            if !out.contains(&target.key()) {
                out.push(target.key());
            }
        }
        Ok(out)
    }

    /// Fail if a finding of `kind` on one of `passages` repeats an open one
    /// (other than `own`), or one the writer dismissed whose text there is
    /// still the same.
    fn check_not_raised(&self, kind: FindingKind, check: Option<&Slug>, passages: &[Located], own: Option<&Slug>) -> Result<()> {
        for other in self.findings() {
            let finding = other.finding();
            if finding.check.as_ref().map(|c| &c.id) != check || (check.is_none() && finding.kind != kind)
                || own == Some(&finding.id) {
                continue;
            }
            let overlapping = |ix: usize| covers(other, ix, passages);
            let mut overlaps = (0..finding.passages.len()).filter(|ix| overlapping(*ix));
            match finding.status {
                FindingStatus::Open if overlaps.next().is_some() => {
                    return Err(invalid(format!(
                        "finding {} already says so there, and is open: \"{}\" (by {}). If it's yours, extend it \
                         with update_finding instead",
                        finding.id, finding.summary, finding.author
                    )));
                }
                FindingStatus::Dismissed if overlaps.any(|ix| other.same_as_dismissed(ix)) => {
                    return Err(invalid(format!(
                        "the writer dismissed this finding, and the text there hasn't changed since: {}, \
                         \"{}\"{}. Don't raise it again",
                        finding.id,
                        finding.summary,
                        reason(finding.reason.as_deref())
                    )));
                }
                FindingStatus::Open | FindingStatus::Dismissed | FindingStatus::Resolved => {}
            }
        }
        Ok(())
    }
}

/// Whether passage `ix` of a finding overlaps one of `passages`.
fn covers(finding: &PlacedFinding, ix: usize, passages: &[Located]) -> bool {
    let Some((passage, range)) = finding.finding().passages.get(ix).zip(finding.range(ix)) else { return false };
    passages.iter().any(|(scene, r, _)| scene == &passage.scene && r.start < range.end && range.start < r.end)
}

fn reason(reason: Option<&str>) -> String {
    reason.map(|r| format!(" (their reason: \"{r}\")")).unwrap_or_default()
}

fn checked_summary(summary: &str) -> Result<&str> {
    let summary = summary.trim();
    let length = summary.chars().count();
    if summary.is_empty() {
        return Err(invalid("a finding needs a summary: what is wrong, in a sentence or two"));
    }
    if length > MAX_SUMMARY {
        return Err(invalid(format!(
            "the summary has {length} characters; keep it to {MAX_SUMMARY}: what is wrong, not how to fix it. What \
             each passage contributes goes in its note"
        )));
    }
    Ok(summary)
}
