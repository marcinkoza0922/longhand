//! What the selected prose can be used for. The menu bar and context menu
//! only need the flags. Commands read the live selection again on dispatch.

use std::ops::Range;

use gpui_kit::{App, Global};

use super::SceneEditor;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct ProseSelection {
    pub scene: bool,
    pub comment: bool,
    pub entry:bool,
    pub insertion:bool,
    pub highlight: bool,
    pub nonblank: bool,
    pub codex_entry: bool,
    pub web_address: bool,
}

impl Global for ProseSelection {}

impl ProseSelection {
    pub fn shown(cx: &App) -> Self {
        cx.try_global::<Self>().copied().unwrap_or_default()
    }

    pub fn lacks(self, command: &str) -> Option<&'static str> {
        match command {
            "scene_editor::ToggleHighlight" | "scene_editor::ChooseHighlightColor" if !self.highlight => {
                Some("in a scene")
            }
            "scene_editor::AddComment" if !self.comment && !self.entry => {
                Some("on a word or selection in a scene")
            }
            "scene_editor::AddSuggestion" if !self.scene && !self.entry && !self.insertion => Some("in a scene or Codex entry"),
            "workspace::MoveToCuts" if !self.scene || !self.nonblank => Some("with prose selected in a scene"),
            "workspace::SendSelectionToNotes" if !self.nonblank => Some("with prose selected"),
            "scene_editor::OpenInBrowser" | "scene_editor::CopyWebAddress" | "scene_editor::EditWebAddress" if !self.web_address => Some("with the cursor or one selection inside a web link in Notes or Research"),
            "scene_editor::GoToEntity" | "scene_editor::DontLinkHere" if !self.codex_entry => Some("on a linked name"),
            _ => None,
        }
    }
}

impl SceneEditor {
    pub(crate) fn comment_range(&self, cx: &App) -> Option<Range<usize>> {
        if !self.annotations.enabled() || self.read_only {
            return None;
        }
        let range = self.passage_range(cx);
        let range = if range.is_empty() {
            super::diagnostics::word_at(&self.text, range.start)?
        } else {
            range
        };
        (!self.text.get(range.clone())?.trim().is_empty()).then_some(range)
    }

    /// For the context menu, and for the workspace when the prose has focus.
    pub(crate) fn selected_prose(&self, cx: &App) -> ProseSelection {
        let web_address = self.web_target(None, cx).is_some();
        let comment = self.comment_range(cx).is_some();
        let highlight = self.can_highlight();
        let codex_entry = self.target_at(self.selection(cx).start).is_some_and(|t| t.is_name());
        let Some(text) = self.text.get(self.passage_range(cx)).filter(|t| !t.is_empty()) else {
            return ProseSelection { web_address, comment, insertion:self.annotations.enabled(), highlight, codex_entry, ..ProseSelection::default() };
        };
        ProseSelection { web_address, comment, highlight, entry:false,insertion:false, scene: self.annotations.enabled(), nonblank: !text.trim().is_empty(), codex_entry }
    }

    /// Quote what was highlighted, omitting the formatting hidden by this
    /// view. The anchor and editable replacement keep the source bytes.
    pub(crate) fn quote(&self, range: Range<usize>) -> Option<String> {
        let mut start = range.start;
        let mut quote = String::new();
        for token in self.hidden.iter().filter(|t| range.start <= t.start && t.end <= range.end) {
            quote.push_str(self.text.get(start..token.start)?);
            start = token.end;
        }
        quote.push_str(self.text.get(start..range.end)?);
        Some(quote)
    }
}
