//! Two-pass floating verso pagination for panoramic and paired spreads.
//!
//! Inserting a 2-page spread on an odd→even boundary shifts every following
//! page by +2, preserving page parity for the rest of the book. Pass 1 lays
//! out the book with floating spreads omitted and records `<lh-float-anchor>`
//! and `<lh-block-end>` markers; Pass 2 places each spread immediately after
//! the best odd-page block boundary (up to 3 passes before falling back to
//! `Placement::Break`).

use std::collections::BTreeMap;

use longhand_core::manuscript::{Block, Book, Item};
use typst::foundations::Bytes;
use typst::foundations::Value;
use typst::introspection::MetadataElem;
use typst_layout::PagedDocument;

use crate::Layout;
use crate::markup;
use crate::world;

/// Unique key identifying a block inside a book's chapter sequence:
/// `(chapter_idx, scene_idx, block_idx)`.
pub(crate) type BlockKey = (usize, usize, usize);

/// Resolution state passed into markup rendering during floating-spread layout.
#[derive(Debug, Clone, Default)]
pub(crate) struct FloatPlan {
    /// When `true`, emit `<lh-float-anchor>` and `<lh-block-end>` markers and
    /// omit floating spreads at their anchor sites.
    pub probe: bool,
    /// Map from floating spread anchor `BlockKey` to the `BlockKey` after which
    /// it should be emitted (or `None` to omit during `probe`).
    pub placements: BTreeMap<BlockKey, BlockKey>,
    /// Floating spreads that hit a parity instability fallback and should be
    /// emitted at their anchor as `Placement::Break`.
    pub fallbacks: std::collections::BTreeSet<BlockKey>,
}

/// Whether `book` contains any floating spread under a facing-page layout.
pub(crate) fn has_floating_spreads(book: &Book, layout: &Layout) -> bool {
    let facing = match layout {
        Layout::Book { .. } => true,
        Layout::Edition(e) => e.facing,
        Layout::Manuscript(_) => false,
    };
    if !facing {
        return false;
    }
    book.contents().iter().any(|(_, item)| match item {
        Item::Division(_) => false,
        Item::Chapter(ch) => ch.written_scenes().any(|s| {
            s.blocks.iter().any(|b| match b {
                Block::Image(fig) => markup::is_floating_spread(fig),
                Block::Paragraph(_)
                | Block::Heading { .. }
                | Block::Quote(_)
                | Block::Centered(_)
                | Block::VisibleBreak | Block::SceneBreak
                | Block::Raw(_) => false,
            })
        }),
    })
}

/// Compile `book` using two-pass floating verso pagination when needed.
pub(crate) fn compile_with_floats(
    book: &Book,
    layout: &Layout,
    files: &BTreeMap<String, Bytes>,
) -> Result<(PagedDocument, Vec<String>, Vec<String>), String> {
    if !has_floating_spreads(book, layout) {
        let rendered = markup::render_with_plan(book, layout, &FloatPlan::default());
        let doc = world::compile(rendered.source, files)?;
        return Ok((doc, rendered.substitutions, rendered.warnings));
    }

    let mut plan = FloatPlan { probe: true, ..FloatPlan::default() };
    let probe_rendered = markup::render_with_plan(book, layout, &plan);
    let probe_doc = world::compile(probe_rendered.source, files)?;
    let (anchors, block_ends) = collect_markers(&probe_doc);

    let mut warnings = Vec::new();
    let mut placements = BTreeMap::new();
    for (anchor_key, anchor_page) in &anchors {
        let target = resolve_slot(*anchor_key, *anchor_page, &block_ends);
        if let Some((slot, blank_recto)) = target {
            placements.insert(*anchor_key, slot);
            if blank_recto {
                warnings.push(
                    "A floating spread reached the end of an even-numbered chapter page and left a blank page before it."
                        .to_owned(),
                );
            }
        } else {
            plan.fallbacks.insert(*anchor_key);
        }
    }

    // Hard cap of 3 layout passes for convergence.
    let mut last_doc = None;
    let mut last_rendered = None;
    for attempt in 0..3 {
        let run_plan = FloatPlan {
            probe: false,
            placements: placements.clone(),
            fallbacks: plan.fallbacks.clone(),
        };
        let rendered = markup::render_with_plan(book, layout, &run_plan);
        let doc = world::compile(rendered.source.clone(), files)?;
        let misaligned = check_spread_parity(&doc);
        if misaligned.is_empty() || attempt == 2 {
            if !misaligned.is_empty() {
                warnings.push(
                    "A floating spread fell back to a direct page break after layout passes did not stabilize."
                        .to_owned(),
                );
            }
            last_doc = Some(doc);
            last_rendered = Some(rendered);
            break;
        }
        // On rare chapter-end parity flip, fall back offending spreads to break.
        for key in placements.keys().copied().collect::<Vec<_>>() {
            plan.fallbacks.insert(key);
        }
        last_doc = Some(doc);
        last_rendered = Some(rendered);
    }

    let doc = last_doc.ok_or_else(|| "Floating spread layout produced no document".to_owned())?;
    let rendered = last_rendered.ok_or_else(|| "Floating spread layout produced no markup".to_owned())?;
    warnings.extend(rendered.warnings);
    Ok((doc, rendered.substitutions, warnings))
}

