//! The scene's CSS vocabulary. The project stylesheet is derived from the
//! manifest, while an element's class and declarations are its only formatting.

use std::fmt::Write as _;

use crate::color_palette::Slot;
use crate::draft::{self, Properties, Styles};

const KEYS: &[(&str, &str)] = &[
    ("font", "font-family"), ("size", "font-size"), ("bold", "font-weight"),
    ("italic", "font-style"), ("caps", "font-variant-caps"), ("color", "color"),
    ("highlight", "background-color"), ("align", "text-align"), ("left", "margin-left"),
    ("right", "margin-right"), ("first", "text-indent"), ("line", "line-height"),
    ("above", "margin-top"), ("below", "margin-bottom"),
];

fn css_value(key: &str, value: &str) -> String {
    match (key, value) {
        ("font", _) => format!("'{value}'"),
        ("size" | "left" | "right" | "first" | "above" | "below", _) => format!("{value}pt"),
        ("bold", "yes") => "bold".into(),
        ("italic", "yes") => "italic".into(),
        ("caps", "yes") => "small-caps".into(),
        ("bold" | "italic" | "caps", "no") => "normal".into(),
        ("color", "auto") => "CanvasText".into(),
        ("highlight", "auto") => "transparent".into(),
        ("color" | "highlight", v) if Slot::parse(v).is_some() => format!("var(--{key}-{v})"),
        _ => value.into(),
    }
}

fn declarations(p: &Properties) -> String {
    let mut css = String::new();
    for &(key, property) in KEYS {
        if let Some(value) = p.get(key) {
            write!(css, "{property}:{};", css_value(key, value)).ok();
        }
    }
    // Keep the two switches independent even when a run overrides only one.
    for key in ["underline", "strike"] {
        if let Some(value) = p.get(key) {
            let width = if value == "yes" { "0.06em" } else { "0" };
            write!(css, "--lh-{key}:{width};").ok();
        }
    }
    css
}

pub(super) fn attributes(text: &str, span: &draft::Span) -> String {
    let p = &span.props;
    let mut attrs = String::new();
    if let Some(id) = p.get("style") {
        write!(attrs, " class=\"lh-{id}\"").ok();
    }
    let css = declarations(p);
    if !css.is_empty() {
        write!(attrs, " style=\"{css}\"").ok();
    }
    // Preserve noncanonical marker order and spacing for stable editor offsets
    // without duplicating any CSS values (docs/spec/project.md#project-009).
    if let Some(raw) = text.get(span.inner.end + 2..span.outer.end - 1)
        && raw != p.attrs(span.paragraph)
        && let Some((_, fields)) = raw.split_once(' ')
    {
        let order = fields.split(' ').map(|s| s.split_once('=').map_or("", |(key, _)| key))
            .collect::<Vec<_>>().join(" ");
        write!(attrs, " data-lh-order=\"{order}\"").ok();
    }
    attrs
}

fn from_css<'a>(key: &str, value: &'a str) -> Option<&'a str> {
    match key {
        "font" => value.strip_prefix('\'')?.strip_suffix('\''),
        "size" | "left" | "right" | "first" | "above" | "below" => value.strip_suffix("pt"),
        "bold" | "italic" | "caps" => match value {
            "normal" => Some("no"),
            "bold" if key == "bold" => Some("yes"),
            "italic" if key == "italic" => Some("yes"),
            "small-caps" if key == "caps" => Some("yes"),
            _ => None,
        },
        "color" | "highlight" => match value {
            "CanvasText" if key == "color" => Some("auto"),
            "transparent" if key == "highlight" => Some("auto"),
            v if v.starts_with('#') => Some(v),
            v => v.strip_prefix(if key == "color" { "var(--color-" } else { "var(--highlight-" })?
                .strip_suffix(')').filter(|s| Slot::parse(s).is_some()),
        },
        _ => Some(value),
    }
}

