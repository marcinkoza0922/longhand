//! Invariants shared by issue creation, editing and loading.

use super::{Issue, IssueStatus, MAX_SUMMARY};
use crate::review::EntryEvidence;
use std::collections::HashSet;

/// Merge independent additions to a discussion, preserving the order on each side.
pub(crate) fn merge_replies(id: &crate::Slug, base: &str, left: &str, right: &str) -> Option<String> {
    let mut old = Issue::parse(base, id).ok()?;
    let mut ours = Issue::parse(left, id).ok()?;
    let mut theirs = Issue::parse(right, id).ok()?;
    let replies = std::mem::take(&mut old.replies);
    let local = std::mem::take(&mut ours.replies);
    let incoming = std::mem::take(&mut theirs.replies);
    if !local.starts_with(&replies) || !incoming.starts_with(&replies) {
        return None;
    }
    if ours != theirs && ours != old && theirs != old {
        return None;
    }
    let mut merged = if ours == old { theirs } else { ours };
    merged.replies = local;
    for reply in incoming {
        if let Some(existing) = merged.replies.iter().find(|r| r.id == reply.id) {
            if existing != &reply {
                return None;
            }
        } else {
            merged.replies.push(reply);
        }
    }
    merged.to_toml().ok()
}

impl Issue {
    pub(crate) fn validate(&self) -> Result<(), String> {
        if self.summary.trim().is_empty() || self.summary.chars().count() > MAX_SUMMARY {
            return Err(format!("Give a summary of 1 to {MAX_SUMMARY} characters."));
        }
        if self.passages.is_empty() && self.entries.is_empty() {
            return Err("An issue needs at least one passage or entry.".into());
        }
        if self.status != IssueStatus::Dismissed && self.reason.is_some() {
            return Err("Only a dismissal can have a reason.".into());
        }
        let mut ids = HashSet::new();
        let mut places = HashSet::new();
        for passage in &self.passages {
            if !ids.insert(&passage.id) || !places.insert((&passage.scene, passage.hint, &passage.quote)) {
                return Err("Duplicate passage.".into());
            }
        }
        for location in &self.entries {
            if !ids.insert(&location.id) || !location.valid() {
                return Err("Invalid or duplicate entry location.".into());
            }
            if self.entries.iter().any(|other| other.id != location.id && location.same_place(other)) {
                return Err("Duplicate entry location.".into());
            }
        }
        let mut replies = HashSet::new();
        for reply in &self.replies {
            if reply.id.is_empty()
                || !replies.insert(&reply.id)
                || reply.body.trim().is_empty()
                || reply.author.trim().is_empty()
                || reply.created.is_empty()
            {
                return Err("Invalid or duplicate reply.".into());
            }
        }
        Ok(())
    }
}

impl crate::review::EntryLocation {
    pub(crate) fn valid(&self) -> bool {
        self.evidence.valid(self.anchor.as_ref()) && self.anchor.as_ref().is_none_or(|a| !a.quote.trim().is_empty())
    }

    pub(crate) fn same_place(&self, other: &Self) -> bool {
        self.entry == other.entry
            && self.evidence.slot() == other.evidence.slot()
            && self.anchor.as_ref().map(|a| (a.hint, &a.quote)) == other.anchor.as_ref().map(|a| (a.hint, &a.quote))
            && match (&self.evidence, &other.evidence) {
                (EntryEvidence::Field { key, .. }, EntryEvidence::Field { key: other, .. }) => key == other,
                (EntryEvidence::Entry { .. }, EntryEvidence::Entry { .. } | EntryEvidence::Notes)
                | (EntryEvidence::Notes, EntryEvidence::Notes | EntryEvidence::Entry { .. }) => true,
                (EntryEvidence::Field { .. }, EntryEvidence::Entry { .. } | EntryEvidence::Notes)
                | (EntryEvidence::Entry { .. } | EntryEvidence::Notes, EntryEvidence::Field { .. }) => false,
            }
    }
}

impl EntryEvidence {
    pub(crate) fn valid(&self, anchor: Option<&crate::annotation::Anchor>) -> bool {
        match self {
            Self::Entry { digest } => !digest.is_empty() && anchor.is_none(),
            Self::Notes => anchor.is_some(),
            Self::Field { key, observed, absent } => {
                !key.is_empty()
                    && match observed {
                        Some(value) => {
                            !absent && anchor.is_none() && serde_json::from_str::<serde_json::Value>(value).is_ok()
                        }
                        None => *absent == anchor.is_none(),
                    }
            }
        }
    }
}
