//! The project's findings (`issues/<id>.toml`,
//! `docs/design/ui/views/findings.md`): loading them, placing their
//! passages in the scenes' prose, and saving them without losing what
//! someone else wrote.
//!
//! [`FindingStore`] keeps each finding twice: as its file was last read or
//! written, and placed ([`PlacedIssue`]), whose anchors follow the prose.
//! Conflicts compare the file with the first, so an anchor that moved in
//! memory is never taken for someone else's change.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::ops::Range;
use std::path::PathBuf;

use super::{Problem, files_with_extension, no_scene, read_if_exists, remove_file_if_exists};
use crate::issue::{ISSUES_DIR, Issue, IssueKind, IssueStatus, Passage, PlacedIssue, ScenePassage};
use crate::fsutil::{read_to_string, write_checked};
use crate::{Error, Project, Result, Slug};

#[derive(Debug, Default)]
pub(super) struct FindingStore {
    placed: BTreeMap<Slug, PlacedIssue>,
    /// Each as last read from its file, or written to it.
    files: BTreeMap<Slug, Issue>,
}

pub(crate) fn no_finding(id: &Slug) -> Error {
    Error::Invalid(format!("no finding {id}"))
}

impl Project {
    pub fn finding_path(&self, id: &Slug) -> PathBuf {
        self.root.join(ISSUES_DIR).join(format!("{id}.toml"))
    }

    pub fn finding(&self, id: &Slug) -> Option<&PlacedIssue> {
        self.findings.placed.get(id)
    }

    /// Every finding: open ones first, then dismissed, then resolved, each
    /// in the reading order of its first passage.
    pub fn findings(&self) -> Vec<&PlacedIssue> {
        let order = self.scene_order();
        let last = order.len();
        let mut all: Vec<_> = (self.findings.placed.values())
            .map(|placed| {
                let first = (placed.passages())
                    .map(|(p, range)| (order.get(&p.scene).copied().unwrap_or(last), range.map_or(p.hint, |r| r.start)))
                    .min();
                ((placed.finding().status, first, &placed.finding().id), placed)
            })
            .collect();
        all.sort_by_key(|(key, _)| *key);
        all.into_iter().map(|(_, placed)| placed).collect()
    }

    /// How many findings are open.
    pub fn open_findings(&self) -> usize {
        self.findings.placed.values().filter(|f| f.finding().status.is_open()).count()
    }

    /// Every finding in id order, without computing reading-order positions.
    pub fn findings_by_id(&self) -> impl Iterator<Item = &PlacedIssue> {
        self.findings.placed.values()
    }

    /// Every scene's place in reading order, unplaced scenes last.
    fn scene_order(&self) -> HashMap<Slug, usize> {
        let unplaced = self.unplaced_scenes();
        self.structure.scenes().chain(unplaced).enumerate().map(|(n, id)| (id.clone(), n)).collect()
    }

    /// The open findings' passages that have a place, in reading order.
    pub fn open_passages(&self) -> Vec<(Slug, ScenePassage)> {
        let order = self.scene_order();
        let mut all: Vec<_> = (self.findings.placed.values())
            .filter(|f| f.finding().status.is_open())
            .flat_map(|f| {
                let scenes: BTreeSet<&Slug> = f.finding().passages.iter().map(|p| &p.scene).collect();
                scenes.into_iter().flat_map(|scene| f.in_scene(scene).map(|p| (scene.clone(), p)))
            })
            .filter_map(|(scene, p)| Some((*order.get(&scene)?, p.range.as_ref()?.start, scene, p)))
            .collect();
        all.sort_by(|a, b| (a.0, a.1, &a.3.finding, a.3.passage).cmp(&(b.0, b.1, &b.3.finding, b.3.passage)));
        all.into_iter().map(|(_, _, scene, passage)| (scene, passage)).collect()
    }

    /// The passages every finding has in a scene, whatever its status, for
    /// the scene's editor. Ranges refer to the prose as last loaded or
    /// saved.
    pub fn scene_passages(&self, scene: &Slug) -> Vec<ScenePassage> {
        self.findings.placed.values().flat_map(|f| f.in_scene(scene)).collect()
    }

