//! Spelling and grammar in the prose editor (`docs/design.md` §5, Language
//! tools, "In the app"): Harper diagnostics as squiggles, with fixes.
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
//! picker of its fixes), add the word at the cursor to the dictionary, and
//! turn every fixable diagnostic into a `suggestion` annotation.

use std::ops::Range;
use std::sync::Arc;
use std::time::Duration;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::TextDecoration;
use gpui_kit::component::theme::Theme;
use gpui_kit::component::{ActiveTheme as _, Sizable as _, StyledExt as _, h_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::annotation::{AUTHOR_HARPER, Annotation, Kind};
use longhand_core::format::Edit;
use longhand_core::language::{Checker, Diagnostic, DiagnosticKind, Fix};

use super::SceneEditor;
use super::SceneEditorEvent;
use super::links::Target;
use super::marks::{Mark, MarkKind, MarkLayer};
use crate::picker::{Picker, PickerItem};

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
        /// Add a suggestion annotation for every issue that has a fix.
        TurnDiagnosticsIntoSuggestions,
    ]
);

/// How long typing must pause before the text is checked again.
pub(super) const CHECK_DELAY: Duration = Duration::from_millis(500);
/// Fixes shown on a card; the picker (`FixDiagnostic`) lists them all.
const CARD_FIXES: usize = 4;

/// Checks text: the [`Checker`], or a stand-in in tests.
pub(super) trait Lint: Send + Sync {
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
    /// Bumped by every edit and every new checker: a check started at an
    /// older generation is out of date.
    pub(super) generation: u64,
    /// The pending or running check.
    task: Option<Task<()>>,
}

impl DiagnosticLayer {
    /// `range` (before the edit) was replaced by `new_len` bytes. Diagnostics
    /// after it move; those it touches, edges included, are dropped.
    pub(super) fn edited(&mut self, range: Range<usize>, new_len: usize) {
        self.generation += 1;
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
            _ => MarkKind::Grammar,
        };
        self.diagnostics.iter().map(|d| Mark { range: d.range.clone(), kind: kind(d) }).collect()
    }

    /// The diagnostic whose range holds `offset`, counting both edges; where
    /// two touch, the one starting at `offset`.
    fn index_at(&self, offset: usize) -> Option<usize> {
        let holds = |d: &Diagnostic| d.range.start <= offset && offset <= d.range.end;
        let starting = self.diagnostics.iter().position(|d| d.range.start == offset);
        starting.or_else(|| self.diagnostics.iter().position(holds))
    }
}

fn squiggle(kind: DiagnosticKind, theme: &Theme) -> HighlightStyle {
    HighlightStyle {
        underline: Some(UnderlineStyle { thickness: px(1.5), color: Some(kind_color(kind, theme)), wavy: true }),
        ..Default::default()
    }
}

fn kind_color(kind: DiagnosticKind, theme: &Theme) -> Hsla {
    match kind {
        DiagnosticKind::Spelling => theme.danger,
        DiagnosticKind::Grammar | DiagnosticKind::Punctuation => theme.warning,
        DiagnosticKind::Style | DiagnosticKind::Other => theme.info,
    }
}

