//! The project's issues (`issues/<id>.toml`,
//! `docs/design/ui/views/findings.md`): loading them, placing their
//! passages in the documents' prose, and saving them without losing what
//! someone else wrote.
//!
//! [`IssueStore`] keeps each issue twice: as its file was last read or
//! written, and placed ([`PlacedIssue`]), whose anchors follow the prose.
//! Conflicts compare the file with the first, so an anchor that moved in
//! memory is never taken for someone else's change.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::ops::Range;
use std::path::PathBuf;

use super::{Problem, files_with_extension, no_document, read_if_exists, remove_file_if_exists};
use crate::issue::{ISSUES_DIR, Issue, IssueKind, IssueStatus, Passage, PlacedIssue, DocumentPassage};
use crate::fsutil::{read_to_string, write_checked};
use crate::{Error, Project, Result, Slug};

#[derive(Debug, Default)]
pub(super) struct IssueStore {
    placed: BTreeMap<Slug, PlacedIssue>,
    /// Each as last read from its file, or written to it.
    files: BTreeMap<Slug, Issue>,
}

pub(crate) fn no_issue(id: &Slug) -> Error {
    Error::Invalid(format!("no finding {id}"))
}

impl Project {
    pub fn issue_path(&self, id: &Slug) -> PathBuf {
        self.root.join(ISSUES_DIR).join(format!("{id}.toml"))
    }

    pub fn issue(&self, id: &Slug) -> Option<&PlacedIssue> {
        self.issues.placed.get(id)
    }

    /// Every issue: open ones first, then dismissed, then resolved, each
    /// in the reading order of its first passage.
    pub fn issues(&self) -> Vec<&PlacedIssue> {
        let order = self.document_order();
        let last = order.len();
        let mut all: Vec<_> = (self.issues.placed.values())
            .map(|placed| {
                let first = (placed.passages())
                    .map(|(p, range)| (order.get(&p.scene).copied().unwrap_or(last), range.map_or(p.hint, |r| r.start)))
                    .min();
                ((placed.issue().status, first, &placed.issue().id), placed)
            })
            .collect();
        all.sort_by_key(|(key, _)| *key);
        all.into_iter().map(|(_, placed)| placed).collect()
    }

    /// How many issues are open.
    pub fn open_issues(&self) -> usize {
        self.issues.placed.values().filter(|f| f.issue().status.is_open()).count()
    }

    /// Every issue in id order, without computing reading-order positions.
    pub fn issues_by_id(&self) -> impl Iterator<Item = &PlacedIssue> {
        self.issues.placed.values()
    }

    /// Every document's place in reading order, unplaced documents last.
    fn document_order(&self) -> HashMap<Slug, usize> {
        let unplaced = self.unplaced_documents();
        self.structure.documents().chain(unplaced).enumerate().map(|(n, id)| (id.clone(), n)).collect()
    }

    /// The open issues' passages that have a place, in reading order.
    pub fn open_passages(&self) -> Vec<(Slug, DocumentPassage)> {
        let order = self.document_order();
        let mut all: Vec<_> = (self.issues.placed.values())
            .filter(|f| f.issue().status.is_open())
            .flat_map(|f| {
                let documents: BTreeSet<&Slug> = f.issue().passages.iter().map(|p| &p.scene).collect();
                documents.into_iter().flat_map(|document| f.in_document(document).map(|p| (document.clone(), p)))
            })
            .filter_map(|(document, p)| Some((*order.get(&document)?, p.range.as_ref()?.start, document, p)))
            .collect();
        all.sort_by(|a, b| (a.0, a.1, &a.3.finding, a.3.passage).cmp(&(b.0, b.1, &b.3.finding, b.3.passage)));
        all.into_iter().map(|(_, _, document, passage)| (document, passage)).collect()
    }

