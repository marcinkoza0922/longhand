//! Encoding and decoding manuscript images, plates and spreads in scene XHTML.

use std::fmt::Write as _;

use roxmltree::Node;

use crate::manuscript::parse::images::{
    ImageAttrs, escape_alt, escape_html_attr, format_attr_value, parse_height_em, parse_leading_attrs, parse_width,
};
use crate::manuscript::{FitMode, ImageAlign, Placement, SpreadSpine};

type Parsed<T> = Result<T, String>;

/// Try to encode a standalone image paragraph (`![alt](path){attrs}`) as `<figure>`.
/// Returns `true` if `paragraph` was handled.
pub(super) fn encode_standalone_figure(out: &mut String, paragraph: &str) -> bool {
    let Some((alt, path, attrs)) = parse_standalone_image(paragraph) else {
        return false;
    };
    let a = attrs.unwrap_or_default();
    if a.plate {
        out.push_str("<figure class=\"plate\"");
        write_plate_attrs(out, &a);
        write_placement_attr(out, a.placement);
        if a.facing_opening == Some(true) {
            out.push_str(" data-facing=\"opening\"");
        }
        write!(
            out,
            "><img src=\"{}\" alt=\"{}\"/>",
            escape_html_attr(&path),
            escape_html_attr(&alt)
        )
        .ok();
        write_figcaption(out, a.caption.as_deref());
        out.push_str("</figure>");
    } else if a.spread {
        out.push_str("<figure class=\"spread\"");
        write_plate_attrs(out, &a);
        write_placement_attr(out, a.placement);
        write_spine_attr(out, a.spine);
        write!(
            out,
            "><img src=\"{}\" alt=\"{}\"/>",
            escape_html_attr(&path),
            escape_html_attr(&alt)
        )
        .ok();
        write_figcaption(out, a.caption.as_deref());
        out.push_str("</figure>");
    } else {
        out.push_str("<figure class=\"figure\"");
        if let Some(w) = a.width_pct && w != 100 {
            write!(out, " data-width=\"{w}%\"").ok();
        }
        if let Some(align) = a.align && align != ImageAlign::Center {
            let label = match align {
                ImageAlign::Left => "left",
                ImageAlign::Center => "center",
                ImageAlign::Right => "right",
            };
            write!(out, " data-align=\"{label}\"").ok();
        }
        write!(
            out,
            "><img src=\"{}\" alt=\"{}\"/>",
            escape_html_attr(&path),
            escape_html_attr(&alt)
        )
        .ok();
        write_figcaption(out, a.caption.as_deref());
        out.push_str("</figure>");
    }
    true
}

/// Try to encode an inline image starting at the beginning of `text` as `<img .../>`.
/// Returns `(html, bytes_consumed)` if matched.
pub(super) fn encode_inline_image(text: &str) -> Option<(String, usize)> {
    let (alt, path, attrs, consumed) = parse_image_syntax(text)?;
    let mut html = format!(
        "<img src=\"{}\" alt=\"{}\"",
        escape_html_attr(&path),
        escape_html_attr(&alt)
    );
    if let Some(h) = attrs.and_then(|a| a.height_em)
        && (h - 1.0).abs() > f32::EPSILON
    {
        write!(html, " data-height=\"{}em\"", format_em(h)).ok();
    }
    html.push_str("/>");
    Some((html, consumed))
}

/// Encode a validated `::: spread {attrs} … :::` block as `<figure class="spread" data-kind="paired">`.
pub(super) fn encode_paired_spread(
    out: &mut String,
    attrs: &ImageAttrs,
    sides: &[&str],
    encode_block: impl Fn(&mut String, &str),
    encode_inlines: impl Fn(&mut String, &str),
) -> bool {
    if sides.len() != 2 {
        return false;
    }
    let Some((&first, rest)) = sides.split_first() else { return false };
    let Some(&second) = rest.first() else { return false };
    out.push_str("<figure class=\"spread\" data-kind=\"paired\"");
    write_placement_attr(out, attrs.placement);
    out.push('>');
    for (side_name, content) in [("verso", first), ("recto", second)] {
        write!(out, "<div data-side=\"{side_name}\">").ok();
        if let Some((alt, path, img_attrs)) = parse_standalone_image(content) {
            write!(
                out,
                "<img src=\"{}\" alt=\"{}\"",
                escape_html_attr(&path),
                escape_html_attr(&alt)
            )
            .ok();
            if let Some(a) = img_attrs {
                write_plate_attrs(out, &a);
                if let Some(cap) = a.caption.as_deref().filter(|c| !c.is_empty()) {
                    write!(out, " data-caption=\"{}\"", escape_html_attr(cap)).ok();
                }
            }
            out.push_str("/>");
        } else {
            for para in content.split("\n\n") {
                let p = para.trim();
                if p.is_empty() {
                    continue;
                }
                if !encode_standalone_figure(out, p) {
                    let _ = &encode_inlines;
                    encode_block(out, p);
                }
            }
        }
        out.push_str("</div>");
    }
    out.push_str("</figure>");
    true
}

