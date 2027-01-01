//! Formatting changes only marker ranges. The editor can record them
//! together while keeping every anchored byte of prose in place.

use super::{Properties, Span, Styles, resolve, spans};
use crate::markdown::{self, SpanKind};
use std::ops::Range;

pub type Changes = Vec<(Range<usize>, String)>;

pub fn paragraph_prefix(text: &str, at: usize) -> &str {
    let Some(head) = text.get(..at) else { return "" };
    let start = head.rfind("\n\n").map_or(0, |i| i + 2);
    let paragraph = head.get(start..).unwrap_or_default();
    spans(paragraph).first().filter(|s| s.paragraph).and_then(|s| paragraph.get(s.outer.clone())).unwrap_or("")
}

pub fn split_markers(text: &str, at: usize) -> (String, String) {
    let mut open = continuation(text, at);
    let mut close = String::new();
    let mut pairs: Vec<_> = spans(text).into_iter().filter(|s| !s.paragraph).map(|s| s.markers()).collect();
    for s in markdown::spans(text) {
        let n = if s.kind == SpanKind::Emphasis {
            1
        } else if s.kind == SpanKind::Strong {
            2
        } else {
            continue;
        };
        pairs.push([s.range.start..s.range.start + n, s.range.end - n..s.range.end]);
    }
    pairs.sort_by_key(|pair| pair.first().map(|r| r.start));
    for [left, right] in pairs {
        if left.end < at && at < right.start {
            open.push_str(text.get(left).unwrap_or_default());
            close.insert_str(0, text.get(right).unwrap_or_default());
        }
    }
    (open, close)
}

pub(crate) fn continuation(text: &str, at: usize) -> String {
    let prefix = paragraph_prefix(text, at);
    spans(prefix).first().map_or_else(String::new, |s| {
        if !s.props.on("reveal") { return prefix.to_owned(); }
        let mut props = s.props.clone();
        props.remove("reveal");
        props.prefix()
    })
}

#[derive(Debug, Clone)]
pub struct Run {
    pub range: Range<usize>,
    pub paragraph: Properties,
    pub direct: Properties,
    pub effective: Properties,
}

fn properties(spans: &[Span], at: usize) -> Properties {
    let mut result = Properties::default();
    for span in spans.iter().filter(|s| !s.paragraph && s.inner.start <= at && at <= s.inner.end) {
        result.overlay(&span.props);
    }
    result
}

// Each table is sorted by source offset. Visit only this paragraph's
// markers, even when a long imported scene has thousands of styles.
fn within<'a, T>(items: &'a [T], p: &Range<usize>, start: impl Fn(&T) -> usize) -> &'a [T] {
    let from = items.partition_point(|i| start(i) < p.start);
    let to = items.partition_point(|i| start(i) < p.end);
    items.get(from..to).unwrap_or_default()
}

fn note_prefix(paragraph: &str) -> Option<usize> {
    let (label, _) = paragraph.strip_prefix("[^")?.split_once("]:")?;
    (!label.is_empty() && !label.contains(['[', ']']) && !label.contains(char::is_whitespace))
        .then_some(4 + label.len())
}

/// Flatten only the draft spans. Existing Markdown delimiters, footnotes
/// and escapes remain independently editable.
pub fn runs(text: &str, styles: &Styles) -> Vec<Run> {
    let md = markdown::spans(text);
    let markers = markdown::concealed_from_spans(text, &md);
    runs_from_spans(text, styles, &md, &markers)
}

