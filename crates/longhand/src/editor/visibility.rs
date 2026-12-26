//! What is drawn over the prose. Hiding a layer never changes its data.

use gpui_kit::*;
use longhand_core::annotation::Kind;

use super::SceneEditor;

fn default_true() -> bool {
    true
}

/// Which marks are drawn over the prose. Clean page hides all marks while
/// keeping individual switches intact; new projects start with a clean page.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(default)]
pub struct MarkSettings {
    #[serde(default = "default_true")]
    pub clean_page: bool,
    pub hide_links: bool,
    pub hide_comments: bool,
    pub hide_highlights: bool,
    pub hide_suggestions: bool,
    pub hide_diagnostics: bool,
    pub hide_revision_marks: bool,
    pub hide_findings: bool,
    /// Hide TODO and provisional passage marks (shown by default even on a clean page).
    pub hide_draft_marks: bool,
}

impl Global for MarkSettings {}

impl MarkSettings {
    /// Default for a new project: a quiet page with marks hidden until asked for.
    pub fn quiet() -> Self {
        Self { clean_page: true, ..Default::default() }
    }
    pub fn revisions(self) -> bool {
        !self.clean_page && !self.hide_revision_marks
    }

    pub fn findings(self) -> bool {
        !self.clean_page && !self.hide_findings
    }

    pub(super) fn links(self) -> bool {
        !self.clean_page && !self.hide_links
    }

    pub(super) fn diagnostics(self) -> bool {
        !self.clean_page && !self.hide_diagnostics
    }

    pub(super) fn annotation(self, kind: &Kind) -> bool {
        match kind {
            // Draft marks and reminders stay visible even on a clean page.
            Kind::Todo | Kind::Provisional => !self.hide_draft_marks,
            Kind::NextTime => true,
            Kind::ReaderHighlight => !self.hide_highlights,
            Kind::Comment => !self.clean_page && !self.hide_comments,
            Kind::Suggestion => !self.clean_page && !self.hide_suggestions,
            Kind::NoLink | Kind::Link => !self.clean_page && !self.hide_links,
            Kind::Revision => !self.clean_page && !self.hide_revision_marks,
            Kind::Cut | Kind::SceneVersion | Kind::Other(_) => false,
        }
    }

    pub fn checked(self, command: &str) -> bool {
        match command {
            "workspace::ToggleCleanPage" => self.clean_page,
            "workspace::ToggleLinkMarks" => self.links(),
            "workspace::ToggleHighlightMarks" => !self.hide_highlights,
            "workspace::ToggleCommentMarks" => self.annotation(&Kind::Comment),
            "workspace::ToggleSuggestionMarks" => self.annotation(&Kind::Suggestion),
            "workspace::ToggleDiagnosticMarks" => self.diagnostics(),
            "workspace::ToggleRevisionMarks" => self.revisions(),
            "workspace::ToggleFindingMarks" => self.findings(),
            _ => false,
        }
    }
}

impl SceneEditor {
    pub fn set_mark_settings(&mut self, marks: MarkSettings, cx: &mut Context<Self>) {
        if self.visibility == marks {
            return;
        }
        self.visibility = marks;
        self.hide_card(cx);
        self.sync_finding_marks(cx);
        self.sync_annotation_marks(cx);
        self.sync_diagnostic_marks(cx);
        self.restyle(cx);
        cx.notify();
    }

    /// Display the prose read-only (hiding spelling/grammar diagnostics while
    /// preserving text selection, copy, and Codex entity links).
    pub fn set_read_only(&mut self, read_only: bool, cx: &mut Context<Self>) {
        if self.read_only == read_only {
            return;
        }
        if read_only && self.suggesting() && self.typed_change(true, cx).is_none() {
            self.set_suggesting(None, cx);
        }
        self.read_only = read_only;
        self.state.update(cx, |state, cx| state.set_readonly_preserving_history(read_only, cx));
        self.hide_card(cx);
        self.sync_diagnostic_marks(cx);
        self.restyle(cx);
        cx.notify();
    }

    pub(super) fn show_diagnostics(&self) -> bool {
        !self.read_only && self.visibility.diagnostics()
    }
}
