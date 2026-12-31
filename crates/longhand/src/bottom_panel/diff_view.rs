//! A proposal's diff in the Review tab: changed fields one per row, then
//! the prose (or an entity type's file) line by line. Removed and added
//! text have red and green backgrounds, and every row also has a marker
//! (`−`, `+`, `~`), so nothing is told by color alone; the words that
//! changed inside a line are underlined as well as highlighted.

use gpui_kit::component::{StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::diff::{self, Diff, FieldChange, Line, LineKind, Span};

use super::Colors;

/// The same comparison the writer sees in History, for saved prose.
pub(crate) fn prose(diff: &Diff, cx: &App) -> AnyElement {
    use gpui_kit::component::ActiveTheme as _;
    render(diff, false, "No changes.", Colors::new(cx), cx.theme().mono_font_family.clone())
}

/// The whole diff; `no_changes` is said when it is empty.
pub(crate) fn render(diff: &Diff, is_type: bool, no_changes: &'static str, c: Colors, mono: SharedString) -> AnyElement {
    if diff.is_empty() {
        return div().text_sm().text_color(c.muted).child(no_changes).into_any_element();
    }
    let mut body = v_flex().gap_3();
    if let Some(earlier) = &diff.since_filing {
        body = body
            .child(div().font_medium().child("Original → Current"))
            .child(render(earlier, is_type, no_changes, c, mono.clone()))
            .child(div().font_medium().child("Current → Suggested"));
        if diff.fields.is_empty() && diff.hunks.is_empty() {
            return body.child(no_changes).into_any_element();
        }
    }
    let fields = (!diff.fields.is_empty()).then(|| {
        v_flex()
            .gap_0p5()
            .child(section_label("Fields", c))
            .children(diff.fields.iter().map(|change| field_row(change, c, &mono)))
    });
    let lines = (!diff.hunks.is_empty()).then(|| {
        let mut rows: Vec<AnyElement> = Vec::new();
        for hunk in &diff.hunks {
            if hunk.skipped_before > 0 {
                rows.push(skipped_row(hunk.skipped_before, c));
            }
            rows.extend(hunk.lines.iter().map(|line| line_row(line, is_type, c, &mono)));
        }
        if diff.skipped_after > 0 {
            rows.push(skipped_row(diff.skipped_after, c));
        }
        v_flex()
            .gap_0p5()
            .child(section_label(if is_type { "File" } else { "Prose" }, c))
            .child(v_flex().border_1().border_color(c.border).rounded_sm().overflow_hidden().children(rows))
    });
    body.children(fields).children(lines).into_any_element()
}

fn section_label(label: &'static str, c: Colors) -> impl IntoElement {
    div().text_xs().font_semibold().text_color(c.muted).child(label.to_uppercase())
}

/// One field: its key, then the old value → the new one.
fn field_row(change: &FieldChange, c: Colors, mono: &SharedString) -> AnyElement {
    let (marker, values) = match (&change.old, &change.new) {
        (Some(old), Some(new)) => {
            let (old_spans, new_spans) = diff::words(old, new);
            let values = h_flex()
                .flex_wrap()
                .gap_x_1p5()
                .gap_y_0p5()
                .child(chip(&old_spans, c.removed, c.removed_strong, true))
                .child(div().text_color(c.muted).child("→"))
                .child(chip(&new_spans, c.added, c.added_strong, false));
            ("~", values)
        }
        (None, Some(new)) => ("+", h_flex().child(chip(&whole(new), c.added, c.added_strong, false))),
        (Some(old), None) => ("−", h_flex().child(chip(&whole(old), c.removed, c.removed_strong, true))),
        (None, None) => ("", h_flex()),
    };
    h_flex()
        .debug_selector({
            let key = change.key.clone();
            move || format!("diff-field-{key}")
        })
        .items_start()
        .gap_2()
        .text_sm()
        .child(div().flex_none().w(px(12.)).font_family(mono.clone()).text_color(c.muted).child(marker))
        .child(div().flex_none().w(px(110.)).truncate().text_color(c.muted).child(change.key.replace('_', " ")))
        .child(div().flex_1().min_w_0().child(values))
        .into_any_element()
}

fn whole(text: &str) -> Vec<Span> {
    vec![Span { text: text.to_owned(), changed: false }]
}

/// A value with a background; `struck` crosses out an old value.
fn chip(spans: &[Span], bg: Hsla, strong: Hsla, struck: bool) -> impl IntoElement {
    let text: String = spans.iter().map(|s| s.text.as_str()).collect();
    let empty = text.is_empty();
    let base = HighlightStyle {
        strikethrough: struck.then_some(StrikethroughStyle { thickness: px(1.), color: None }),
        ..Default::default()
    };
    div()
        .px_1()
        .rounded_sm()
        .bg(bg)
        .child(if empty {
            StyledText::new("(empty)")
        } else {
            StyledText::new(text).with_highlights(highlights(spans, strong, base))
        })
}

/// Highlights for spans: `base` on all of the text, and a stronger
/// background and an underline on the changed words.
pub(crate) fn passage(spans: &[Span], tint: Hsla) -> StyledText {
    let text = spans.iter().map(|span| span.text.as_str()).collect::<String>();
    let mut offset = 0;
    let changes = spans.iter().filter_map(|span| {
        let start = offset;
        offset += span.text.len();
        span.changed.then_some((start..offset, HighlightStyle {
            background_color: Some(tint),
            ..HighlightStyle::default()
        }))
    });
    StyledText::new(text).with_highlights(changes)
}

fn highlights(spans: &[Span], strong: Hsla, base: HighlightStyle) -> Vec<(std::ops::Range<usize>, HighlightStyle)> {
    let mut out = Vec::new();
    let mut at = 0;
    for span in spans {
        let range = at..at + span.text.len();
        at = range.end;
        let style = if span.changed {
            HighlightStyle {
                background_color: Some(strong),
                underline: Some(UnderlineStyle { thickness: px(1.), color: None, wavy: false }),
                ..base
            }
        } else {
            base
        };
        if style != HighlightStyle::default() && !range.is_empty() {
            out.push((range, style));
        }
    }
    out
}

/// A line of the prose or file: line numbers, marker, text.
fn line_row(line: &Line, fixed: bool, c: Colors, mono: &SharedString) -> AnyElement {
    let (marker, bg, strong) = match line.kind {
        LineKind::Same => (" ", None, c.hover),
        LineKind::Removed => ("−", Some(c.removed), c.removed_strong),
        LineKind::Added => ("+", Some(c.added), c.added_strong),
    };
    let number = |n: Option<usize>| {
        div()
            .flex_none()
            .w(px(30.))
            .pr_1()
            .text_right()
            .text_xs()
            .font_family(mono.clone())
            .text_color(c.muted)
            .children(n.map(|n| n.to_string()))
    };
    let text = line.text();
    let content = if text.is_empty() {
        // Keep the row's height for a blank line.
        StyledText::new(" ")
    } else {
        StyledText::new(text).with_highlights(highlights(&line.spans, strong, HighlightStyle::default()))
    };
    h_flex()
        .items_start()
        .when_some(bg, |this, bg| this.bg(bg))
        .text_sm()
        .child(number(line.old_number))
        .child(number(line.new_number))
        .child(div().flex_none().w(px(14.)).font_family(mono.clone()).text_color(c.muted).child(marker))
        .child(div().flex_1().min_w_0().pr_2().when(fixed, |this| this.font_family(mono.clone())).child(content))
        .into_any_element()
}

fn skipped_row(count: usize, c: Colors) -> AnyElement {
    let label = if count == 1 { "1 unchanged line".to_owned() } else { format!("{count} unchanged lines") };
    h_flex()
        .px_2()
        .py_0p5()
        .gap_1()
        .text_xs()
        .text_color(c.muted)
        .bg(c.hover)
        .child("⋯")
        .child(label)
        .into_any_element()
}
