//! Spelling and grammar in the prose editor
//! (`docs/design/editor/language-tools.md`, "In the app"): Harper diagnostics
//! as squiggles, with fixes.
//!
//! With a checker set, the text is checked on a background thread after
//! typing pauses ([`CHECK_DELAY`]), and at once when the checker is set. A
//! result is dropped if the text changed while it was computed. Between
//! checks, diagnostics follow edits ([`DiagnosticLayer::edited`]), and an
//! edit that touches one removes it until the next check.
//!
//! Spelling is underlined in the error color, grammar and punctuation in the
//! warning color, style in the info color; the hover card names the kind,
//! so color is never the only signal. Each diagnostic is also a mark
//! ([`MarkLayer::Diagnostics`]) for the gutter and the overview ruler.
//!
//! Commands: next and previous diagnostic, fix the one at the cursor (a
//! picker of its fixes), dictionary and lexicon additions, and ignoring a rule.

use std::ops::Range;
use std::sync::Arc;
use std::time::Duration;

use gpui_kit::component::input::TextDecoration;
use gpui_kit::component::theme::Theme;
use gpui_kit::*;
use longhand_core::language::{Checker, Diagnostic, DiagnosticKind};

use super::ProseEditor;
use super::links::Target;
use super::marks::{Mark, MarkKind, MarkLayer};

pub(crate) const HERE: &str = "Hide this issue only here until you change or remove the marked text.";
pub(crate) const DICTIONARY: &str = "Accept this spelling throughout the project without creating a Codex entry.";
pub(crate) const LEXICON: &str = "Open a new Language entry in the Codex. Save it to record this word and accept its spelling throughout the project.";
pub(crate) const PROJECT: &str = "Ignore this rule wherever the same wording appears in this project.";

mod card;
mod commands;
#[cfg(test)]
mod tests;

actions!(
    scene_editor,
    [
        /// Move to the next spelling or grammar issue.
        NextDiagnostic,
        /// Move to the previous spelling or grammar issue.
        PreviousDiagnostic,
        /// Pick a fix for the spelling or grammar issue at the cursor.
        FixDiagnostic,
        /// Accept the word at the cursor as spelled right in this project.
        AddWordToDictionary,
        /// Add the word at the cursor to a Language entry's lexicon.
        AddWordToLanguageLexicon,
        /// Ignore the grammar or style issue at the cursor in this project.
        IgnoreDiagnostic,
        /// Hide this issue only here until you change or remove the marked text.
        IgnoreHere,
    ]
);

/// How long typing must pause before the text is checked again.
pub(super) const CHECK_DELAY: Duration = Duration::from_millis(500);

/// Checks text: the [`Checker`], or a stand-in in tests.
pub(crate) trait Lint: Send + Sync {
    fn check(&self, text: &str) -> Vec<Diagnostic>;
}

impl Lint for Checker {
    fn check(&self, text: &str) -> Vec<Diagnostic> {
        Checker::check(self, text)
    }
}

#[derive(Default)]
pub(super) struct DiagnosticLayer {
    lint: Option<Arc<dyn Lint>>,
    /// Sorted by start; ranges refer to the editor's current text.
    pub(super) diagnostics: Vec<Diagnostic>,
    raw: Vec<Diagnostic>,
    /// Whether the project has at least one Language entry with a lexicon field.
    pub(super) has_languages: bool,
    /// Bumped by every edit and every new checker: a check started at an
    /// older generation is out of date.
    pub(super) generation: u64,
    /// The pending or running check.
    task: Option<Task<()>>,
    completed: Option<u64>,
}

impl DiagnosticLayer {
    /// `range` (before the edit) was replaced by `new_len` bytes. Diagnostics
    /// after it move; those it touches, edges included, are dropped.
    pub(super) fn edited(&mut self, range: Range<usize>, new_len: usize) {
        self.generation += 1;
        self.raw.clear();
        if self.diagnostics.is_empty() {
            return;
        }
        let shift = |offset: usize| offset - (range.end - range.start) + new_len;
        let touches = |r: &Range<usize>| r.start <= range.end && range.start <= r.end;
        self.diagnostics.retain_mut(|d| {
            if touches(&d.range) || d.fixes.iter().any(|f| touches(&f.range)) {
                return false;
            }
            for r in std::iter::once(&mut d.range).chain(d.fixes.iter_mut().map(|f| &mut f.range)) {
                if r.start >= range.end {
                    *r = shift(r.start)..shift(r.end);
                }
            }
            true
        });
    }

    /// Squiggles under the diagnostics.
    pub(super) fn decorations(&self, theme: &Theme) -> Vec<TextDecoration> {
        self.diagnostics.iter().map(|d| TextDecoration::new(d.range.clone(), squiggle(d.kind, theme))).collect()
    }

