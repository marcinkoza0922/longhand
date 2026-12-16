//! Revision decisions and changes between saves. Reviews and findings
//! count once in their current state, on the day of that decision.
//! A session still belongs to its starting day, even across midnight.

use std::collections::{BTreeMap, HashMap};

use jiff::civil::Date;
use jiff::tz::TimeZone;
use jiff::Timestamp;

use super::{Session, local_date, net_words};
use crate::finding::FindingStatus;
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
pub struct SceneRow {
    pub scene: Slug,
    pub state: ReviewState,
    pub date: Option<Date>,
}

/// A missing split cannot be inferred from the net. In particular, adding
/// and later cutting the same number leaves no entry in the old scene map.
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
    /// All saves in the scope, whether or not a pass was running.
    pub words: Words,
    pub pass_words: Words,
}

#[derive(Debug, Default, Clone)]
pub struct Report {
    pub total: Counts,
    pub days: BTreeMap<Date, Day>,
    pub scenes: Vec<SceneRow>,
}

/// A book uses current membership, just like the word goal in the status
/// bar. Project includes unplaced scenes. Without an active pass, show
/// findings across all passes and leave the review queue empty.
pub struct Scope<'a> {
    project: &'a Project,
    pass: Option<&'a Slug>,
    /// Distinguish scenes outside the book from old IDs we can no longer place.
    book: Option<HashMap<&'a str, bool>>,
}

impl<'a> Scope<'a> {
    pub fn new(project: &'a Project, pass: Option<&'a Slug>, book: Option<&Slug>) -> Self {
        let book = book.map(|id| {
            let mut membership: HashMap<_, _> = project.scenes().map(|(s, _)| (s.as_str(), false)).collect();
            for scene in project.structure.scenes_in(id) {
                membership.insert(scene.as_str(), true);
            }
            membership
        });
        Self { project, pass, book }
    }

    fn includes(&self, id: &str) -> bool {
        self.book.as_ref().is_none_or(|scenes| scenes.get(id) == Some(&true))
    }

    fn decisions(&self, mut count: impl FnMut(Option<Timestamp>, Decision)) {
        if let Some(pass) = self.pass {
            for (scene, _) in self.project.scenes() {
                if self.includes(scene.as_str()) && let Some((at, _)) = self.project.scene_review(scene, pass) {
                    count(Some(at), Decision::Reviewed);
                }
            }
        }
        // Iterate IDs, not passages. A cross-book finding counts once in
        // each book and still only once in the whole project.
        for (_, placed) in self.project.placed_findings() {
            let f = placed.finding();
            if self.pass.is_some_and(|p| f.status_pass.as_ref() != Some(p))
                || !f.passages.iter().any(|p| self.includes(p.scene.as_str()))
            {
                continue;
            }
            let decision = match f.status {
                FindingStatus::Resolved => Decision::Resolved,
                FindingStatus::Dismissed => Decision::Dismissed,
                FindingStatus::Open => continue,
            };
            count(f.status_changed.as_deref().and_then(|s| s.parse().ok()), decision);
        }
    }

    /// The status bar needs no session history, scene text or disk reads.
    pub fn on_day(&self, date: Date, tz: &TimeZone) -> Counts {
        let mut counts = Counts::default();
        self.decisions(|at, decision| {
            if at.is_some_and(|at| local_date(at, tz) == date) {
                decision.add_to(&mut counts);
            }
        });
        counts
    }

    pub fn scenes(&self, tz: &TimeZone) -> Vec<SceneRow> {
        let Some(pass) = self.pass else { return Vec::new() };
        let project = self.project;
        project.structure.scenes().chain(project.unplaced_scenes())
            .filter(|id| self.includes(id.as_str()))
            .filter_map(|id| {
                let scene = project.scene(id)?;
                let review = project.scene_review(id, pass);
                let state = match review {
                    None => ReviewState::Pending,
                    Some((_, hash)) if hash == prose_hash(scene.prose()) => ReviewState::Reviewed,
                    Some(_) => ReviewState::Changed,
                };
                Some(SceneRow { scene: id.clone(), state, date: review.map(|(at, _)| local_date(at, tz)) })
            })
            .collect()
    }

    pub fn report(&self, sessions: &[Session], tz: &TimeZone) -> Report {
        let mut report = Report { scenes: self.scenes(tz), ..Report::default() };
        self.decisions(|at, decision| {
            decision.add_to(&mut report.total);
            if let Some(at) = at {
                decision.add_to(&mut report.days.entry(local_date(at, tz)).or_default().counts);
            }
        });
        for session in sessions {
            let day = report.days.entry(local_date(session.start, tz)).or_default();
            day.words.include(self.words(session, None));
            if let Some(pass) = self.pass {
                day.pass_words.include(self.words(session, Some(pass)));
            }
        }
        report
    }

    fn words(&self, session: &Session, pass: Option<&Slug>) -> Words {
        if self.book.is_none() && pass.is_none() {
            return Words::known(session.added, session.removed);
        }
        let mut all = Words::default();
        let mut selected = Words::default();
        let unknown = |scene: &str| self.book.as_ref().is_some_and(|book| !book.contains_key(scene));
        for change in &session.changes {
            let words = Words::known(change.added, change.removed);
            all.include(words);
            if pass.is_some_and(|p| change.pass.as_deref() != Some(p.as_str())) {
                continue;
            }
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
        // Old lines have no pass and may have no per-scene data at all.
        let accounted = session.scenes.values().try_fold(0i64, |n, v| n.checked_add(*v));
        let net = if pass.is_none() && !session.scenes.is_empty() && accounted == Some(session.net())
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
