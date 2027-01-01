//! Split and join documents, tracking each piece of text so its anchors
//! can follow it (`docs/design/editor/split-and-merge.md`).
//!
//! Footnotes are per document, so each part of a split gets the definitions it
//! refers to, and two notes with one label are told apart when joining.

use std::collections::BTreeMap;
use std::ops::Range;

use pulldown_cmark::{Event, Options, Parser, Tag};

use crate::markdown::{self, SpanKind};

/// Optional scene break between joined documents.
const SCENE_BREAK: &str = "***";
const PARAGRAPH_BREAK: &str = "\n\n";

/// Text taken from a document.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Piece {
    /// Index of the source document in text order.
    source: usize,
    from: Range<usize>,
    /// Where it starts in the new text.
    to: usize,
}

/// Composed prose and the original positions of its pieces.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Composed {
    pub visible_break: bool,
    text: String,
    pieces: Vec<Piece>,
}

impl Composed {
    pub fn text(&self) -> &str {
        &self.text
    }

    /// End of the document, including footnotes. A mark goes here when
    /// its original location has gone.
    pub fn end(&self) -> usize {
        self.text.trim_end().len()
    }

    /// Where the text of `source` starts.
    pub fn start_of(&self, source: usize) -> usize {
        self.pieces.iter().find(|p| p.source == source).map_or_else(|| self.end(), |p| p.to)
    }

    /// Where the text at `range` of the prose of `source` is now, trimmed
    /// to what is here; `None` if none of it is. A point is kept where it
    /// touches a piece.
    pub fn place(&self, source: usize, range: &Range<usize>) -> Option<Range<usize>> {
        let mut found: Option<Range<usize>> = None;
        for piece in self.pieces.iter().filter(|p| p.source == source) {
            let (start, end) = (range.start.max(piece.from.start), range.end.min(piece.from.end));
            if start > end || (start == end && !range.is_empty()) {
                continue;
            }
            let here = piece.to + (start - piece.from.start)..piece.to + (end - piece.from.start);
            found = Some(match found {
                // The first place a point touches.
                Some(so_far) if range.is_empty() => so_far,
                Some(so_far) => so_far.start.min(here.start)..so_far.end.max(here.end),
                None => here,
            });
        }
        found
    }

    fn push(&mut self, text: &str) {
        self.text.push_str(text);
    }

    /// Add `range` of the prose of `source`, with the footnote labels in it
    /// changed as `labels` says.
    fn take(&mut self, source: usize, prose: &str, range: Range<usize>, labels: &[(Range<usize>, String)]) {
        let mut at = range.start;
        for (label, new) in labels.iter().filter(|(l, _)| range.start <= l.start && l.end <= range.end) {
            self.take_as_is(source, prose, at..label.start);
            self.push(new);
            at = label.end;
        }
        self.take_as_is(source, prose, at..range.end);
    }

    fn take_as_is(&mut self, source: usize, prose: &str, range: Range<usize>) {
        let Some(text) = prose.get(range.clone()).filter(|text| !text.is_empty()) else { return };
        self.pieces.push(Piece { source, from: range, to: self.text.len() });
        self.push(text);
    }

    /// Start a new paragraph, if there is text before it.
    fn paragraph(&mut self) {
        if !self.text.is_empty() {
            self.push(PARAGRAPH_BREAK);
        }
    }
}

/// A footnote's definition: the whole block, trimmed, and its label.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Definition {
    range: Range<usize>,
    label: Range<usize>,
}

/// The footnotes in a document.
#[derive(Debug, Default)]
struct Footnotes {
    definitions: Vec<Definition>,
    /// The labels of the references: in `[^1]`, the `1`.
    references: Vec<Range<usize>>,
}

/// Labels are compared without case, as Markdown does.
fn key(prose: &str, label: &Range<usize>) -> String {
    prose.get(label.clone()).unwrap_or_default().to_lowercase()
}

fn definition(prose: &str, range: &Range<usize>) -> Option<Definition> {
    let text = prose.get(range.clone())?;
    let (open, close) = text.find("[^").zip(text.find(']'))?;
    let label = range.start + open + 2..range.start + close;
    (!label.is_empty()).then(|| Definition { range: range.start..range.start + text.trim_end().len(), label })
}

