//! Per-project UI state: `~/.local/state/longhand/<project-uuid>/ui.toml`.
//!
//! Losing this file is harmless
//! (`docs/design/project-layout.md#outside-the-project-xdg`): it only lets
//! Longhand reopen the last scene with the cursor where the writer left it.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UiState {
    /// The scene that was open. Kept for UI state written before `item`.
    pub scene: Option<String>,
    /// The item that was open, as a binder id (`scene:dockside`, `entity:mara-voss`).
    pub item: Option<String>,
    /// The item in the other pane, with two side by side.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub beside: Option<String>,
    /// `item` is in the pane on the right.
    pub lead_right: bool,
    /// How much of the two panes' width the left one has, once the writer has
    /// dragged the line between them.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pane_split: Option<f32>,
    /// Cursor in that item's prose, as a byte offset into its Markdown.
    pub cursor: usize,
    /// Where the cursor was in each document with prose, by binder id; one
    /// that was at the start isn't listed.
    pub cursors: std::collections::BTreeMap<String, usize>,
    /// Editor view: `source`, `preview` or `rendered`.
    pub view: Option<String>,
    pub hide_binder: bool,
    pub hide_inspector: bool,
    /// The binder lists the Codex's empty types too.
    pub show_empty_types: bool,
    /// More is open in the inspector's scene form.
    pub show_more_fields: bool,
    /// The bottom panel (Review, Diagnostics) is shown; hidden by default.
    pub show_bottom_panel: bool,
    /// How wide the binder and the inspector and how tall the bottom panel
    /// are, in pixels, once the writer has dragged them.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub binder_width: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub inspector_width: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bottom_height: Option<f32>,
    /// How large prose is drawn, in percent, if not 100 (`crate::zoom`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub zoom: Option<u16>,
    /// The bottom panel's tab: `review`, `diagnostics`, `history` or `search`.
    pub bottom_tab: Option<String>,
    /// History's scope: `document` or `project`.
    pub history_scope: Option<String>,
    /// Command names, most recently run first.
    pub recent_commands: Vec<String>,
    /// The type of the entry made last, by id.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_type: Option<String>,
    /// Binder ids (`scene:dockside`) of recently opened items, most recent first.
    pub recent: Vec<String>,
    /// What each story view remembers (order, lanes, position), by view key
    /// (`timeline`, `knowledge`, `threads`, `findings`).
    pub views: std::collections::BTreeMap<String, toml::Table>,
    /// The view the Story document showed last (`timeline`, `findings`…).
    pub story_view: Option<String>,
    /// The view of the Manuscript document shown last, by key.
    pub manuscript_view: Option<String>,
    /// Findings aren't marked in the prose.
    pub hide_findings: bool,
    /// The active revision pass's id (`docs/design/revision-tools.md`).
    pub revision_pass: Option<String>,
    /// Revision marks are hidden.
    pub hide_revision_marks: bool,
    /// The writing session in progress, a `stats/sessions.jsonl` line not
    /// written yet (`docs/design/editor/writing-aids.md`).
    pub session: Option<longhand_core::stats::Session>,
    /// What the Export dialog had chosen, and where it last exported.
    #[serde(skip_serializing_if = "ExportState::is_default")]
    pub export: ExportState,
    /// Find in Project's options and scope.
    #[serde(skip_serializing_if = "SearchUiState::is_default")]
    pub search: SearchUiState,
}

/// Find in Project's options and scope, kept between sessions
/// (`docs/design/editor/find-replace.md`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SearchUiState {
    pub options: longhand_core::search::Options,
    pub scope: longhand_core::search::Scope,
}

impl SearchUiState {
    fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

/// The Export dialog's choices, remembered per project
/// (`docs/design/import-export/export.md`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ExportState {
    /// The folder exported to last; the project's `exports/` at first.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub folder: Option<PathBuf>,
    /// The format, by its extension (`docx`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub format: Option<String>,
    /// A PDF's layout: `book` or `manuscript`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pdf_layout: Option<String>,
    /// A book PDF's trim: `digest` or `a5`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub trim: Option<String>,
    /// The project archive includes the history.
    pub archive_history: bool,
}

impl ExportState {
    pub fn is_default(&self) -> bool {
        self == &Self::default()
    }
}

/// Longhand's state folder: `~/.local/state/longhand` (`$XDG_STATE_HOME`).
pub fn state_dir() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|home| Path::new(&home).join(".local/state")))?;
    Some(base.join("longhand"))
}

/// Where a project's UI state lives. `None` keeps nothing (used by tests).
#[derive(Debug, Clone)]
pub struct UiStateStore {
    path: Option<PathBuf>,
}

impl UiStateStore {
    /// The default location for the project with this manifest id.
    pub fn for_project(id: uuid::Uuid) -> Self {
        Self { path: state_dir().map(|b| b.join(id.to_string()).join("ui.toml")) }
    }

    #[cfg(test)]
    pub fn none() -> Self {
        Self { path: None }
    }

    #[cfg(test)]
    pub fn at(path: PathBuf) -> Self {
        Self { path: Some(path) }
    }

    pub fn load(&self) -> UiState {
        self.path
            .as_ref()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .and_then(|text| toml::from_str(&text).ok())
            .unwrap_or_default()
    }

    /// Best effort: failing to remember the cursor must never bother the writer.
    pub fn save(&self, state: &UiState) {
        let Some(path) = &self.path else { return };
        let Ok(text) = toml::to_string(state) else { return };
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).ok();
        }
        let tmp = path.with_extension("toml.tmp");
        if std::fs::write(&tmp, text).is_ok() {
            std::fs::rename(&tmp, path).ok();
        }
    }
}