fn kind_label(kind: DiagnosticKind) -> &'static str {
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
fn validated(mut diagnostics: Vec<Diagnostic>, text: &str) -> Vec<Diagnostic> {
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
fn word_at(text: &str, offset: usize) -> Option<Range<usize>> {
    let is_word = |c: char| c.is_alphanumeric() || c == '\'' || c == '’';
    let offset = offset.min(text.len());
    if !text.is_char_boundary(offset) {
        return None;
    }
    let start = text[..offset].char_indices().rev().take_while(|(_, c)| is_word(*c)).last().map_or(offset, |(i, _)| i);
    let end = text[offset..].char_indices().find(|(_, c)| !is_word(*c)).map_or(text.len(), |(i, _)| offset + i);
    let word = text[start..end].trim_matches(|c| c == '\'' || c == '’');
    if word.is_empty() {
        return None;
    }
    let start = start + text[start..end].find(word)?;
    Some(start..start + word.len())
}

/// What the fix picker offers.
#[derive(Clone)]
enum Choice {
    Fix(Fix),
    AddToDictionary(String),
}

impl SceneEditor {
    // ---- Checking ---------------------------------------------------------

    /// Check the text with `checker` from now on; `None` turns checking off.
    pub fn set_checker(&mut self, checker: Option<Arc<Checker>>, cx: &mut Context<Self>) {
        let lint = checker.map(|c| c as Arc<dyn Lint>);
        #[cfg(debug_assertions)]
        let lint = lint.map(debug_lint);
        self.set_lint(lint, cx);
    }

    pub(super) fn set_lint(&mut self, lint: Option<Arc<dyn Lint>>, cx: &mut Context<Self>) {
        let layer = &mut self.diagnostics;
        layer.generation += 1;
        layer.task = None;
        let checking = lint.is_some();
        layer.lint = lint;
        if !checking {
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
        let marks = self.diagnostics.marks();
        self.set_marks(MarkLayer::Diagnostics, marks, cx);
        self.schedule_check(CHECK_DELAY, cx);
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
            let _ = this.update(cx, |this, cx| this.check_finished(generation, &text, found, cx));
        }));
    }

    /// A check of `text`, started at `generation`, found `found`: show it,
    /// unless the text or the checker changed since.
    pub(super) fn check_finished(&mut self, generation: u64, text: &str, found: Vec<Diagnostic>, cx: &mut Context<Self>) {
        if self.diagnostics.generation != generation || self.text != text {
            return;
        }
        let found = validated(found, &self.text);
        self.set_diagnostics(found, cx);
    }

    fn set_diagnostics(&mut self, diagnostics: Vec<Diagnostic>, cx: &mut Context<Self>) {
        if diagnostics == self.diagnostics.diagnostics {
            return;
        }
        self.diagnostics.diagnostics = diagnostics;
        let marks = self.diagnostics.marks();
        self.set_marks(MarkLayer::Diagnostics, marks, cx);
        self.restyle(cx);
        // A card shown for a diagnostic follows it, or goes with it.
        if let Some(Target::Diagnostic { range, .. }) = self.card_target().cloned() {
            match self.diagnostics.diagnostics.iter().position(|d| d.range == range) {
                Some(index) => self.show_card(Target::Diagnostic { range, index }, cx),
                None => self.hide_card(cx),
            }
        }
        cx.notify();
    }

    /// The current diagnostics, sorted by start.
    pub fn diagnostics(&self) -> &[Diagnostic] {
        &self.diagnostics.diagnostics
    }

    // ---- Hover card ---------------------------------------------------------

    /// The diagnostic a hover card can show at `offset` (see `links::Target`).
    pub(super) fn diagnostic_target_at(&self, offset: usize) -> Option<Target> {
        let index = self.diagnostics.index_at(offset)?;
        Some(Target::Diagnostic { range: self.diagnostics.diagnostics[index].range.clone(), index })
    }

    /// The hover card for a diagnostic: its kind and message, its fixes and,
    /// for a spelling mistake, "Add to dictionary".
    pub(super) fn render_diagnostic_card(&self, index: usize, window: &Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let diagnostic = self.diagnostics.diagnostics.get(index)?.clone();
        let card = self.card_frame("diagnostic-card", cx);
        let theme = cx.theme();
        let (muted, color) = (theme.muted_foreground, kind_color(diagnostic.kind, theme));
        let word = self.text.get(diagnostic.range.clone()).unwrap_or_default().to_owned();
        let spelling = diagnostic.kind == DiagnosticKind::Spelling;

        let header = h_flex()
            .gap_2()
            .items_center()
            .child(div().size(px(8.)).flex_none().rounded_full().bg(color))
            .child(div().font_semibold().child(kind_label(diagnostic.kind)))
            .when(!diagnostic.rule.is_empty(), |row| row.child(div().text_xs().text_color(muted).child(diagnostic.rule.clone())));
        let fixes = diagnostic.fixes.iter().take(CARD_FIXES).enumerate().map(|(ix, fix)| {
            let fix = fix.clone();
            Button::new(("diagnostic-fix", ix))
                .debug_selector(move || format!("diagnostic-fix-{ix}"))
                .outline()
                .small()
                .label(fix.label.clone())
                .on_click(cx.listener(move |this, _, window, cx| this.apply_fix(&fix, window, cx)))
        });
        let add = spelling.then(|| {
            Button::new("diagnostic-add-word")
                .debug_selector(|| "diagnostic-add-word".into())
                .ghost()
                .small()
                .label("Add to dictionary")
                .on_click(cx.listener(move |this, _, _, cx| this.add_to_dictionary(&word, cx)))
        });
        let card = card
            .child(header)
            .child(div().line_height(relative(1.4)).child(diagnostic.message.clone()))
            .when(!diagnostic.fixes.is_empty() || add.is_some(), |card| {
                card.child(h_flex().pt_1().gap_1().flex_wrap().children(fixes).children(add))
            })
            .children(self.fix_hint(window, cx).map(|hint| div().pt_1().text_xs().text_color(muted).child(hint)));
        Some(card.into_any_element())
    }

    /// The keys for the fix picker and the next issue, as the writer types them.
    fn fix_hint(&self, window: &Window, cx: &App) -> Option<SharedString> {
        let focus = self.state.read(cx).focus_handle(cx);
        let key = |action: &dyn Action| {
            window.highest_precedence_binding_for_action_in(action, &focus).map(|b| crate::picker::format_binding(&b))
        };
        match (key(&FixDiagnostic), key(&NextDiagnostic)) {
            (Some(fix), Some(next)) => Some(format!("{fix} for fixes, {next} for the next issue").into()),
            (Some(fix), None) => Some(format!("{fix} for fixes").into()),
            (None, Some(next)) => Some(format!("{next} for the next issue").into()),
            (None, None) => None,
        }
    }

    // ---- Acting on diagnostics ----------------------------------------------

    /// Apply a fix as one undo step, the cursor after it. Ignored if the text
    /// it was made for has changed.
    fn apply_fix(&mut self, fix: &Fix, window: &mut Window, cx: &mut Context<Self>) {
        if fix.range.end > self.text.len() || !self.text.is_char_boundary(fix.range.start) || !self.text.is_char_boundary(fix.range.end) {
            return;
        }
        let end = fix.range.start + fix.text.len();
        self.apply(Edit { range: fix.range.clone(), text: fix.text.clone(), selection: end..end }, window, cx);
    }

    /// Ask for `word` to be added to the project dictionary, and stop
    /// flagging it here right away.
    fn add_to_dictionary(&mut self, word: &str, cx: &mut Context<Self>) {
        if word.is_empty() {
            return;
        }
        let text = &self.text;
        let remaining = (self.diagnostics.diagnostics.iter())
            .filter(|d| !(d.kind == DiagnosticKind::Spelling && text.get(d.range.clone()) == Some(word)))
            .cloned()
            .collect();
        self.hide_card(cx);
        self.set_diagnostics(remaining, cx);
        cx.emit(SceneEditorEvent::AddToDictionary(word.to_owned()));
    }

    /// The diagnostic at the cursor (the start of the selection).
    fn diagnostic_at_cursor(&self, cx: &App) -> Option<usize> {
        let offset = self.state.read(cx).selected_range().start;
        self.diagnostics.index_at(offset)
    }

    /// Move the cursor to the start of the next (or previous) diagnostic,
    /// wrapping around, and show its card.
    pub fn go_to_diagnostic(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        let all = &self.diagnostics.diagnostics;
        let cursor = self.state.read(cx).selected_range().start;
        let index = if forward {
            all.iter().position(|d| d.range.start > cursor).or((!all.is_empty()).then_some(0))
        } else {
            all.iter().rposition(|d| d.range.start < cursor).or(all.len().checked_sub(1))
        };
        let Some(index) = index else { return };
        let range = all[index].range.clone();
        self.set_cursor(range.start, window, cx);
        // After the cursor move, which hides cards, has been handled.
        cx.defer_in(window, move |this, _, cx| {
            if this.diagnostics.diagnostics.get(index).is_some_and(|d| d.range == range) {
                this.show_card(Target::Diagnostic { range, index }, cx);
            }
        });
    }

    fn on_next_diagnostic(&mut self, _: &NextDiagnostic, window: &mut Window, cx: &mut Context<Self>) {
        self.go_to_diagnostic(true, window, cx);
    }

    fn on_previous_diagnostic(&mut self, _: &PreviousDiagnostic, window: &mut Window, cx: &mut Context<Self>) {
        self.go_to_diagnostic(false, window, cx);
    }

    /// `FixDiagnostic`: apply the only thing there is to do for the
    /// diagnostic at the cursor, or pick from its fixes (and "Add to
    /// dictionary" for a spelling mistake) in a picker.
    fn on_fix_diagnostic(&mut self, _: &FixDiagnostic, window: &mut Window, cx: &mut Context<Self>) {
        let Some(index) = self.diagnostic_at_cursor(cx) else { return };
        let diagnostic = &self.diagnostics.diagnostics[index];
        let mut choices: Vec<(Choice, PickerItem)> = (diagnostic.fixes.iter())
            .map(|fix| (Choice::Fix(fix.clone()), PickerItem::new(fix.label.clone())))
            .collect();
        if diagnostic.kind == DiagnosticKind::Spelling {
            let word = self.text[diagnostic.range.clone()].to_owned();
            let item = PickerItem::new(format!("Add “{word}” to dictionary"));
            choices.push((Choice::AddToDictionary(word), item));
        }
        if choices.len() == 1 {
            let (choice, _) = choices.remove(0);
            self.choose(choice, window, cx);
            return;
        }
        if choices.is_empty() {
            // Nothing to apply: show the message instead.
            self.show_card(Target::Diagnostic { range: diagnostic.range.clone(), index }, cx);
            return;
        }
        let placeholder = format!("{}: {}", kind_label(diagnostic.kind), diagnostic.message);
        let (choices, items): (Vec<_>, Vec<_>) = choices.into_iter().unzip();
        let this = cx.entity().downgrade();
        let text = self.text.clone();
        self.hide_card(cx);
        Picker::open(
            placeholder,
            items,
            move |ix, window, cx| {
                let choice = choices[ix].clone();
                let _ = this.update(cx, |this, cx| {
                    if this.text == text {
                        this.choose(choice, window, cx);
                    }
                });
            },
            window,
            cx,
        );
    }

    fn choose(&mut self, choice: Choice, window: &mut Window, cx: &mut Context<Self>) {
        match choice {
            Choice::Fix(fix) => self.apply_fix(&fix, window, cx),
            Choice::AddToDictionary(word) => self.add_to_dictionary(&word, cx),
        }
    }

    /// `AddWordToDictionary`: the misspelling at the cursor, else the word
    /// there.
    fn on_add_word(&mut self, _: &AddWordToDictionary, _: &mut Window, cx: &mut Context<Self>) {
        let offset = self.state.read(cx).selected_range().start;
        let misspelled = (self.diagnostics.diagnostics.iter())
            .find(|d| d.kind == DiagnosticKind::Spelling && d.range.start <= offset && offset <= d.range.end)
            .map(|d| d.range.clone());
        let Some(range) = misspelled.or_else(|| word_at(&self.text, offset)) else { return };
        let word = self.text[range].to_owned();
        self.add_to_dictionary(&word, cx);
    }

    /// `TurnDiagnosticsIntoSuggestions`: a `suggestion` annotation by Harper
    /// for every diagnostic with a fix (its first), unless an open one
    /// already proposes the same change.
    fn on_turn_into_suggestions(&mut self, _: &TurnDiagnosticsIntoSuggestions, _: &mut Window, cx: &mut Context<Self>) {
        let mut annotations = self.annotations().clone();
        let mut added = 0;
        for diagnostic in &self.diagnostics.diagnostics {
            let Some(fix) = diagnostic.fixes.first() else { continue };
            let duplicate = annotations.iter().any(|(a, range)| {
                a.kind == Kind::Suggestion && a.author == AUTHOR_HARPER && a.status.is_open() && range == Some(&fix.range)
            });
            if duplicate {
                continue;
            }
            let mut suggestion = Annotation::new(Kind::Suggestion, AUTHOR_HARPER);
            suggestion.body = diagnostic.message.clone();
            suggestion.replacement = Some(fix.text.clone());
            annotations.add(suggestion, Some(fix.range.clone()), &self.text);
            added += 1;
        }
        if added > 0 {
            self.set_annotations(annotations, cx);
            cx.emit(SceneEditorEvent::AnnotationsChanged);
        }
    }

    /// Handlers for this module's commands.
    pub(super) fn diagnostic_actions(div: Div, cx: &mut Context<Self>) -> Div {
        div.on_action(cx.listener(Self::on_next_diagnostic))
            .on_action(cx.listener(Self::on_previous_diagnostic))
            .on_action(cx.listener(Self::on_fix_diagnostic))
            .on_action(cx.listener(Self::on_add_word))
            .on_action(cx.listener(Self::on_turn_into_suggestions))
    }
}