fn metadata_str(item: &typst::foundations::Content) -> Option<String> {
    let elem = item.to_packed::<MetadataElem>()?;
    if let Value::Str(s) = &elem.value { Some(s.to_string()) } else { None }
}

fn parse_key(s: &str) -> Option<BlockKey> {
    let mut parts = s.split(':');
    let c = parts.next()?.parse().ok()?;
    let sc = parts.next()?.parse().ok()?;
    let b = parts.next()?.parse().ok()?;
    Some((c, sc, b))
}

fn collect_markers(doc: &PagedDocument) -> (BTreeMap<BlockKey, usize>, Vec<(BlockKey, usize)>) {
    let mut anchors = BTreeMap::new();
    let mut block_ends = Vec::new();
    let inspector = doc.introspector();
    for item in inspector.elements().query_labelled() {
        let Some(label) = item.label() else { continue };
        let Some(pos) = item.location().and_then(|l| inspector.position(l)) else { continue };
        let page = pos.page.get();
        match label.resolve().as_str() {
            "lh-float-anchor" => {
                if let Some(val) = metadata_str(&item)
                    && let Some(rest) = val.strip_prefix("a:")
                    && let Some(key) = parse_key(rest)
                {
                    anchors.insert(key, page);
                }
            }
            "lh-block-end" => {
                if let Some(val) = metadata_str(&item)
                    && let Some(rest) = val.strip_prefix("b:")
                    && let Some(key) = parse_key(rest)
                {
                    block_ends.push((key, page));
                }
            }
            _ => {}
        }
    }
    block_ends.sort_by_key(|(k, _)| *k);
    (anchors, block_ends)
}

/// Find the best block boundary after `anchor_key` inside the same chapter.
/// Returns `Some((slot_key, blank_recto))`.
fn resolve_slot(
    anchor_key: BlockKey,
    anchor_page: usize,
    block_ends: &[(BlockKey, usize)],
) -> Option<(BlockKey, bool)> {
    let (ch, _, _) = anchor_key;
    let candidates: Vec<(BlockKey, usize)> = block_ends
        .iter()
        .copied()
        .filter(|&(k, _)| k.0 == ch && k >= anchor_key)
        .collect();
    if candidates.is_empty() {
        return None;
    }
    // Prefer the first clean odd -> even page transition at or after anchor_page.
    for pair in candidates.windows(2) {
        if let [(k, p), (_, next_p)] = pair
            && *p >= anchor_page
            && *p % 2 == 1
            && *next_p > *p
        {
            return Some((*k, false));
        }
    }
    // Otherwise use the last block ending on the first odd page >= anchor_page.
    if let Some(first_odd) = candidates.iter().find(|&&(_, p)| p >= anchor_page && p % 2 == 1).map(|&(_, p)| p)
        && let Some((k, _)) = candidates.iter().rev().find(|&&(_, p)| p == first_odd)
    {
        return Some((*k, false));
    }
    // Chapter ended on an even page: place at end of chapter and note blank page.
    candidates.last().map(|&(k, _)| (k, true))
}

/// Verify that `<lh-spread>` markers land on expected pages (no orphaned even start).
fn check_spread_parity(doc: &PagedDocument) -> Vec<usize> {
    let mut bad = Vec::new();
    let inspector = doc.introspector();
    let mut pages = Vec::new();
    for item in inspector.elements().query_labelled() {
        let Some(label) = item.label() else { continue };
        if label.resolve().as_str() == "lh-spread"
            && let Some(pos) = item.location().and_then(|l| inspector.position(l))
        {
            pages.push(pos.page.get());
        }
    }
    // Spreads emit in pairs (verso, recto). Flag if the first page of a pair is odd.
    let mut iter = pages.into_iter();
    while let (Some(verso), Some(recto)) = (iter.next(), iter.next()) {
        if verso % 2 != 0 || recto != verso + 1 {
            bad.push(verso);
        }
    }
    bad
}