//! Locating, formatting, and inserting manuscript images and two-page spreads
//! inside a scene's Markdown buffer.

use std::ops::Range;

use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};

use crate::format::Edit;
use crate::manuscript::parse::images::{
    build_figure, build_inline_image, escape_alt, format_attr_value, parse_leading_attrs,
};
use crate::manuscript::{
    Block, Figure, FitMode, ImageAlign, Inline, InlineImage, Placement, PlateImage, SpineMode,
    SpreadSide, SpreadSpine,
};

/// A single image or spread occurrence in the Markdown buffer.
#[derive(Debug, Clone, PartialEq)]
pub struct ImageSpan {
    /// Byte range covering the entire image syntax (or `::: spread ... :::` block).
    pub range: Range<usize>,
    /// 0-based line range covered by `range` (end exclusive).
    pub lines: Range<usize>,
    /// Parsed inline image or block figure/plate/spread.
    pub kind: ImageSpanKind,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ImageSpanKind {
    Inline(InlineImage),
    Figure(Figure),
}

impl ImageSpanKind {
    /// Whether this image occupies its own block line(s) rather than sitting inline.
    pub fn is_block(&self) -> bool {
        matches!(self, Self::Figure(_))
    }

    /// Primary media path, if the image is not a text-only paired spread.
    pub fn primary_path(&self) -> Option<&str> {
        match self {
            Self::Inline(img) => Some(&img.path),
            Self::Figure(Figure::Block { path, .. }) => Some(path),
            Self::Figure(Figure::Plate { image, .. } | Figure::PanoramicSpread { image, .. }) => {
                Some(&image.path)
            }
            Self::Figure(Figure::PairedSpread { verso, recto, .. }) => match (verso, recto) {
                (SpreadSide::Image(img), _) | (_, SpreadSide::Image(img)) => Some(&img.path),
                (SpreadSide::Text(_), SpreadSide::Text(_)) => None,
            },
        }
    }

