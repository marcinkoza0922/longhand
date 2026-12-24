//! Parsing Pandoc `{…}` image and spread attributes and assembling
//! [`Figure`] and [`InlineImage`] values.

use crate::manuscript::{
    Figure, FitMode, ImageAlign, InlineImage, Placement, PlateImage, SpineMode, SpreadSpine,
};

/// Parsed attributes from a `{…}` block on an image or `::: spread` fence.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct ImageAttrs {
    pub(crate) plate: bool,
    pub(crate) spread: bool,
    pub(crate) width_pct: Option<u8>,
    pub(crate) align: Option<ImageAlign>,
    pub(crate) height_em: Option<f32>,
    pub(crate) caption: Option<String>,
    pub(crate) fit: Option<FitMode>,
    pub(crate) bleed: Option<bool>,
    pub(crate) placement: Option<Placement>,
    pub(crate) spine: Option<SpreadSpine>,
    pub(crate) facing_opening: Option<bool>,
}

/// Find the end byte offset (exclusive) of a leading `{…}` attribute block,
/// respecting double-quoted values with `\"` and `\\` escapes.
pub(crate) fn attr_block_end(text: &str) -> Option<usize> {
    let rest = text.strip_prefix('{')?;
    let mut chars = rest.char_indices();
    let mut in_quotes = false;
    while let Some((i, c)) = chars.next() {
        match c {
            '\\' if in_quotes => {
                chars.next();
            }
            '"' => in_quotes = !in_quotes,
            '}' if !in_quotes => return Some(1 + i + 1),
            '\n' | '\r' => return None,
            _ => {}
        }
    }
    None
}

/// Parse a leading `{…}` attribute block, returning the parsed attributes and
/// the number of bytes consumed. Returns `None` if malformed or if any key/value
/// is unrecognized so unfinished hand typing stays literal text.
pub(crate) fn parse_leading_attrs(text: &str) -> Option<(ImageAttrs, usize)> {
    let end = attr_block_end(text)?;
    let inner = text.get(1..end - 1)?;
    let attrs = parse_attr_inner(inner)?;
    Some((attrs, end))
}

/// Parse the contents inside `{…}`.
pub(crate) fn parse_attr_inner(inner: &str) -> Option<ImageAttrs> {
    let tokens = tokenize_attrs(inner)?;
    let mut attrs = ImageAttrs::default();
    for (key, value) in tokens {
        match (key, value.as_deref()) {
            (".plate", None) => attrs.plate = true,
            (".spread", None) => attrs.spread = true,
            ("width", Some(v)) => attrs.width_pct = Some(parse_width(v)?),
            ("align", Some("left")) => attrs.align = Some(ImageAlign::Left),
            ("align", Some("center")) => attrs.align = Some(ImageAlign::Center),
            ("align", Some("right")) => attrs.align = Some(ImageAlign::Right),
            ("height", Some(v)) => attrs.height_em = Some(parse_height_em(v)?),
            ("caption", Some(v)) => attrs.caption = Some(v.to_owned()),
            ("fit", Some("contain")) => attrs.fit = Some(FitMode::Contain),
            ("fit", Some("cover")) => attrs.fit = Some(FitMode::Cover),
            ("bleed", Some("no")) => attrs.bleed = Some(false),
            ("bleed", Some("yes")) => attrs.bleed = Some(true),
            ("placement", Some("float")) => attrs.placement = Some(Placement::Float),
            ("placement", Some("break")) => attrs.placement = Some(Placement::Break),
            ("spine", Some("edition")) => attrs.spine = Some(SpreadSpine::Edition),
            ("spine", Some("continuous")) => attrs.spine = Some(SpreadSpine::Override(SpineMode::Continuous)),
            ("spine", Some("gutter")) => attrs.spine = Some(SpreadSpine::Override(SpineMode::Gutter)),
            ("spine", Some("overlap")) => attrs.spine = Some(SpreadSpine::Override(SpineMode::Overlap)),
            ("facing", Some("none")) => attrs.facing_opening = Some(false),
            ("facing", Some("opening")) => attrs.facing_opening = Some(true),
            _ => return None,
        }
    }
    Some(attrs)
}

