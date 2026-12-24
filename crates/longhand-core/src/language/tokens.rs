//! Turning Longhand's Markdown into Harper tokens: only the prose, with
//! Markdown syntax, footnote definitions and Pandoc's fenced divs and
//! bracketed spans left out, and the paragraph keys the cache uses.

use std::ops::Range;

use harper_core::parsers::{Parser, PlainEnglish};
use harper_core::{Span, Token, TokenKind};
use pulldown_cmark::{Event, Options, Tag, TagEnd};

use super::ParagraphKey;
use crate::num::LossyFrom;

/// Byte offset of every char of a text, and of its end.
pub(super) struct CharOffsets(Vec<usize>);

impl CharOffsets {
    pub(super) fn new(text: &str) -> Self {
        Self(text.char_indices().map(|(i, _)| i).chain(std::iter::once(text.len())).collect())
    }

    pub(super) fn byte(&self, char_index: usize) -> usize {
        // The last entry is the text's end, for any index past it.
        self.0.get(char_index).or(self.0.last()).copied().unwrap_or_default()
    }

    /// The char at `byte` (a char boundary).
    pub(super) fn char(&self, byte: usize) -> usize {
        self.0.partition_point(|&b| b < byte)
    }
}

/// Harper tokens for the prose of a scene in Longhand's Markdown dialect
/// (see the module docs), with paragraph breaks between blocks.
pub(super) fn tokenize(text: &str, source: &[char], offsets: &CharOffsets) -> Vec<Token> {
    let skips = dialect_syntax(text);
    let mut tokens: Vec<Token> = Vec::new();
    // Whether the innermost open element's text is prose.
    let mut stack: Vec<bool> = Vec::new();
    let mut footnotes = 0usize;
    let mut images = 0usize;
    let char_span = |range: &Range<usize>| Span::new(offsets.char(range.start), offsets.char(range.end));
    // Tokenize the prose in a byte range with Harper's plain-English parser.
    let prose = |bytes: Range<usize>, tokens: &mut Vec<Token>| {
        let span = char_span(&bytes);
        if bytes.start < bytes.end
            && let Some(chars) = source.get(span.start..span.end)
        {
            tokens.extend(PlainEnglish.parse(chars).into_iter().map(|mut token| {
                token.span.push_by(span.start);
                token
            }));
        }
    };
    let paragraph_break = |tokens: &mut Vec<Token>| {
        if let Some(last) = tokens.last()
            && !last.kind.is_paragraph_break()
        {
            tokens.push(Token::new(Span::empty(last.span.end), TokenKind::ParagraphBreak));
        }
    };

    for (event, range) in pulldown_cmark::Parser::new_ext(text, Options::ENABLE_FOOTNOTES).into_offset_iter() {
        match event {
            Event::Start(tag) => {
                #[expect(clippy::wildcard_enum_match_arm, reason = "pulldown-cmark's many tags: the rest change nothing")]
                match tag {
                    Tag::FootnoteDefinition(_) => footnotes += 1,
                    Tag::Image { .. } => images += 1,
                    Tag::Heading { .. } if footnotes == 0 && images == 0 => {
                        paragraph_break(&mut tokens);
                        tokens.push(Token::new(Span::empty(offsets.char(range.start)), TokenKind::HeadingStart));
                    }
                    Tag::List(_) if footnotes == 0 && images == 0 => paragraph_break(&mut tokens),
                    _ => {}
                }
                stack.push(matches!(
                    tag,
                    Tag::Paragraph
                        | Tag::Heading { .. }
                        | Tag::Item
                        | Tag::Emphasis
                        | Tag::Strong
                        | Tag::Strikethrough
                        | Tag::Link { .. }
                ));
            }
            Event::End(end) => {
                stack.pop();
                #[expect(clippy::wildcard_enum_match_arm, reason = "pulldown-cmark's many tags: the rest change nothing")]
                match end {
                    TagEnd::FootnoteDefinition => footnotes -= 1,
                    TagEnd::Image => images -= 1,
                    TagEnd::Paragraph | TagEnd::Heading(_) | TagEnd::Item | TagEnd::CodeBlock if footnotes == 0 && images == 0 => {
                        paragraph_break(&mut tokens)
                    }
                    _ => {}
                }
            }
            _ if footnotes > 0 || images > 0 => {}
            Event::Text(_) if stack.last() == Some(&true) => {
                // The prose, minus Pandoc syntax inside it.
                let mut start = range.start;
                for skip in skips.iter().filter(|s| s.start < range.end && s.end > range.start) {
                    prose(start..skip.start.max(start), &mut tokens);
                    let syntax = skip.start.max(range.start)..skip.end.min(range.end);
                    tokens.push(Token::new(char_span(&syntax), TokenKind::Unlintable));
                    start = syntax.end;
                }
                prose(start..range.end, &mut tokens);
            }
            Event::SoftBreak => {
                tokens.push(Token::new(Span::new_with_len(offsets.char(range.start), 1), TokenKind::Newline(1)))
            }
            Event::HardBreak => {
                tokens.push(Token::new(Span::new_with_len(offsets.char(range.start), 1), TokenKind::Newline(2)))
            }
            Event::Code(_) | Event::Html(_) | Event::InlineHtml(_) | Event::Text(_) => {
                tokens.push(Token::new(char_span(&range), TokenKind::Unlintable))
            }
            // Footnote references, scene breaks: not prose.
            Event::InlineMath(_)
            | Event::DisplayMath(_)
            | Event::FootnoteReference(_)
            | Event::Rule
            | Event::TaskListMarker(_) => {}
        }
    }
    tokens
}

