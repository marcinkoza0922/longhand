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
                    Tag::Heading { .. } if footnotes == 0 => {
                        paragraph_break(&mut tokens);
                        tokens.push(Token::new(Span::empty(offsets.char(range.start)), TokenKind::HeadingStart));
                    }
                    Tag::List(_) if footnotes == 0 => paragraph_break(&mut tokens),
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
                    TagEnd::Paragraph | TagEnd::Heading(_) | TagEnd::Item | TagEnd::CodeBlock if footnotes == 0 => {
                        paragraph_break(&mut tokens)
                    }
                    _ => {}
                }
            }
            _ if footnotes > 0 => {}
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
    pub(super) fn new(text: &[char], tokens: &[Token], start: usize) -> Self {
        let tokens = tokens
            .iter()
            .map(|t| {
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
                let relative = |at: usize| u32::lossy_from(at.saturating_sub(start));
                (relative(t.span.start), relative(t.span.end), kind)
            })
            .collect();
        Self { text: text.into(), tokens }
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
        }
        offset += line.len();
    }
    out
}
