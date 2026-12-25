//! Which of the editor's commands have something to act on where the cursor
//! is, for the command palette (`docs/design/ui/keymaps.md`), which dims the
//! others and says what they need.

use gpui_kit::App;

use super::SceneEditor;
use super::annotations::{is_comment_thread, is_deletable, is_link_override};
use super::diagnostics::word_at;

impl SceneEditor {
    /// What the command `name` needs and hasn't, as an ending to "It works
    /// …" ("on a comment"); `None` if it can run, or isn't the editor's.
    pub fn lacks(&self, name: &str, cx: &App) -> Option<&'static str> {
        let at = self.selection(cx).start;
        let issues = &self.diagnostics.diagnostics;
        let (has, needs) = match name {
            "scene_editor::ResolveComment" => {
                (self.annotation_for_command(is_comment_thread, cx).is_some(), "on a comment in a scene")
            }
            "scene_editor::ApplySuggestion" | "scene_editor::RejectSuggestion" => {
                (self.suggestion_or_mark(cx).is_some(), "on a suggestion in a scene")
            }
            "scene_editor::DeleteAnnotation" => {
                (self.annotation_for_command(is_deletable, cx).is_some(), "on a comment or suggestion in a scene")
            }
            "scene_editor::RemoveLinkOverride" => {
                (self.annotation_for_command(is_link_override, cx).is_some(), "on a name whose link you changed")
            }
            "scene_editor::NextAnnotation" | "scene_editor::PreviousAnnotation" => {
                (self.has_open_notes(), "in a scene with open comments or suggestions")
            }
            "scene_editor::LinkSelectionToEntity" | "scene_editor::DontLinkHere" => {
                let links = self.annotations.enabled() && self.entity_cards().is_some();
                (links && self.link_override_range(cx).is_some(), "on a name in a scene")
            }
            "scene_editor::AddToCodex" | "scene_editor::AddAlias" => {
                (self.name_for_codex(cx).is_some(), "on a name that isn't in the Codex yet")
            }
            "scene_editor::GoToEntity" | "scene_editor::GoToEntityToSide" => (self.target_at(at).is_some_and(|t| t.is_name()), "on a linked name"),
            "scene_editor::NextRevisionMark" | "scene_editor::PreviousRevisionMark" => {
                (self.has_marks_to_visit(), "in a scene with revision marks")
            }
            "scene_editor::AcceptRevisionMark" | "scene_editor::RevertRevisionMark" => {
                (self.mark_for_command(cx).is_some(), "on a revision mark")
            }
            "scene_editor::NextDiagnostic" | "scene_editor::PreviousDiagnostic" => {
                (!issues.is_empty(), "where there are spelling or grammar issues")
            }
            "scene_editor::FixDiagnostic" => {
                (self.diagnostics.index_at(at).is_some(), "on a spelling or grammar issue")
            }
            "scene_editor::TurnDiagnosticsIntoSuggestions" => {
                let fixable = issues.iter().any(|issue| !issue.fixes.is_empty());
                (self.annotations.enabled() && fixable, "in a scene with spelling or grammar issues")
            }
            "scene_editor::AddWordToDictionary" | "scene_editor::AddWordToLanguageLexicon" => {
                let word = self.diagnostics.index_at(at).is_some() || word_at(&self.text, at).is_some();
                (word, "on a word")
            }
            "scene_editor::IgnoreDiagnostic" => {
                let ignorable = self
                    .diagnostics
                    .index_at(at)
                    .and_then(|ix| self.diagnostics.diagnostics.get(ix))
                    .is_some_and(|d| d.kind != longhand_core::language::DiagnosticKind::Spelling && !d.rule.is_empty());
                (ignorable, "on a grammar or style issue")
            }
            _ => return None,
        };
        (!has).then_some(needs)
    }
}