    fn marks(&self) -> Vec<Mark> {
        let kind = |d: &Diagnostic| match d.kind {
            DiagnosticKind::Spelling => MarkKind::Spelling,
            DiagnosticKind::Grammar | DiagnosticKind::Punctuation | DiagnosticKind::Style | DiagnosticKind::Other => {
                MarkKind::Grammar
            }
        };
        self.diagnostics.iter().map(|d| Mark { range: d.range.clone(), kind: kind(d) }).collect()
    }

    /// The diagnostic whose range holds `offset`, counting both edges; where
    /// two touch, the one starting at `offset`.
    pub(super) fn index_at(&self, offset: usize) -> Option<usize> {
        let holds = |d: &Diagnostic| d.range.start <= offset && offset <= d.range.end;
        let starting = self.diagnostics.iter().position(|d| d.range.start == offset);
        starting.or_else(|| self.diagnostics.iter().position(holds))
    }
}

fn squiggle(kind: DiagnosticKind, theme: &Theme) -> HighlightStyle {
    HighlightStyle {
        underline: Some(UnderlineStyle { thickness: px(1.5), color: Some(kind_color(kind, theme)), wavy: kind == DiagnosticKind::Spelling }),
        ..Default::default()
    }
}

fn kind_color(kind: DiagnosticKind, theme: &Theme) -> Hsla {
    match kind {
        DiagnosticKind::Spelling => theme.danger,
        DiagnosticKind::Grammar | DiagnosticKind::Punctuation => theme.blue,
        DiagnosticKind::Style | DiagnosticKind::Other => theme.info,
    }
}

pub(crate) fn kind_label(kind: DiagnosticKind) -> &'static str {
    match kind {
        DiagnosticKind::Spelling => "Spelling",
        DiagnosticKind::Grammar => "Grammar",
        DiagnosticKind::Punctuation => "Punctuation",
        DiagnosticKind::Style => "Style",
        DiagnosticKind::Other => "Language",
    }
}

/// Diagnostics as a checker returned them, made safe for `text`: ranges in
/// the text and on char boundaries, sorted by start.
pub(crate) fn validated(mut diagnostics: Vec<Diagnostic>, text: &str) -> Vec<Diagnostic> {
    let valid =
        |r: &Range<usize>| r.start <= r.end && r.end <= text.len() && text.is_char_boundary(r.start) && text.is_char_boundary(r.end);
    diagnostics.retain_mut(|d| {
        d.fixes.retain(|f| valid(&f.range));
        valid(&d.range) && !d.range.is_empty()
    });
    diagnostics.sort_by_key(|d| (d.range.start, d.range.end));
    diagnostics
}

/// The word around `offset`: letters, digits and inner apostrophes.
pub(super) fn word_at(text: &str, offset: usize) -> Option<Range<usize>> {
    let is_word = |c: char| c.is_alphanumeric() || c == '\'' || c == '’';
    let offset = offset.min(text.len());
    let (before, after) = text.split_at_checked(offset)?;
    let start = before.char_indices().rev().take_while(|(_, c)| is_word(*c)).last().map_or(offset, |(i, _)| i);
    let end = after.char_indices().find(|(_, c)| !is_word(*c)).map_or(text.len(), |(i, _)| offset + i);
    let around = text.get(start..end)?;
    let word = around.trim_matches(|c| c == '\'' || c == '’');
    if word.is_empty() {
        return None;
    }
    let start = start + around.find(word)?;
    Some(start..start + word.len())
}

impl ProseEditor {
    // ---- Checking ---------------------------------------------------------

    /// Check the text with `checker` from now on; `None` turns checking off.
    /// Tell the editor whether the project has Language entries with a lexicon.
    pub fn set_has_languages(&mut self, has: bool) {
        self.diagnostics.has_languages = has;
    }

    pub fn set_checker(&mut self, checker: Option<Arc<Checker>>, cx: &mut Context<Self>) {
        self.set_lint(checker.map(|c| -> Arc<dyn Lint> { c }), cx);
    }

