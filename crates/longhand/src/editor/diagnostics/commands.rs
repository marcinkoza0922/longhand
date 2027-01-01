//! Acting on diagnostics: applying fixes, adding words to the dictionary,
//! moving between them and opening the fix picker.

use gpui_kit::*;
use longhand_core::format::Edit;
use longhand_core::language::{DiagnosticKind, Fix};

use super::super::ProseEditor;
use super::super::ProseEditorEvent;
use super::super::links::Target;
use super::{
    AddWordToDictionary, AddWordToLanguageLexicon, FixDiagnostic, IgnoreDiagnostic, NextDiagnostic,
    PreviousDiagnostic, kind_label, word_at,
};
use crate::picker::{Picker, PickerItem};

/// What the fix picker offers.
#[derive(Clone)]
enum Choice {
    Fix(Fix),
    AddToDictionary(String),
    IgnoreHere(longhand_core::language::Diagnostic),
    Lexicon(String),
}

impl ProseEditor {
    /// Apply a fix as one undo step, the cursor after it. Ignored if the text
    /// it was made for has changed.
    pub(crate) fn apply_fix(&mut self, fix: &Fix, window: &mut Window, cx: &mut Context<Self>) {
        if fix.range.end > self.text.len() || !self.text.is_char_boundary(fix.range.start) || !self.text.is_char_boundary(fix.range.end) {
            return;
        }
        let end = fix.range.start + fix.text.len();
        self.apply_direct(Edit { range: fix.range.clone(), text: fix.text.clone(), selection: end..end }, window, cx);
    }

    /// Ask for `word` to be added to the project dictionary, and stop
    /// flagging it here right away.
    pub(super) fn add_to_dictionary(&mut self, word: &str, cx: &mut Context<Self>) {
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
        cx.emit(ProseEditorEvent::AddToDictionary(word.to_owned()));
    }

    /// Ask for `word` to be added to a Language entry's lexicon.
    pub(super) fn add_to_language_lexicon(&mut self, word: &str, cx: &mut Context<Self>) {
        if word.is_empty() || !self.diagnostics.has_languages {
            return;
        }
        self.hide_card(cx);
        cx.emit(ProseEditorEvent::AddToLanguageLexicon(word.to_owned()));
    }

    /// Ask for a specific diagnostic (`rule` on `text`) to be ignored in
    /// this project, and stop flagging it here right away.
    pub(super) fn ignore_diagnostic(&mut self, rule: &str, text: &str, cx: &mut Context<Self>) {
        if rule.is_empty() || text.is_empty() {
            return;
        }
        let editor_text = &self.text;
        let remaining = (self.diagnostics.diagnostics.iter())
            .filter(|d| !(d.rule == rule && editor_text.get(d.range.clone()) == Some(text)))
            .cloned()
            .collect();
        self.hide_card(cx);
        self.set_diagnostics(remaining, cx);
        cx.emit(ProseEditorEvent::IgnoreDiagnostic { rule: rule.to_owned(), text: text.to_owned() });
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
        let Some(range) = all.get(index).map(|d| d.range.clone()) else { return };
        self.set_cursor(range.start, window, cx);
        self.flash_arrival(Some(range.clone()), cx);
        // After the cursor move, which hides cards, has been handled.
        cx.defer_in(window, move |this, _, cx| {
            if this.diagnostics.diagnostics.get(index).is_some_and(|d| d.range == range) {
                this.show_card(Target::Diagnostic { range, index }, cx);
            }
        });
    }

