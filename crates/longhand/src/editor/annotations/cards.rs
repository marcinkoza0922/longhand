//! Annotations' hover cards: a comment thread, a suggestion, a link
//! override or a revision mark beside the text, with their buttons, and the
//! labels cards (and the panels) show for authors, times and excerpts.

use std::ops::Range;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::annotation::{AUTHOR_HUMAN, Annotation, Kind, Status};

use super::super::SceneEditor;
use super::super::links::Target;
use super::super::revision::is_mark;
use super::{
    AcceptSuggestion, ClearDraftMark, DeleteAnnotation, RejectSuggestion, RemoveLinkOverride, ReplyToComment,
    ResolveComment, is_open_note,
};

/// How an author is shown: "You", "Harper", "claude (agent)".
pub fn author_label(author: &str) -> String {
    match author {
        "" | AUTHOR_HUMAN => "You".into(),
        "harper" => "Harper".into(),
        "reader:Reader" => "Reader".into(),
        a => match a.strip_prefix("agent:") {
            Some(name) => format!("{name} (agent)"),
            None => a.strip_prefix("reader:").map_or_else(|| a.into(), |name| format!("{name} (reader)")),
        },
    }
}

/// A note's body on a card: each line as written, a blank line a gap.
fn body_text(body: &str) -> Div {
    v_flex().line_height(relative(1.4)).children(body.trim_end().split('\n').map(|line| match line.trim() {
        "" => div().h(px(6.)),
        _ => div().child(line.trim_end().to_owned()),
    }))
}

/// `2026-12-13T10:02:00Z` → `2026-12-13 10:02`.
pub fn time_label(created: &str) -> String {
    created.get(..16).map_or_else(|| created.to_owned(), |t| t.replacen('T', " ", 1))
}

/// Text on one line, at most `max` characters, with an ellipsis if cut.
pub fn excerpt(text: &str, max: usize) -> String {
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if flat.chars().count() <= max {
        return flat;
    }
    let cut: String = flat.chars().take(max.saturating_sub(1)).collect();
    format!("{}…", cut.trim_end())
}

impl SceneEditor {
    /// The annotation a hover card can show at `offset` (see
    /// `links::Target`): an open comment or suggestion, a `no-link`
    /// override or a revision mark (while they are shown), whose range
    /// holds it.
    pub(in crate::editor) fn annotation_target_at(&self, offset: usize) -> Option<Target> {
        let want = |a: &Annotation| {
            self.visibility.annotation(&a.kind)
                && (is_open_note(a) || a.kind == Kind::NoLink || a.kind == Kind::NextTime || is_mark(a))
        };
        let (a, range) = self.annotations.at(offset, want)?;
        Some(Target::Annotation { range, id: a.id.clone() })
    }

    /// The key bound to `action` where the writer types, for hints.
    fn key_for(&self, action: &dyn Action, window: &Window, cx: &App) -> Option<SharedString> {
        let focus = self.state.read(cx).focus_handle(cx);
        window.highest_precedence_binding_for_action_in(action, &focus).map(|b| crate::picker::format_binding(&b))
    }