fn parse(node: roxmltree::Node<'_, '_>, paragraph: bool) -> Result<(Properties, bool), String> {
    let mut p = Properties::default();
    let mut retired = std::collections::BTreeSet::new();
    if let Some(class) = node.attribute("class")
        && !class.strip_prefix("lh-").is_some_and(|id| p.set("style", id))
    {
        return Err(format!("unsupported style class {class}"));
    }
    for declaration in node.attribute("style").unwrap_or_default().trim().split_terminator(';') {
        let (property, value) = declaration.split_once(':').ok_or("expected a CSS declaration")?;
        let property = property.trim();
        let value = value.trim();
        let (key, value) = match property {
            // Read scene files from the paragraph layout prototype. The
            // binder owns openings now, so these never enter draft text.
            "--lh-keep" | "--lh-shape" | "--lh-reveal" if paragraph => {
                let valid = if property == "--lh-keep" { matches!(value, "next" | "end") } else { value == "yes" };
                if valid && retired.insert(property) { continue; }
                return Err(format!("invalid or repeated CSS property {property}"));
            }
            "--lh-underline" | "--lh-strike" => {
                let key = property.trim_start_matches("--lh-");
                let switch = match value {
                    "0" => "no",
                    "0.06em" => "yes",
                    _ => return Err(format!("invalid {property}")),
                };
                (key, switch)
            }
            _ => {
                let (key, _) = KEYS.iter().find(|(_, name)| *name == property)
                    .ok_or_else(|| format!("unsupported CSS property {property}"))?;
                (*key, from_css(key, value).ok_or_else(|| format!("invalid {property}"))?)
            }
        };
        if (!paragraph && draft::PARAGRAPH.contains(&key)) || p.get(key).is_some() || !p.set(key, value) {
            return Err(format!("invalid or repeated CSS property {property}"));
        }
    }
    if node.attribute("style").is_some_and(|s| s.trim().is_empty()) || p.is_empty() && !paragraph {
        return Err("empty formatting".into());
    }
    Ok((p, !retired.is_empty()))
}

pub(crate) fn stylesheet(custom: &Styles) -> String {
    let mut css = String::from(concat!(
        "/* Generated by Longhand from longhand.toml. */\n",
        "body{max-width:42rem;margin:3rem auto;padding:0 1rem;font:1.1rem/1.55 serif;overflow-wrap:anywhere}\n",
        "p,h1,h2,h3,h4,h5,h6,aside,td,.cell{white-space:pre-wrap}\n",
        "blockquote{margin-inline:2rem}\n.centered{text-align:center}\n",
        ".smallcaps{font-variant-caps:small-caps}\n",
        "img{max-width:100%;height:auto}p img{height:1em;vertical-align:middle}\n",
        "figure{text-align:center}figure[data-align=left]{text-align:left}figure[data-align=right]{text-align:right}\n",
        ".spread[data-kind=paired]{display:flex;gap:1rem}.spread[data-kind=paired]>div{flex:1;min-width:0}\n",
        "table{border-collapse:collapse;table-layout:fixed;width:100%}\n",
        "td,.cell{border:1px solid GrayText;padding:.5em;vertical-align:top}\n",
        ".grid{display:grid;gap:.5em}\n",
        "span,em,strong{background-image:linear-gradient(currentColor,currentColor),linear-gradient(currentColor,currentColor);",
        "background-position:0 100%,0 50%;background-size:100% var(--lh-underline,0),100% var(--lh-strike,0);",
        "background-repeat:no-repeat}\n:root{"
    ));
    for slot in Slot::ALL {
        for (key, background) in [("color", false), ("highlight", true)] {
            write!(css, "--{key}-{}:{};", slot.key(), slot.print(background)).ok();
        }
    }
    css.push_str("}\n");
    for (id, style) in draft::effective_styles(custom) {
        let selector = if id == "body" { "p:not([class^=lh-]),.lh-body".to_owned() } else { format!(".lh-{id}") };
        writeln!(css, "{selector}{{{}}}", declarations(&style.properties)).ok();
    }
    for columns in 1..=6 {
        writeln!(css, ".columns-{columns}{{grid-template-columns:repeat({columns},minmax(0,1fr))}}").ok();
    }
    css
}

/// Reorder only the validated properties, requiring each key exactly once.
pub(super) fn marker(node: roxmltree::Node<'_, '_>, paragraph: bool) -> Result<String, String> {
    let (props, retired) = parse(node, paragraph)?;
    if retired {
        return Ok(if props.is_empty() { String::new() } else { props.attrs(true) });
    }
    if props.is_empty() && !node.has_attribute("data-lh-order") {
        return Ok(String::new());
    }
    let attrs = props.attrs(paragraph);
    let Some(order) = node.attribute("data-lh-order") else { return Ok(attrs) };
    let mut parts = attrs.split_ascii_whitespace();
    let mut marker = parts.next().unwrap_or_default().to_owned();
    let mut fields: std::collections::BTreeMap<_, _> = parts.filter_map(|s| s.split_once('=')).collect();
    if fields.is_empty() { return Err("missing ordered properties".into()); }
    for key in order.split(' ') {
        marker.push(' ');
        if !key.is_empty() {
            let value = fields.remove(key).ok_or("invalid formatting order")?;
            write!(marker, "{key}={value}").ok();
        }
    }
    if !fields.is_empty() { return Err("incomplete formatting order".into()); }
    Ok(marker)
}

pub(super) fn prefix(node: roxmltree::Node<'_, '_>) -> Result<String, String> {
    let attrs = marker(node, true)?;
    Ok(if attrs.is_empty() { String::new() } else { format!("[]{{{attrs}}}") })
}