/// Resolve formatting using the editor's existing Markdown parse. Both
/// tables must be from the same revision of `text`.
pub fn runs_from_spans(
    text: &str,
    styles: &Styles,
    md: &[markdown::Span],
    markers: &[markdown::Concealed],
) -> Vec<Run> {
    let spans = spans(text);
    let mut runs = Vec::new();
    for p in crate::text::paragraphs(text) {
        let spans = within(&spans, &p, |s| s.outer.start);
        let md = within(md, &p, |s| s.range.start);
        let markers = within(markers, &p, |m| m.range.start);
        let paragraph =
            spans.iter().find(|s| s.paragraph && s.outer.start == p.start).map(|s| s.props.clone()).unwrap_or_default();
        let mut at = p.start + text.get(p.clone()).and_then(note_prefix).unwrap_or(0);
        let mut push = |range: Range<usize>| {
            if range.is_empty() {
                return;
            }
            let direct = properties(spans, range.start);
            let mut effective = resolve(styles, &paragraph, &direct);
            if md.iter().any(|s| s.kind == SpanKind::BlockQuote && s.range.contains(&range.start)) {
                for key in ["left", "right"] {
                    if effective.get(key).is_none() { effective.set(key, "24"); }
                }
            }
            for s in md.iter().filter(|s| s.range.contains(&range.start)) {
                if s.kind == SpanKind::Emphasis {
                    effective.set("italic", "yes");
                }
                if s.kind == SpanKind::Strong {
                    effective.set("bold", "yes");
                }
            }
            runs.push(Run { range, direct, effective, paragraph: paragraph.clone() });
        };
        for m in markers {
            if m.range.start < at {
                continue;
            }
            // A backslash escape belongs to the punctuation it protects.
            // Splitting between them would escape the new '[' instead.
            if text.get(m.range.clone()) == Some("\\") && text.get(m.range.end..).is_some_and(|s| !s.starts_with('\n'))
            {
                continue;
            }
            push(at..m.range.start);
            at = m.range.end;
        }
        push(at..p.end);
    }
    runs
}

pub fn sample(text: &str, selection: Range<usize>, styles: &Styles) -> Vec<Run> {
    sample_runs(text, selection, styles, &runs(text, styles)).into_owned()
}

/// Sample an already resolved scene as the selection moves. A caret can
/// touch the end of a run, while a selection must overlap its text.
pub fn sample_runs<'a>(
    text: &str,
    selection: Range<usize>,
    styles: &Styles,
    runs: &'a [Run],
) -> std::borrow::Cow<'a, [Run]> {
    let caret = selection.is_empty();
    let start = runs.partition_point(|r| r.range.end < selection.start || !caret && r.range.end == selection.start);
    let end = runs.partition_point(|r| r.range.start < selection.end || caret && r.range.start == selection.end);
    if let Some(selected) = runs.get(start..end).filter(|s| !s.is_empty()) {
        return std::borrow::Cow::Borrowed(selected);
    }
    let paragraph =
        spans(paragraph_prefix(text, selection.start)).first().map(|s| s.props.clone()).unwrap_or_default();
    let direct = properties(&spans(text), selection.start);
    let effective = resolve(styles, &paragraph, &direct);
    std::borrow::Cow::Owned(vec![Run { range: selection, direct, paragraph, effective }])
}