/// Split the body of a `::: spread` div into its two sides (raw markdown strings).
pub(super) fn parse_paired_spread_source(block: &str) -> Option<(ImageAttrs, Vec<String>)> {
    let (first_line, rest) = block.split_once('\n')?;
    let header = first_line.strip_prefix("::: spread")?.trim_start();
    let attrs = if header.is_empty() {
        ImageAttrs::default()
    } else {
        let (parsed, consumed) = parse_leading_attrs(header)?;
        if consumed != header.len() {
            return None;
        }
        parsed
    };
    let inner = rest.strip_suffix("\n:::")?;
    let mut sides = Vec::new();
    let mut pos = 0usize;
    let bytes = inner.as_bytes();
    while pos < bytes.len() {
        let tail = inner.get(pos..)?.trim_start_matches('\n');
        let skipped = inner.len() - pos - tail.len();
        pos += skipped;
        if tail.is_empty() {
            break;
        }
        if tail.starts_with("::: left\n") || tail.starts_with("::: right\n") {
            let after_header = tail.split_once('\n')?.1;
            let close_offset = find_closing_fence(after_header)?;
            let side_body = after_header.get(..close_offset)?.trim().to_owned();
            sides.push(side_body);
            let header_len = tail.len() - after_header.len();
            let rest_after = after_header.get(close_offset + 3..)?;
            let nl = if rest_after.starts_with('\n') { 1 } else { 0 };
            pos += header_len + close_offset + 3 + nl;
        } else if let Some(end) = tail.find("\n\n") {
            sides.push(tail.get(..end)?.trim().to_owned());
            pos += end + 2;
        } else {
            sides.push(tail.trim().to_owned());
            pos = inner.len();
        }
    }
    if sides.len() != 2 {
        return None;
    }
    Some((attrs, sides))
}

fn find_closing_fence(text: &str) -> Option<usize> {
    let mut offset = 0usize;
    for line in text.split_inclusive('\n') {
        if line.trim_end_matches(['\n', '\r']) == ":::" {
            return Some(offset);
        }
        offset += line.len();
    }
    None
}