    pub(super) fn set_lint(&mut self, lint: Option<Arc<dyn Lint>>, cx: &mut Context<Self>) {
        let same = match (&self.diagnostics.lint, &lint) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        };
        if same {
            return;
        }
        let layer = &mut self.diagnostics;
        layer.generation += 1;
        layer.task = None;
        let checking = lint.is_some();
        layer.lint = lint;
        if !checking {
            self.diagnostics.raw.clear();
            self.set_diagnostics(Vec::new(), cx);
        } else {
            // Keep the old diagnostics on screen until the new ones arrive.
            self.schedule_check(Duration::ZERO, cx);
        }
    }

    /// With a checker set, a number that changes whenever a checker is set
    /// or the text is edited.
    #[cfg(test)]
    pub fn checking(&self) -> Option<u64> {
        self.diagnostics.lint.as_ref().map(|_| self.diagnostics.generation)
    }

    /// Called after every change of the text: check again once typing
    /// pauses, and show the diagnostics where edits moved them meanwhile.
    pub(super) fn diagnostics_text_changed(&mut self, cx: &mut Context<Self>) {
        if self.diagnostics.lint.is_none() {
            return;
        }
        self.sync_diagnostic_marks(cx);
        self.schedule_check(CHECK_DELAY, cx);
    }

    pub(super) fn sync_diagnostic_marks(&mut self, cx: &mut Context<Self>) {
        let marks = if self.show_diagnostics() { self.diagnostics.marks() } else { Vec::new() };
        self.set_marks(MarkLayer::Diagnostics, marks, cx);
    }

    /// After `delay`, check the text on the background executor. Replaces
    /// any check pending or running.
    fn schedule_check(&mut self, delay: Duration, cx: &mut Context<Self>) {
        self.diagnostics.task = Some(cx.spawn(async move |this, cx| {
            if !delay.is_zero() {
                cx.background_executor().timer(delay).await;
            }
            let Ok(Some((lint, text, generation))) = this.update(cx, |this, _| {
                let layer = &this.diagnostics;
                layer.lint.clone().map(|lint| (lint, this.text.clone(), layer.generation))
            }) else {
                return;
            };
            let (text, found) = cx
                .background_spawn(async move {
                    let found = lint.check(&text);
                    (text, found)
                })
                .await;
            this.update(cx, |this, cx| this.check_finished(generation, &text, found, cx)).ok();
        }));
    }

    /// A check of `text`, started at `generation`, found `found`: show it,
    /// unless the text or the checker changed since.
    pub(super) fn check_finished(&mut self, generation: u64, text: &str, found: Vec<Diagnostic>, cx: &mut Context<Self>) {
        if self.diagnostics.generation != generation || self.text != text {
            return;
        }
        self.diagnostics.raw = validated(found, &self.text);
        self.diagnostics.completed = Some(generation);
        cx.emit(super::ProseEditorEvent::DiagnosticsChanged);
        self.filter_diagnostics(cx);
    }

    pub(crate) fn edit_field_decisions(&mut self, key: &str, event: &super::InputEditsEvent) {
        let slot = longhand_core::review::TextSlot::Field(key.to_owned());
        let notes = &mut self.annotations.annotations;
        if !notes.has_ignored_slot(&slot) { return; }
        for (edit, after) in event.edits() {
            notes.edit_ignored_slot(&slot, &(edit.start_byte..edit.old_end_byte), edit.new_end_byte - edit.start_byte);
            notes.check_ignored(&slot, &after.to_string());
        }
    }

    pub(crate) fn set_ignored(&mut self, decisions: Vec<longhand_core::annotation::Ignored>, cx: &mut Context<Self>) {
        self.annotations.annotations.replace_ignored(decisions);
        self.filter_diagnostics(cx);
    }

    pub(super) fn filter_diagnostics(&mut self, cx: &mut Context<Self>) {
        let found = self.diagnostics.raw.iter().filter(|d| !self.annotations().ignored().iter().any(|i|
            i.matches(&longhand_core::review::TextSlot::Notes, &self.text, d))).cloned().collect();
        self.set_diagnostics(found, cx);
    }

    fn set_diagnostics(&mut self, diagnostics: Vec<Diagnostic>, cx: &mut Context<Self>) {
        if diagnostics == self.diagnostics.diagnostics {
            return;
        }
        self.diagnostics.diagnostics = diagnostics;
        self.sync_diagnostic_marks(cx);
        self.restyle(cx);
        // A card shown for a diagnostic follows it, or goes with it.
        if let Some(Target::Diagnostic { range, .. }) = self.shown_card().cloned() {
            match self.diagnostics.diagnostics.iter().position(|d| d.range == range) {
                Some(index) => self.show_card(Target::Diagnostic { range, index }, cx),
                None => self.hide_card(cx),
            }
        }
        cx.notify();
    }

    pub(crate) fn current_diagnostics(&self, checker: &Arc<Checker>) -> Option<&[Diagnostic]> {
        let lint: Arc<dyn Lint> = checker.clone();
        let layer = &self.diagnostics;
        (layer.completed == Some(layer.generation) && layer.lint.as_ref().is_some_and(|l| Arc::ptr_eq(l, &lint))).then_some(&layer.raw)
    }

    /// The current diagnostics, sorted by start.
    pub fn diagnostics(&self) -> &[Diagnostic] {
        &self.diagnostics.diagnostics
    }
}