    /// Canonical Markdown representation for this image or spread.
    pub fn to_markdown(&self) -> String {
        match self {
            Self::Inline(img) => format_inline(img),
            Self::Figure(fig) => format_figure(fig),
        }
    }
}

/// Find every valid inline image, block figure, plate, panoramic spread and
/// paired spread in `text`, sorted by start byte offset and non-overlapping.
pub fn find_images(text: &str) -> Vec<ImageSpan> {
    if !text.contains("![") && !text.contains("::: spread") {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut fenced_ranges: Vec<Range<usize>> = Vec::new();

    // 1. Scan top-level `::: spread ... :::` fenced blocks.
    let mut offset = 0usize;
    let mut line_ix = 0usize;
    let lines: Vec<(usize, usize, &str)> = text
        .split_inclusive('\n')
        .map(|raw| {
            let start = offset;
            offset += raw.len();
            let trimmed = raw.trim_end_matches(['\n', '\r']);
            let ix = line_ix;
            line_ix += 1;
            (ix, start, trimmed)
        })
        .collect();

    let mut i = 0;
    while let Some(&(start_line, start_byte, content)) = lines.get(i) {
        let trimmed = content.trim_start();
        if is_spread_open(trimmed) {
            let mut depth = 1usize;
            let mut j = i + 1;
            let mut end_info = None;
            while let Some(&(l_ix, l_start, l_content)) = lines.get(j) {
                let lt = l_content.trim();
                if lt.starts_with(":::") && lt.get(3..).is_some_and(|rest| !rest.trim().is_empty()) {
                    depth += 1;
                } else if lt == ":::" {
                    depth = depth.saturating_sub(1);
                    if depth == 0 {
                        end_info = Some((l_ix, l_start + l_content.len()));
                        break;
                    }
                }
                j += 1;
            }
            if let Some((end_line, end_byte)) = end_info {
                let block_src = text.get(start_byte..end_byte).unwrap_or_default();
                let parsed = crate::manuscript::parse(block_src);
                if let Some(Block::Image(fig @ Figure::PairedSpread { .. })) = parsed.blocks.first()
                    && parsed.blocks.len() == 1
                {
                    let range = start_byte..end_byte;
                    fenced_ranges.push(range.clone());
                    out.push(ImageSpan {
                        range,
                        lines: start_line..(end_line + 1),
                        kind: ImageSpanKind::Figure(fig.clone()),
                    });
                }
                i = j + 1;
                continue;
            }
        }
        i += 1;
    }

    // 2. Scan inline & standalone `![alt](path){…}` occurrences with pulldown-cmark.
    let parser = Parser::new_ext(text, Options::ENABLE_FOOTNOTES).into_offset_iter();
    let mut active_image: Option<(usize, String, String)> = None;
    for (event, range) in parser {
        if fenced_ranges.iter().any(|r| r.start <= range.start && range.start < r.end) {
            continue;
        }
        match event {
            Event::Start(Tag::Image { dest_url, .. }) => {
                active_image = Some((range.start, dest_url.into_string(), String::new()));
            }
            Event::Text(t) | Event::Code(t) => {
                if let Some((_, _, alt)) = &mut active_image {
                    alt.push_str(&t);
                }
            }
            Event::End(TagEnd::Image) => {
                let Some((start, path, alt)) = active_image.take() else { continue };
                let mut end = range.end;
                let attrs = text.get(end..).and_then(|after| {
                    let (parsed, consumed) = parse_leading_attrs(after)?;
                    end += consumed;
                    Some(parsed)
                });
                let full_range = start..end;
                let line = line_number(text, start);
                let is_standalone = line_is_only_range(text, &full_range);
                let kind = if is_standalone {
                    ImageSpanKind::Figure(build_figure(path, alt, attrs.as_ref()))
                } else {
                    ImageSpanKind::Inline(build_inline_image(path, alt, attrs.as_ref()))
                };
                out.push(ImageSpan {
                    range: full_range,
                    lines: line..(line + 1),
                    kind,
                });
            }
            Event::Start(_)
            | Event::End(_)
            | Event::InlineMath(_)
            | Event::DisplayMath(_)
            | Event::Html(_)
            | Event::InlineHtml(_)
            | Event::FootnoteReference(_)
            | Event::SoftBreak
            | Event::HardBreak
            | Event::Rule
            | Event::TaskListMarker(_) => {}
        }
    }

    out.sort_by_key(|span| span.range.start);
    out
}

fn is_spread_open(trimmed: &str) -> bool {
    let Some(rest) = trimmed.strip_prefix(":::") else { return false };
    let rest = rest.trim_start();
    rest == "spread"
        || rest
            .strip_prefix("spread")
            .is_some_and(|after| after.starts_with(char::is_whitespace) || after.starts_with('{'))
}

fn line_number(text: &str, byte: usize) -> usize {
    let prefix = text.get(..text.floor_char_boundary(byte)).unwrap_or_default();
    prefix.as_bytes().iter().filter(|&&b| b == b'\n').count()
}

fn line_is_only_range(text: &str, range: &Range<usize>) -> bool {
    let start = text.floor_char_boundary(range.start);
    let end = text.floor_char_boundary(range.end);
    let line_start = text.get(..start).and_then(|s| s.rfind('\n')).map_or(0, |i| i + 1);
    let line_end = text
        .get(end..)
        .and_then(|s| s.find('\n'))
        .map_or(text.len(), |i| end + i);
    let before = text.get(line_start..start).unwrap_or_default();
    let after = text.get(end..line_end).unwrap_or_default();
    before.trim().is_empty() && after.trim().is_empty()
}

/// Format an [`InlineImage`] as canonical Markdown.
pub fn format_inline(img: &InlineImage) -> String {
    let mut out = format!("![{}]({})", escape_alt(&img.alt), img.path);
    if (img.height_em - 1.0).abs() > 0.005 {
        out.push_str(&format!("{{height={}em}}", trim_float(img.height_em)));
    }
    out
}

/// Format a [`Figure`] as canonical Markdown.
pub fn format_figure(figure: &Figure) -> String {
    match figure {
        Figure::Block { path, alt, caption, width_pct, align } => {
            let mut attrs = Vec::new();
            if *width_pct != 100 {
                attrs.push(format!("width={width_pct}%"));
            }
            match align {
                ImageAlign::Left => attrs.push("align=left".to_owned()),
                ImageAlign::Center => {}
                ImageAlign::Right => attrs.push("align=right".to_owned()),
            }
            if let Some(cap) = caption.as_deref().filter(|c| !c.is_empty()) {
                attrs.push(format!("caption={}", format_attr_value(cap)));
            }
            format_image_with_attrs(alt, path, &attrs)
        }
        Figure::Plate { image, placement, facing_opening } => {
            let mut attrs = vec![".plate".to_owned()];
            push_plate_attrs(&mut attrs, image);
            if *placement == Placement::Break {
                attrs.push("placement=break".to_owned());
            }
            if *facing_opening {
                attrs.push("facing=opening".to_owned());
            }
            format_image_with_attrs(&image.alt, &image.path, &attrs)
        }
        Figure::PanoramicSpread { image, placement, spine } => {
            let mut attrs = vec![".spread".to_owned()];
            push_plate_attrs(&mut attrs, image);
            if *placement == Placement::Break {
                attrs.push("placement=break".to_owned());
            }
            match spine {
                SpreadSpine::Edition => {}
                SpreadSpine::Override(SpineMode::Continuous) => attrs.push("spine=continuous".to_owned()),
                SpreadSpine::Override(SpineMode::Gutter) => attrs.push("spine=gutter".to_owned()),
                SpreadSpine::Override(SpineMode::Overlap) => attrs.push("spine=overlap".to_owned()),
            }
            format_image_with_attrs(&image.alt, &image.path, &attrs)
        }
        Figure::PairedSpread { verso, recto, placement } => {
            let mut out = String::from("::: spread");
            if *placement == Placement::Break {
                out.push_str(" {placement=break}");
            }
            out.push('\n');
            out.push_str(&format_side(verso, "left"));
            out.push_str("\n\n");
            out.push_str(&format_side(recto, "right"));
            out.push_str("\n:::");
            out
        }
    }
}

fn push_plate_attrs(attrs: &mut Vec<String>, image: &PlateImage) {
    if image.fit == FitMode::Cover {
        attrs.push("fit=cover".to_owned());
    }
    if image.bleed {
        attrs.push("bleed=yes".to_owned());
    }
    if let Some(cap) = image.caption.as_deref().filter(|c| !c.is_empty()) {
        attrs.push(format!("caption={}", format_attr_value(cap)));
    }
}

fn format_image_with_attrs(alt: &str, path: &str, attrs: &[String]) -> String {
    let mut out = format!("![{}]({})", escape_alt(alt), path);
    if !attrs.is_empty() {
        out.push('{');
        out.push_str(&attrs.join(" "));
        out.push('}');
    }
    out
}

fn format_side(side: &SpreadSide, label: &str) -> String {
    match side {
        SpreadSide::Image(image) => {
            let mut attrs = Vec::new();
            push_plate_attrs(&mut attrs, image);
            format_image_with_attrs(&image.alt, &image.path, &attrs)
        }
        SpreadSide::Text(blocks) => {
            let body = format_text_blocks(blocks);
            format!("::: {label}\n{body}\n:::")
        }
    }
}

fn format_text_blocks(blocks: &[Block]) -> String {
    let mut parts = Vec::new();
    for block in blocks {
        match block {
            Block::Paragraph(inlines) => parts.push(format_inlines(inlines)),
            Block::Heading { level, content } => {
                let hashes = "#".repeat(usize::from(*level).clamp(1, 6));
                parts.push(format!("{hashes} {}", format_inlines(content)));
            }
            Block::Quote(inner) => {
                for line in format_text_blocks(inner).lines() {
                    parts.push(format!("> {line}"));
                }
            }
            Block::Centered(inner) => {
                parts.push(format!("::: centered\n{}\n:::", format_text_blocks(inner)));
            }
            Block::VisibleBreak | Block::SceneBreak => parts.push("***".to_owned()),
            Block::Raw(t) => parts.push(t.clone()),
            Block::Image(fig) => parts.push(format_figure(fig)),
        }
    }
    parts.join("\n\n")
}

fn format_inlines(inlines: &[Inline]) -> String {
    let mut out = String::new();
    for inline in inlines {
        match inline {
            Inline::Text(t) | Inline::Raw(t) => out.push_str(t),
            Inline::Emphasis(c) => {
                out.push('*');
                out.push_str(&format_inlines(c));
                out.push('*');
            }
            Inline::Strong(c) => {
                out.push_str("**");
                out.push_str(&format_inlines(c));
                out.push_str("**");
            }
            Inline::SmallCaps(c) => {
                out.push('[');
                out.push_str(&format_inlines(c));
                out.push_str("]{.smallcaps}");
            }
            Inline::Styled(_, _, c) => out.push_str(&format_inlines(c)),
            Inline::Note(n) => out.push_str(&format!("[^{n}]")),
            Inline::LineBreak => out.push('\n'),
            Inline::Image(img) => out.push_str(&format_inline(img)),
        }
    }
    out
}

fn trim_float(v: f32) -> String {
    let s = format!("{v:.2}");
    s.trim_end_matches('0').trim_end_matches('.').to_owned()
}

/// Build an atomic edit inserting an image at `cursor`.
///
/// - Inside a non-empty line of prose: inserts an inline image `![stem](path)`.
/// - On a blank line (or empty buffer): inserts a block figure separated by
///   blank lines as needed.
pub fn insert_image_edit(text: &str, cursor: usize, path: &str, stem: &str) -> Edit {
    let at = text.floor_char_boundary(cursor.min(text.len()));
    let line_start = text.get(..at).and_then(|s| s.rfind('\n')).map_or(0, |i| i + 1);
    let line_end = text.get(at..).and_then(|s| s.find('\n')).map_or(text.len(), |i| at + i);
    let line = text.get(line_start..line_end).unwrap_or_default();
    let snippet = format!("![{}]({})", escape_alt(stem), path);

    if !line.trim().is_empty() {
        let end = at + snippet.len();
        return Edit {
            range: at..at,
            text: snippet,
            selection: end..end,
        };
    }

    let before = text.get(..at).unwrap_or_default();
    let after = text.get(at..).unwrap_or_default();
    let prefix = if before.is_empty() || before.ends_with("\n\n") {
        ""
    } else if before.ends_with('\n') {
        "\n"
    } else {
        "\n\n"
    };
    let suffix = if after.is_empty() || after.starts_with("\n\n") {
        ""
    } else if after.starts_with('\n') {
        "\n"
    } else {
        "\n\n"
    };
    let inserted = format!("{prefix}{snippet}{suffix}");
    let img_start = at + prefix.len();
    let img_end = img_start + snippet.len();
    Edit {
        range: at..at,
        text: inserted,
        selection: img_start..img_end,
    }
}

/// Replace an existing image span with a new Markdown representation, adjusting
/// surrounding blank lines when switching between inline and block roles.
pub fn replace_image_edit(text: &str, range: Range<usize>, was_block: bool, new_kind: &ImageSpanKind) -> Edit {
    let start = text.floor_char_boundary(range.start.min(text.len()));
    let end = text.floor_char_boundary(range.end.min(text.len()));
    let snippet = new_kind.to_markdown();
    let is_block = new_kind.is_block();
    if !was_block && is_block {
        let before = text.get(..start).unwrap_or_default();
        let after = text.get(end..).unwrap_or_default();
        let prefix = if before.is_empty() || before.ends_with("\n\n") {
            ""
        } else if before.ends_with('\n') {
            "\n"
        } else {
            "\n\n"
        };
        let suffix = if after.is_empty() || after.starts_with("\n\n") {
            ""
        } else if after.starts_with('\n') {
            "\n"
        } else {
            "\n\n"
        };
        let inserted = format!("{prefix}{snippet}{suffix}");
        let new_start = start + prefix.len();
        let new_end = new_start + snippet.len();
        Edit {
            range: start..end,
            text: inserted,
            selection: new_start..new_end,
        }
    } else {
        let new_end = start + snippet.len();
        Edit {
            range: start..end,
            text: snippet,
            selection: start..new_end,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_all_five_forms_and_round_trips() {
        let src = "Seal ![Wax seal](media/seal.svg){height=1.2em} here.\n\n\
                   ![Docks](media/docks.png){width=65% align=left caption=\"Port Calder\"}\n\n\
                   ![Front](media/front.png){.plate fit=cover bleed=yes facing=opening}\n\n\
                   ![Map](media/map.png){.spread placement=break spine=gutter}\n\n\
                   ::: spread {placement=break}\n\
                   ![West](media/west.png){fit=cover}\n\n\
                   ::: right\n\
                   ### Gazetteer\n\n\
                   Port Calder.\n\
                   :::\n\
                   :::";
        let found = find_images(src);
        assert_eq!(found.len(), 5);
        for span in &found {
            let formatted = span.kind.to_markdown();
            let probe = if span.kind.is_block() { formatted.clone() } else { format!("Before {formatted} after.") };
            let reparsed = find_images(&probe);
            assert_eq!(reparsed.len(), 1, "reparse failed for: {formatted}");
            assert_eq!(reparsed[0].kind, span.kind);
        }
    }

    #[test]
    fn insert_inline_vs_block() {
        let inline = insert_image_edit("Hello world.", 6, "media/a.png", "a");
        assert_eq!(inline.text, "![a](media/a.png)");
        assert_eq!(inline.range, 6..6);

        let block = insert_image_edit("Hello.\n\n", 8, "media/b.png", "b");
        assert_eq!(block.text, "![b](media/b.png)");
    }
}