    /// A small button on a card, with its key in the tooltip.
    pub(in crate::editor) fn card_button(
        &self,
        id: &'static str,
        label: &'static str,
        action: &dyn Action,
        window: &Window,
        cx: &mut Context<Self>,
        on_click: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> AnyElement {
        let tooltip: SharedString = match self.key_for(action, window, cx) {
            Some(keys) => format!("{label} ({keys})").into(),
            None => label.into(),
        };
        div()
            .debug_selector(move || id.into())
            .child(
                Button::new(id)
                    .xsmall()
                    .ghost()
                    .label(label)
                    .tooltip(tooltip)
                    .on_click(cx.listener(move |this, _, window, cx| on_click(this, window, cx))),
            )
            .into_any_element()
    }

    /// The hover card for an annotation: a comment thread, a suggestion
    /// with Apply and Reject, or a `no-link` override with Remove.
    pub(in crate::editor) fn render_annotation_card(&self, id: &str, window: &Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let a = self.annotations.annotations.get(id)?.clone();
        let range = self.annotations.annotations.range(id)?;
        let theme = cx.theme();
        let (muted, border) = (theme.muted_foreground, theme.border);
        let (danger, success, warning, cyan, yellow, magenta) =
            (theme.danger, theme.success, theme.warning, theme.cyan, theme.yellow, theme.magenta);
        let byline = |a: &Annotation| {
            h_flex()
                .gap_2()
                .items_baseline()
                .child(div().font_semibold().child(author_label(&a.author)))
                .child(div().text_xs().text_color(muted).child(time_label(&a.created)))
        };
        let card = self.card_frame("annotation-card", cx);
        let id = a.id.clone();
        let card = match a.kind {
            Kind::Comment => {
                let replies: Vec<Annotation> = self.annotations.annotations.replies(&id).cloned().collect();
                let buttons = h_flex()
                    .pt_1()
                    .gap_1()
                    .child(self.card_button("annotation-reply", "Reply", &ReplyToComment, window, cx, |_, window, cx| {
                        window.dispatch_action(Box::new(ReplyToComment), cx)
                    }))
                    .child(self.card_button("annotation-resolve", "Resolve", &ResolveComment, window, cx, {
                        let id = id.clone();
                        move |this, _, cx| this.set_annotation_status(&id, Status::Resolved, cx)
                    }))
                    .child(self.card_button("annotation-delete", "Delete", &DeleteAnnotation, window, cx, {
                        let id = id.clone();
                        move |this, window, cx| this.delete_annotation(&id, window, cx)
                    }));
                glow_card(card, yellow)
                    .child(byline(&a))
                    .child(body_text(&a.body))
                    .children(replies.iter().map(|reply| {
                        v_flex()
                            .mt_1()
                            .pl_2()
                            .border_l_2()
                            .border_color(border)
                            .child(byline(reply))
                            .child(body_text(&reply.body))
                    }))
                    .child(buttons)
            }
            Kind::Suggestion => {
                let quote = a.expected.as_ref().map_or_else(||self.text.get(range.clone()).unwrap_or_default().to_owned(),|q|q.quote.clone());
                let replacement = a.replacement.clone().unwrap_or_default();
                let change = h_flex()
                    .flex_wrap()
                    .gap_x_2()
                    .items_baseline()
                    .child(div().line_through().text_color(danger).child(excerpt(&quote, 120)))
                    .child(div().text_color(muted).child("→"))
                    .child(div().font_medium().text_color(success).child(if replacement.is_empty() {
                        "Removed".to_owned()
                    } else {
                        excerpt(&replacement, 120)
                    }));
                let buttons = h_flex()
                    .pt_1()
                    .gap_1()
                    .child(self.card_button("annotation-apply", "Accept", &AcceptSuggestion, window, cx, {
                        let id = id.clone();
                        move |this, window, cx| this.apply_suggestion(&id, window, cx)
                    }))
                    .child(self.card_button("annotation-reject", if a.author == AUTHOR_HUMAN {
                        "Discard suggestion"
                    } else { "Reject" }, &RejectSuggestion, window, cx, {
                        let id = id.clone();
                        move |this, _, cx| this.set_annotation_status(&id, Status::Rejected, cx)
                    }));
                glow_card(card, success)
                    .child(byline(&a).child(div().text_xs().text_color(muted).child("suggests")))
                    .child(change)
                    .when(!a.body.is_empty(), |card| {
                        card.child(body_text(&a.body).text_xs().text_color(muted))
                    })
                    .child(buttons)
            }
            Kind::Revision => self.render_revision_card(&a, &range, card, window, cx),
            Kind::NoLink => glow_card(card, muted)
                .child(div().font_semibold().child("Not linked here"))
                .child(div().text_xs().text_color(muted).child("Names in this text aren't linked to the Codex."))
                .child(h_flex().pt_1().child(self.card_button(
                    "annotation-remove-link",
                    "Link again",
                    &RemoveLinkOverride,
                    window,
                    cx,
                    move |this, _, cx| this.remove_annotation(&id, cx),
                ))),
            Kind::Todo | Kind::Provisional => {
                let is_todo = a.kind == Kind::Todo;
                let (label, accent, other_label, other_kind) = if is_todo {
                    ("TODO", warning, "Mark as provisional", Kind::Provisional)
                } else {
                    ("Provisional", cyan, "Mark as TODO", Kind::Todo)
                };
                let badge = div()
                    .px_1p5()
                    .py_0p5()
                    .rounded_sm()
                    .bg(accent.opacity(0.22))
                    .text_xs()
                    .font_semibold()
                    .text_color(accent)
                    .child(label);
                let note_hint = if is_todo {
                    "Included in the collated draft with a warning."
                } else {
                    "Provisional wording — included in the collated draft with a warning."
                };
                let id_switch = id.clone();
                let buttons = h_flex()
                    .pt_1()
                    .gap_1()
                    .child(self.card_button("annotation-clear-draft", "Clear mark", &ClearDraftMark, window, cx, {
                        let id = id.clone();
                        move |this, _, cx| this.remove_annotation(&id, cx)
                    }))
                    .child(
                        Button::new("annotation-switch-draft")
                            .xsmall()
                            .ghost()
                            .label(other_label)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.switch_draft_mark(&id_switch, other_kind.clone(), cx);
                            })),
                    );
                glow_card(card, accent)
                    .child(h_flex().gap_2().items_center().child(badge).child(byline(&a)))
                    .when(!a.body.is_empty(), |card| card.child(body_text(&a.body)))
                    .child(div().text_xs().text_color(muted).child(note_hint))
                    .child(buttons)
            }
            Kind::NextTime => {
                let badge = div()
                    .px_1p5()
                    .py_0p5()
                    .rounded_sm()
                    .bg(magenta.opacity(0.22))
                    .text_xs()
                    .font_semibold()
                    .text_color(magenta)
                    .child("Reminder");
                let buttons = h_flex().pt_1().gap_1().child(
                    Button::new("annotation-dismiss-reminder")
                        .xsmall()
                        .ghost()
                        .label("Dismiss")
                        .tooltip("Keep the copy in the Inbox")
                        .on_click(cx.listener(move |this, _, _, cx| this.remove_annotation(&id, cx))),
                );
                glow_card(card, magenta)
                    .child(h_flex().gap_2().items_center().child(badge).child(byline(&a)))
                    .when(!a.body.is_empty(), |card| card.child(body_text(&a.body)))
                    .child(buttons)
            }
            Kind::Link | Kind::Cut | Kind::SceneVersion | Kind::ReaderHighlight | Kind::Other(_) => return None,
        };
        Some(card.into_any_element())
    }

    /// For an entity's card: "Linked by hand" and a way to remove manual link
    /// override(s) covering `range` (supporting consolidated adjacent links).
    pub(in crate::editor) fn render_link_override_footer(
        &self,
        range: &Range<usize>,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let ids: Vec<String> = self
            .annotations
            .annotations
            .iter()
            .filter_map(|(a, r)| {
                let r = r?;
                (a.kind == Kind::Link && r.start < range.end && range.start < r.end).then(|| a.id.clone())
            })
            .collect();
        if ids.is_empty() {
            return None;
        }
        let muted = cx.theme().muted_foreground;
        let remove = self.card_button("annotation-remove-link", "Remove link", &RemoveLinkOverride, window, cx, {
            move |this, _, cx| {
                for id in &ids {
                    this.remove_annotation(id, cx);
                }
            }
        });
        Some(
            h_flex()
                .pt_1()
                .gap_2()
                .items_center()
                .child(div().flex_1().text_xs().text_color(muted).child("Linked by hand"))
                .child(remove)
                .into_any_element(),
        )
    }

}

/// Apply a subtle border and glow matching an annotation's accent color,
/// layered over a soft drop shadow.
pub(in crate::editor) fn glow_card(card: Stateful<Div>, accent: Hsla) -> Stateful<Div> {
    card.border_1().border_color(accent.opacity(0.75)).shadow(vec![
        BoxShadow {
            color: accent.opacity(0.28),
            offset: point(px(0.), px(0.)),
            blur_radius: px(12.),
            spread_radius: px(0.),
            inset: false,
        },
        BoxShadow {
            color: black().opacity(0.18),
            offset: point(px(0.), px(4.)),
            blur_radius: px(10.),
            spread_radius: px(-2.),
            inset: false,
        },
    ])
}