    // ---- Writing --------------------------------------------------------

    /// Make an open finding with passages at `(scene, range, note)`, whose
    /// ranges refer to each scene's prose as last saved. Its id comes from
    /// the first words of the summary.
    pub fn create_finding(
        &mut self,
        kind: IssueKind,
        summary: &str,
        author: &str,
        passages: &[(Slug, Range<usize>, String)],
        records: Vec<String>,
    ) -> Result<Slug> {
        self.create_review_finding(kind, summary, author, passages, records, Vec::new(), false)
    }

    /// Store evidence and uncertainty alongside the finding in the same write.
    #[expect(clippy::too_many_arguments, reason = "stores evidence and uncertainty alongside the finding in one write")]
    pub fn create_review_finding(
        &mut self,
        kind: IssueKind,
        summary: &str,
        author: &str,
        passages: &[(Slug, Range<usize>, String)],
        records: Vec<String>,
        evidence: Vec<String>,
        uncertain: bool,
    ) -> Result<Slug> {
        if summary.trim().is_empty() {
            return Err(Error::Invalid("a finding needs a summary: what is wrong".into()));
        }
        if passages.is_empty() {
            return Err(Error::Invalid("a finding needs at least one passage".into()));
        }
        let passages =
            passages.iter().map(|(s, range, note)| self.new_passage(s, range.clone(), note)).collect::<Result<_>>()?;
        let id = self.new_issue_id(summary);
        let mut finding = Issue::new(id.clone(), kind, summary, author, passages);
        finding.records = records;
        finding.evidence = evidence;
        finding.uncertain = uncertain;
        let placed = self.placed(finding);
        self.write_finding(placed)?;
        Ok(id)
    }

    /// A passage at `range` of a scene's prose, which must be some text.
    pub(crate) fn new_passage(&self, scene: &Slug, range: Range<usize>, note: &str) -> Result<Passage> {
        let prose = self.scene(scene).ok_or_else(|| no_scene(scene))?.prose();
        if prose.get(range.clone()).is_none_or(|quote| quote.trim().is_empty()) {
            return Err(Error::Invalid("a passage needs some text".into()));
        }
        Ok(Passage::new(scene.clone(), prose, range, note))
    }

    /// Change a finding and write it. What someone else wrote to its file
    /// since it was read is taken in first, so `edit` applies to that.
    pub(crate) fn edit_finding(
        &mut self,
        id: &Slug,
        edit: impl FnOnce(&Self, &mut PlacedIssue) -> Result<()>,
    ) -> Result<()> {
        self.check_finding_on_disk(id)?;
        let mut placed = self.finding(id).ok_or_else(|| no_finding(id))?.clone();
        edit(self, &mut placed)?;
        self.write_finding(placed)
    }

    /// Dismiss (with an optional reason), resolve or reopen a finding.
    pub fn set_finding_status(&mut self, id: &Slug, status: IssueStatus, reason: Option<&str>) -> Result<()> {
        self.set_finding_status_at(id, status, reason, jiff::Timestamp::now())
    }

    /// Persist the decision and its date together, even outside a writing session.
    pub fn set_finding_status_at(
        &mut self,
        id: &Slug,
        status: IssueStatus,
        reason: Option<&str>,
        at: jiff::Timestamp,
    ) -> Result<()> {
        self.follow_finding_file(id)?;
        self.edit_finding(id, |project, placed| {
            placed.edit(|finding| {
                for location in &mut finding.entries {
                    location.extra.remove("dismissed_as");
                    if status == IssueStatus::Dismissed && let Some(value) = project.entry_observation(location) {
                        location.extra.insert("dismissed_as".into(), value.into());
                    }
                }
                finding.decide(status, reason, at);
            });
            Ok(())
        })
    }

