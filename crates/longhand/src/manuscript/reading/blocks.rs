//! A scene's prose as the paragraphs the reading page shows: without its
//! Markdown markers, with its emphasis as ranges, and with where each piece
//! is in the scene, so that a place on the page can be opened there.

use std::ops::Range;

use longhand_core::markdown::{ConcealKind, SpanKind, concealed_from_spans, spans};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlockKind {
    Paragraph,
    Quote,
    SceneBreak,
}

/// A line of the source that isn't blank, which is a paragraph.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block {
    pub kind: BlockKind,
    pub text: String,
    /// Ranges of `text`, in order, that look different from the rest.
    pub styles: Vec<(Range<usize>, SpanKind)>,
    pub draft: Vec<(Range<usize>, longhand_core::draft::Properties)>,
    /// No blank line before it, so no space either.
    pub tight: bool,
    /// Where it starts in the scene.
    pub start: usize,
    /// Pieces of `text`: where each starts in it and in the scene.
    pieces: Vec<(usize, usize)>,
}

impl Block {
    /// Where the byte `at` of the text is in the scene.
    pub fn source(&self, at: usize) -> usize {
        let piece = self.pieces.iter().rfind(|(shown, _)| *shown <= at);
        piece.map_or(self.start, |(shown, source)| source + (at.min(self.text.len()) - shown))
    }
}

#[cfg(test)]
pub fn blocks(prose: &str) -> Vec<Block> {
    formatted(prose, &Default::default())
}

pub fn formatted(prose: &str, styles: &longhand_core::draft::Styles) -> Vec<Block> {
    let runs = if styles.is_empty() && !prose.contains("]{.") {
        Vec::new()
    } else {
        longhand_core::draft::edit::runs(prose, styles)
    };
    let spans = spans(prose);
    let hidden = concealed_from_spans(prose, &spans);
    let mut blocks = Vec::new();
    let (mut offset, mut tight) = (0, false);
    let (mut hi, mut si, mut ri) = (0usize, 0usize, 0usize);
    for line in prose.split_inclusive('\n') {
        let start = offset;
        offset += line.len();
        if line.trim().is_empty() {
            tight = false;
            continue;
        }
        let range = start..start + line.trim_end().len();
        let mut block = Block {
            kind: BlockKind::Paragraph,
            text: String::new(),
            styles: Vec::new(),
            draft: Vec::new(),
            tight,
            start,
            pieces: Vec::new(),
        };
        let mut at = range.start;
        while hi < hidden.len() && hidden.get(hi).is_some_and(|h| h.range.start < range.start) {
            hi += 1;
        }
        let mut h_idx = hi;
        while let Some(hidden) = hidden.get(h_idx) {
            if hidden.range.start >= range.end {
                break;
            }
            if hidden.range.end <= range.end {
                block.push(prose, at..hidden.range.start);
                match &hidden.kind {
                    ConcealKind::Marker => {}
                    ConcealKind::Quote => block.kind = BlockKind::Quote,
                    ConcealKind::SceneBreak => block.kind = BlockKind::SceneBreak,
                    ConcealKind::FootnoteRef(label) => {
                        let from = block.text.len();
                        block.pieces.push((from, hidden.range.start));
                        block.text.push_str(label);
                        block.styles.push((from..block.text.len(), SpanKind::FootnoteRef));
                    }
                }
                at = hidden.range.end;
            }
            h_idx += 1;
        }
        block.push(prose, at..range.end);
        while si < spans.len() && spans.get(si).is_some_and(|s| s.range.end <= range.start) {
            si += 1;
        }
        for span in spans.get(si..).unwrap_or_default() {
            if span.range.start >= range.end {
                break;
            }
            if span.range.end > range.start
                && matches!(span.kind, SpanKind::Emphasis | SpanKind::Strong | SpanKind::Heading | SpanKind::FootnoteDef)
            {
                let shown = block.shown(span.range.start)..block.shown(span.range.end);
                if !shown.is_empty() {
                    block.styles.push((shown, span.kind));
                }
            }
        }
        while ri < runs.len() && runs.get(ri).is_some_and(|r| r.range.end <= range.start) {
            ri += 1;
        }
        for run in runs.get(ri..).unwrap_or_default() {
            if run.range.start >= range.end {
                break;
            }
            if run.range.end > range.start {
                let shown = block.shown(run.range.start)..block.shown(run.range.end);
                if !shown.is_empty() && !run.effective.is_empty() {
                    block.draft.push((shown, run.effective.clone()));
                }
            }
        }
        block.styles.sort_by_key(|(range, _)| (range.start, range.end));
        tight = block.kind != BlockKind::SceneBreak;
        blocks.push(block);
    }
    blocks
}

impl Block {
    fn push(&mut self, prose: &str, source: Range<usize>) {
        if let Some(text) = prose.get(source.clone()).filter(|text| !text.is_empty()) {
            self.pieces.push((self.text.len(), source.start));
            self.text.push_str(text);
        }
    }

    /// Where the byte `source` of the scene is in the text: for one that is
    /// hidden, where what comes after it is.
    fn shown(&self, source: usize) -> usize {
        let mut ends = self.pieces.iter().skip(1).map(|(shown, _)| *shown).chain([self.text.len()]);
        for (shown, from) in &self.pieces {
            let end = ends.next().unwrap_or(self.text.len());
            if source <= *from {
                return *shown;
            }
            if source - from <= end - shown {
                return shown + (source - from);
            }
        }
        self.text.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hides_markers_and_knows_where_they_were() {
        let prose = "The *ship* came.\n\n> Late.\n\n***\n\nShe **ran**.\nOn.";
        let blocks = blocks(prose);
        let shown: Vec<_> = blocks.iter().map(|b| (b.kind, b.text.as_str(), b.tight)).collect();
        assert_eq!(
            shown,
            [
                (BlockKind::Paragraph, "The ship came.", false),
                (BlockKind::Quote, "Late.", false),
                (BlockKind::SceneBreak, "", false),
                (BlockKind::Paragraph, "She ran.", false),
                (BlockKind::Paragraph, "On.", true),
            ]
        );
        assert_eq!(blocks[0].styles, [(4..8, SpanKind::Emphasis)]);
        for (block, word) in [(0, "ship"), (0, "came"), (1, "Late"), (3, "ran"), (4, "On")] {
            let at = blocks[block].text.find(word).unwrap();
            assert_eq!(blocks[block].source(at), prose.find(word).unwrap(), "{word}");
        }
    }

    #[test]
    fn a_footnote_is_its_label() {
        let prose = "Salt[^1] air.\n\n[^1]: From the sea.";
        let blocks = blocks(prose);
        assert_eq!(blocks[0].text, "Salt1 air.");
        assert_eq!(blocks[0].source(6), prose.find("air").unwrap());
    }
}
