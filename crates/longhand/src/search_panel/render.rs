//! Drawing the Search tab: the fields, the options and scope, and the
//! results grouped by document under their chapter or kind.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Selectable as _, Sizable as _, StyledExt as _, h_flex, v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::search::{DocRef, Field, Hit, Options, Scope};

use super::{
    CONTEXT, CycleScope, QUERY_CONTEXT, REPLACE_CONTEXT, RESULTS_CONTEXT, Replace, ReplaceAll, SearchEvent,
    SearchPanel, ToggleMatchCase, TogglePreserveCase, ToggleRegex, ToggleWholeWord,
};
use crate::empty_state::{Empty, Room};

/// Theme colors used while rendering, copied out so `cx` stays free.
#[derive(Clone, Copy)]
struct Colors {
    fg: Hsla,
    muted: Hsla,
    hover: Hsla,
    selected: Hsla,
    selected_border: Hsla,
    border: Hsla,
    danger: Hsla,
    found: Hsla,
}

impl Colors {
    fn new(cx: &App) -> Self {
        let theme = cx.theme();
        Self {
            fg: theme.foreground,
            muted: theme.muted_foreground,
            hover: theme.list_hover,
            selected: theme.list_active,
            selected_border: theme.list_active_border,
            border: theme.border,
            danger: theme.danger,
            found: theme.yellow.opacity(0.35),
        }
    }
}

impl SearchPanel {
    fn option_button(
        &self,
        id: &'static str,
        label: &'static str,
        on: bool,
        tip: SharedString,
        flip: fn(&mut Options),
        cx: &mut Context<Self>,
    ) -> AnyElement {
        div()
            .debug_selector(move || format!("search-{id}"))
            .child(
                Button::new(id)
                    .ghost()
                    .xsmall()
                    .label(label)
                    .selected(on)
                    .tooltip(tip)
                    .on_click(cx.listener(move |this, _, _, cx| this.toggle(flip, cx))),
            )
            .into_any_element()
    }

    fn render_fields(&self, c: Colors, cx: &mut Context<Self>) -> AnyElement {
        let Options { match_case, whole_word, regex, preserve_case } = self.options;
        let scopes = Scope::ALL.map(|scope| {
            let selected = scope == self.scope;
            let contents = match scope {
                Scope::Manuscript => "Scene prose in reading order, then unplaced scenes",
                Scope::Codex => "Entries, events, facts and threads",
                Scope::Everything => "Manuscript, Codex, notes and saved editorial guidance",
                Scope::Planning => "Scene and section field labels and answers",
                Scope::Editorial => "Saved style sheet, standing instructions and your agent instructions",
            };
            Button::new(scope.key())
                .ghost()
                .xsmall()
                .label(scope.label())
                .selected(selected)
                .tooltip(crate::keys::tooltip(contents, &CycleScope, cx))
                .on_click(cx.listener(move |this, _, _, cx| this.set_scope(scope, cx)))
        });
        let no_results = self.results.total == self.results.guide_matches;
        let read_only = match self.scope() {
            Scope::Planning => Some("Open a match to edit its planning field"),
            Scope::Editorial => Some("Open an editorial document to edit it"),
            Scope::Everything | Scope::Codex | Scope::Manuscript => None,
        };
        let selected_guide = self.selected().is_some_and(|(_, doc, _)| matches!(doc.doc, DocRef::Guide(_)));
        let replace_all_tip = match no_results {
            true => "No editable matches".into(),
            false if self.results.guide_matches > 0 => "Replace editable matches only. Editorial guidance stays unchanged.".into(),
            false => crate::keys::tooltip("Replace every match, after asking", &ReplaceAll, cx),
        };
        let replace_tip = match self.selected() {
            None => "Select a match to replace it".into(),
            Some(_) => crate::keys::tooltip("Replace the selected match and go to the next", &Replace, cx),
        };
        v_flex()
            .flex_none()
            .px_2()
            .py_1()
            .gap_1()
            .border_b_1()
            .border_color(c.border)
            .child(
                h_flex()
                    .gap_1()
                    .child(div().key_context(QUERY_CONTEXT).flex_1().min_w_0().child(Input::new(&self.query).small()))
                    .child(self.option_button(
                        "match-case",
                        "Aa",
                        match_case,
                        crate::keys::tooltip("Match case", &ToggleMatchCase, cx),
                        |o| o.match_case = !o.match_case,
                        cx,
                    ))
                    .child(self.option_button(
                        "whole-word",
                        "ab|",
                        whole_word,
                        crate::keys::tooltip("Whole word", &ToggleWholeWord, cx),
                        |o| o.whole_word = !o.whole_word,
                        cx,
                    ))
                    .child(self.option_button(
                        "regex",
                        ".*",
                        regex,
                        crate::keys::tooltip("Regular expression", &ToggleRegex, cx),
                        |o| o.regex = !o.regex,
                        cx,
                    ))
            )
            .child(
                h_flex().gap_1().flex_wrap().children(scopes)
            )
            .child(
                h_flex()
                    .gap_1()
                    .child(
                        div().key_context(REPLACE_CONTEXT).flex_1().min_w_0().child(Input::new(&self.replace).small()),
                    )
                    .child(div().opacity(if match_case { 0.5 } else { 1. }).child(self.option_button(
                        "preserve-case",
                        "AB",
                        preserve_case && !match_case,
                        crate::keys::tooltip(
                            "Matching case: a match in capitals or capitalised gets the replacement so",
                            &TogglePreserveCase,
                            cx,
                        ),
                        |o| o.preserve_case = !o.preserve_case,
                        cx,
                    )))
                    .child(
                        div().debug_selector(|| "search-replace".into()).child(
                            Button::new("search-replace")
                                .outline()
                                .xsmall()
                                .label("Replace")
                                .disabled(read_only.is_some() || selected_guide || self.selected().is_none())
                                .tooltip(if selected_guide { "Open the editorial document to edit it".into() }
                                    else { read_only.map_or(replace_tip, SharedString::from) })
                                .on_click(cx.listener(|this, _, _, cx| {
                                    if this.selected().is_some() {
                                        cx.emit(SearchEvent::Replace(this.selected));
                                    }
                                })),
                        ),
                    )
                    .child(
                        div().debug_selector(|| "search-replace-all".into()).child(
                            Button::new("search-replace-all")
                                .outline()
                                .xsmall()
                                .label("Replace all")
                                .disabled(read_only.is_some() || no_results)
                                .tooltip(read_only.map_or(replace_all_tip, SharedString::from))
                                .on_click(cx.listener(|_, _, _, cx| cx.emit(SearchEvent::ReplaceAll))),
                        ),
                    ),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(if self.error.is_some() { c.danger } else { c.muted })
                    .debug_selector(|| "search-summary".into())
                    .child(self.summary(cx)),
            )
            .into_any_element()
    }

