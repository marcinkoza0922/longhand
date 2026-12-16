//! Translate supported CSS, Word and OpenDocument values into draft
//! properties. Untrusted markup and resource URLs never become styles.

use super::inline::{self, Fmt, Piece};
use crate::draft::Properties;

pub(super) fn push(pieces: &mut Vec<Piece>, text: String, fmt: Fmt, props: &Properties) {
    if props.is_empty() || text.trim().is_empty() {
        pieces.push(Piece::Text(text, fmt));
        return;
    }
    let space = || Piece::Text(" ".into(), Fmt::default());
    if text.starts_with(char::is_whitespace) {
        pieces.push(space());
    }
    let trailing = text.ends_with(char::is_whitespace);
    let markdown = inline::render(&[Piece::Text(text, fmt)], false);
    pieces.push(Piece::Raw(props.wrap(&markdown)));
    if trailing {
        pieces.push(space());
    }
}

fn length(value: &str) -> Option<String> {
    for (unit, scale) in [("pt", 1.), ("px", 0.75), ("in", 72.), ("cm", 72. / 2.54), ("mm", 72. / 25.4)] {
        if let Some(n) = value.strip_suffix(unit).and_then(|v| v.parse::<f32>().ok()) {
            return Some((n * scale).to_string());
        }
    }
    None
}

fn ink(value: &str) -> Option<String> {
    let value = value.trim();
    if let Some(rgb) = value.strip_prefix("rgb(").and_then(|v| v.strip_suffix(')')) {
        let mut bytes = rgb.split(',').map(|s| s.trim().parse::<u8>());
        let (r, g, b) = (bytes.next()?.ok()?, bytes.next()?.ok()?, bytes.next()?.ok()?);
        return Some(format!("#{r:02X}{g:02X}{b:02X}"));
    }
    Some(
        match value {
            "red" => "#FF0000",
            "blue" => "#0000FF",
            "green" => "#008000",
            "yellow" => "#FFFF00",
            "cyan" => "#00FFFF",
            "magenta" => "#FF00FF",
            "white" => "#FFFFFF",
            "black" => "#000000",
            _ => value,
        }
        .to_owned(),
    )
}

pub(super) fn css(p: &mut Properties, key: &str, value: &str) -> bool {
    let value = value.trim();
    match key {
        "font-family" | "font-name" | "face" => {
            p.set("font", value.split(',').next().unwrap_or("").trim_matches(['\'', '"', ' ']))
        }
        "font-variant" => p.set("caps", if value == "small-caps" { "yes" } else { "no" }),
        "text-underline-style" => p.set("underline", if value == "none" { "no" } else { "yes" }),
        "text-line-through-style" => p.set("strike", if value == "none" { "no" } else { "yes" }),
        "text-decoration" | "text-decoration-line" => {
            if value.contains("underline") {
                p.set("underline", "yes");
            }
            if value.contains("line-through") {
                p.set("strike", "yes");
            }
            true
        }
        "color" | "background" | "background-color" => {
            ink(value).is_some_and(|v| p.set(if key == "color" { "color" } else { "highlight" }, &v))
        }
        "text-align" => p.set(
            "align",
            match value {
                "start" => "left",
                "end" => "right",
                v => v,
            },
        ),
        "line-height" => {
            if let Some(percent) = value.strip_suffix('%').and_then(|v| v.parse::<f32>().ok()) {
                p.set("line", &(percent / 100.).to_string())
            } else {
                p.set("line", value)
            }
        }
        _ => {
            let name = match key {
                "font-size" => "size",
                "margin-left" => "left",
                "margin-right" => "right",
                "text-indent" => "first",
                "margin-top" => "above",
                "margin-bottom" => "below",
                _ => return false,
            };
            length(value).is_some_and(|v| p.set(name, &v))
        }
    }
}

pub(super) fn word(p: &mut Properties, e: &quick_xml::events::BytesStart<'_>) {
    use super::docx::{attr, bool_val};
    let val = attr(e, b"val").unwrap_or_default();
    let toggle = if bool_val(e) { "yes" } else { "no" };
    let mut scaled = |key: &str, field: &[u8], divisor: f32| {
        if let Some(n) = attr(e, field).and_then(|v| v.parse::<f32>().ok()) {
            p.set(key, &(n / divisor).to_string());
        }
    };
    match e.local_name().as_ref() {
        b"sz" => scaled("size", b"val", 2_f32),
        b"ind" => {
            scaled("first", b"firstLine", 20.);
            scaled("first", b"hanging", -20.);
            scaled("left", b"left", 20.);
            scaled("right", b"right", 20.);
        }
        b"spacing" => {
            scaled("above", b"before", 20.);
            scaled("below", b"after", 20.);
            if attr(e, b"lineRule").is_none_or(|v| v == "auto") {
                scaled("line", b"line", 240.);
            }
        }
        b"jc" => {
            p.set("align", if val == "both" { "justify" } else { &val });
        }
        b"u" => {
            p.set("underline", if val == "none" { "no" } else { toggle });
        }
        b"strike" => {
            p.set("strike", toggle);
        }
        b"smallCaps" => {
            p.set("caps", toggle);
        }
        b"color" => {
            p.set("color", &format!("#{val}"));
        }
        b"shd" => {
            if let Some(v) = attr(e, b"fill") {
                p.set("highlight", &format!("#{v}"));
            }
        }
        b"highlight" => {
            css(p, "background", &val);
        }
        b"rFonts" => {
            if let Some(v) = attr(e, b"ascii").or_else(|| attr(e, b"hAnsi")) {
                p.set("font", &v);
            }
        }
        _ => {}
    }
}