    /// The passages every issue has in a document, whatever its status, for
    /// the document's editor. Ranges refer to the prose as last loaded or
    /// saved.
    pub fn document_passages(&self, document: &Slug) -> Vec<DocumentPassage> {
        self.issues.placed.values().flat_map(|f| f.in_document(document)).collect()
    }

    // ---- Writing --------------------------------------------------------

    /// Make an open issue with passages at `(document, range, note)`, whose
    /// ranges refer to each document's prose as last saved. Its id comes from
    /// the first words of the summary.
    pub fn create_issue(
        &mut self,
        kind: IssueKind,
        summary: &str,
        author: &str,
        passages: &[(Slug, Range<usize>, String)],
        records: Vec<String>,
    ) -> Result<Slug> {
        self.create_review_issue(kind, summary, author, passages, records, Vec::new(), false)
    }

    /// Store evidence and uncertainty alongside the issue in the same write.
    #[expect(clippy::too_many_arguments, reason = "stores evidence and uncertainty alongside the finding in one write")]
    pub fn create_review_issue(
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
        let mut issue = Issue::new(id.clone(), kind, summary, author, passages);
        issue.records = records;
        issue.evidence = evidence;
        issue.uncertain = uncertain;
        let placed = self.placed(issue);
        self.write_issue(placed)?;
        Ok(id)
    }

    /// A passage at `range` of a document's prose, which must be some text.
    pub(crate) fn new_passage(&self, document: &Slug, range: Range<usize>, note: &str) -> Result<Passage> {
        let prose = self.document(document).ok_or_else(|| no_document(document))?.prose();
        if prose.get(range.clone()).is_none_or(|quote| quote.trim().is_empty()) {
            return Err(Error::Invalid("a passage needs some text".into()));
        }
        Ok(Passage::new(document.clone(), prose, range, note))
    }

    /// Change an issue and write it. What someone else wrote to its file
    /// since it was read is taken in first, so `edit` applies to that.
    pub(crate) fn edit_issue(
        &mut self,
        id: &Slug,
        edit: impl FnOnce(&Self, &mut PlacedIssue) -> Result<()>,
    ) -> Result<()> {
        self.check_issue_on_disk(id)?;
        let mut placed = self.issue(id).ok_or_else(|| no_issue(id))?.clone();
        edit(self, &mut placed)?;
        self.write_issue(placed)
    }

    /// Dismiss (with an optional reason), resolve or reopen an issue.
    pub fn set_issue_status(&mut self, id: &Slug, status: IssueStatus, reason: Option<&str>) -> Result<()> {
        self.set_issue_status_at(id, status, reason, jiff::Timestamp::now())
    }

    /// Persist the decision and its date together, even outside a writing session.
    pub fn set_issue_status_at(
        &mut self,
        id: &Slug,
        status: IssueStatus,
        reason: Option<&str>,
        at: jiff::Timestamp,
    ) -> Result<()> {
        self.follow_issue_file(id)?;
        self.edit_issue(id, |project, placed| {
            placed.edit(|issue| {
                for location in &mut issue.entries {
                    location.extra.remove("dismissed_as");
                    if status == IssueStatus::Dismissed && let Some(value) = project.entry_observation(location) {
                        location.extra.insert("dismissed_as".into(), value.into());
                    }
                }
                issue.decide(status, reason, at);
            });
            Ok(())
        })
    }

    /// Add a passage to an issue: `range` of the document's prose as last
    /// saved.
    pub fn add_passage(&mut self, id: &Slug, document: &Slug, range: Range<usize>, note: &str) -> Result<()> {
        self.edit_issue(id, |project, placed| {
            if !placed.issue().status.is_open() || placed.passages().any(|(p, r)| &p.scene == document && r == Some(&range)) {
                return Err(Error::Invalid("Choose an open issue and a new location.".into()));
            }
            let mut passage = project.new_passage(document, range.clone(), note)?;
            passage.extra.insert("added_by".into(), crate::annotation::AUTHOR_HUMAN.into());
            placed.push(passage, range);
            Ok(())
        })
    }