    /// Move the cursor to the start of diagnostic `index` and show its
    /// card (the bottom panel's Diagnostics tab).
    pub fn reveal_diagnostic(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(range) = self.diagnostics.diagnostics.get(index).map(|d| d.range.clone()) else { return };
        self.set_cursor(range.start, window, cx);
        self.flash_arrival(Some(range.clone()), cx);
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
        let Some(diagnostic) = self.diagnostics.diagnostics.get(index) else { return };
        let mut choices: Vec<(Choice, PickerItem)> = (diagnostic.fixes.iter())
            .map(|fix| (Choice::Fix(fix.clone()), PickerItem::new(fix.label.clone())))
            .collect();
        choices.push((Choice::IgnoreHere(diagnostic.clone()), PickerItem::new("Ignore here").detail(super::HERE)));
        if diagnostic.kind == DiagnosticKind::Spelling
            && let Some(word) = self.text.get(diagnostic.range.clone()).map(str::to_owned)
        {
            if self.diagnostics.has_languages {
                choices.push((Choice::Lexicon(word.clone()), PickerItem::new("Add to language lexicon…").detail(super::LEXICON)));
            }
            choices.push((Choice::AddToDictionary(word), PickerItem::new("Add to dictionary").detail(super::DICTIONARY)));
        }
        let generation = self.diagnostics.generation;
        let issue = diagnostic.clone();
        let placeholder = format!("{}: {}", kind_label(diagnostic.kind), diagnostic.message);
        let (choices, items): (Vec<_>, Vec<_>) = choices.into_iter().unzip();
        let this = cx.entity().downgrade();
        let text = self.text.clone();
        self.hide_card(cx);
        Picker::open(
            placeholder,
            items,
            move |ix, window, cx| {
                let Some(choice) = choices.get(ix).cloned() else { return };
                this.update(cx, |this, cx| {
                    if this.text == text && this.diagnostics.generation == generation && this.diagnostics.diagnostics.contains(&issue) {
                        this.choose(choice, window, cx);
                    }
                }).ok();
            },
            window,
            cx,
        );
    }

    fn choose(&mut self, choice: Choice, window: &mut Window, cx: &mut Context<Self>) {
        match choice {
            Choice::IgnoreHere(issue) => self.ignore_here(&issue, cx),
            Choice::Lexicon(word) => self.add_to_language_lexicon(&word, cx),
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
        let Some(word) = self.text.get(range).map(str::to_owned) else { return };
        self.add_to_dictionary(&word, cx);
    }

    /// `AddWordToLanguageLexicon`: the misspelling at the cursor, else the word there.
    fn on_add_word_to_lexicon(&mut self, _: &AddWordToLanguageLexicon, _: &mut Window, cx: &mut Context<Self>) {
        let offset = self.state.read(cx).selected_range().start;
        let misspelled = (self.diagnostics.diagnostics.iter())
            .find(|d| d.kind == DiagnosticKind::Spelling && d.range.start <= offset && offset <= d.range.end)
            .map(|d| d.range.clone());
        let Some(range) = misspelled.or_else(|| word_at(&self.text, offset)) else { return };
        let Some(word) = self.text.get(range).map(str::to_owned) else { return };
        self.add_to_language_lexicon(&word, cx);
    }

    /// `IgnoreDiagnostic`: silence the non-spelling diagnostic at the cursor.
    fn on_ignore_diagnostic(&mut self, _: &IgnoreDiagnostic, _: &mut Window, cx: &mut Context<Self>) {
        let Some(index) = self.diagnostic_at_cursor(cx) else { return };
        let Some(diagnostic) = self.diagnostics.diagnostics.get(index) else { return };
        if diagnostic.kind == DiagnosticKind::Spelling {
            return;
        }
        let Some(text) = self.text.get(diagnostic.range.clone()).map(str::to_owned) else { return };
        let rule = diagnostic.rule.clone();
        self.ignore_diagnostic(&rule, &text, cx);
    }

    pub(super) fn ignore_here(&mut self, issue: &longhand_core::language::Diagnostic, cx: &mut Context<Self>) {
        if !self.diagnostics.diagnostics.contains(issue) { return; }
        let Some(quote) = self.text.get(issue.range.clone()) else { return };
        cx.emit(ProseEditorEvent::IgnoreHere {
            issue: issue.clone(), quote: quote.to_owned(),
            revision: longhand_core::story::stale::prose_hash(&self.text),
        });
    }

    fn on_ignore_here(&mut self, _: &super::IgnoreHere, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(issue) = self.diagnostic_at_cursor(cx).and_then(|ix| self.diagnostics.diagnostics.get(ix)).cloned() {
            self.ignore_here(&issue, cx);
        }
    }

    /// Handlers for this module's commands.
    pub(in crate::editor) fn diagnostic_actions(div: Div, cx: &mut Context<Self>) -> Div {
        div.on_action(cx.listener(Self::on_next_diagnostic))
            .on_action(cx.listener(Self::on_previous_diagnostic))
            .on_action(cx.listener(Self::on_fix_diagnostic))
            .on_action(cx.listener(Self::on_add_word))
            .on_action(cx.listener(Self::on_add_word_to_lexicon))
            .on_action(cx.listener(Self::on_ignore_here))
            .on_action(cx.listener(Self::on_ignore_diagnostic))
    }
}
