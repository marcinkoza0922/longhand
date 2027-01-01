//! Draft formatting. Only validated properties cross the boundary between
//! Markdown, project settings, the screen and the different output formats.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::ops::Range;

pub mod edit;
pub mod output;
pub mod projection;
#[cfg(test)]
mod tests;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Properties(BTreeMap<String, String>);

pub const CHARACTER: &[&str] = &["font", "size", "bold", "italic", "underline", "strike", "caps", "color", "highlight"];
pub const PARAGRAPH: &[&str] = &["align", "left", "right", "first", "line", "above", "below", "keep", "shape", "reveal"];

impl Properties {
    pub fn get(&self, key: &str) -> Option<&str> {
        self.0.get(key).map(String::as_str)
    }
    pub fn on(&self, key: &str) -> bool {
        self.get(key) == Some("yes")
    }
    pub fn number(&self, key: &str) -> Option<f32> {
        self.get(key)?.parse().ok()
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    pub fn remove(&mut self, key: &str) {
        self.0.remove(key);
    }
    pub fn set(&mut self, key: &str, value: &str) -> bool {
        if !valid(key, value) {
            return false;
        }
        self.0.insert(key.into(), value.into());
        true
    }
    pub fn overlay(&mut self, other: &Self) {
        self.0.extend(other.0.clone());
    }
    pub fn character(&self) -> Self {
        let mut result = self.clone();
        result.0.retain(|k, _| CHARACTER.contains(&k.as_str()));
        result
    }
    pub fn attrs(&self, paragraph: bool) -> String {
        let mut out = if paragraph { ".para" } else { ".run" }.to_string();
        for (key, value) in &self.0 {
            out.push_str(&format!(" {key}={}", value.replace('+', "%2B").replace(' ', "+")));
        }
        out
    }
    pub fn wrap(&self, text: &str) -> String {
        if self.is_empty() { text.into() } else { format!("[{text}]{{{}}}", self.attrs(false)) }
    }
    pub fn prefix(&self) -> String {
        if self.is_empty() { String::new() } else { format!("[]{{{}}}", self.attrs(true)) }
    }
    pub fn parse(attrs: &str) -> Option<(bool, Self)> {
        if attrs.contains(char::is_control) {
            return None;
        }
        let mut parts = attrs.split_ascii_whitespace();
        let para = match parts.next()? {
            ".para" => true,
            ".run" => false,
            _ => return None,
        };
        let mut result = Self::default();
        for part in parts {
            let (key, value) = part.split_once('=')?;
            if (!para && PARAGRAPH.contains(&key))
                || result.get(key).is_some()
                || !result.set(key, &value.replace('+', " ").replace("%2B", "+"))
            {
                return None;
            }
        }
        (!result.is_empty()).then_some((para, result))
    }
}

pub fn valid(key: &str, value: &str) -> bool {
    let within = |lo, hi| {
        value.parse::<f32>().is_ok_and(|n| (lo..=hi).contains(&n))
            && value.bytes().all(|b| b.is_ascii_digit() || b == b'.' || b == b'-')
    };
    match key {
        "style" => crate::Slug::new(value).is_ok(),
        "font" => {
            !value.trim().is_empty()
                && value.len() <= 128
                && value.chars().all(|c| c.is_alphanumeric() || " -.+_".contains(c))
        }
        "size" => within(6., 144.),
        "bold" | "italic" | "underline" | "strike" | "caps" => matches!(value, "yes" | "no"),
        "color" | "highlight" => {
            value == "auto"
                || crate::color_palette::Slot::parse(value).is_some()
                || value.strip_prefix('#').is_some_and(|s| s.len() == 6 && s.bytes().all(|b| b.is_ascii_hexdigit()))
        }
        "align" => matches!(value, "left" | "center" | "right" | "justify"),
        "first" => within(-288., 288.),
        "left" | "right" | "above" | "below" => within(0., 288.),
        "line" => within(1., 4.),
        "keep" => matches!(value, "next" | "end"),
        "shape" | "reveal" => value == "yes",
        _ => false,
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Style {
    pub name: String,
    pub paragraph: bool,
    pub properties: Properties,
}
pub type Styles = BTreeMap<String, Style>;

/// Built-in draft styles available in every project. Project styles stored in
/// `longhand.toml` override entries with the same ID.
pub fn default_styles() -> Styles {
    let make = |name: &str, paragraph: bool, entries: &[(&str, &str)]| {
        let mut properties = Properties::default();
        for &(k, v) in entries {
            properties.set(k, v);
        }
        Style { name: name.into(), paragraph, properties }
    };
    Styles::from([
        ("body".into(), make("Body", true, &[])),
        (
            "heading".into(),
            make("Heading", true, &[("bold", "yes"), ("size", "18"), ("above", "12"), ("below", "4")]),
        ),
        (
            "subheading".into(),
            make("Subheading", true, &[("bold", "yes"), ("size", "14"), ("above", "8"), ("below", "4")]),
        ),
        (
            "block-quote".into(),
            make("Block quote", true, &[("left", "24"), ("right", "24"), ("italic", "yes"), ("above", "6"), ("below", "6")]),
        ),
        (
            "epigraph".into(),
            make("Epigraph", true, &[("left", "36"), ("right", "24"), ("italic", "yes"), ("above", "10"), ("below", "10")]),
        ),
        ("centered".into(), make("Centered", true, &[("align", "center"), ("above", "6"), ("below", "6")])),
        ("thought".into(), make("Thought", false, &[("italic", "yes")])),
        ("small-caps".into(), make("Small caps", false, &[("caps", "yes")])),
    ])
}

/// Built-in styles overlaid with any custom or edited project styles.
pub fn effective_styles(custom: &Styles) -> Styles {
    let mut styles = default_styles();
    for (id, style) in custom {
        styles.insert(id.clone(), style.clone());
    }
    styles
}

pub fn validate(styles: &Styles) -> bool {
    styles.iter().all(|(id, s)| {
        valid("style", id)
            && !s.name.trim().is_empty()
            && (id != "body" || s.paragraph)
            && s.properties.0.iter().all(|(key, value)| {
                key != "style" && valid(key, value) && (s.paragraph || CHARACTER.contains(&key.as_str()))
            })
    })
}

/// Direct character overrides have the last word.
pub fn resolve(styles: &Styles, paragraph: &Properties, run: &Properties) -> Properties {
    let mut result = Properties::default();
    for (p, is_para) in [(paragraph, true), (run, false)] {
        if let Some(style) = styles.get(p.get("style").unwrap_or(if is_para { "body" } else { "" }))
            && style.paragraph == is_para
        {
            result.overlay(&style.properties);
        }
        result.overlay(p);
        result.remove("style");
    }
    result
}

#[derive(Debug, Clone)]
pub struct Span {
    pub outer: Range<usize>,
    pub inner: Range<usize>,
    pub paragraph: bool,
    pub props: Properties,
}

impl Span {
    pub fn markers(&self) -> [Range<usize>; 2] {
        [self.outer.start..self.inner.start, self.inner.end..self.outer.end]
    }
}

/// Match unescaped brackets in a single pass. Unfinished or unsupported
/// syntax stays literal. Limit nesting before handing it to recursive writers.
pub fn spans(text: &str) -> Vec<Span> {
    if !text.contains("]{.") {
        return Vec::new();
    }
    let mut opens = Vec::new();
    let mut out = Vec::new();
    let mut chars = text.char_indices();
    while let Some((at, c)) = chars.next() {
        match c {
            '\\' if chars.clone().next().is_some_and(|(_, c)| c.is_ascii_punctuation()) => {
                chars.next();
            }
            '\n' if chars.as_str().starts_with('\n') => opens.clear(),
            '⟪' | '⟫' => opens.clear(),
            '[' => opens.push(at),
            ']' => {
                let Some(start) = opens.pop() else { continue };
                if opens.len() >= 48 {
                    continue;
                }
                let Some(rest) = chars.as_str().strip_prefix("{.") else { continue };
                let Some(n) = rest.find(['}', '{', '\n']) else { continue };
                let Some(attrs) = chars.as_str().get(1..n + 2) else { continue };
                if rest.as_bytes().get(n) != Some(&b'}') {
                    continue;
                }
                let Some((paragraph, props)) = Properties::parse(attrs) else { continue };
                if paragraph
                    && (at != start + 1 || (start > 0 && !text.get(..start).is_some_and(|s| s.ends_with('\n'))))
                {
                    continue;
                }
                out.push(Span { outer: start..at + n + 4, inner: start + 1..at, paragraph, props });
            }
            _ => {}
        }
    }
    out.sort_by_key(|s| s.outer.start);
    out
}

pub fn uses(prose: &str, id: &str) -> usize {
    let spans = spans(prose);
    if id == "body" {
        crate::text::paragraphs(prose).len().saturating_sub(
            spans.iter().filter(|s| s.paragraph && s.props.get("style").is_some_and(|v| v != id)).count(),
        )
    } else {
        spans.iter().filter(|s| s.props.get("style") == Some(id)).count()
    }
}

pub fn markers(text: &str) -> Vec<Range<usize>> {
    let mut markers = crate::cells::markers(text);
    for span in spans(text) {
        if span.paragraph {
            markers.push(span.outer);
        } else {
            markers.extend(span.markers());
        }
    }
    markers.sort_by_key(|m| m.start);
    markers
}
