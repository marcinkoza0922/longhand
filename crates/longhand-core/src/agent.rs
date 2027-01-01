//! Agent writes follow the MCP rules in `docs/design/agents/README.md`.
//! Manuscript prose is read-only. Substantive edits to protected records
//! become record suggestions. Longhand checks writes against the type
//! templates and records the agent's name.
//!
//! The MCP server (`crates/longhand-mcp`) is a thin layer over these.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::annotation::{Kind, now_rfc3339};
use crate::record_suggestion::{Decision, RecordSuggestion, Target};
use crate::story::records::SourceHashes;
use crate::{Error, Project, Result, Slug};

/// The agent making a write.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Agent {
    /// A slug made from the MCP client's name, e.g. `claude-code`.
    pub name: String,
    /// The current task title (`begin_task`), saved with record suggestions.
    pub task: Option<String>,
}

impl Agent {
    /// An agent named after an MCP client's `clientInfo.name`, made into a
    /// slug (`"Claude Code"` → `claude-code`; `agent` if nothing is left).
    pub fn from_client_name(client: &str) -> Self {
        let name = Slug::from_title(client).map_or_else(|| "agent".to_owned(), |s| s.to_string());
        Self { name, task: None }
    }

    /// The `author` of the agent's annotations and record suggestions.
    pub fn author(&self) -> String {
        format!("agent:{}", self.name)
    }
}

/// `upsert_entry`'s input.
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
    /// Replaces the entity's timed `changes` if given.
    pub changes: Option<Vec<crate::entity::FieldChange>>,
    /// Replaces the body if given.
    pub prose: Option<String>,
    /// Source documents for this write. Refresh their `source_hashes` and
    /// drop the hashes of any listed documents that no longer exist.
    pub sources: Vec<Slug>,
    /// Reason saved with the record suggestion.
    pub note: String,
}

/// `upsert_event`, `upsert_fact` and `upsert_thread`'s input.
#[derive(Debug, Clone, PartialEq)]
pub struct RecordInput {
    pub kind: crate::story::RecordKind,
    /// `None` when creating: made from the title (a fact's statement),
    /// unique.
    pub id: Option<Slug>,
    /// Merged into the record: a key given replaces that value, `null`
    /// removes it, keys not given stay. The keys of the kind's file
    /// (`docs/design/agents/milestone-6.md`), except `id`,
    /// `provenance` and `source_hashes`; a fact's `states` maps `who` to
    /// that character's complete list of changes (`null` removes them).
    pub fields: serde_json::Map<String, serde_json::Value>,
    /// As for [`EntityInput::sources`].
    pub sources: Vec<Slug>,
    /// Reason saved with the record suggestion.
    pub note: String,
}

/// `add_annotation`'s input.
#[derive(Debug, Clone, PartialEq)]
pub struct AnnotationInput {
    pub scene: Slug,
    /// `Comment`, `Suggestion`, `Link` or `NoLink`.
    pub kind: Kind,
    /// Exact text from the document's prose. Empty for a reply.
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
    /// For a link: optional Codex field key (e.g. `"first_name"`, `"born"`).
    pub field: Option<String>,
    /// For a link to a list field such as `aliases`: the specific item value.
    pub field_value: Option<String>,
    /// For a reply: the id of the comment that starts the thread.
    pub reply_to: Option<String>,
}

/// What an agent's write did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WriteOutcome {
    Created { id: Slug, path: PathBuf },
    Updated { id: Slug, path: PathBuf },
    /// The agent's edit was saved as a record suggestion.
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

/// Keep every automatic suggestion for ID reuse and withdrawal, even when
/// only a later suggestion can supply the starting content.
struct PendingSuggestions<T> {
    earlier: Vec<RecordSuggestion>,
    compatible: Option<T>,
}

enum AutomaticUpdate<'a> {
    Unchanged,
    RefreshSources,
    Propose(&'a [RecordSuggestion]),
}

impl<T> PendingSuggestions<T> {
    fn start<'a>(&'a self, current: &'a T) -> &'a T {
        self.compatible.as_ref().unwrap_or(current)
    }

    /// Compare the merged content with the saved file first. Only a reversion
    /// of an edit we built on withdraws suggestions (docs/spec/agents.md#agent-018).
    /// Otherwise a substantive edit keeps its hashes pending, even when this
    /// call supplied only sources (docs/spec/agents.md#agent-017).
    fn after_merge(
        &self,
        project: &mut Project,
        same_content_as_saved: bool,
        saved_hashes: &SourceHashes,
        updated_hashes: &SourceHashes,
        same_as_start: impl FnOnce() -> bool,
    ) -> Result<AutomaticUpdate<'_>> {
        if same_content_as_saved {
            if self.compatible.is_some() {
                for suggestion in &self.earlier {
                    project.finish_decision(suggestion, Decision::Rejected)?;
                }
            }
            if saved_hashes == updated_hashes {
                return Ok(AutomaticUpdate::Unchanged);
            }
            return Ok(AutomaticUpdate::RefreshSources);
        }
        if same_as_start() {
            return Ok(AutomaticUpdate::Unchanged);
        }
        Ok(AutomaticUpdate::Propose(&self.earlier))
    }
}

