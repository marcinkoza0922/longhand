//! Checked agent issue creation, editing, withdrawal and duplicate detection.

use std::ops::Range;
use std::path::PathBuf;

use super::{Agent, invalid};
use crate::annotation::AUTHOR_HUMAN;
use crate::issue::{Issue, IssueKind, IssueStatus, MAX_SUMMARY, PlacedIssue};
use crate::project::findings::no_finding;
use crate::review::{EntryLocation, Target};
use crate::story::records::RecordRef;
use crate::{Project, Result, Slug};

#[derive(Debug, Clone, PartialEq)]
pub struct IssueInput {
    pub evidence: Vec<String>,
    pub uncertain: bool,
    pub kind: IssueKind,
    pub summary: String,
    pub locations: Vec<(Target, String)>,
    pub records: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct IssueUpdate {
    pub evidence: Option<Vec<String>>,
    pub uncertain: Option<bool>,
    pub summary: Option<String>,
    pub kind: Option<IssueKind>,
    pub add_locations: Vec<(Target, String)>,
    pub remove_locations: Vec<Slug>,
    pub records: Option<Vec<String>>,
}

type Located = (Slug, Range<usize>, String);

impl Project {
    pub fn agent_add_issue(&mut self, agent: &Agent, input: IssueInput) -> Result<(Slug, PathBuf)> {
        let summary = checked_summary(&input.summary)?;
        let id = self.new_issue_id(summary);
        let mut issue = Issue::new(id.clone(), input.kind, summary, agent.author(), Vec::new());
        issue.records = self.checked_records(&input.records)?;
        issue.evidence = input.evidence;
        issue.uncertain = input.uncertain;
        self.save_agent_issue(issue, input.locations, None)?;
        Ok((id.clone(), self.relative(&self.finding_path(&id))))
    }

    pub fn agent_update_issue(&mut self, agent: &Agent, id: &Slug, update: IssueUpdate) -> Result<PathBuf> {
        self.own_open_issue(agent, id)?;
        if update == IssueUpdate::default() {
            return Err(invalid("nothing to change"));
        }
        let mut issue = self.finding(id).ok_or_else(|| no_finding(id))?.finding().clone();
        for id in &update.remove_locations {
            if issue
                .passages
                .iter()
                .filter(|p| &p.id == id)
                .map(|p| &p.extra)
                .chain(issue.entries.iter().filter(|p| &p.id == id).map(|p| &p.extra))
                .any(|extra| extra.get("added_by").and_then(toml::Value::as_str) == Some(AUTHOR_HUMAN))
            {
                return Err(invalid("The writer added this location. Reply instead."));
            }
            let count = issue.passages.len() + issue.entries.len();
            issue.passages.retain(|p| &p.id != id);
            issue.entries.retain(|p| &p.id != id);
            if count == issue.passages.len() + issue.entries.len() {
                return Err(invalid(format!("no location {id}; use the IDs from list_issues")));
            }
        }
        if let Some(summary) = update.summary {
            issue.summary = checked_summary(&summary)?.into();
        }
        if let Some(kind) = update.kind {
            issue.kind = kind;
        }
        if let Some(records) = update.records {
            issue.records = self.checked_records(&records)?;
        }
        if let Some(evidence) = update.evidence {
            issue.evidence = evidence;
        }
        if let Some(uncertain) = update.uncertain {
            issue.uncertain = uncertain;
        }
        self.save_agent_issue(issue, update.add_locations, Some(id))?;
        Ok(self.relative(&self.finding_path(id)))
    }

