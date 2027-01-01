//! Map visible prose back to exact UTF-8 ranges in a document. Use the
//! manuscript parser's own text events, before it merges adjacent runs.
//! In particular, never find the first occurrence of a selected string.

use std::ops::Range;

use pulldown_cmark::Event;

use super::{parse, sample};
use crate::draft::output::{RemovedBytes, mapped_text};

#[derive(Debug)]
pub struct VisibleParagraph {
    /// Rendered words, without footnote numbers.
    pub text: String,
    pieces: Vec<(Range<usize>, Range<usize>)>,
}

impl VisibleParagraph {
    /// Translate non-empty selections. A decoded entity (e.g. &amp;)
    /// maps to the full entity. Unknown syntax is never guessed.
    pub fn source(&self, range: Range<usize>) -> Option<Range<usize>> {
        if self.text.get(range.clone())?.is_empty() {
            return None;
        }
        let offset = |at: usize, end: bool| {
            let index = self
                .pieces
                .partition_point(|(shown, _)| shown.end < at || (!end && shown.end == at));
            let (shown, original) = self.pieces.get(index)?;
            if shown.len() == original.len() {
                Some(original.start + at.checked_sub(shown.start)?)
            } else if at == shown.start {
                Some(original.start)
            } else {
                (at == shown.end).then_some(original.end)
            }
        };
        Some(offset(range.start, false)?..offset(range.end, true)?)
    }

    /// Locate a stored mark in the current paragraph.
    pub fn visible(&self, at: usize) -> usize {
        let index = self.pieces.partition_point(|(_, source)| source.end <= at);
        let Some((shown, range)) = self.pieces.get(index) else {
            return self.text.len();
        };
        if range.len() == shown.len() {
            self.text
                .floor_char_boundary(shown.start + at.saturating_sub(range.start))
        } else {
            shown.start
        }
    }
}

/// The body only, in reading order. No metadata, scene labels, notes or cuts.
pub fn paragraphs(prose: &str) -> Vec<VisibleParagraph> {
    scene(prose).body
}

/// Same leaf order as a submission's IncludedScene with private highlights off.
pub struct VisibleScene {
    pub body: Vec<VisibleParagraph>,
    pub notes: Vec<Vec<VisibleParagraph>>,
}

pub fn scene(source: &str) -> VisibleScene {
    let (prose, offsets) = mapped_text(source, false);
    let mut cut = sample::Cut {
        visible: Some(Vec::new()),
        remaining: usize::MAX,
        ..sample::Cut::default()
    };
    let content = parse::mapped(&prose, Some(&mut cut));
    let tokens = cut.visible.unwrap_or_default();
    // Keep paragraphs and tokens in reader coordinates until each visible
    // piece has been matched to the corresponding text.
    let map = |p: sample::Paragraph| map_paragraph(p, &prose, &tokens, &offsets);
    let body = sample::paragraphs(&content.blocks, &cut.body, &RemovedBytes::EMPTY)
        .into_iter()
        .map(map)
        .collect();
    let notes = content
        .notes
        .iter()
        .zip(cut.notes)
        .map(|(blocks, ranges)| sample::paragraphs(blocks, &ranges, &RemovedBytes::EMPTY).into_iter().map(map).collect())
        .collect();
    VisibleScene { body, notes }
}

pub(super) struct Fragment {
    range: Range<usize>,
    text: String,
}