/// A Harper parser that returns tokens made earlier.
pub(super) struct Tokens(pub(super) Vec<Token>);

impl Parser for Tokens {
    fn parse(&self, _source: &[char]) -> Vec<Token> {
        self.0.clone()
    }
}

impl ParagraphKey {
    pub(super) fn new(text: &str, tokens: &[Token], start: usize) -> Self {
        // Ordinary adjacent tokens need just their length. Zero escapes
        // to a fixed-size record for gaps, special kinds and unusual lengths.
        // This keeps the exact token boundaries in the key, including for
        // paragraphs that look identical but have different Markdown context.
        let mut layout = Vec::with_capacity(tokens.len());
        let mut previous = start;
        for t in tokens {
            let kind = match t.kind {
                TokenKind::Unlintable => 1,
                TokenKind::HeadingStart => 2,
                TokenKind::Newline(n) => 2 + u8::lossy_from(n.min(250)),
                TokenKind::Word(_)
                | TokenKind::Punctuation(_)
                | TokenKind::Decade
                | TokenKind::Number(_)
                | TokenKind::Space(_)
                | TokenKind::EmailAddress
                | TokenKind::Url
                | TokenKind::Hostname
                | TokenKind::ParagraphBreak
                | TokenKind::Regexish => 0,
            };
            if kind == 0 && t.span.start == previous
                && let Ok(len @ 1..) = u8::try_from(t.span.len())
            {
                layout.push(len);
            } else {
                layout.extend([0, kind]);
                layout.extend(t.span.start.saturating_sub(start).to_ne_bytes());
                layout.extend(t.span.end.saturating_sub(start).to_ne_bytes());
            }
            previous = t.span.end;
        }
        Self { text: text.into(), tokens: layout.into_boxed_slice() }
    }
}

/// Byte ranges of Pandoc syntax that pulldown-cmark reads as text: fenced
/// div lines (`::: centered`, `:::`) and the attributes of bracketed spans
/// (`{.smallcaps}` in `[The End]{.smallcaps}`). Sorted.
fn dialect_syntax(text: &str) -> Vec<Range<usize>> {
    let mut out = Vec::new();
    let mut offset = 0;
    for line in text.split_inclusive('\n') {
        let content = line.trim_end_matches(['\n', '\r']);
        let indent = content.len() - content.trim_start().len();
        if content.trim_start().starts_with(":::") {
            out.push(offset + indent..offset + content.len());
        } else {
            let mut from = 0;
            while let Some(i) = content.get(from..).and_then(|rest| rest.find("]{")) {
                let open = from + i + 1;
                match content.get(open..).and_then(|rest| rest.find('}')) {
                    Some(close) => {
                        out.push(offset + open..offset + open + close + 1);
                        from = open + close + 1;
                    }
                    None => break,
                }
            }
            // Skip image attribute blocks `){…}` so attribute keys/values
            // never trigger spelling or grammar warnings.
            let mut img_from = 0;
            while let Some(i) = content.get(img_from..).and_then(|rest| rest.find("){")) {
                let open = img_from + i + 1;
                let tail = content.get(open..).unwrap_or_default();
                match crate::manuscript::parse::images::attr_block_end(tail) {
                    Some(len) => {
                        out.push(offset + open..offset + open + len);
                        img_from = open + len;
                    }
                    None => break,
                }
            }
        }
        offset += line.len();
    }
    out.sort_by_key(|r| (r.start, r.end));
    out
}