    fn render_results(&self, focused: bool, c: Colors, cx: &mut Context<Self>) -> AnyElement {
        let mut rows: Vec<AnyElement> = Vec::new();
        let mut group: Option<&str> = None;
        let mut index = 0;
        for doc in &self.results.docs {
            if group != Some(doc.group.as_str()) {
                rows.push(header(doc.group.clone(), c, true));
                group = Some(&doc.group);
            }
            rows.push(header(format!("{} · {}", doc.title, doc.hits.len()), c, false));
            for hit in &doc.hits {
                let ix = index;
                index += 1;
                let selected = ix == self.selected;
                rows.push(
                    div()
                        .id(("search-row", ix))
                        .debug_selector(move || format!("search-row-{ix}"))
                        .mx_1()
                        .pl_4()
                        .pr_1p5()
                        .py_0p5()
                        .rounded_sm()
                        .border_1()
                        .border_color(transparent_black())
                        .cursor_pointer()
                        .when(!selected, |this| this.hover(|s| s.bg(c.hover)))
                        .when(selected, |this| {
                            this.bg(c.selected).when(focused, |this| this.border_color(c.selected_border))
                        })
                        .child(hit_row(hit, c))
                        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                            this.focus_results(window, cx);
                            this.select(ix, cx);
                            cx.emit(SearchEvent::Activate(ix));
                        }))
                        .into_any_element(),
                );
            }
        }
        if rows.is_empty() {
            let nothing = match (self.query_text(cx).is_empty(), self.error.is_some() || self.searching) {
                (true, _) => Empty::Search.render(Room::Panel, cx),
                (false, true) => div().into_any_element(),
                (false, false) => {
                    div().px_3().py_2().text_sm().text_color(c.muted).child("No matches.").into_any_element()
                }
            };
            rows.push(nothing);
        }
        div()
            .id("search-results")
            .key_context(RESULTS_CONTEXT)
            .track_focus(&self.results_focus)
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .pb_2()
            .children(rows)
            .vertical_scrollbar(&self.scroll)
            .into_any_element()
    }
}

fn header(title: String, c: Colors, group: bool) -> AnyElement {
    div()
        .px_2()
        .when(group, |this| this.pt_1p5().text_color(c.muted).font_semibold())
        .when(!group, |this| this.pl_3().pt_0p5().text_color(c.fg).font_medium())
        .text_xs()
        .truncate()
        .child(title)
        .into_any_element()
}

/// A match: its field (unless prose), then the line with the match marked.
fn hit_row(hit: &Hit, c: Colors) -> impl IntoElement {
    let label = match &hit.field {
        Field::Prose => None,
        field @ (Field::Name
        | Field::Alias(_)
        | Field::Value(_)
        | Field::Item(..)
        | Field::Title
        | Field::Summary
        | Field::Statement
        | Field::Belief(..)
        | Field::ChangeNote(..)) => Some(field.label()),
    };
    h_flex()
        .w_full()
        .gap_2()
        .text_sm()
        .children(label.map(|l| div().flex_none().text_xs().text_color(c.muted).child(l)))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .child(hit.snippet.before.clone())
                .child(div().bg(c.found).rounded_sm().child(hit.snippet.matched.clone()))
                .child(hit.snippet.after.clone())
                .flex()
                .flex_row()
                .whitespace_nowrap()
                .overflow_hidden(),
        )
}

impl Render for SearchPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = Colors::new(cx);
        let focused = self.results_focus.is_focused(window);
        let fields = self.render_fields(c, cx);
        let results = self.render_results(focused, c, cx);
        v_flex()
            .id("search-panel")
            .key_context(CONTEXT)
            .on_action(cx.listener(Self::on_select_next))
            .on_action(cx.listener(Self::on_select_previous))
            .on_action(cx.listener(Self::on_select_first))
            .on_action(cx.listener(Self::on_select_last))
            .on_action(cx.listener(Self::on_activate))
            .on_action(cx.listener(Self::on_replace))
            .on_action(cx.listener(Self::on_replace_all))
            .on_action(cx.listener(Self::on_toggle_match_case))
            .on_action(cx.listener(Self::on_toggle_whole_word))
            .on_action(cx.listener(Self::on_toggle_regex))
            .on_action(cx.listener(Self::on_toggle_preserve_case))
            .on_action(cx.listener(Self::on_cycle_scope))
            .size_full()
            .child(fields)
            .child(results)
    }
}