/// Decode a `<figure>` node back into canonical Markdown.
pub(super) fn decode_figure(
    node: Node<'_, '_>,
    out: &mut String,
    decode_block: impl Fn(Node<'_, '_>, &mut String) -> Parsed<()>,
) -> Parsed<()> {
    let class = node.attribute("class").ok_or("missing class on <figure>")?;
    match class {
        "figure" => {
            check_attrs(node, &["class", "data-width", "data-align"])?;
            let (img, caption) = extract_img_and_caption(node)?;
            let mut attrs = Vec::new();
            if let Some(w) = node.attribute("data-width") {
                if parse_width(w).is_none() {
                    return Err("invalid figure width".into());
                }
                attrs.push(format!("width={w}"));
            }
            if let Some(a) = node.attribute("data-align") {
                if !matches!(a, "left" | "center" | "right") {
                    return Err("invalid figure align".into());
                }
                attrs.push(format!("align={a}"));
            }
            if let Some(cap) = caption {
                attrs.push(format!("caption={}", format_attr_value(&cap)));
            }
            write_md_image(out, &img.alt, &img.src, &attrs);
            Ok(())
        }
        "plate" => {
            check_attrs(node, &["class", "data-fit", "data-bleed", "data-placement", "data-facing"])?;
            let (img, caption) = extract_img_and_caption(node)?;
            let mut attrs = vec![".plate".to_owned()];
            push_plate_md_attrs(node, &mut attrs)?;
            if let Some(p) = node.attribute("data-placement") {
                if !matches!(p, "float" | "break") {
                    return Err("invalid placement".into());
                }
                attrs.push(format!("placement={p}"));
            }
            if let Some(f) = node.attribute("data-facing") {
                if !matches!(f, "none" | "opening") {
                    return Err("invalid facing".into());
                }
                attrs.push(format!("facing={f}"));
            }
            if let Some(cap) = caption {
                attrs.push(format!("caption={}", format_attr_value(&cap)));
            }
            write_md_image(out, &img.alt, &img.src, &attrs);
            Ok(())
        }
        "spread" if node.attribute("data-kind") == Some("paired") => {
            check_attrs(node, &["class", "data-kind", "data-placement"])?;
            let children: Vec<_> = node
                .children()
                .filter(|n| !n.is_text() || !n.text().unwrap_or_default().trim().is_empty())
                .collect();
            if children.len() != 2 {
                return Err("paired spread must have exactly two sides".into());
            }
            out.push_str("::: spread");
            if let Some(p) = node.attribute("data-placement") {
                if !matches!(p, "float" | "break") {
                    return Err("invalid spread placement".into());
                }
                write!(out, " {{placement={p}}}").ok();
            }
            out.push('\n');
            for (idx, expected_side) in ["verso", "recto"].into_iter().enumerate() {
                if idx > 0 {
                    out.push_str("\n\n");
                }
                let child = children.get(idx).copied().ok_or("missing spread side")?;
                if !child.has_tag_name("div") {
                    return Err("expected <div> inside paired spread".into());
                }
                check_attrs(child, &["data-side"])?;
                if child.attribute("data-side") != Some(expected_side) {
                    return Err(format!("expected data-side=\"{expected_side}\""));
                }
                let inner: Vec<_> = child
                    .children()
                    .filter(|n| !n.is_text() || !n.text().unwrap_or_default().trim().is_empty())
                    .collect();
                if let [only] = inner.as_slice() && only.has_tag_name("img") {
                    check_attrs(*only, &["src", "alt", "data-fit", "data-bleed", "data-caption"])?;
                    let src = only.attribute("src").ok_or("missing src on <img>")?;
                    let alt = only.attribute("alt").unwrap_or_default();
                    let mut attrs = Vec::new();
                    push_plate_md_attrs(*only, &mut attrs)?;
                    if let Some(cap) = only.attribute("data-caption") && !cap.is_empty() {
                        attrs.push(format!("caption={}", format_attr_value(cap)));
                    }
                    write_md_image(out, alt, src, &attrs);
                } else {
                    let fence = if idx == 0 { "left" } else { "right" };
                    writeln!(out, "::: {fence}").ok();
                    for (bi, b) in inner.into_iter().enumerate() {
                        if bi > 0 {
                            out.push_str("\n\n");
                        }
                        decode_block(b, out)?;
                    }
                    out.push_str("\n:::");
                }
            }
            out.push_str("\n:::");
            Ok(())
        }
        "spread" => {
            check_attrs(node, &["class", "data-fit", "data-bleed", "data-placement", "data-spine"])?;
            let (img, caption) = extract_img_and_caption(node)?;
            let mut attrs = vec![".spread".to_owned()];
            push_plate_md_attrs(node, &mut attrs)?;
            if let Some(p) = node.attribute("data-placement") {
                if !matches!(p, "float" | "break") {
                    return Err("invalid placement".into());
                }
                attrs.push(format!("placement={p}"));
            }
            if let Some(s) = node.attribute("data-spine") {
                if !matches!(s, "edition" | "continuous" | "gutter" | "overlap") {
                    return Err("invalid spine mode".into());
                }
                attrs.push(format!("spine={s}"));
            }
            if let Some(cap) = caption {
                attrs.push(format!("caption={}", format_attr_value(&cap)));
            }
            write_md_image(out, &img.alt, &img.src, &attrs);
            Ok(())
        }
        other => Err(format!("unsupported figure class {other}")),
    }
}

/// Decode an inline `<img>` node back into Markdown `![alt](src){height=...}`.
pub(super) fn decode_inline_img(node: Node<'_, '_>, out: &mut String) -> Parsed<()> {
    if node.has_children() {
        return Err("<img> must be empty".into());
    }
    check_attrs(node, &["src", "alt", "data-height"])?;
    let src = node.attribute("src").ok_or("missing src on <img>")?;
    let alt = node.attribute("alt").unwrap_or_default();
    let mut attrs = Vec::new();
    if let Some(h) = node.attribute("data-height") {
        if parse_height_em(h).is_none() {
            return Err("invalid inline image height".into());
        }
        attrs.push(format!("height={h}"));
    }
    write_md_image(out, alt, src, &attrs);
    Ok(())
}

struct ImgData {
    src: String,
    alt: String,
}

fn extract_img_and_caption(node: Node<'_, '_>) -> Parsed<(ImgData, Option<String>)> {
    let mut img = None;
    let mut caption = None;
    for child in node.children() {
        if child.is_text() && child.text().unwrap_or_default().trim().is_empty() {
            continue;
        }
        if !child.is_element() {
            return Err("unexpected text in <figure>".into());
        }
        match child.tag_name().name() {
            "img" if img.is_none() && !child.has_children() => {
                check_attrs(child, &["src", "alt"])?;
                let src = child.attribute("src").ok_or("missing src on <img>")?.to_owned();
                let alt = child.attribute("alt").unwrap_or_default().to_owned();
                img = Some(ImgData { src, alt });
            }
            "figcaption" if caption.is_none() => {
                check_attrs(child, &[])?;
                if child.children().any(|n| !n.is_text()) {
                    return Err("expected plain text in <figcaption>".into());
                }
                caption = Some(child.text().unwrap_or_default().to_owned());
            }
            name => return Err(format!("unexpected <{name}> in <figure>")),
        }
    }
    Ok((img.ok_or("missing <img> in <figure>")?, caption))
}

