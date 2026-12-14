//! Proposals: an agent's change to a record it may not overwrite
//! (`docs/design.md` §4, Proposals).
//!
//! A proposal is a file, `proposals/<id>.toml`, holding the whole file as
//! it was (`base`) and as the agent wants it (`proposed`). Proposals aren't
//! cached in [`Project`]: [`Project::proposals`] reads the folder.

use serde::{Deserialize, Serialize};

use crate::{Problem, Project, Result, Slug};

pub const PROPOSALS_DIR: &str = "proposals";

/// The record a proposal changes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "id", rename_all = "kebab-case")]
pub enum Target {
    Entity(Slug),
    EntityType(Slug),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Proposal {
    /// `p-` and short random hex; also the file stem.
    pub id: String,
    /// `agent:<name>`.
    pub author: String,
    /// RFC 3339, UTC.
    pub created: String,
    /// The title of the task it was made in, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub task: Option<String>,
    /// The agent's reason for the change.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
    pub target: Target,
    /// The target's file, relative to the project root, `/`-separated.
    pub path: String,
    /// The target file's text when the proposal was made.
    pub base: String,
    /// The whole file as the agent wants it.
    pub proposed: String,
    /// Keys this version doesn't know, kept so they survive a rewrite.
    #[serde(flatten)]
    pub extra: toml::Table,
}

/// How a proposal relates to its target as it is now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProposalState {
    /// The target still matches `base`.
    Current,
    /// The target changed since the proposal was made; diff against the
    /// current file, and ask before accepting.
    TargetChanged,
    /// The target no longer exists; the proposal can only be rejected.
    TargetMissing,
}

impl Project {
    /// Every proposal in `proposals/`, oldest first, and problems with
    /// files that don't parse (those are left alone).
    pub fn proposals(&self) -> (Vec<Proposal>, Vec<Problem>) {
        todo!("milestone 5: core agent writes and proposals")
    }

    /// One proposal, by id.
    pub fn proposal(&self, id: &str) -> Result<Proposal> {
        let _ = id;
        todo!("milestone 5: core agent writes and proposals")
    }

    /// The text of the proposal's target file now, if it exists.
    pub fn proposal_current_text(&self, proposal: &Proposal) -> Option<String> {
        let _ = proposal;
        todo!("milestone 5: core agent writes and proposals")
    }

    pub fn proposal_state(&self, proposal: &Proposal) -> ProposalState {
        let _ = proposal;
        todo!("milestone 5: core agent writes and proposals")
    }

    /// Write the proposed text over the target, through the same checks as
    /// a save from the app (an entity keeps its id, type and provenance),
    /// and delete the proposal file. Accepts a changed target too: the
    /// caller asks the writer first ([`ProposalState::TargetChanged`]).
    pub fn accept_proposal(&mut self, id: &str) -> Result<()> {
        let _ = id;
        todo!("milestone 5: core agent writes and proposals")
    }

    /// Delete the proposal file.
    pub fn reject_proposal(&mut self, id: &str) -> Result<()> {
        let _ = id;
        todo!("milestone 5: core agent writes and proposals")
    }
}
