//! Keep footnote numbers continuous across document boundaries.

use super::{Block, Figure, Inline, SpreadSide};

/// Turn a scene's note indices (from 0) into book numbers (from `offset + 1`).
pub(crate) fn renumber_notes(blocks: &mut [Block], offset: usize) {
    fn inlines(content: &mut [Inline], offset: usize) {
        for inline in content {
            match inline {
                Inline::Note(n) => *n += offset + 1,
                Inline::Emphasis(c) | Inline::Strong(c) | Inline::Styled(_, _, c) | Inline::SmallCaps(c) => inlines(c, offset),
                Inline::Text(_) | Inline::Image(_) | Inline::LineBreak | Inline::Raw(_) => {}
            }
        }
    }
    for block in blocks {
        match block {
            Block::Paragraph(c) | Block::Heading { content: c, .. } => inlines(c, offset),
            Block::Quote(b) | Block::Centered(b) => renumber_notes(b, offset),
            Block::Image(Figure::PairedSpread { verso, recto, .. }) => {
                for side in [verso, recto] {
                    match side {
                        SpreadSide::Text(b) => renumber_notes(b, offset),
                        SpreadSide::Image(_) => {}
                    }
                }
            }
            Block::Image(Figure::Block { .. } | Figure::Plate { .. } | Figure::PanoramicSpread { .. })
            | Block::VisibleBreak | Block::SceneBreak
            | Block::Raw(_) => {}
        }
    }
}