fn push_plate_md_attrs(node: Node<'_, '_>, attrs: &mut Vec<String>) -> Parsed<()> {
    if let Some(fit) = node.attribute("data-fit") {
        if !matches!(fit, "contain" | "cover") {
            return Err("invalid fit mode".into());
        }
        attrs.push(format!("fit={fit}"));
    }
    if let Some(bleed) = node.attribute("data-bleed") {
        if !matches!(bleed, "yes" | "no") {
            return Err("invalid bleed flag".into());
        }
        attrs.push(format!("bleed={bleed}"));
    }
    Ok(())
}

fn check_attrs(node: Node<'_, '_>, allowed: &[&str]) -> Parsed<()> {
    if let Some(a) = node.attributes().find(|a| !allowed.contains(&a.name())) {
        return Err(format!("unsupported attribute {} on <{}>", a.name(), node.tag_name().name()));
    }
    Ok(())
}

fn write_md_image(out: &mut String, alt: &str, src: &str, attrs: &[String]) {
    write!(out, "![{}]({src})", escape_alt(alt)).ok();
    if !attrs.is_empty() { write!(out, "{{{}}}", attrs.join(" ")).ok(); }
}

fn write_plate_attrs(out: &mut String, a: &ImageAttrs) {
    if a.fit == Some(FitMode::Cover) { out.push_str(" data-fit=\"cover\""); }
    if a.bleed == Some(true) { out.push_str(" data-bleed=\"yes\""); }
}

fn write_placement_attr(out: &mut String, placement: Option<Placement>) {
    if let Some(p) = placement {
        let label = match p { Placement::Float => "float", Placement::Break => "break" };
        write!(out, " data-placement=\"{label}\"").ok();
    }
}

fn write_spine_attr(out: &mut String, spine: Option<SpreadSpine>) {
    if let Some(s) = spine {
        let label = match s {
            SpreadSpine::Edition => "edition",
            SpreadSpine::Override(crate::manuscript::SpineMode::Continuous) => "continuous",
            SpreadSpine::Override(crate::manuscript::SpineMode::Gutter) => "gutter",
            SpreadSpine::Override(crate::manuscript::SpineMode::Overlap) => "overlap",
        };
        write!(out, " data-spine=\"{label}\"").ok();
    }
}

fn write_figcaption(out: &mut String, caption: Option<&str>) {
    if let Some(cap) = caption.filter(|c| !c.is_empty()) {
        write!(out, "<figcaption>{}</figcaption>", escape_html_attr(cap)).ok();
    }
}

fn format_em(h: f32) -> String {
    format!("{h:.2}").trim_end_matches('0').trim_end_matches('.').to_owned()
}

fn parse_standalone_image(text: &str) -> Option<(String, String, Option<ImageAttrs>)> {
    let (alt, path, attrs, consumed) = parse_image_syntax(text)?;
    (consumed == text.len()).then_some((alt, path, attrs))
}

fn parse_image_syntax(text: &str) -> Option<(String, String, Option<ImageAttrs>, usize)> {
    let after_bang = text.strip_prefix("![")?;
    let mut alt = String::new();
    let mut chars = after_bang.char_indices();
    let mut alt_end = None;
    while let Some((i, c)) = chars.next() {
        match c {
            '\\' => {
                let (_, next) = chars.next()?;
                alt.push(next);
            }
            ']' => {
                alt_end = Some(i);
                break;
            }
            '\n' | '\r' => return None,
            other => alt.push(other),
        }
    }
    let alt_end = alt_end?;
    let after_bracket = after_bang.get(alt_end + 1..)?;
    let after_paren = after_bracket.strip_prefix('(')?;
    let path_end = after_paren.find(')')?;
    let path = after_paren.get(..path_end)?;
    if path.is_empty() || path.contains('\n') {
        return None;
    }
    let mut consumed = 2 + alt_end + 1 + 1 + path_end + 1;
    let rest = text.get(consumed..).unwrap_or_default();
    let attrs = if rest.starts_with('{') {
        let (parsed, attr_len) = parse_leading_attrs(rest)?;
        consumed += attr_len;
        Some(parsed)
    } else {
        None
    };
    Some((alt, path.to_owned(), attrs, consumed))
}