impl Footnotes {
    fn of(prose: &str) -> Self {
        let mut out = Self::default();
        for (event, range) in Parser::new_ext(prose, Options::ENABLE_FOOTNOTES).into_offset_iter() {
            let Some(note) = definition(prose, &range) else { continue };
            if let Event::Start(Tag::FootnoteDefinition(_)) = event {
                out.definitions.push(note);
            } else if let Event::FootnoteReference(_) = event {
                out.references.push(note.label);
            }
        }
        out
    }

    /// Where the run of definitions that ends the prose starts; the end of
    /// the text before it, if there is none.
    fn trailing(&self, prose: &str) -> usize {
        let mut end = prose.trim_end().len();
        for definition in self.definitions.iter().rev() {
            if definition.range.end != end {
                break;
            }
            end = prose.get(..definition.range.start).unwrap_or_default().trim_end().len();
        }
        end
    }

    fn labels(&self) -> impl Iterator<Item = &Range<usize>> {
        self.definitions.iter().map(|d| &d.label).chain(&self.references)
    }
}

/// `range` of `prose` without the blank space around it, or the scene
/// breaks on the side where the text was split.
fn trimmed(prose: &str, mut range: Range<usize>, breaks: &[Range<usize>]) -> Range<usize> {
    loop {
        let text = prose.get(range.clone()).unwrap_or_default();
        range.end = range.start + text.trim_end().len();
        range.start += text.len() - text.trim_start().len();
        if range.start >= range.end {
            return range.end..range.end;
        }
        if let Some(first) = breaks.iter().find(|b| b.start == range.start && b.end <= range.end) {
            range.start = first.end;
        } else if let Some(last) = breaks.iter().find(|b| b.end == range.end && b.start >= range.start) {
            range.end = last.start;
        } else {
            return range;
        }
    }
}

pub(super) struct Side {
    range: Range<usize>,
    texts: Vec<Range<usize>>,
    visible_break: bool,
}

/// The same cut determines menu availability and the actual split. A
/// definition alone isn't prose, even when the cursor is inside it.
pub(super) fn split_ranges(prose: &str, at: usize, spans: &[markdown::Span]) -> Option<[Side; 2]> {
    prose.get(..at)?;
    let breaks: Vec<_> = spans.iter().filter(|s| s.kind == SpanKind::SceneBreak).map(|s| s.range.clone()).collect();
    let definitions: Vec<_> = spans.iter().filter(|s| s.kind == SpanKind::FootnoteDef)
        .filter_map(|s| definition(prose, &s.range).map(|note| note.range)).collect();
    // A footnote or a scene break the cursor is in stays whole.
    let whole = definitions.iter().chain(&breaks);
    let at = whole.into_iter().find(|r| r.start < at && at < r.end).map_or(at, |r| r.start);
    let side = |range: Range<usize>, first: bool| {
        let near: Vec<_> = breaks.iter()
            .filter(|b| if first { blank(prose, b.end..range.end) } else { blank(prose, range.start..b.start) })
            .cloned().collect();
        let visible_break = near.iter().any(|b| prose.get(b.clone()) == Some(markdown::VISIBLE_BREAK));
        let mut from = range.start;
        let ends = definitions.iter().filter(|d| range.contains(&d.start))
            .map(|d| (d.start, d.end)).chain([(range.end, range.end)]);
        let mut texts = Vec::new();
        for (end, next) in ends {
            let text = trimmed(prose, from..end, &near);
            if !text.is_empty() {
                texts.push(text);
            }
            from = next;
        }
        (!texts.is_empty()).then_some(Side { range, texts, visible_break })
    };
    Some([side(0..at, true)?, side(at..prose.len(), false)?])
}