/// Sorted, merged char ranges that should be skipped by narrative tense
/// checking: blockquotes, headings, footnotes, code blocks, Pandoc fenced
/// div blocks, italics (when `skip_italics` is true), and quoted dialogue.
pub(super) fn excluded_tense_ranges(
    text: &str,
    source: &[char],
    offsets: &CharOffsets,
    quotes: crate::manifest::QuoteStyle,
    skip_italics: bool,
) -> Vec<Range<usize>> {
    let mut ranges = Vec::new();
    let mut depth = 0usize;
    let mut start_stack = Vec::new();

    for (event, range) in pulldown_cmark::Parser::new_ext(text, Options::ENABLE_FOOTNOTES).into_offset_iter() {
        match event {
            Event::Start(tag) => {
                #[expect(clippy::wildcard_enum_match_arm, reason = "pulldown-cmark's many tags: only excluded ones matter")]
                let exclude = match tag {
                    Tag::BlockQuote(_)
                    | Tag::Heading { .. }
                    | Tag::FootnoteDefinition(_)
                    | Tag::CodeBlock(_) => true,
                    Tag::Emphasis => skip_italics,
                    _ => false,
                };
                if exclude {
                    if depth == 0 {
                        start_stack.push(offsets.char(range.start));
                    }
                    depth += 1;
                }
            }
            Event::End(end) => {
                #[expect(clippy::wildcard_enum_match_arm, reason = "pulldown-cmark's many tags: only excluded ones matter")]
                let exclude = match end {
                    TagEnd::BlockQuote(_)
                    | TagEnd::Heading(_)
                    | TagEnd::FootnoteDefinition
                    | TagEnd::CodeBlock => true,
                    TagEnd::Emphasis => skip_italics,
                    _ => false,
                };
                if exclude && depth > 0 {
                    depth -= 1;
                    if depth == 0
                        && let Some(start) = start_stack.pop()
                    {
                        ranges.push(start..offsets.char(range.end));
                    }
                }
            }
            Event::Code(_) => ranges.push(offsets.char(range.start)..offsets.char(range.end)),
            Event::Text(_)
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

    // Pandoc fenced div blocks (`::: quote` ... `:::`).
    let mut offset = 0usize;
    let mut div_start: Option<usize> = None;
    for line in text.split_inclusive('\n') {
        let trimmed = line.trim_start();
        if trimmed.starts_with(":::") {
            let is_close = trimmed.trim() == ":::";
            if is_close {
                if let Some(start) = div_start.take() {
                    ranges.push(offsets.char(start)..offsets.char(offset + line.len()));
                }
            } else if div_start.is_none() {
                div_start = Some(offset);
            }
        }
        offset += line.len();
    }

    // Quoted dialogue spans (supports multi-paragraph speeches left unclosed
    // with curly quotes; straight quotes close at paragraph end).
    let allow_single = quotes == crate::manifest::QuoteStyle::Single;
    let mut in_double: Option<usize> = None;
    let mut in_single: Option<usize> = None;
    let mut double_is_straight = false;
    let mut single_is_straight = false;
    let mut blank_line_pending = false;

    for (i, &c) in source.iter().enumerate() {
        let prev = i.checked_sub(1).and_then(|p| source.get(p)).copied();
        let next = source.get(i + 1).copied();
        if c == '\n' {
            if blank_line_pending {
                // Paragraph break: close straight quotes (keep curly unclosed
                // speeches open across paragraphs).
                if double_is_straight && let Some(s) = in_double.take() {
                    ranges.push(s..i);
                }
                if single_is_straight && let Some(s) = in_single.take() {
                    ranges.push(s..i);
                }
            }
            blank_line_pending = true;
            continue;
        }
        if !c.is_whitespace() {
            blank_line_pending = false;
        }

        match c {
            '“' => {
                if in_double.is_none() {
                    in_double = Some(i);
                    double_is_straight = false;
                }
            }
            '”' => {
                if let Some(s) = in_double.take() {
                    ranges.push(s..i + 1);
                }
            }
            '"' => {
                if let Some(s) = in_double.take() {
                    ranges.push(s..i + 1);
                } else {
                    in_double = Some(i);
                    double_is_straight = true;
                }
            }
            '‘' if allow_single => {
                if in_single.is_none() {
                    in_single = Some(i);
                    single_is_straight = false;
                }
            }
            '’' if allow_single => {
                let inside_word = prev.is_some_and(char::is_alphanumeric) && next.is_some_and(char::is_alphanumeric);
                if !inside_word && let Some(s) = in_single.take() {
                    ranges.push(s..i + 1);
                }
            }
            '\'' if allow_single => {
                let inside_word = prev.is_some_and(char::is_alphanumeric) && next.is_some_and(char::is_alphanumeric);
                if !inside_word {
                    if let Some(s) = in_single.take() {
                        ranges.push(s..i + 1);
                    } else if prev.is_none_or(|p| p.is_whitespace() || matches!(p, '(' | '[' | '—' | '–')) {
                        in_single = Some(i);
                        single_is_straight = true;
                    }
                }
            }
            _ => {}
        }
    }
    if let Some(s) = in_double {
        ranges.push(s..source.len());
    }
    if let Some(s) = in_single {
        ranges.push(s..source.len());
    }

    // Sort and merge overlapping ranges.
    ranges.sort_by_key(|r| (r.start, r.end));
    let mut merged: Vec<Range<usize>> = Vec::with_capacity(ranges.len());
    for range in ranges {
        if range.start >= range.end {
            continue;
        }
        if let Some(last) = merged.last_mut()
            && range.start <= last.end
        {
            last.end = last.end.max(range.end);
        } else {
            merged.push(range);
        }
    }
    merged
}
