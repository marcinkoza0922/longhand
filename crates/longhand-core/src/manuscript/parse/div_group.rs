//! Grouping matched fenced divs (`::: centered`, `::: spread`, `::: left`,
//! `::: right`) into AST blocks.

use std::ops::Range;

use super::divs::{Div, DivKind};
use super::images::ImageAttrs;
use crate::manuscript::{Block, Figure, FitMode, PlateImage, SpreadSide};

/// A plain figure has no fit or bleed. Keep those attributes until we
/// know whether this block makes up one side of a spread.
pub(super) struct ParsedBlock {
    block: Block,
    fit: FitMode,
    bleed: bool,
}

impl ParsedBlock {
    pub(super) fn new(block: Block, attrs: Option<ImageAttrs>) -> Self {
        let attrs = attrs.unwrap_or_default();
        Self { block, fit: attrs.fit.unwrap_or_default(), bleed: attrs.bleed.unwrap_or_default() }
    }
}

enum FrameItem {
    Block(ParsedBlock),
    Side(Vec<Block>),
}

/// Gather blocks between matched div fences at `depth` within `range`.
pub(super) fn group_divs(
    source: &str,
    divs: &[Div],
    items: Vec<(usize, ParsedBlock)>,
    range: Range<usize>,
    depth: usize,
) -> Vec<Block> {
    let mut fences: Vec<(usize, Option<&Div>)> = Vec::new();
    for div in divs.iter().filter(|d| d.depth == depth && range.contains(&d.open)) {
        fences.push((div.open, Some(div)));
        fences.push((div.close, None));
    }
    if fences.is_empty() {
        return items.into_iter().map(|(_, b)| b.block).collect();
    }
    fences.sort_by_key(|f| f.0);

    let mut frames: Vec<(Option<&Div>, Vec<FrameItem>)> = vec![(None, Vec::new())];
    let mut fences = fences.into_iter().peekable();
    for (offset, block) in items {
        while let Some((_, kind)) = fences.next_if(|f| f.0 <= offset) {
            match kind {
                Some(div) => frames.push((Some(div), Vec::new())),
                None if frames.len() > 1 => close_frame(source, &mut frames),
                None => {}
            }
        }
        frames.last_mut().expect("the root").1.push(FrameItem::Block(block));
    }
    while frames.len() > 1 {
        close_frame(source, &mut frames);
    }
    flatten_items(frames.pop().expect("the root").1)
}

fn flatten_items(items: Vec<FrameItem>) -> Vec<Block> {
    items
        .into_iter()
        .flat_map(|item| match item {
            FrameItem::Block(b) => vec![b.block],
            FrameItem::Side(bs) => bs,
        })
        .collect()
}

fn close_frame(source: &str, frames: &mut Vec<(Option<&Div>, Vec<FrameItem>)>) {
    let (Some(div), contents) = frames.pop().expect("a frame above the root") else { return };
    let in_spread = frames.iter().any(|(d, _)| matches!(d.map(|d| &d.kind), Some(DivKind::Spread(_))));
    let parent = &mut frames.last_mut().expect("the root").1;
    let block = |b| FrameItem::Block(ParsedBlock::new(b, None));
    match &div.kind {
        DivKind::Centered => {
            let blocks = flatten_items(contents);
            if !blocks.is_empty() {
                parent.push(block(Block::Centered(blocks)));
            }
        }
        DivKind::Left | DivKind::Right if in_spread && contents.len() != 1 => {
            parent.push(FrameItem::Side(flatten_items(contents)));
        }
        DivKind::Spread(attrs) => {
            let raw = source.get(div.open..div.close_end).unwrap_or_default().trim().to_owned();
            match build_paired(attrs, contents) {
                Some(figure) => parent.push(block(Block::Image(figure))),
                None => parent.push(block(Block::Raw(raw))),
            }
        }
        DivKind::Left | DivKind::Right | DivKind::Other => parent.extend(contents),
    }
}

fn build_paired(attrs: &ImageAttrs, contents: Vec<FrameItem>) -> Option<Figure> {
    let [verso, recto]: [_; 2] = contents.try_into().ok()?;
    Some(Figure::PairedSpread {
        verso: side(verso)?,
        recto: side(recto)?,
        placement: attrs.placement.unwrap_or_default(),
    })
}

fn side(item: FrameItem) -> Option<SpreadSide> {
    let blocks = match item {
        FrameItem::Block(ParsedBlock { block: Block::Image(Figure::Block { path, alt, caption, .. }), fit, bleed }) => {
            return Some(SpreadSide::Image(PlateImage { path, alt, caption, fit, bleed }));
        }
        FrameItem::Block(ParsedBlock { block: Block::Image(Figure::Plate { image, .. }), .. }) => {
            return Some(SpreadSide::Image(image));
        }
        FrameItem::Block(b) => vec![b.block],
        FrameItem::Side(blocks) => blocks,
    };
    if blocks.iter().any(|b| matches!(b, Block::Image(Figure::PanoramicSpread { .. } | Figure::PairedSpread { .. }))) {
        return None;
    }
    Some(SpreadSide::Text(blocks))
}