pub(super) fn collect(out: &mut Vec<Fragment>, events: &[(Event<'_>, Range<usize>)], markers: bool) {
    for (event, range) in events {
        let text = match event {
            Event::Text(s) => s.as_ref(),
            Event::SoftBreak => " ",
            Event::HardBreak => "\n",
            Event::FootnoteReference(_)
            | Event::Start(_)
            | Event::End(_)
            | Event::Code(_)
            | Event::Rule
            | Event::Html(_)
            | Event::InlineHtml(_)
            | Event::TaskListMarker(_)
            | Event::InlineMath(_)
            | Event::DisplayMath(_) => continue,
        };
        if markers && text.len() == range.len() {
            // Spans were blanked with single-byte control characters.
            let mut at = range.start;
            for part in text.split(|c| ('\u{e}'..='\u{1a}').contains(&c)) {
                if !part.is_empty() {
                    out.push(Fragment { range: at..at + part.len(), text: part.into() });
                }
                at += part.len() + 1;
            }
        } else {
            out.push(Fragment {
                range: range.clone(),
                text: text.into(),
            });
        }
    }
}

fn map_paragraph(
    p: sample::Paragraph,
    prose: &str,
    tokens: &[Fragment],
    offsets: &RemovedBytes,
) -> VisibleParagraph {
    let mut pieces = Vec::new();
    let mut push = |shown: Range<usize>, range: Range<usize>| {
        if range.is_empty() {
            return;
        }
        if offsets.is_empty() {
            pieces.push((shown, range));
            return;
        }
        // Decoded entities and other length-changing tokens are indivisible.
        if shown.len() != range.len() {
            pieces.push((shown, offsets.visible_range(range)));
            return;
        }
        // Removing a private highlight can join text on either side of
        // both of its delimiters into one Markdown text event.
        let mut start = range.start;
        for end in offsets.boundaries(&range).chain([range.end]) {
            if start < end {
                let visible = shown.start + (start - range.start)..shown.start + (end - range.start);
                pieces.push((visible, offsets.visible_range(start..end)));
            }
            start = end;
        }
    };
    if prose
        .get(p.source.clone())
        .is_some_and(|s| s.trim_end_matches(['\r', '\n']) == p.text)
    {
        push(0..p.text.len(), p.source.start..p.source.start + p.text.len());
    } else {
        let mut cursor = 0;
        let index = tokens.partition_point(|t| t.range.start < p.source.start);
        for token in tokens.iter().skip(index).take_while(|t| t.range.end <= p.source.end) {
            if !p.text.get(cursor..).is_some_and(|s| s.starts_with(&token.text)) {
                cursor = usize::MAX;
                break;
            }
            push(cursor..cursor + token.text.len(), token.range.clone());
            cursor += token.text.len();
        }
        if cursor != p.text.len() {
            pieces.clear();
        }
    }
    VisibleParagraph { text: p.text, pieces }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_repeated_words_emphasis_redactions_and_notes() {
        let prose = "Mára *Mára*[^sea] [Mára]{.run highlight=#ffaa00} **Mára**.\n\n[^sea]: *Same*.";
        let page = scene(prose);
        let p = &page.body[0];
        assert_eq!(page.body.len(), 1);
        assert_eq!(p.text, "Mára Mára Mára Mára.");
        for ((from, word), (at, _)) in p.text.match_indices("Mára").zip(prose.match_indices("Mára")) {
            assert_eq!(p.source(from..from + word.len()), Some(at..at + word.len()));
            assert_eq!(p.visible(at), from);
        }
        assert_eq!(&prose[p.source(6..17).unwrap()], "Mára*[^sea] [Mára");
        assert_eq!(&prose[page.notes[0][0].source(0..4).unwrap()], "Same");
        assert!(p.source(2..3).is_none());
    }

    #[test]
    fn adjacent_highlights_leave_exact_utf8_selections_in_body_and_notes() {
        let prose = "à[É]{.run highlight=#FFDDAA}[海]{.run highlight=#AABBCC}岸[^n]\n\n\
                     [^n]: [œ]{.run highlight=#FFDDAA}[🌊]{.run highlight=#AABBCC}";
        let page = scene(prose);
        for (p, expected) in [(&page.body[0], "àÉ海岸"), (&page.notes[0][0], "œ🌊")] {
            assert_eq!(p.text, expected);
            for (at, c) in expected.char_indices() {
                let start = prose.find(c).unwrap();
                assert_eq!(p.source(at..at + c.len_utf8()), Some(start..start + c.len_utf8()));
                assert_eq!(p.visible(start), at);
            }
        }
        let both = page.body[0].source("à".len().."àÉ海".len()).unwrap();
        assert_eq!(&prose[both], "É]{.run highlight=#FFDDAA}[海");
    }

    #[test]
    fn a_highlight_inside_a_decoded_entity_keeps_the_entity_whole() {
        let prose = "&[am]{.run highlight=#FFDDAA}p;";
        let p = &paragraphs(prose)[0];
        assert_eq!(p.text, "&");
        assert_eq!(p.source(0..1), Some(0..prose.len()));
    }

    #[test]
    fn decodes_entities_and_keeps_the_source_through_paragraph_and_run_styles() {
        let prose = "> []{.para align=left}[one]{.run italic=yes} &amp;\n> [two]{.smallcaps}";
        let p = &paragraphs(prose)[0];
        assert_eq!(p.text, "one & two");
        for (range, expected) in [(0..3, "one"), (4..5, "&amp;"), (6..9, "two")] {
            assert_eq!(&prose[p.source(range).unwrap()], expected);
        }
    }
}
