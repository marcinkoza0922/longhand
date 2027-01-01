//! Revision decisions and changes between saves. Reviews and issues
//! count once in their current state, on the day of that decision.
//! A session still belongs to its starting day, even across midnight.

use std::collections::{BTreeMap, HashMap};

use jiff::civil::Date;
use jiff::tz::TimeZone;
use jiff::Timestamp;

use super::{Session, local_date, net_words};
use crate::issue::IssueStatus;
use crate::story::stale::prose_hash;
use crate::{Project, Slug};

#[cfg(test)]
mod tests;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Counts {
    pub reviewed: usize,
    pub resolved: usize,
    pub dismissed: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReviewState {
    Pending,
    Reviewed,
    Changed,
}

#[derive(Debug, Clone)]
pub struct DocumentRow {
    pub scene: Slug,
    pub state: ReviewState,
    pub date: Option<Date>,
}

impl Project {
    pub fn review_state(&self, document_id: &Slug, prose: &str) -> ReviewState {
        match self.document_review(document_id) {
            None => ReviewState::Pending,
            Some((_, hash)) if hash == prose_hash(prose) => ReviewState::Reviewed,
            Some(_) => ReviewState::Changed,
        }
    }
}

/// The net alone cannot recover additions and removals. Adding and then
/// cutting the same number of words leaves no entry in the old `scenes` map.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Words {
    pub added: Option<u64>,
    pub removed: Option<u64>,
    pub net: Option<i64>,
}

impl Default for Words {
    fn default() -> Self {
        Self { added: Some(0), removed: Some(0), net: Some(0) }
    }
}

impl Words {
    fn include(&mut self, words: Self) {
        self.added = self.added.zip(words.added).and_then(|(a, b)| a.checked_add(b));
        self.removed = self.removed.zip(words.removed).and_then(|(a, b)| a.checked_add(b));
        self.net = self.net.zip(words.net).and_then(|(a, b)| a.checked_add(b));
    }

    fn known(added: u64, removed: u64) -> Self {
        Self { added: Some(added), removed: Some(removed), net: Some(net_words(added, removed)) }
    }
}

#[derive(Debug, Clone, Default)]
pub struct Day {
    pub counts: Counts,
    /// All saves in the scope.
    pub words: Words,
}

#[derive(Debug, Default, Clone)]
pub struct Report {
    pub total: Counts,
    pub days: BTreeMap<Date, Day>,
    pub scenes: Vec<DocumentRow>,
}

/// A book uses current membership, just like the word goal in the status
/// bar. Whole project includes unplaced documents.
pub struct Scope<'a> {
    project: &'a Project,
    /// A known document outside this book contributes zero. An unknown
    /// ID makes the book's breakdown unavailable (docs/spec/progress.md#progress-018).
    book: Option<HashMap<&'a str, bool>>,
}

impl<'a> Scope<'a> {
    pub fn new(project: &'a Project, book: Option<&Slug>) -> Self {
        let book = book.map(|id| {
            let mut membership: HashMap<_, _> = project.documents().map(|(id, _)| (id.as_str(), false)).collect();
            for document_id in project.structure.documents_in(id) {
                membership.insert(document_id.as_str(), true);
            }
            membership
        });
        Self { project, book }
    }

    fn includes(&self, id: &str) -> bool {
        self.book.as_ref().is_none_or(|membership| membership.get(id) == Some(&true))
    }

    fn decisions(&self, mut count: impl FnMut(Option<Timestamp>, Decision)) {
        for (id, _) in self.project.documents() {
            if self.includes(id.as_str()) && let Some((at, _)) = self.project.document_review(id) {
                count(Some(at), Decision::Reviewed);
            }
        }
        for (_, placed) in self.project.placed_issues() {
            let issue = placed.issue();
            if self.book.is_some() && !issue.passages.iter().any(|p| self.includes(p.scene.as_str())) {
                continue;
            }
            let decision = match issue.status {
                IssueStatus::Resolved => Decision::Resolved,
                IssueStatus::Dismissed => Decision::Dismissed,
                IssueStatus::Open => continue,
            };
            count(issue.status_changed.as_deref().and_then(|s| s.parse().ok()), decision);
        }
    }

    /// The status bar needs no session history, prose or disk reads.
    pub fn on_day(&self, date: Date, tz: &TimeZone) -> Counts {
        let mut counts = Counts::default();
        self.decisions(|at, decision| {
            if at.is_some_and(|at| local_date(at, tz) == date) {
                decision.add_to(&mut counts);
            }
        });
        counts
    }

    pub fn documents(&self, tz: &TimeZone) -> Vec<DocumentRow> {
        let project = self.project;
        project.structure.documents().chain(project.unplaced_documents())
            .filter(|id| self.includes(id.as_str()))
            .filter_map(|id| {
                let document = project.document(id)?;
                let review = project.document_review(id);
                let state = project.review_state(id, document.prose());
                Some(DocumentRow { scene: id.clone(), state, date: review.map(|(at, _)| local_date(at, tz)) })
            })
            .collect()
    }

    pub fn report(&self, sessions: &[Session], tz: &TimeZone) -> Report {
        let mut report = Report { scenes: self.documents(tz), ..Report::default() };
        self.decisions(|at, decision| {
            decision.add_to(&mut report.total);
            if let Some(at) = at {
                decision.add_to(&mut report.days.entry(local_date(at, tz)).or_default().counts);
            }
        });
        for session in sessions {
            let day = report.days.entry(local_date(session.start, tz)).or_default();
            day.words.include(self.words(session));
        }
        report
    }

    fn words(&self, session: &Session) -> Words {
        if self.book.is_none() {
            return Words::known(session.added, session.removed);
        }
        let mut all = Words::default();
        let mut selected = Words::default();
        let unknown = |id: &str| self.book.as_ref().is_some_and(|book| !book.contains_key(id));
        for change in &session.changes {
            let words = Words::known(change.added, change.removed);
            all.include(words);
            if unknown(&change.scene) {
                return Words { added: None, removed: None, net: None };
            }
            if self.includes(&change.scene) {
                selected.include(words);
            }
        }
        if all == Words::known(session.added, session.removed) {
            return selected;
        }
        // Older sessions may have only the net per document, or just project totals.
        let accounted = session.scenes.values().try_fold(0i64, |n, v| n.checked_add(*v));
        let net = if !session.scenes.is_empty() && accounted == Some(session.net())
            && !session.scenes.keys().any(|id| unknown(id))
        {
            session.scenes.iter().filter(|(id, _)| self.includes(id)).try_fold(0i64, |n, (_, v)| n.checked_add(*v))
        } else {
            None
        };
        Words { added: None, removed: None, net }
    }
}

#[derive(Clone, Copy)]
enum Decision {
    Reviewed,
    Resolved,
    Dismissed,
}

impl Decision {
    fn add_to(self, counts: &mut Counts) {
        match self {
            Self::Reviewed => counts.reviewed += 1,
            Self::Resolved => counts.resolved += 1,
            Self::Dismissed => counts.dismissed += 1,
        }
    }
}
