//! Per-project UI state: `~/.local/state/longhand/<project-uuid>/ui.toml`.
//!
//! Losing it forgets local preferences and places in the novel, never prose.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

fn default_true() -> bool {
    true
}

/// Which section the left sidebar (binder) is showing.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BinderTab {
    #[default]
    Manuscript,
    Codex,
    Notes,
}

impl BinderTab {
    pub const ALL: [Self; 3] = [Self::Manuscript, Self::Codex, Self::Notes];

    pub fn key(self) -> &'static str {
        match self {
            Self::Manuscript => "manuscript",
            Self::Codex => "codex",
            Self::Notes => "notes",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Manuscript => "Manuscript",
            Self::Codex => "Codex",
            Self::Notes => "Notes",
        }
    }
}

/// Local choices shared by both draft panes. Focus mode temporarily hides both.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Toolbars {
    pub hide_formatting: bool,
    pub hide_editorial: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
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
    /// Which section of the left sidebar is open.
    pub binder_tab: BinderTab,
    pub hide_binder: bool,
    #[serde(default = "default_true")]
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
    pub toolbars: Toolbars,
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

impl Default for UiState {
    fn default() -> Self {
        Self {
            scene: None,
            item: None,
            beside: None,
            lead_right: false,
            pane_split: None,
            cursor: 0,
            cursors: Default::default(),
            scrolls: Default::default(),
            binder_tab: BinderTab::Manuscript,
            hide_binder: false,
            hide_inspector: true,
            show_bottom_panel: false,
            binder_width: None,
            inspector_width: None,
            bottom_height: None,
            bottom_tab: None,
            inspector_tab: None,
            marks: crate::editor::MarkSettings::quiet(),
            toolbars: Toolbars::default(),
            show_empty_types: false,
            show_more_fields: false,
            inspector_collapsed: Vec::new(),
            zoom: None,
            draft: Default::default(),
            history_scope: None,
            recent_commands: Vec::new(),
            last_type: None,
            recent: Vec::new(),
            views: Default::default(),
            story_view: None,
            manuscript_view: None,
            revision_pass: None,
            progress: Default::default(),
            session: None,
            export: Default::default(),
            search: Default::default(),
        }
    }
}

impl UiState {
    pub fn bottom_tab_or_default(&self) -> crate::bottom_panel::Tab {
        self.bottom_tab
            .as_deref()
            .and_then(crate::bottom_panel::Tab::from_key)
            .unwrap_or(crate::bottom_panel::Tab::Review)
    }

    pub fn inspector_tab_or_default(&self) -> crate::inspector::InspectorTab {
        self.inspector_tab
            .as_deref()
            .and_then(crate::inspector::InspectorTab::from_key)
            .unwrap_or_default()
    }
}

/// Find in Project's options, areas and toggles, kept between sessions
/// (`docs/design/editor/find-replace.md`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SearchUiState {
    pub options: longhand_core::search::Options,
    pub areas: longhand_core::search::SearchIn,
    pub show_replace: bool,
    pub entire_project: bool,
}

impl Default for SearchUiState {
    fn default() -> Self {
        Self {
            options: longhand_core::search::Options::default(),
            areas: longhand_core::search::SearchIn::default(),
            show_replace: false,
            entire_project: true,
        }
    }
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