    /// Put a passage (an orphan, usually) at `range` of `document`'s prose as
    /// last saved. `found` stays, so the passage counts as changed if the
    /// text there differs.
    pub fn place_passage(&mut self, id: &Slug, passage: usize, document: &Slug, range: Range<usize>) -> Result<()> {
        self.edit_issue(id, |project, placed| {
            let new = project.new_passage(document, range.clone(), "")?;
            placed.move_to(passage, new, range);
            Ok(())
        })
    }

    pub fn delete_issue(&mut self, id: &Slug) -> Result<()> {
        if self.issue(id).is_none() {
            return Err(no_issue(id));
        }
        self.check_issue_on_disk(id)?;
        let path = self.issue_path(id);
        remove_file_if_exists(&path)?;
        self.forget_issue(id);
        Ok(())
    }

    /// Take the passages' places in `document` from its editor, after its
    /// prose was saved, and write the issues whose anchors moved.
    ///
    /// An issue changed on disk meanwhile keeps that version, with its
    /// passages placed in the prose; a file that can't be read stays as it
    /// is, and is reported.
    pub fn save_passages(&mut self, document: &Slug, passages: &[DocumentPassage]) -> Result<()> {
        let Some(prose) = self.document(document).map(|s| s.prose().to_owned()) else { return Err(no_document(document)) };
        let here: Vec<Slug> = self.issues_in(document);
        for id in here {
            if let Err(e) = self.follow_issue_file(&id) {
                let path = self.issue_path(&id);
                self.problems.retain(|p| p.path != path);
                self.problems.push(Problem { path, message: e.to_string() });
                continue;
            }
            let Some(placed) = self.issues.placed.get_mut(&id) else { continue };
            let now: Vec<DocumentPassage> = placed.in_document(document).collect();
            for passage in passages.iter().filter(|p| now.iter().any(|n| n.is_same(p))) {
                // Without a place in the editor, it keeps the one the text
                // gives it, if any: an undone deletion, say.
                if let Some(range) = &passage.range {
                    placed.place_at(passage.passage, &prose, range.clone());
                }
            }
            if self.issues.files.get(&id) != Some(placed.issue()) {
                let placed = placed.clone();
                self.write_issue(placed)?;
            }
        }
        Ok(())
    }

    /// The issues with a passage in `document`.
    pub(super) fn issues_in(&self, document: &Slug) -> Vec<Slug> {
        (self.issues.placed.iter())
            .filter(|(_, f)| f.issue().passages.iter().any(|p| &p.scene == document))
            .map(|(id, _)| id.clone())
            .collect()
    }

    /// Place the passages in `document` again, in memory, after its prose
    /// changed or it came or went. Returns the issues that changed.
    pub(super) fn replace_document_passages(&mut self, document: &Slug) -> Vec<Slug> {
        let prose = self.documents.get(document).map(|s| s.prose());
        let mut changed = Vec::new();
        for (id, placed) in &mut self.issues.placed {
            if !placed.issue().passages.iter().any(|p| &p.scene == document) {
                continue;
            }
            let before = placed.clone();
            placed.place(document, prose);
            if *placed != before {
                changed.push(id.clone());
            }
        }
        changed
    }

    // ---- Files ----------------------------------------------------------

    pub(super) fn load_issues(&mut self, problems: &mut Vec<Problem>) {
        let files = files_with_extension(&self.root.join(ISSUES_DIR), "toml", problems);
        let loaded = super::map_batch(files, |(id, path)| {
            read_to_string(&path)
                .map_err(|e| e.to_string())
                .and_then(|text| Issue::parse(&text, &id))
                .map(|issue| (self.placed(issue.clone()), issue))
                .map_err(|message| Problem { path, message })
        });
        for result in loaded {
            match result {
                Ok((placed, issue)) => self.store_issue(issue, placed),
                Err(problem) => problems.push(problem),
            }
        }
    }

