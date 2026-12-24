//! Grouping matched fenced divs (`::: centered`, `::: spread`, `::: left`,
//! `::: right`) into AST blocks.

use std::ops::Range;

use super::divs::{Div, DivKind};
use super::images::ImageAttrs;
use crate::manuscript::{Block, Figure, FitMode, PlateImage, SpreadSide};

enum FrameItem {
    Block(Block),
    Side(DivKind, Vec<Block>),
}

/// Gather blocks between matched div fences at `depth` within `range`.
pub(super) fn group_divs(
    source: &str,
    divs: &[Div],
    items: Vec<(usize, Block)>,
    range: Range<usize>,
    depth: usize,
) -> Vec<Block> {
    let mut fences: Vec<(usize, Option<&Div>)> = Vec::new();
    for div in divs.iter().filter(|d| d.depth == depth && range.contains(&d.open)) {
        fences.push((div.open, Some(div)));
        fences.push((div.close, None));
    }
    if fences.is_empty() {
        return items.into_iter().map(|(_, b)| b).collect();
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
            FrameItem::Block(b) => vec![b],
            FrameItem::Side(_, bs) => bs,
        })
        .collect()
}

fn close_frame(source: &str, frames: &mut Vec<(Option<&Div>, Vec<FrameItem>)>) {
    let (Some(div), contents) = frames.pop().expect("a frame above the root") else { return };
    let in_spread = frames.iter().any(|(d, _)| matches!(d.map(|d| &d.kind), Some(DivKind::Spread(_))));
    let parent = &mut frames.last_mut().expect("the root").1;
    match &div.kind {
        DivKind::Centered => {
            let blocks = flatten_items(contents);
            if !blocks.is_empty() {
                parent.push(FrameItem::Block(Block::Centered(blocks)));
            }
        }
        DivKind::Left | DivKind::Right => {
            let blocks = flatten_items(contents);
            if in_spread {
                parent.push(FrameItem::Side(div.kind.clone(), blocks));
            } else {
                for b in blocks {
                    parent.push(FrameItem::Block(b));
                }
            }
        }
        DivKind::Spread(attrs) => {
            let raw = source.get(div.open..div.close_end).unwrap_or_default().trim().to_owned();
            match build_paired(attrs, contents) {
                Some(figure) => parent.push(FrameItem::Block(Block::Image(figure))),
                None => parent.push(FrameItem::Block(Block::Raw(raw))),
            }
        }
        DivKind::Other => {
            for b in flatten_items(contents) {
                parent.push(FrameItem::Block(b));
            }
        }
    }
}

fn build_paired(attrs: &ImageAttrs, contents: Vec<FrameItem>) -> Option<Figure> {
    if contents.len() != 2 {
        return None;
    }
    let mut sides = Vec::with_capacity(2);
    for item in contents {
        let side = match item {
            FrameItem::Block(Block::Image(Figure::Block { path, alt, caption, .. })) => {
                SpreadSide::Image(PlateImage {
                    path,
                    alt,
                    caption,
                    fit: FitMode::Contain,
                    bleed: false,
                })
            }
            FrameItem::Block(Block::Image(Figure::Plate { image, .. })) => SpreadSide::Image(image),
            FrameItem::Block(Block::Image(Figure::PanoramicSpread { .. } | Figure::PairedSpread { .. })) => {
                return None;
            }
            FrameItem::Block(other) => SpreadSide::Text(vec![other]),
            FrameItem::Side(DivKind::Left | DivKind::Right, blocks) => {
                if blocks.iter().any(|b| {
                    matches!(b, Block::Image(Figure::PanoramicSpread { .. } | Figure::PairedSpread { .. }))
                }) {
                    return None;
                }
                if blocks.len() == 1
                    && let Some(Block::Image(Figure::Block { path, alt, caption, .. })) = blocks.first()
                {
                    SpreadSide::Image(PlateImage {
                        path: path.clone(),
                        alt: alt.clone(),
                        caption: caption.clone(),
                        fit: FitMode::Contain,
                        bleed: false,
                    })
                } else if blocks.len() == 1
                    && let Some(Block::Image(Figure::Plate { image, .. })) = blocks.first()
                {
                    SpreadSide::Image(image.clone())
                } else {
                    SpreadSide::Text(blocks)
                }
            }
            FrameItem::Side(_, _) => return None,
        };
        sides.push(side);
    }
    let mut iter = sides.into_iter();
    let verso = iter.next()?;
    let recto = iter.next()?;
    Some(Figure::PairedSpread {
        verso,
        recto,
        placement: attrs.placement.unwrap_or_default(),
    })
}
