//! A diagnostic's hover card: its kind and message, and the first few
//! fixes as buttons.

use gpui_kit::component::button::{Button, ButtonCustomVariant, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, StyledExt as _, h_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::language::DiagnosticKind;

use super::super::SceneEditor;
use super::super::annotations::glow_card;
use super::super::links::Target;
use super::{
    AddWordToDictionary, AddWordToLanguageLexicon, FixDiagnostic, IgnoreDiagnostic, NextDiagnostic, kind_color,
    kind_label,
};

/// Fixes shown on a card; the picker (`FixDiagnostic`) lists them all.
const CARD_FIXES: usize = 4;

impl SceneEditor {
    /// The diagnostic a hover card can show at `offset` (see `links::Target`).
    pub(in crate::editor) fn diagnostic_target_at(&self, offset: usize) -> Option<Target> {
        let index = self.diagnostics.index_at(offset)?;
        let range = self.diagnostics.diagnostics.get(index)?.range.clone();
        Some(Target::Diagnostic { range, index })
    }

    /// The hover card for a diagnostic: its kind and message, its fixes and,
    /// for a spelling mistake, "Add to dictionary".
    pub(in crate::editor) fn render_diagnostic_card(&self, index: usize, window: &Window, cx: &mut Context<Self>) -> Option<AnyElement> {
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
                .tooltip(if ix == 0 {
                    crate::keys::tooltip("Replace the flagged text with this", &FixDiagnostic, cx)
                } else {
                    "Replace the flagged text with this".into()
                })
                .on_click(cx.listener(move |this, _, window, cx| this.apply_fix(&fix, window, cx)))
        });
        let quiet_style = ButtonCustomVariant::new(cx)
            .color(theme.muted_foreground)
            .foreground(theme.muted_foreground)
            .hover(theme.muted)
            .hover_foreground(theme.foreground)
            .active(theme.secondary_active);
        let has_word = !word.is_empty();
        let add = spelling.then(|| {
            let word = word.clone();
            Button::new("diagnostic-add-word")
                .debug_selector(|| "diagnostic-add-word".into())
                .custom(quiet_style)
                .outline()
                .xsmall()
                .label("Add to dictionary")
                .tooltip(crate::keys::tooltip(
                    "Add the word to the project's dictionary, so it isn't flagged again",
                    &AddWordToDictionary,
                    cx,
                ))
                .on_click(cx.listener(move |this, _, _, cx| this.add_to_dictionary(&word, cx)))
        });
        let add_lexicon = (spelling && self.diagnostics.has_languages && has_word).then(|| {
            let word = word.clone();
            Button::new("diagnostic-add-lexicon")
                .debug_selector(|| "diagnostic-add-lexicon".into())
                .custom(quiet_style)
                .outline()
                .xsmall()
                .label("Add to lexicon…")
                .tooltip(crate::keys::tooltip(
                    "Add the word to a Language entry's lexicon",
                    &AddWordToLanguageLexicon,
                    cx,
                ))
                .on_click(cx.listener(move |this, _, _, cx| this.add_to_language_lexicon(&word, cx)))
        });
        let ignore = (!spelling && !diagnostic.rule.is_empty() && has_word).then(|| {
            let rule = diagnostic.rule.clone();
            let text = self.text.get(diagnostic.range.clone()).unwrap_or_default().to_owned();
            Button::new("diagnostic-ignore")
                .debug_selector(|| "diagnostic-ignore".into())
                .custom(quiet_style)
                .outline()
                .xsmall()
                .label("Ignore")
                .tooltip(crate::keys::tooltip(
                    "Ignore this phrasing for this rule in the project, so it isn't flagged again",
                    &IgnoreDiagnostic,
                    cx,
                ))
                .on_click(cx.listener(move |this, _, _, cx| this.ignore_diagnostic(&rule, &text, cx)))
        });
        let card = glow_card(card, color)
            .child(header)
            .child(div().line_height(relative(1.4)).child(diagnostic.message.clone()))
            .when(!diagnostic.fixes.is_empty() || add.is_some() || add_lexicon.is_some() || ignore.is_some(), |card| {
                card.child(
                    h_flex()
                        .pt_1()
                        .gap_1()
                        .items_center()
                        .flex_wrap()
                        .children(fixes)
                        .children(add)
                        .children(add_lexicon)
                        .children(ignore),
                )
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
}