    fn save_agent_issue(&mut self, mut issue: Issue, added: Vec<(Target, String)>, own: Option<&Slug>) -> Result<()> {
        let mut passages = Vec::new();
        let current = own.and_then(|id| self.finding(id));
        let changed_kind = current.is_some_and(|old| old.finding().kind != issue.kind);
        if let Some(old) = current {
            for (p, range) in old.passages() {
                if issue.passages.contains(p)
                    && let Some(range) = range
                {
                    passages.push((p.scene.clone(), range.clone(), String::new()));
                }
            }
        }
        let kept = passages.len();
        for (target, note) in added {
            match target {
                Target::Scene(scene, range) => {
                    self.check_review_target(&scene)?;
                    if passages.iter().any(|(id, r, _)| id == &scene && r == &range) {
                        return Err(invalid("duplicate location"));
                    }
                    let mut passage = self.new_passage(&scene, range.clone(), &note)?;
                    passage.extra.insert("added_by".into(), issue.author.clone().into());
                    issue.passages.push(passage);
                    passages.push((scene, range, note));
                }
                Target::Entry(_) | Target::Field(..) | Target::EntryText(..) => {
                    let mut location = self.entry_location(&target, &note)?;
                    location.extra.insert("added_by".into(), issue.author.clone().into());
                    if issue.entries.iter().any(|old| self.same_entry_location(old, &location)) {
                        return Err(invalid("duplicate location"));
                    }
                    issue.entries.push(location);
                }
            }
        }
        if issue.passages.is_empty() && issue.entries.is_empty() {
            return Err(invalid("an issue needs at least one location"));
        }
        if !changed_kind {
            passages.drain(..kept);
        }
        self.check_not_raised(issue.kind, &passages, own)?;
        self.check_entry_duplicates(&issue, own)?;
        self.write_finding(self.placed(issue))
    }

    pub(crate) fn same_entry_location(&self, a: &EntryLocation, b: &EntryLocation) -> bool {
        if a.entry != b.entry || a.evidence.slot() != b.evidence.slot() {
            return false;
        }
        match (&a.anchor, &b.anchor) {
            (Some(left), Some(right)) => a
                .evidence
                .slot()
                .and_then(|slot| self.slot_text(&a.entry, &slot).ok())
                .is_some_and(|text| {
                    left.locate(&text)
                        .is_some_and(|range| Some(range) == right.locate(&text))
                }),
            (None, None) => match (&a.evidence, &b.evidence) {
                (crate::review::EntryEvidence::Entry { .. }, crate::review::EntryEvidence::Entry { .. }) => true,
                (
                    crate::review::EntryEvidence::Field { key, .. },
                    crate::review::EntryEvidence::Field { key: other, .. },
                ) => key == other,
                _ => false,
            },
            _ => false,
        }
    }

    fn check_entry_duplicates(&self, issue: &Issue, own: Option<&Slug>) -> Result<()> {
        let normalized = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase();
        for other in self.findings_by_id().map(PlacedIssue::finding) {
            if other.kind != issue.kind || own == Some(&other.id) || other.status == IssueStatus::Resolved {
                continue;
            }
            for location in &issue.entries {
                if location.anchor.is_none() && normalized(&issue.summary) != normalized(&other.summary) {
                    continue;
                }
                for old in &other.entries {
                    if !self.same_entry_location(old, location) {
                        continue;
                    }
                    let observed = old
                        .extra
                        .get("dismissed_as")
                        .and_then(toml::Value::as_str)
                        .map(str::to_owned)
                        .or_else(|| old.anchor.as_ref().map(|a| a.quote.clone()))
                        .or_else(|| serde_json::to_string(&old.evidence).ok());
                    if observed.is_some() && observed == self.entry_observation(location) {
                        return Err(invalid(format!(
                            "issue {} is already {}: {}{}. Reply to it instead if open.",
                            other.id,
                            other.status.key(),
                            other.summary,
                            reason(other.reason.as_deref())
                        )));
                    }
                }
            }
        }
        Ok(())
    }