    /// Add a passage to a finding: `range` of the scene's prose as last
    /// saved.
    pub fn add_passage(&mut self, id: &Slug, scene: &Slug, range: Range<usize>, note: &str) -> Result<()> {
        self.edit_finding(id, |project, placed| {
            if !placed.finding().status.is_open() || placed.passages().any(|(p, r)| &p.scene == scene && r == Some(&range)) {
                return Err(Error::Invalid("Choose an open issue and a new location.".into()));
            }
            let mut passage = project.new_passage(scene, range.clone(), note)?;
            passage.extra.insert("added_by".into(), crate::annotation::AUTHOR_HUMAN.into());
            placed.push(passage, range);
            Ok(())
        })
    }

    /// Put a passage (an orphan, usually) at `range` of `scene`'s prose as
    /// last saved. `found` stays, so the passage counts as changed if the
    /// text there differs.
    pub fn place_passage(&mut self, id: &Slug, passage: usize, scene: &Slug, range: Range<usize>) -> Result<()> {
        self.edit_finding(id, |project, placed| {
            let new = project.new_passage(scene, range.clone(), "")?;
            placed.move_to(passage, new, range);
            Ok(())
        })
    }

    pub fn delete_finding(&mut self, id: &Slug) -> Result<()> {
        if self.finding(id).is_none() {
            return Err(no_finding(id));
        }
        self.check_finding_on_disk(id)?;
        let path = self.finding_path(id);
        remove_file_if_exists(&path)?;
        self.forget_finding(id);
        Ok(())
    }

    /// Take the passages' places in `scene` from its editor, after its
    /// prose was saved, and write the findings whose anchors moved.
    ///
    /// A finding changed on disk meanwhile keeps that version, with its
    /// passages placed in the prose; a file that can't be read stays as it
    /// is, and is reported.
    pub fn save_passages(&mut self, scene: &Slug, passages: &[ScenePassage]) -> Result<()> {
        let Some(prose) = self.scene(scene).map(|s| s.prose().to_owned()) else { return Err(no_scene(scene)) };
        let here: Vec<Slug> = self.findings_in(scene);
        for id in here {
            if let Err(e) = self.follow_finding_file(&id) {
                let path = self.finding_path(&id);
                self.problems.retain(|p| p.path != path);
                self.problems.push(Problem { path, message: e.to_string() });
                continue;
            }
            let Some(placed) = self.findings.placed.get_mut(&id) else { continue };
            let now: Vec<ScenePassage> = placed.in_scene(scene).collect();
            for passage in passages.iter().filter(|p| now.iter().any(|n| n.is_same(p))) {
                // Without a place in the editor, it keeps the one the text
                // gives it, if any: an undone deletion, say.
                if let Some(range) = &passage.range {
                    placed.place_at(passage.passage, &prose, range.clone());
                }
            }
            if self.findings.files.get(&id) != Some(placed.finding()) {
                let placed = placed.clone();
                self.write_finding(placed)?;
            }
        }
        Ok(())
    }

    /// The findings with a passage in `scene`.
    pub(super) fn findings_in(&self, scene: &Slug) -> Vec<Slug> {
        (self.findings.placed.iter())
            .filter(|(_, f)| f.finding().passages.iter().any(|p| &p.scene == scene))
            .map(|(id, _)| id.clone())
            .collect()
    }

    /// Place the passages in `scene` again, in memory, after its prose
    /// changed or it came or went. Returns the findings that changed.
    pub(super) fn replace_scene_passages(&mut self, scene: &Slug) -> Vec<Slug> {
        let prose = self.scenes.get(scene).map(|s| s.prose());
        let mut changed = Vec::new();
        for (id, placed) in &mut self.findings.placed {
            if !placed.finding().passages.iter().any(|p| &p.scene == scene) {
                continue;
            }
            let before = placed.clone();
            placed.place(scene, prose);
            if *placed != before {
                changed.push(id.clone());
            }
        }
        changed
    }

    // ---- Files ----------------------------------------------------------

    pub(super) fn load_findings(&mut self, problems: &mut Vec<Problem>) {
        let files = files_with_extension(&self.root.join(ISSUES_DIR), "toml", problems);
        let loaded = super::map_batch(files, |(id, path)| {
            read_to_string(&path)
                .map_err(|e| e.to_string())
                .and_then(|text| Issue::parse(&text, &id))
                .map(|finding| (self.placed(finding.clone()), finding))
                .map_err(|message| Problem { path, message })
        });
        for result in loaded {
            match result {
                Ok((placed, finding)) => self.store_finding(finding, placed),
                Err(problem) => problems.push(problem),
            }
        }
    }

