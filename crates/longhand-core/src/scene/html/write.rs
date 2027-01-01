//! Serialize the editor's block and inline styles as semantic HTML.
//! Non-default delimiters stay on their elements for stable source offsets.

// Writing to a String is infallible.
use std::fmt::Write as _;

use crate::markdown::{self, SpanKind};

pub(super) fn encode(yaml: &str, prose: &str) -> String {
    let mut out = String::from(
        "<!DOCTYPE html>\n<html xmlns=\"http://www.w3.org/1999/xhtml\">\n<head data-longhand-version=\"1\"><meta charset=\"utf-8\"/><title>Longhand</title><link rel=\"stylesheet\" href=\"../longhand.css\"/>\n<template id=\"longhand\">",
    );
    out.push_str(&escape(yaml));
    out.push_str("</template></head>\n");
    let prose = if let Some(body) = prose.strip_suffix('\n').filter(|body| !body.ends_with(['\n', '\\'])) {
        out.push_str("<body data-final-newline=\"true\">\n");
        body
    } else {
        out.push_str("<body>\n");
        prose
    };
    let mut paragraphs = prose.split("\n\n");
    let mut can_close = true;
    while let Some(paragraph) = paragraphs.next() {
        // A paired spread fence (`::: spread ... :::`) may span several
        // paragraphs and inner `::: left`/`::: right` fences.
        if paragraph.starts_with("::: spread") {
            let mut joined = paragraph.to_owned();
            let mut depth = fence_depth_delta(paragraph);
            let mut saved = paragraphs.clone();
            while depth > 0 {
                let Some(next) = saved.next() else { break };
                joined.push_str("\n\n");
                joined.push_str(next);
                depth += fence_depth_delta(next);
            }
            if depth == 0
                && let Some((attrs, sides)) = super::images::parse_paired_spread_source(&joined)
                && sides.len() == 2
            {
                let side_refs: Vec<&str> = sides.iter().map(String::as_str).collect();
                if super::images::encode_paired_spread(&mut out, &attrs, &side_refs, block) {
                    paragraphs = saved;
                    out.push('\n');
                    continue;
                }
            }
        }
        // A centered fence may span several paragraphs. After an unclosed
        // fence there's no need to scan the rest of the scene again.
        if let Some(first) = paragraph.strip_prefix("::: centered\n")
            && !first.ends_with("\n:::")
            && can_close
        {
            if let Some(last) = paragraphs.clone().position(|p| p.ends_with("\n:::")) {
                out.push_str("<div class=\"centered\">");
                for p in std::iter::once(first).chain(paragraphs.by_ref().take(last + 1)) {
                    out.push_str("<p>");
                    inlines(&mut out, p.strip_suffix("\n:::").unwrap_or(p));
                    out.push_str("</p>");
                }
                out.push_str("</div>\n");
                continue;
            }
            can_close = false;
        }
        block(&mut out, paragraph);
        out.push('\n');
    }
    out.push_str("</body>\n</html>\n");
    out
}

fn fence_depth_delta(chunk: &str) -> isize {
    let mut delta = 0isize;
    for line in chunk.lines() {
        let trimmed = line.trim();
        if trimmed == ":::" {
            delta -= 1;
        } else if trimmed.starts_with("::: ") {
            delta += 1;
        }
    }
    delta
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('\r', "&#13;")
}

fn block(out: &mut String, paragraph: &str) {
    if super::cells::encode(out, paragraph) { return; }
    if super::images::encode_standalone_figure(out, paragraph) {
        return;
    }
    if let Some(span) = crate::draft::spans(paragraph).first().filter(|s| s.paragraph && s.outer.start == 0) {
        let attrs = super::css::attributes(paragraph, span);
        let body = paragraph.get(span.outer.end..).expect("validated paragraph");
        let quote = body.strip_prefix("> ");
        if quote.is_some() { out.push_str("<blockquote>"); }
        write!(out, "<p{attrs}>").ok();
        inlines(out, quote.unwrap_or(body));
        out.push_str("</p>");
        if quote.is_some() { out.push_str("</blockquote>"); }
        return;
    }
    let (open, close, content) = if matches!(paragraph, "***" | "---" | "* * *" | "- - -" | "#") {
        if paragraph == "***" {
            out.push_str("<hr/>");
        } else {
            write!(out, "<hr data-break=\"{paragraph}\"/>").ok();
        }
        return;
    } else if let Some(quote) = paragraph.strip_prefix("> ") {
        out.push_str("<blockquote>");
        for p in quote.split("\n>\n> ") {
            out.push_str("<p>");
            inlines(out, p);
            out.push_str("</p>");
        }
        out.push_str("</blockquote>");
        return;
    } else if let Some(centered) = paragraph.strip_prefix("::: centered\n").and_then(|p| p.strip_suffix("\n:::")) {
        ("p class=\"centered\"", "p", centered)
    } else if let Some((hashes, heading)) = paragraph.split_once(' ')
        && (1..=6).contains(&hashes.len())
        && hashes.bytes().all(|b| b == b'#')
    {
        let n = hashes.len();
        write!(out, "<h{n}>").ok();
        inlines(out, heading);
        write!(out, "</h{n}>").ok();
        return;
    } else if let Some((label, body)) = paragraph.strip_prefix("[^").and_then(|p| p.split_once("]: "))
        && label_ok(label)
    {
        write!(out, "<aside data-note=\"{label}\">").ok();
        inlines(out, body);
        out.push_str("</aside>");
        return;
    } else {
        ("p", "p", paragraph)
    };
    write!(out, "<{open}>").ok();
    inlines(out, content);
    write!(out, "</{close}>").ok();
}