impl Project {
    /// The agent's open automatic record suggestions for `target`, oldest first.
    fn own_record_suggestions(&self, agent: &Agent, target: &Target) -> Vec<RecordSuggestion> {
        let author = agent.author();
        self.open_record_suggestions().0.into_iter().filter(|p| p.author == author && &p.target == target && !p.extra.contains_key("explicit_review")).collect()
    }

    /// Build on the oldest suggestion made against this exact file that
    /// still parses as the target entry or story record.
    fn pending_suggestions<T>(
        &self,
        agent: &Agent,
        target: &Target,
        base: &str,
        parse: impl Fn(&str) -> Option<T>,
    ) -> PendingSuggestions<T> {
        let earlier = self.own_record_suggestions(agent, target);
        let compatible = earlier.iter().filter(|p| p.base == base).find_map(|p| parse(&p.proposed));
        PendingSuggestions { earlier, compatible }
    }

    /// Replace the agent's earlier record suggestions for the same target.
    /// Reuse the first one's id and reject the others (docs/spec/agents.md#agent-018).
    /// Return the suggestion's id and file path relative to the project root.
    fn write_record_suggestion(&mut self, agent: &Agent, draft: Draft, earlier: &[RecordSuggestion]) -> Result<(String, PathBuf)> {
        let id = match earlier.first() {
            Some(p) => p.id.clone(),
            None => self.new_record_suggestion_id(),
        };
        let suggestion = RecordSuggestion {
            status: Default::default(),
            decided_at: None,
            issue: None,
            id: id.clone(),
            author: agent.author(),
            created: now_rfc3339(),
            task: agent.task.clone(),
            note: draft.note.trim().to_owned(),
            target: draft.target,
            path: draft.path,
            base: draft.base,
            proposed: draft.proposed,
            extra: toml::Table::new(),
        };
        self.ensure_review_format()?;
        let path = RecordSuggestion::file_path(&id);
        if let Some(previous) = earlier.first() {
            let mut suggestion = suggestion;
            suggestion.issue.clone_from(&previous.issue);
            suggestion.extra.clone_from(&previous.extra);
            self.replace_suggestion(previous, &suggestion)?;
        } else {
            crate::fsutil::write_checked(&self.root().join(&path), None, &suggestion.to_toml()?)?;
        }
        for p in earlier.iter().skip(1) {
            self.finish_decision(p, Decision::Rejected)?;
        }
        Ok((id, path))
    }

    /// `p-` and six hex digits, not used by a suggestion file.
    pub(crate) fn new_record_suggestion_id(&self) -> String {
        loop {
            let id = format!("p-{}", uuid::Uuid::new_v4().simple().to_string().chars().take(6).collect::<String>());
            if !self.root().join(RecordSuggestion::file_path(&id)).exists() {
                return id;
            }
        }
    }

    fn relative(&self, path: &Path) -> PathBuf {
        path.strip_prefix(self.root()).map_or_else(|_| path.to_path_buf(), Path::to_path_buf)
    }

    fn type_list(&self) -> String {
        self.entity_types().map(|(id, _)| id.to_string()).collect::<Vec<_>>().join(", ")
    }

    fn no_type_error(&self, kind: &Slug) -> Error {
        invalid(format!(
            "there's no entity type {kind}; the types are {} (create one with upsert_entity_type)",
            self.type_list()
        ))
    }
}

/// A record suggestion to write.
struct Draft<'a> {
    target: Target,
    path: String,
    base: String,
    proposed: String,
    note: &'a str,
}

pub(crate) enum FieldError {
    /// The type has no such field.
    Unknown,
    Invalid(String),
}

fn invalid(message: impl Into<String>) -> Error {
    Error::Invalid(message.into())
}

fn no_document(id: &Slug) -> Error {
    invalid(format!("there's no scene {id}; list_structure shows the scene ids"))
}

/// A record suggestion stores a `/`-separated path relative to the project root.
fn rel_string(path: &Path) -> String {
    path.components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/")
}

mod travel;
pub use travel::TravelDeletion;
mod annotations;
mod planning;
pub use planning::{Assessment, Evidence, Reading, ReviewData};
mod entities;
mod fields;
mod findings;
mod review;
pub(crate) mod story;

pub use review::Position;
pub use findings::{IssueInput, IssueUpdate};

#[cfg(test)]
mod tests;