/// With `LONGHAND_DEBUG_LINT=1` (debug builds only), flag every "teh" as a
/// spelling mistake and every "could of" as grammar, besides what the real
/// checker finds: a way to see squiggles and cards before Harper is wired in.
#[cfg(debug_assertions)]
fn debug_lint(lint: Arc<dyn Lint>) -> Arc<dyn Lint> {
    struct DebugLint(Arc<dyn Lint>);

    impl Lint for DebugLint {
        fn check(&self, text: &str) -> Vec<Diagnostic> {
            let mut found = self.0.check(text);
            for (word, kind, rule, message, fixes) in [
                ("teh", DiagnosticKind::Spelling, "SpellCheck", "Did you mean to spell “teh” this way?", &["the", "ten", "tea"][..]),
                ("could of", DiagnosticKind::Grammar, "CouldOf", "Did you mean “could have”?", &["could have"][..]),
            ] {
                for (at, _) in text.match_indices(word) {
                    let range = at..at + word.len();
                    let fixes = fixes
                        .iter()
                        .map(|f| Fix { range: range.clone(), text: (*f).into(), label: format!("Replace with “{f}”") })
                        .collect();
                    found.push(Diagnostic { range, kind, rule: rule.into(), message: message.into(), fixes });
                }
            }
            found.sort_by_key(|d| d.range.start);
            found
        }
    }

    if std::env::var_os("LONGHAND_DEBUG_LINT").is_some_and(|v| v == "1") { Arc::new(DebugLint(lint)) } else { lint }
}
