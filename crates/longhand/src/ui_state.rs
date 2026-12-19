//! Per-project UI state: `~/.local/state/longhand/<project-uuid>/ui.toml`.
//!
//! Losing it forgets local preferences and places in the novel, never prose.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// Older UI state describes the Reviewing layout and keeps its original keys.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Layout {
    Writing,
    #[default]
    Reviewing,
}

impl gpui_kit::Global for Layout {}

impl Layout {
    pub fn other(self) -> Self {
        match self {
            Self::Writing => Self::Reviewing,
            Self::Reviewing => Self::Writing,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Writing => "Writing",
            Self::Reviewing => "Reviewing",
        }
    }

    pub fn initial(self) -> LayoutState {
        match self {
            Self::Writing => LayoutState {
                hide_inspector: true,
                marks: crate::editor::MarkSettings { clean_page: true, ..Default::default() },
                ..Default::default()
            },
            Self::Reviewing => LayoutState::default(),
        }
    }
}

/// Empty values follow the writer's Appearance settings, including later changes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Spacing {
    pub measure: Option<f32>,
    pub line_height: Option<f32>,
    pub paragraph_spacing: Option<f32>,
}

impl gpui_kit::Global for Spacing {}

impl Spacing {
    pub fn get(cx: &gpui_kit::App) -> Self {
        cx.try_global::<Self>().copied().unwrap_or_default()
    }
}

/// What changes with the layout. Documents and the split between them stay.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LayoutState {
    pub hide_binder: bool,
    pub hide_inspector: bool,
    pub show_bottom_panel: bool,
    pub binder_width: Option<f32>,
    pub inspector_width: Option<f32>,
    pub bottom_height: Option<f32>,
    pub bottom_tab: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub inspector_tab: Option<String>,
    #[serde(flatten)]
    pub marks: crate::editor::MarkSettings,
    pub spacing: Spacing,
}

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
    /// Exact vertical scroll offset (`<= 0.0`) in each prose document, by
    /// binder id; documents at the top aren't listed.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub scrolls: std::collections::BTreeMap<String, f32>,
    pub layout: Layout,
    #[serde(flatten)]
    pub current: LayoutState,
    pub other_layout: Option<LayoutState>,
    /// The binder lists the Codex's empty types too.
    pub show_empty_types: bool,
    /// More is open in the inspector's scene form.
    pub show_more_fields: bool,
    /// Inspector section collapse overrides (`"key"` collapsed, `"+key"` expanded).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub inspector_collapsed: Vec<String>,
    /// How large prose is drawn, in percent, if not 100 (`crate::zoom`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub zoom: Option<u16>,
    pub draft: crate::editor::draft::Screen,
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
    /// The active revision pass's id (`docs/design/revision-tools.md`).
    pub revision_pass: Option<String>,
    pub progress: crate::progress::revision::Settings,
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
    pub submission: Option<ExportPreset>,
    pub beta: Option<ExportPreset>,
}

/// No destination, name or contact text travels with these choices.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExportPreset {
    pub format: String,
    pub layout: String,
    pub trim: String,
    pub draft: bool,
    pub highlights: bool,
    pub contact: bool,
    pub page: crate::config::PageConfig,
    pub font: crate::config::FontConfig,
    pub min_status: Option<longhand_core::scene::SceneStatus>,
    pub chapters: String,
    pub limit: String,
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
    last_written: std::rc::Rc<std::cell::RefCell<Option<String>>>,
}

impl UiStateStore {
    pub fn is_none(&self) -> bool {
        self.path.is_none()
    }

    pub fn backup_path(&self) -> Option<PathBuf> {
        self.path.as_ref().map(|path| path.with_file_name("backups.toml"))
    }

    /// The default location for the project with this manifest id.
    pub fn for_project(id: uuid::Uuid) -> Self {
        Self { path: state_dir().map(|b| b.join(id.to_string()).join("ui.toml")), last_written: Default::default() }
    }

    #[cfg(test)]
    pub fn none() -> Self {
        Self { path: None, last_written: Default::default() }
    }

    #[cfg(test)]
    pub fn at(path: PathBuf) -> Self {
        Self { path: Some(path), last_written: Default::default() }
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
        if self.last_written.borrow().as_deref() == Some(text.as_str()) {
            return;
        }
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).ok();
        }
        let tmp = path.with_extension("toml.tmp");
        if std::fs::write(&tmp, &text).is_ok() && std::fs::rename(&tmp, path).is_ok() {
            *self.last_written.borrow_mut() = Some(text);
        }
    }
}