#[derive(Clone)]
pub enum Change {
    Layout(&'static str, bool),
    Character(Properties),
    Paragraph(Properties),
    Both(Properties, Properties),
    /// Move the sampled overrides into the new definition, so that
    /// editing it later also changes the passage it was created from.
    Create {
        id: String,
        style: super::Style,
    },
    Body,
    Clear,
}

pub struct Plan {
    pub edits: Changes,
    pub selection: Range<usize>,
}

impl Plan {
    pub fn apply(&self, text: &str) -> String {
        let mut result = text.to_string();
        for (range, value) in self.edits.iter().rev() {
            result.replace_range(range.clone(), value);
        }
        result
    }
}

pub fn plan(text: &str, selection: Range<usize>, change: &Change) -> Plan {
    let mut edits = Changes::new();
    let chosen;
    let mut definition = None;
    let mut change = change;
    if let Change::Create { id, style } = change {
        let mut reference = Properties::default();
        reference.set("style", id);
        chosen = if style.paragraph { Change::Paragraph(reference) } else { Change::Character(reference) };
        change = &chosen;
        definition = Some(&style.properties);
    }
    if text.get(selection.clone()).is_none() {
        return Plan { edits, selection };
    }
    let spans = spans(text);
    let mut paragraphs = crate::text::paragraphs(text);
    if selection.is_empty() && !paragraphs.iter().any(|p| p.start <= selection.start && selection.start <= p.end) {
        paragraphs.push(selection.clone());
    }
    let mut touched = paragraphs.into_iter().filter(|p| {
        p.start <= selection.end && p.end >= selection.start && (selection.is_empty() || p.start != selection.end)
    }).peekable();
    let mut first = true;
    while let Some(p) = touched.next() {
        let source = text.get(p.clone()).unwrap_or_default();
        if crate::cells::block(source).is_some() || note_prefix(source).is_some() || matches!(source, "***" | "---" | "* * *" | "#") {
            continue;
        }
        let prefix = within(&spans, &p, |s| s.outer.start).first().filter(|s| s.paragraph && s.outer.start == p.start);
        let mut props = prefix.map(|s| s.props.clone()).unwrap_or_default();
        match change {
            Change::Paragraph(add) | Change::Both(_, add) => {
                inherit(&mut props, definition);
                props.overlay(add);
            }
            // docs/spec/editor.md#edit-034. A reveal belongs to one incoming boundary.
            Change::Layout(key, enabled) => {
                if *key == "reveal" && !first { break; }
                first = false;
                props.remove(key);
                if *enabled {
                    let value = match *key {
                        "keep" if touched.peek().is_some() => "next",
                        "keep" => "end",
                        _ => "yes",
                    };
                    props.set(key, value);
                }
            }
            Change::Body => props.0.retain(|k, _| matches!(k.as_str(), "keep" | "shape" | "reveal")),
            Change::Clear => props.0.retain(|k, _| matches!(k.as_str(), "style" | "keep" | "shape" | "reveal")),
            Change::Character(_) | Change::Create { .. } => continue,
        }
        let range = prefix.map_or(p.start..p.start, |s| s.outer.clone());
        let value = props.prefix();
        if text.get(range.clone()) != Some(&value) {
            edits.push((range, value));
        }
    }
    if let Change::Character(add) | Change::Both(add, _) = change
        && selection.is_empty()
        && !add.is_empty()
    {
        if crate::cells::markers(text).iter().any(|r| r.contains(&selection.start)) {
            return Plan { edits, selection };
        }
        // The buffer permits the caret before or inside a paragraph prefix.
        // Place the typing position after it, even when also replacing it.
        let at = spans
            .iter()
            .find(|s| s.paragraph && s.outer.contains(&selection.start))
            .map_or(selection.start, |s| s.outer.end);
        let mut props = properties(&spans, at);
        inherit(&mut props, definition);
        props.overlay(add);
        let mut marker = props.wrap("");
        let mut cursor = at + 1;
        // An empty run is a typing position. Reuse it when the next
        // command adds a second property before the first keystroke.
        let mut range = at..at;
        if let Some(s) = spans.iter().find(|s| !s.paragraph && s.inner == selection) {
            range = s.outer.clone();
            cursor = range.start + 1;
        } else if let Some(s) = spans.iter().find(|s| !s.paragraph && s.inner.end == at) {
            marker.insert_str(0, text.get(s.inner.end..s.outer.end).unwrap_or_default());
            range.end = s.outer.end;
            cursor = range.end + 1;
        }
        for (r, v) in &edits {
            if r.end <= range.start {
                cursor = cursor.saturating_sub(r.len()) + v.len();
            }
        }
        if let Some((r, v)) = edits.last_mut()
            && range.is_empty()
            && r == &range
        {
            v.push_str(&marker);
        } else {
            edits.push((range, marker));
        }
        return Plan { edits, selection: cursor..cursor };
    }
    if !selection.is_empty()
        && (matches!(change, Change::Character(_) | Change::Both(..) | Change::Clear) || definition.is_some())
    {
        rewrite(text, &selection, change, definition, &spans, &mut edits);
    }
    if selection.is_empty()
        && matches!(change, Change::Clear)
        && let Some(s) = spans.iter().find(|s| !s.paragraph && s.inner == selection)
    {
        let mut direct = s.props.clone();
        direct.0.retain(|k, _| k == "style");
        edits.push((s.outer.clone(), direct.wrap("")));
    }
    edits.sort_by_key(|(r, _)| (r.start, r.end));
    // A single command can insert a paragraph prefix and a run at
    // exactly the same position. The input expects distinct ranges.
    edits.dedup_by(|next, previous| {
        if previous.0.start == next.0.start && previous.0.is_empty() {
            previous.0.end = next.0.end;
            previous.1.push_str(&next.1);
            true
        } else {
            false
        }
    });
    let map = |at: usize, start: bool| {
        let mut result = at;
        for (r, v) in &edits {
            if r.start > at || (r.start == at && !start) {
                break;
            }
            result = result.saturating_sub(r.end.min(at) - r.start) + v.len();
        }
        result
    };
    let start = map(selection.start, true);
    let end = if selection.is_empty() { start } else { map(selection.end, false).max(start) };
    Plan { edits, selection: start..end }
}

fn inherit(props: &mut Properties, definition: Option<&Properties>) {
    if let Some(definition) = definition {
        props.0.retain(|k, v| definition.get(k) != Some(v));
    }
}

// Rebuild the gaps between text runs in touched paragraphs. Restrict
// edits to gaps even when a selection starts and ends in different spans.
fn rewrite(
    text: &str,
    selection: &Range<usize>,
    change: &Change,
    definition: Option<&Properties>,
    spans: &[Span],
    edits: &mut Changes,
) {
    let runs = runs(text, &Styles::new());
    let mut gaps = std::collections::BTreeMap::<usize, (usize, String)>::new();
    for p in crate::text::paragraphs(text) {
        if p.start >= selection.end || p.end <= selection.start {
            continue;
        }
        for s in within(spans, &p, |s| s.outer.start).iter().filter(|s| !s.paragraph) {
            for marker in s.markers() {
                gaps.entry(marker.start).or_default().0 = marker.len();
            }
        }
        for r in within(&runs, &p, |r| r.range.start) {
            let mut start = r.range.start;
            for end in [selection.start, selection.end, r.range.end] {
                if end <= start || end > r.range.end {
                    continue;
                }
                let mut props = r.direct.clone();
                if selection.contains(&start) {
                    inherit(&mut props, definition);
                    match change {
                        Change::Character(add) | Change::Both(add, _) => props.overlay(add),
                        Change::Clear => props.0.retain(|k, _| k == "style"),
                        Change::Layout(..) | Change::Body | Change::Paragraph(_) | Change::Create { .. } => {}
                    }
                }
                if !props.is_empty() {
                    gaps.entry(start).or_default().1.push('[');
                    gaps.entry(end).or_default().1.push_str(&format!("]{{{}}}", props.attrs(false)));
                }
                start = end;
            }
        }
    }
    let mut merged: Changes = Vec::new();
    for (at, (len, marker)) in gaps {
        if let Some((range, value)) = merged.last_mut()
            && range.end == at
        {
            range.end += len;
            value.push_str(&marker);
        } else {
            merged.push((at..at + len, marker));
        }
    }
    edits.extend(merged.into_iter().filter(|(r, v)| text.get(r.clone()) != Some(v)));
    if matches!(change, Change::Clear) {
        for s in markdown::spans(text) {
            let n = if s.kind == SpanKind::Emphasis {
                1
            } else if s.kind == SpanKind::Strong {
                2
            } else {
                continue;
            };
            if selection.start <= s.range.start + n && selection.end >= s.range.end - n {
                edits.push((s.range.start..s.range.start + n, String::new()));
                edits.push((s.range.end - n..s.range.end, String::new()));
            }
        }
    }
}