    /// Delete one of the agent's own open issues. Returns its file.
    pub fn agent_withdraw_issue(&mut self, agent: &Agent, id: &Slug) -> Result<PathBuf> {
        self.own_open_issue(agent, id)?;
        self.check_finding_on_disk(id)?;
        let (rows, problems) = self.review(None);
        if !problems.is_empty() {
            return Err(invalid("Check unreadable feedback before withdrawing an issue."));
        }
        let issue = self.finding(id).ok_or_else(|| no_finding(id))?.finding();
        let attached = issue
            .passages
            .iter()
            .map(|p| &p.extra)
            .chain(issue.entries.iter().map(|p| &p.extra))
            .any(|extra| extra.get("added_by").and_then(toml::Value::as_str) != Some(issue.author.as_str()));
        if attached || !issue.replies.is_empty() || rows.iter().any(|r| r.issue.as_ref() == Some(id)) {
            return Err(invalid(
                "This issue has attached locations, replies or linked suggestions. Reply instead.",
            ));
        }
        self.delete_finding(id)?;
        Ok(self.relative(&self.finding_path(id)))
    }

    /// Fail unless `id` is an open issue by this agent.
    fn own_open_issue(&self, agent: &Agent, id: &Slug) -> Result<()> {
        let finding = self
            .finding(id)
            .ok_or_else(|| invalid(format!("there's no issue {id}; list_issues shows the ids")))?
            .finding();
        if finding.author != agent.author() {
            let by = match finding.author.as_str() {
                AUTHOR_HUMAN | "" => "the writer",
                other => other,
            };
            return Err(invalid(format!(
                "{id} is by {by}; you can only change your own issues (yours are by {})",
                agent.author()
            )));
        }
        match finding.status {
            IssueStatus::Open => Ok(()),
            IssueStatus::Dismissed | IssueStatus::Resolved => Err(invalid(format!(
                "the writer {} {id}{}; only open issues can be changed",
                finding.status.key(),
                reason(finding.reason.as_deref())
            ))),
        }
    }

    /// The records an issue may name: ones that exist, as binder ids.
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

    /// Fail if an issue of `kind` on one of `passages` repeats an open one
    /// (other than `own`), or one the writer dismissed whose text there is
    /// still the same.
    fn check_not_raised(&self, kind: IssueKind, passages: &[Located], own: Option<&Slug>) -> Result<()> {
        for other in self.findings() {
            let issue = other.finding();
            if issue.kind != kind || own == Some(&issue.id) {
                continue;
            }
            let overlapping = |ix: usize| covers(other, ix, passages);
            let mut overlaps = (0..issue.passages.len()).filter(|ix| overlapping(*ix));
            match issue.status {
                IssueStatus::Open if overlaps.next().is_some() => {
                    return Err(invalid(format!(
                        "issue {} already says so there, and is open: \"{}\" (by {}). If it's yours, extend it \
                         with update_issue instead",
                        issue.id, issue.summary, issue.author
                    )));
                }
                IssueStatus::Dismissed if overlaps.any(|ix| other.same_as_dismissed(ix)) => {
                    return Err(invalid(format!(
                        "the writer dismissed this issue, and the text there hasn't changed since: {}, \
                         \"{}\"{}. Don't raise it again",
                        issue.id,
                        issue.summary,
                        reason(issue.reason.as_deref())
                    )));
                }
                IssueStatus::Open | IssueStatus::Dismissed | IssueStatus::Resolved => {}
            }
        }
        Ok(())
    }
}

/// Whether passage `ix` of an issue overlaps one of `passages`.
fn covers(finding: &PlacedIssue, ix: usize, passages: &[Located]) -> bool {
    let Some((passage, range)) = finding.finding().passages.get(ix).zip(finding.range(ix)) else {
        return false;
    };
    passages
        .iter()
        .any(|(scene, r, _)| scene == &passage.scene && r.start < range.end && range.start < r.end)
}

fn reason(reason: Option<&str>) -> String {
    reason.map(|r| format!(" (their reason: \"{r}\")")).unwrap_or_default()
}

fn checked_summary(summary: &str) -> Result<&str> {
    let summary = summary.trim();
    let length = summary.chars().count();
    if summary.is_empty() {
        return Err(invalid("an issue needs a summary: what is wrong, in a sentence or two"));
    }
    if length > MAX_SUMMARY {
        return Err(invalid(format!(
            "the summary has {length} characters; keep it to {MAX_SUMMARY}: what is wrong, not how to fix it. What \
             each passage contributes goes in its note"
        )));
    }
    Ok(summary)
}