    /// The findings in memory, by id.
    pub(super) fn finding_ids(&self) -> Vec<Slug> {
        self.findings.placed.keys().cloned().collect()
    }

    /// Compare the saved evidence before live scene placement.
    pub fn is_finding_as_filed(&self, finding: &Issue) -> bool {
        self.findings.files.get(&finding.id) == Some(finding)
    }

    /// Keep a finding as just read from its file.
    pub(super) fn take_finding(&mut self, finding: Issue) {
        self.store_finding(finding.clone(), self.placed(finding));
    }

    fn store_finding(&mut self, finding: Issue, placed: PlacedIssue) {
        let id = finding.id.clone();
        self.findings.files.insert(id.clone(), finding);
        self.findings.placed.insert(id, placed);
    }

    pub(super) fn forget_finding(&mut self, id: &Slug) {
        self.findings.placed.remove(id);
        self.findings.files.remove(id);
        let path = self.finding_path(id);
        self.problems.retain(|p| p.path != path);
    }

    /// A finding with its passages placed in the scenes as they are.
    pub(crate) fn placed(&self, finding: Issue) -> PlacedIssue {
        let scenes: BTreeSet<Slug> = finding.passages.iter().map(|p| p.scene.clone()).collect();
        let mut placed = PlacedIssue::new(finding);
        for scene in scenes {
            placed.place(&scene, self.scenes.get(&scene).map(|s| s.prose()));
        }
        placed
    }

    /// Take in what someone else did to a finding's file since it was last
    /// read or written. Fails, changing nothing, if it doesn't parse.
    pub(super) fn follow_finding_file(&mut self, id: &Slug) -> Result<()> {
        let path = self.finding_path(id);
        match read_if_exists(&path)? {
            None => self.forget_finding(id),
            Some(text) => {
                let finding = Issue::parse(&text, id).map_err(|e| Error::parse(&path, e))?;
                if !self.is_finding_as_filed(&finding) {
                    self.take_finding(finding);
                }
            }
        }
        Ok(())
    }

    /// Fail with [`Error::ChangedOnDisk`] if a finding's file changed since
    /// it was last read or written.
    pub(crate) fn check_finding_on_disk(&self, id: &Slug) -> Result<()> {
        let path = self.finding_path(id);
        match read_if_exists(&path)? {
            Some(text) if !Issue::parse(&text, id).is_ok_and(|f| self.is_finding_as_filed(&f)) => {
                Err(Error::ChangedOnDisk(path))
            }
            None if self.findings.files.contains_key(id) => Err(Error::ChangedOnDisk(path)),
            Some(_) | None => Ok(()),
        }
    }

    /// Write a finding's file, and keep it in memory.
    pub(crate) fn write_finding(&mut self, placed: PlacedIssue) -> Result<()> {
        self.ensure_review_format()?;
        let finding = placed.finding().clone();
        let path = self.finding_path(&finding.id);
        finding.validate().map_err(Error::Invalid)?;
        let before = crate::fsutil::read_optional(self.root(), &format!("issues/{}.toml", finding.id))?;
        if before.as_ref().is_some_and(|text| !Issue::parse(text, &finding.id).is_ok_and(|f| self.is_finding_as_filed(&f)))
            || before.is_none() && self.findings.files.contains_key(&finding.id) {
            return Err(Error::ChangedOnDisk(path));
        }
        write_checked(&path, before.as_deref(), &finding.to_toml()?)?;
        self.problems.retain(|p| p.path != path);
        let id = finding.id.clone();
        self.findings.files.insert(id.clone(), finding);
        self.findings.placed.insert(id, placed);
        Ok(())
    }

    /// The findings in memory with their ids, for changing the ids they
    /// refer to (`story/ids.rs`).
    pub(crate) fn placed_findings(&self) -> impl Iterator<Item = (&Slug, &PlacedIssue)> {
        self.findings.placed.iter()
    }
}
