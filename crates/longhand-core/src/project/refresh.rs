//! Picking up changes made to the project folder by someone else: an
//! agent, a text editor, git (`docs/design.md` §4, Conflicts).

use std::collections::BTreeSet;

use crate::{Project, Slug};

/// What [`Project::refresh`] found changed on disk. Each set holds ids that
/// were added, changed or removed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ExternalChanges {
    /// Scene files (frontmatter or prose).
    pub scenes: BTreeSet<Slug>,
    /// Scenes whose annotations file changed.
    pub annotations: BTreeSet<Slug>,
    pub entities: BTreeSet<Slug>,
    pub entity_types: BTreeSet<Slug>,
    /// `manuscript/structure.toml`.
    pub structure: bool,
    /// `longhand.toml`.
    pub manifest: bool,
    /// Anything under `proposals/`.
    pub proposals: bool,
}

impl ExternalChanges {
    pub fn is_empty(&self) -> bool {
        self == &Self::default()
    }
}

impl Project {
    /// Re-read every project file whose content differs from what Longhand
    /// last read or wrote, replacing what's in memory, and say what
    /// changed. Longhand's own writes don't count. Files that no longer
    /// parse are reported in [`Self::problems`] and the old version is
    /// kept in memory.
    ///
    /// The app calls this when the folder watcher fires; the MCP server
    /// before every tool call. Neither has unsaved state in `Project`: the
    /// app compares the result with its open editor (`docs/design.md` §4).
    pub fn refresh(&mut self) -> ExternalChanges {
        // Placeholder until milestone 5's external changes land: callers
        // (the MCP server) may already call it.
        ExternalChanges::default()
    }
}
