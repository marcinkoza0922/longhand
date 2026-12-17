//! Map visible prose back to exact UTF-8 ranges in a scene. Use the
//! manuscript parser's own text events, before it merges adjacent runs.
//! In particular, never find the first occurrence of a selected string.

use std::ops::Range;

use pulldown_cmark::Event;

use super::{parse, sample};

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
    let mut offsets = Vec::new();
    let prose = crate::draft::output::mapped_text(source, false, Some(&mut offsets));
    let mut cut = sample::Cut {
        visible: Some(Vec::new()),
        remaining: usize::MAX,
        ..sample::Cut::default()
    };
    let content = parse::mapped(&prose, Some(&mut cut));
    let tokens = cut.visible.unwrap_or_default();
    let map = |p: sample::Paragraph| map_paragraph(p, &prose, &tokens, &offsets);
    let body = sample::paragraphs(&content.blocks, &cut.body, &[])
        .into_iter()
        .map(map)
        .collect();
    let notes = content
        .notes
        .iter()
        .zip(cut.notes)
        .map(|(blocks, ranges)| sample::paragraphs(blocks, &ranges, &[]).into_iter().map(map).collect())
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
    offsets: &[(usize, usize)],
) -> VisibleParagraph {
    let original = |at: usize, end: bool| {
        let i = offsets.partition_point(|&(pos, _)| pos < at || (!end && pos == at));
        at + i.checked_sub(1).and_then(|i| offsets.get(i)).map_or(0, |&(_, n)| n)
    };
    let mut pieces = Vec::new();
    let mut push = |shown: Range<usize>, range: Range<usize>| {
        // Removing a private highlight can join text on either side of
        // both of its delimiters into one Markdown text event.
        let mut start = range.start;
        let skip = offsets.partition_point(|&(at, _)| at <= range.start);
        for end in offsets
            .iter()
            .skip(skip)
            .map(|&(at, _)| at)
            .take_while(|&at| at < range.end && shown.len() == range.len())
            .chain([range.end])
        {
            if start < end {
                let visible = if shown.len() == range.len() {
                    shown.start + (start - range.start)..shown.start + (end - range.start)
                } else {
                    shown.clone()
                };
                pieces.push((visible, original(start, false)..original(end, true)));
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
    fn decodes_entities_and_keeps_the_source_through_paragraph_and_run_styles() {
        let prose = "> []{.para align=left}[one]{.run italic=yes} &amp;\n> [two]{.smallcaps}";
        let p = &paragraphs(prose)[0];
        assert_eq!(p.text, "one & two");
        for (range, expected) in [(0..3, "one"), (4..5, "&amp;"), (6..9, "two")] {
            assert_eq!(&prose[p.source(range).unwrap()], expected);
        }
    }
}
