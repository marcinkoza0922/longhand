//! Dated document reviews. A log per document follows its ID like annotations.
//! The last valid decision wins, including older lines with a pass key.

use std::path::{Path, PathBuf};

use jiff::Timestamp;
use serde::{Deserialize, Serialize};

use super::{files_with_extension, no_document};
use crate::stats::{append_line, parse_lines};
use crate::story::stale::prose_hash;
use crate::{Error, Problem, Project, Result, Slug};

pub(super) const REVIEWS_DIR: &str = "stats/reviews";

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Decision {
    #[serde(with = "crate::stats::rfc3339")]
    at: Timestamp,
    #[serde(flatten)]
    decision: Review,
}

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "decision", rename_all = "lowercase")]
enum Review {
    Finished { hash: String },
    Reopened,
}

#[derive(Default, Debug, PartialEq, Eq)]
pub(super) struct DocumentReviews(Option<Decision>);

impl DocumentReviews {
    pub(super) fn read(text: &str, path: &Path) -> (Self, Vec<Problem>) {
        let (lines, problems) = parse_lines::<Decision>(text, path);
        // File order breaks ties, including reopen and finish in one second.
        let mut reviews = Self::default();
        for line in lines {
            reviews.insert(line);
        }
        (reviews, problems)
    }

    fn insert(&mut self, line: Decision) {
        self.0 = Some(line);
    }
}

impl Project {
    pub fn reviews_path(&self, scene: &Slug) -> PathBuf {
        self.root.join(REVIEWS_DIR).join(format!("{scene}.jsonl"))
    }

    pub(super) fn load_reviews(&mut self, problems: &mut Vec<Problem>) {
        let files = files_with_extension(&self.root.join(REVIEWS_DIR), "jsonl", problems);
        let loaded = super::map_batch(files, |(scene, path)| {
            crate::fsutil::read_to_string(&path)
                .map(|text| (scene, DocumentReviews::read(&text, &path)))
                .map_err(|e| Problem { path, message: e.to_string() })
        });
        for result in loaded {
            match result {
                Ok((scene, (reviews, issues))) => {
                    self.reviews.insert(scene, reviews);
                    problems.extend(issues);
                }
                Err(problem) => problems.push(problem),
            }
        }
    }

    pub(super) fn move_reviews(&mut self, old: &Slug, new: &Slug) -> Result<()> {
        let path = self.reviews_path(old);
        if path.exists() {
            std::fs::rename(&path, self.reviews_path(new)).map_err(|e| Error::io(path, e))?;
        }
        if let Some(reviews) = self.reviews.remove(old) {
            self.reviews.insert(new.clone(), reviews);
        }
        Ok(())
    }

    /// Date and prose hash of the current completed review, if any.
    pub fn document_review(&self, scene: &Slug) -> Option<(Timestamp, &str)> {
        let decision = self.reviews.get(scene)?.0.as_ref()?;
        match &decision.decision {
            Review::Finished { hash } => Some((decision.at, hash)),
            Review::Reopened => None,
        }
    }

    /// Record only a transition. Repeating Finish on unchanged text never
    /// moves a previous day's work into today.
    pub fn set_document_review(&mut self, scene: &Slug, finished: bool, at: Timestamp) -> Result<bool> {
        let prose = self.document(scene).ok_or_else(|| no_document(scene))?.prose();
        let decision = if finished {
            self.check_unchanged_on_disk(scene)?;
            Review::Finished { hash: prose_hash(prose) }
        } else {
            Review::Reopened
        };
        let previous = self.reviews.get(scene).and_then(|r| r.0.as_ref());
        if previous.map_or(&Review::Reopened, |line| &line.decision) == &decision {
            return Ok(false);
        }
        let line = Decision { at: crate::stats::to_second(at), decision };
        let text = serde_json::to_string(&line).map_err(|e| Error::serialize("scene review", e))?;
        append_line(&self.reviews_path(scene), &text)?;
        self.reviews.entry(scene.clone()).or_default().insert(line);
        Ok(true)
    }
}

impl Project {
    pub(crate) fn latest_review(&self, scene: &Slug) -> Option<(Timestamp, Option<&str>)> {
        self.reviews.get(scene)?.0.as_ref().map(|line| {
            let hash = match &line.decision {
                Review::Finished { hash } => Some(hash.as_str()),
                Review::Reopened => None,
            };
            (line.at, hash)
        })
    }
}