    /// The issues in memory, by id.
    pub(super) fn issue_ids(&self) -> Vec<Slug> {
        self.issues.placed.keys().cloned().collect()
    }

    /// Compare the saved evidence before live document placement.
    pub fn is_issue_as_filed(&self, issue: &Issue) -> bool {
        self.issues.files.get(&issue.id) == Some(issue)
    }

    /// Keep an issue as just read from its file.
    pub(super) fn take_issue(&mut self, issue: Issue) {
        self.store_issue(issue.clone(), self.placed(issue));
    }

    fn store_issue(&mut self, issue: Issue, placed: PlacedIssue) {
        let id = issue.id.clone();
        self.issues.files.insert(id.clone(), issue);
        self.issues.placed.insert(id, placed);
    }

    pub(super) fn forget_issue(&mut self, id: &Slug) {
        self.issues.placed.remove(id);
        self.issues.files.remove(id);
        let path = self.issue_path(id);
        self.problems.retain(|p| p.path != path);
    }

    /// An issue with its passages placed in the documents as they are.
    pub(crate) fn placed(&self, issue: Issue) -> PlacedIssue {
        let documents: BTreeSet<Slug> = issue.passages.iter().map(|p| p.scene.clone()).collect();
        let mut placed = PlacedIssue::new(issue);
        for document in documents {
            placed.place(&document, self.documents.get(&document).map(|s| s.prose()));
        }
        placed
    }

    /// Take in what someone else did to an issue's file since it was last
    /// read or written. Fails, changing nothing, if it doesn't parse.
    pub(super) fn follow_issue_file(&mut self, id: &Slug) -> Result<()> {
        let path = self.issue_path(id);
        match read_if_exists(&path)? {
            None => self.forget_issue(id),
            Some(text) => {
                let issue = Issue::parse(&text, id).map_err(|e| Error::parse(&path, e))?;
                if !self.is_issue_as_filed(&issue) {
                    self.take_issue(issue);
                }
            }
        }
        Ok(())
    }

    /// Fail with [`Error::ChangedOnDisk`] if an issue's file changed since
    /// it was last read or written.
    pub(crate) fn check_issue_on_disk(&self, id: &Slug) -> Result<()> {
        let path = self.issue_path(id);
        match read_if_exists(&path)? {
            Some(text) if !Issue::parse(&text, id).is_ok_and(|f| self.is_issue_as_filed(&f)) => {
                Err(Error::ChangedOnDisk(path))
            }
            None if self.issues.files.contains_key(id) => Err(Error::ChangedOnDisk(path)),
            Some(_) | None => Ok(()),
        }
    }

    /// Write an issue's file, and keep it in memory.
    pub(crate) fn write_issue(&mut self, placed: PlacedIssue) -> Result<()> {
        self.ensure_review_format()?;
        let issue = placed.issue().clone();
        let path = self.issue_path(&issue.id);
        issue.validate().map_err(Error::Invalid)?;
        let before = crate::fsutil::read_optional(self.root(), &format!("issues/{}.toml", issue.id))?;
        if before.as_ref().is_some_and(|text| !Issue::parse(text, &issue.id).is_ok_and(|f| self.is_issue_as_filed(&f)))
            || before.is_none() && self.issues.files.contains_key(&issue.id) {
            return Err(Error::ChangedOnDisk(path));
        }
        write_checked(&path, before.as_deref(), &issue.to_toml()?)?;
        self.problems.retain(|p| p.path != path);
        let id = issue.id.clone();
        self.issues.files.insert(id.clone(), issue);
        self.issues.placed.insert(id, placed);
        Ok(())
    }

    /// The issues in memory with their ids, for changing the ids they
    /// refer to (`story/ids.rs`).
    pub(crate) fn placed_issues(&self) -> impl Iterator<Item = (&Slug, &PlacedIssue)> {
        self.issues.placed.iter()
    }
}
