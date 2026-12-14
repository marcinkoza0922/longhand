//! Spelling and grammar in the prose editor (`docs/design.md` §5, Language
//! tools, "In the app"): Harper diagnostics as squiggles, with fixes.
//!
//! With a checker set, the text is checked on a background thread after
//! typing pauses; between checks, diagnostics follow edits
//! ([`DiagnosticLayer::edited`]).

use std::ops::Range;
use std::sync::Arc;

use gpui_kit::component::input::TextDecoration;
use gpui_kit::component::theme::Theme;
use gpui_kit::*;
use longhand_core::language::{Checker, Diagnostic};

use super::SceneEditor;
use super::links::Target;

#[derive(Default)]
pub(super) struct DiagnosticLayer {
    pub(super) checker: Option<Arc<Checker>>,
    pub(super) diagnostics: Vec<Diagnostic>,
}

impl DiagnosticLayer {
    /// `range` (before the edit) was replaced by `new_len` bytes.
    pub(super) fn edited(&mut self, _range: Range<usize>, _new_len: usize) {}

    /// Squiggles under the diagnostics.
    pub(super) fn decorations(&self, _theme: &Theme) -> Vec<TextDecoration> {
        Vec::new()
    }
}

impl SceneEditor {
    /// The diagnostic a hover card can show at `offset` (see `links::Target`).
    pub(super) fn diagnostic_target_at(&self, _offset: usize) -> Option<Target> {
        None
    }

    /// The hover card for a diagnostic: its message, its fixes and, for a
    /// spelling mistake, "Add to dictionary".
    pub(super) fn render_diagnostic_card(&self, _index: usize, _: &Window, _: &mut Context<Self>) -> Option<AnyElement> {
        None
    }

    /// Check the text with `checker` from now on; `None` turns checking off.
    pub fn set_checker(&mut self, checker: Option<Arc<Checker>>, cx: &mut Context<Self>) {
        self.diagnostics.checker = checker;
        self.diagnostics.diagnostics.clear();
        self.restyle(cx);
    }

    /// The current diagnostics, sorted by start.
    pub fn diagnostics(&self) -> &[Diagnostic] {
        &self.diagnostics.diagnostics
    }
}