fn tokenize_attrs(inner: &str) -> Option<Vec<(&str, Option<String>)>> {
    let mut out = Vec::new();
    let mut pos = 0;
    let bytes = inner.as_bytes();
    while pos < bytes.len() {
        while let Some(&b) = bytes.get(pos) {
            if b.is_ascii_whitespace() {
                pos += 1;
            } else {
                break;
            }
        }
        if pos >= bytes.len() {
            break;
        }
        let start = pos;
        while let Some(&b) = bytes.get(pos) {
            if b == b'=' || b.is_ascii_whitespace() {
                break;
            }
            pos += 1;
        }
        let key = inner.get(start..pos)?;
        if key.is_empty() {
            return None;
        }
        if bytes.get(pos) == Some(&b'=') {
            pos += 1;
            let val = if bytes.get(pos) == Some(&b'"') {
                pos += 1;
                let mut unescaped = String::new();
                let mut closed = false;
                let rest = inner.get(pos..)?;
                let mut chars = rest.char_indices();
                while let Some((i, c)) = chars.next() {
                    match c {
                        '\\' => {
                            let (_, next) = chars.next()?;
                            if matches!(next, '"' | '\\') {
                                unescaped.push(next);
                            } else {
                                unescaped.push('\\');
                                unescaped.push(next);
                            }
                        }
                        '"' => {
                            pos += i + 1;
                            closed = true;
                            break;
                        }
                        other => unescaped.push(other),
                    }
                }
                if !closed {
                    return None;
                }
                unescaped
            } else {
                let vstart = pos;
                while let Some(&b) = bytes.get(pos) {
                    if b.is_ascii_whitespace() {
                        break;
                    }
                    pos += 1;
                }
                let raw = inner.get(vstart..pos)?;
                if raw.is_empty() {
                    return None;
                }
                raw.to_owned()
            };
            out.push((key, Some(val)));
        } else {
            out.push((key, None));
        }
    }
    (!out.is_empty()).then_some(out)
}

pub(crate) fn parse_width(v: &str) -> Option<u8> {
    match v {
        "narrow" => Some(40),
        "medium" => Some(70),
        "full" => Some(100),
        _ => {
            let n: u8 = v.strip_suffix('%')?.parse().ok()?;
            (10..=100).contains(&n).then_some(n)
        }
    }
}

pub(crate) fn parse_height_em(v: &str) -> Option<f32> {
    let n: f32 = v.strip_suffix("em")?.parse().ok()?;
    (n.is_finite() && (0.5..=4.0).contains(&n)).then_some(n)
}

pub(crate) fn build_inline_image(path: String, alt: String, attrs: Option<&ImageAttrs>) -> InlineImage {
    let height_em = attrs.and_then(|a| a.height_em).unwrap_or(1.0);
    InlineImage { path, alt, height_em }
}

pub(crate) fn build_figure(path: String, alt: String, attrs: Option<&ImageAttrs>) -> Figure {
    let a = attrs.cloned().unwrap_or_default();
    if a.plate {
        Figure::Plate {
            image: PlateImage {
                path,
                alt,
                caption: a.caption.filter(|c| !c.is_empty()),
                fit: a.fit.unwrap_or_default(),
                bleed: a.bleed.unwrap_or(false),
            },
            placement: a.placement.unwrap_or_default(),
            facing_opening: a.facing_opening.unwrap_or(false),
        }
    } else if a.spread {
        Figure::PanoramicSpread {
            image: PlateImage {
                path,
                alt,
                caption: a.caption.filter(|c| !c.is_empty()),
                fit: a.fit.unwrap_or_default(),
                bleed: a.bleed.unwrap_or(false),
            },
            placement: a.placement.unwrap_or_default(),
            spine: a.spine.unwrap_or_default(),
        }
    } else {
        Figure::Block {
            path,
            alt,
            caption: a.caption.filter(|c| !c.is_empty()),
            width_pct: a.width_pct.unwrap_or(100),
            align: a.align.unwrap_or_default(),
        }
    }
}

/// Format an attribute string value for Markdown `{…}` syntax (quoting if needed).
pub(crate) fn format_attr_value(value: &str) -> String {
    if value.is_empty() || value.chars().any(|c| c.is_whitespace() || matches!(c, '"' | '\\' | '}')) {
        let mut out = String::with_capacity(value.len() + 2);
        out.push('"');
        for c in value.chars() {
            match c {
                '"' => out.push_str("\\\""),
                '\\' => out.push_str("\\\\"),
                other => out.push(other),
            }
        }
        out.push('"');
        out
    } else {
        value.to_owned()
    }
}

/// Escape an HTML attribute value.
pub(crate) fn escape_html_attr(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Escape Markdown alt text brackets.
pub(crate) fn escape_alt(alt: &str) -> String {
    alt.replace('\\', "\\\\").replace(']', "\\]")
}

/// Check whether a raw prose string contains any manuscript image syntax or
/// `::: spread` fence (for format 12 upgrade-on-write).
pub fn prose_has_images(prose: &str) -> bool {
    prose.contains("![") || prose.contains("::: spread")
}