pub(super) fn label_ok(label: &str) -> bool {
    !label.is_empty() && label.chars().all(|c| c.is_alphanumeric() || matches!(c, '-' | '_'))
}

pub(super) fn inlines(out: &mut String, text: &str) {
    // Disjoint or nested spans. Replace only the delimiter bytes, leaving
    // literal punctuation and unfinished typing alone.
    let mut tags = Vec::new();
    for span in markdown::spans(text) {
        let (tag, width) = match span.kind {
            SpanKind::Emphasis => ("em", 1),
            SpanKind::Strong => ("strong", 2),
            SpanKind::Heading
            | SpanKind::BlockQuote
            | SpanKind::SceneBreak
            | SpanKind::Marker
            | SpanKind::FootnoteRef
            | SpanKind::FootnoteDef => continue,
        };
        let range = span.range;
        let Some(delim) = text.get(range.start..range.start + width) else {
            continue;
        };
        if !matches!(delim, "*" | "**" | "_" | "__")
            || range.len() <= width * 2
            || text.get(range.end - width..range.end) != Some(delim)
        {
            continue;
        }
        let attr = if delim.starts_with('_') { " data-marker=\"_\"" } else { "" };
        tags.push((range.start, width, format!("<{tag}{attr}>")));
        tags.push((range.end - width, width, format!("</{tag}>")));
    }
    // Only emit balanced HTML. A hand-typed run crossing emphasis
    // stays literal, so even unfinished Source edits round-trip.
    let emphasis = tags.clone();
    for s in crate::draft::spans(text).into_iter().filter(|s| !s.paragraph) {
        let mut depth = 0;
        let mut crossed = false;
        let mut inside: Vec<_> = emphasis.iter().filter(|(pos, _, _)| s.inner.contains(pos)).collect();
        inside.sort_by_key(|t| t.0);
        for (_, _, tag) in inside {
            depth += if tag.starts_with("</") { -1 } else { 1 };
            crossed |= depth < 0;
        }
        if crossed || depth != 0 {
            continue;
        }
        let attrs = super::css::attributes(text, &s);
        tags.push((s.outer.start, 1, format!("<span{attrs}>")));
        tags.push((s.inner.end, s.outer.end - s.inner.end, "</span>".into()));
    }
    tags.sort_by_key(|t| t.0);
    let mut at = 0;
    for (offset, width, tag) in tags {
        if let Some(before) = text.get(at..offset) {
            literal(out, before);
            out.push_str(&tag);
            at = offset + width;
        }
    }
    literal(out, text.get(at..).unwrap_or_default());
}

fn literal(out: &mut String, text: &str) {
    let mut chars = text.char_indices();
    while let Some((i, c)) = chars.next() {
        let rest = text.get(i..).unwrap_or_default();
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '\r' => out.push_str("&#13;"),
            '\\' if rest.starts_with("\\\n") => {
                chars.next();
                out.push_str("<br/>");
            }
            '\\' if let Some((_, next)) = chars.clone().next().filter(|(_, c)| c.is_ascii_punctuation()) => {
                chars.next();
                write!(out, "<span data-escaped=\"true\">{}</span>", escape(&next.to_string())).ok();
            }
            '!' if rest.starts_with("![") => {
                if let Some((html, consumed)) = super::images::encode_inline_image(rest) {
                    out.push_str(&html);
                    let skip_chars = rest.get(..consumed).map_or(0, |s| s.chars().count());
                    if skip_chars > 1 {
                        chars.nth(skip_chars - 2);
                    }
                } else {
                    out.push('!');
                }
            }
            '[' => {
                // Stop at another opening bracket as well, keeping a run
                // of incomplete references linear in the length of the text.
                let tail = rest.strip_prefix('[').expect("current character");
                let Some(end) = tail.find(['[', ']', '\n']) else {
                    out.push('[');
                    continue;
                };
                let (words, suffix) = tail.split_at(end);
                if let Some(label) = words.strip_prefix('^')
                    && suffix.starts_with(']')
                    && label_ok(label)
                {
                    write!(out, "<sup data-note=\"{label}\">{label}</sup>").ok();
                    chars.nth(words.chars().count());
                } else if !words.is_empty()
                    && suffix.starts_with("]{.smallcaps}")
                    && !words.contains(['\u{fffe}', '\u{ffff}'])
                    && !words.contains(char::is_control)
                {
                    write!(out, "<span class=\"smallcaps\">{}</span>", escape(words)).ok();
                    chars.nth(words.chars().count() + "]{.smallcaps}".len() - 1);
                } else {
                    out.push('[');
                }
            }
            '\0'..='\u{8}' | '\u{b}' | '\u{c}' | '\u{e}'..='\u{1f}' | '\u{fffe}' | '\u{ffff}' => {
                write!(out, "<span data-code=\"{}\"></span>", u32::from(c)).ok();
            }
            _ => out.push(c),
        }
    }
}
