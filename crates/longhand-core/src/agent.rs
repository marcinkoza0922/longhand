//! Writes made by agents, with the rules the MCP server enforces
//! (`docs/design.md` §4): manuscript prose is read-only, writes are checked
//! against the type templates, records that aren't `agent` get proposals
//! instead of being overwritten, and everything is stamped with the agent.
//!
//! The MCP server (`crates/longhand-mcp`) is a thin layer over these.

use std::collections::BTreeMap;
use std::path::PathBuf;

use crate::annotation::Kind;
use crate::entity::EntityType;
use crate::{Project, Result, Slug};

/// The agent making a write.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Agent {
    /// A slug made from the MCP client's name, e.g. `claude-code`.
    pub name: String,
    /// The title of the task in progress (`begin_task`), if any; recorded
    /// on proposals.
    pub task: Option<String>,
}

impl Agent {
    /// An agent named after an MCP client's `clientInfo.name`, made into a
    /// slug (`"Claude Code"` → `claude-code`; `agent` if nothing is left).
    pub fn from_client_name(client: &str) -> Self {
        let name = Slug::from_title(client).map_or_else(|| "agent".to_owned(), |s| s.to_string());
        Self { name, task: None }
    }

    /// The `author` of the agent's annotations and proposals.
    pub fn author(&self) -> String {
        format!("agent:{}", self.name)
    }
}

/// `upsert_entity`'s input.
#[derive(Debug, Clone, PartialEq)]
pub struct EntityInput {
    /// The entity type.
    pub kind: Slug,
    /// `None` when creating: made from the name, unique.
    pub id: Option<Slug>,
    /// Required when creating.
    pub name: Option<String>,
    /// Merged into the entity's fields: a key replaces that field, `null`
    /// removes it, keys not given stay. `aliases` is a field here.
    pub fields: BTreeMap<String, serde_json::Value>,
    /// Replaces the body if given.
    pub prose: Option<String>,
    /// Why; kept on a proposal.
    pub note: String,
}

/// `add_annotation`'s input.
#[derive(Debug, Clone, PartialEq)]
pub struct AnnotationInput {
    pub scene: Slug,
    /// `Comment`, `Suggestion`, `Link` or `NoLink`.
    pub kind: Kind,
    /// Exact text from the scene's prose. Empty for a reply.
    pub quote: String,
    /// 1-based paragraph ([`crate::text::paragraphs`]) the quote is in.
    pub paragraph: Option<usize>,
    /// 1-based occurrence of the quote (within `paragraph`, if given).
    pub occurrence: Option<usize>,
    pub body: String,
    /// For a suggestion.
    pub replacement: Option<String>,
    /// For a link.
    pub target: Option<Slug>,
    /// For a reply: the id of the comment that starts the thread.
    pub reply_to: Option<String>,
}

/// What an agent's write did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WriteOutcome {
    Created { id: Slug, path: PathBuf },
    Updated { id: Slug, path: PathBuf },
    /// The record isn't the agent's to overwrite: a proposal was written.
    Proposed { id: Slug, proposal: String, path: PathBuf },
    /// The write changed nothing.
    Unchanged { id: Slug },
}

impl WriteOutcome {
    /// The files written, relative to the project root, for the agent's
    /// commit.
    pub fn paths(&self) -> Vec<PathBuf> {
        match self {
            Self::Created { path, .. } | Self::Updated { path, .. } | Self::Proposed { path, .. } => vec![path.clone()],
            Self::Unchanged { .. } => Vec::new(),
        }
    }
}

impl Project {
    /// Create or change an entity as `agent`. A new entity, or one whose
    /// provenance is `agent`, is written with provenance `agent`; a `human`
    /// or `confirmed` one gets a proposal (replacing the agent's earlier
    /// open proposal for it). Fails, writing nothing, if the input doesn't
    /// fit the type; the message lists what's allowed.
    pub fn agent_upsert_entity(&mut self, agent: &Agent, input: EntityInput) -> Result<WriteOutcome> {
        let _ = (agent, input);
        todo!("milestone 5: core agent writes and proposals")
    }

    /// Create an entity type, or propose a change to an existing one.
    pub fn agent_upsert_entity_type(&mut self, agent: &Agent, id: &Slug, ty: EntityType, note: &str) -> Result<WriteOutcome> {
        let _ = (agent, id, ty, note);
        todo!("milestone 5: core agent writes and proposals")
    }

    /// Add an annotation to a scene, anchored to the quote as the scene is
    /// on disk now, and write the scene's annotations file (merging with
    /// any change made since it was read). Returns the annotation's id and
    /// the file written. An ambiguous or missing quote fails, saying which
    /// paragraphs it occurs in.
    pub fn agent_add_annotation(&mut self, agent: &Agent, input: AnnotationInput) -> Result<(String, PathBuf)> {
        let _ = (agent, input);
        todo!("milestone 5: core agent writes and proposals")
    }

    /// Resolve one of the agent's own annotations: a comment (and its
    /// thread) becomes `resolved`, a suggestion `rejected`. Fails for
    /// annotations by anyone else. Returns the file written.
    pub fn agent_resolve_annotation(&mut self, agent: &Agent, scene: &Slug, id: &str) -> Result<PathBuf> {
        let _ = (agent, scene, id);
        todo!("milestone 5: core agent writes and proposals")
    }
}
