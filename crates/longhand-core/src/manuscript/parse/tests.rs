//! Tests for parsing scenes into the manuscript model.
//! This file holds the shared helpers; the tests are in `prose`, `footnotes`, `divs`,
//! `spans` and `raw`.
use super::super::{Block, Inline, parse};

mod divs;
mod footnotes;
mod images;
mod prose;
mod raw;
mod spans;

fn t(text: &str) -> Inline {
    Inline::Text(text.into())
}

fn em(content: Vec<Inline>) -> Inline {
    Inline::Emphasis(content)
}

fn strong(content: Vec<Inline>) -> Inline {
    Inline::Strong(content)
}

fn sc(content: Vec<Inline>) -> Inline {
    Inline::SmallCaps(content)
}

fn raw(text: &str) -> Inline {
    Inline::Raw(text.into())
}

fn p(content: Vec<Inline>) -> Block {
    Block::Paragraph(content)
}

fn pt(text: &str) -> Block {
    p(vec![t(text)])
}

fn blocks(prose: &str) -> Vec<Block> {
    let content = parse(prose);
    assert!(content.notes.is_empty(), "unexpected notes: {:?}", content.notes);
    content.blocks
}