/// Split a document at `at`, trimming whitespace and scene breaks there.
/// Both parts keep any shared footnotes. Return `None` if either part
/// would have no text.
pub(crate) fn split(prose: &str, at: usize) -> Option<(Composed, Composed)> {
    let sides = split_ranges(prose, at, &markdown::spans(prose))?;
    let notes = Footnotes::of(prose);
    let referring = |label: &str, side: &Range<usize>| {
        notes.references.iter().any(|r| {
            let in_definition = notes.definitions.iter().any(|d| d.range.start <= r.start && r.end <= d.range.end);
            !in_definition && side.contains(&r.start) && key(prose, r) == label
        })
    };
    let ends_with_newline = prose.ends_with('\n');
    let [left, right] = sides;
    let at = left.range.end;
    let (open, close) = crate::draft::edit::split_markers(prose, at);
    let compose = |source: &Side, other: &Range<usize>, first: bool| {
        let side = &source.range;
        let mut part = Composed { visible_break: source.visible_break, ..Default::default() };
        for text in &source.texts {
            part.paragraph();
            if !first && part.text.is_empty() { part.push(&open); }
            let last = text.end <= at && prose.get(text.end..at).is_some_and(|s| s.trim().is_empty());
            part.take(0, prose, text.clone(), &[]);
            if first && last { part.push(&close); }
        }
        for definition in &notes.definitions {
            let label = key(prose, &definition.label);
            let here = side.contains(&definition.range.start);
            if referring(&label, side) || (here && !referring(&label, other)) {
                part.paragraph();
                part.take(0, prose, definition.range.clone(), &[]);
            }
        }
        if ends_with_newline {
            part.push("\n");
        }
        part
    };
    Some((compose(&left, &right.range, true), compose(&right, &left.range, false)))
}

/// Whether `range` holds nothing but blank space and scene breaks.
fn blank(prose: &str, range: Range<usize>) -> bool {
    let text = prose.get(range).unwrap_or_default();
    text.lines().all(|line| line.chars().all(|c| c.is_whitespace() || matches!(c, '*' | '-' | '_')))
}

/// Join two documents with an optional scene break. Collect trailing
/// footnotes at the end in document order, renaming conflicting labels.
pub(crate) fn join(first: &str, second: &str, scene_break: bool) -> Composed {
    join_with_marker(first, second, scene_break.then_some(SCENE_BREAK))
}

pub(crate) fn join_with_marker(first: &str, second: &str, marker: Option<&str>) -> Composed {
    let (notes, others) = (Footnotes::of(first), Footnotes::of(second));
    let renamed = renamed_labels((first, &notes), (second, &others));
    let mut out = Composed::default();
    let bodies = [(first, notes.trailing(first)), (second, others.trailing(second))];
    for (source, (prose, end)) in bodies.iter().enumerate() {
        let body = trimmed(prose, 0..*end, &[]);
        if body.is_empty() {
            continue;
        }
        if let Some(marker) = marker && !out.text.is_empty() {
            out.paragraph();
            out.push(marker);
        }
        out.paragraph();
        out.take(source, prose, body, if source == 0 { &[] } else { &renamed });
    }
    for (source, (prose, end)) in bodies.iter().enumerate() {
        let footnotes = trimmed(prose, *end..prose.len(), &[]);
        if !footnotes.is_empty() {
            out.paragraph();
            out.take(source, prose, footnotes, if source == 0 { &[] } else { &renamed });
        }
    }
    if first.ends_with('\n') || second.ends_with('\n') {
        out.push("\n");
    }
    out
}

/// Rename conflicting labels in the second document in text order.
/// Numeric labels get the next free number.
fn renamed_labels(first: (&str, &Footnotes), second: (&str, &Footnotes)) -> Vec<(Range<usize>, String)> {
    let keys = |(prose, notes): (&str, &Footnotes)| notes.labels().map(|l| key(prose, l)).collect::<Vec<_>>();
    let taken = keys(first);
    let mut used: Vec<String> = taken.iter().cloned().chain(keys(second)).collect();
    let mut names: BTreeMap<String, String> = BTreeMap::new();
    let mut out = Vec::new();
    let mut labels: Vec<&Range<usize>> = second.1.labels().collect();
    labels.sort_by_key(|l| l.start);
    labels.dedup();
    for label in labels {
        let old = key(second.0, label);
        if !taken.contains(&old) {
            continue;
        }
        let new = names.entry(old).or_insert_with_key(|old| {
            let number = old.parse::<u32>().is_ok();
            let free = (1u32..)
                .map(|n| if number { n.to_string() } else { format!("{old}-{}", n.saturating_add(1)) })
                .find(|name| !used.contains(name))
                .expect("labels don't run out");
            used.push(free.clone());
            free
        });
        out.push((label.clone(), new.clone()));
    }
    out
}

#[cfg(test)]
mod tests;
