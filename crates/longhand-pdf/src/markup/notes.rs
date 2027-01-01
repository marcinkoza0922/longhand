//! Flatten references inside footnotes without recursively laying out notes.

use longhand_core::manuscript::{Block, Figure, Inline};

/// `blocks` with note references turned into their text (`[^n]`).
pub(super) fn strip_notes(blocks: &[Block]) -> Vec<Block> {
    fn inlines(content: &[Inline]) -> Vec<Inline> {
        content
            .iter()
            .map(|inline| match inline {
                Inline::Note(n) => Inline::Text(format!("[^{n}]")),
                Inline::Emphasis(c) => Inline::Emphasis(inlines(c)),
                Inline::Strong(c) => Inline::Strong(inlines(c)),
                Inline::Styled(b,p,c) => Inline::Styled(*b,p.clone(),inlines(c)),
                Inline::SmallCaps(c) => Inline::SmallCaps(inlines(c)),
                other @ (Inline::Text(_) | Inline::Image(_) | Inline::LineBreak | Inline::Raw(_)) => other.clone(),
            })
            .collect()
    }
    blocks
        .iter()
        .map(|block| match block {
            Block::Paragraph(c) => Block::Paragraph(inlines(c)),
            Block::Heading { level, content } => Block::Heading { level: *level, content: inlines(content) },
            Block::Quote(b) => Block::Quote(strip_notes(b)),
            Block::Centered(b) => Block::Centered(strip_notes(b)),
            Block::Image(Figure::PairedSpread { verso, recto, placement }) => {
                let side = |s: &longhand_core::manuscript::SpreadSide| match s {
                    longhand_core::manuscript::SpreadSide::Image(i) => {
                        longhand_core::manuscript::SpreadSide::Image(i.clone())
                    }
                    longhand_core::manuscript::SpreadSide::Text(b) => {
                        longhand_core::manuscript::SpreadSide::Text(strip_notes(b))
                    }
                };
                Block::Image(Figure::PairedSpread {
                    verso: side(verso),
                    recto: side(recto),
                    placement: *placement,
                })
            }
            other @ (Block::Image(_) | Block::VisibleBreak | Block::SceneBreak | Block::Raw(_)) => other.clone(),
        })
        .collect()
}
