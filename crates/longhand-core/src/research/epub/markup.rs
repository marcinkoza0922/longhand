//! Stream chapter markup into selectable paragraphs. The HTML tokenizer
//! also handles named entities and older books with unclosed void tags.

use std::cell::RefCell;
use std::collections::BTreeMap;

use html5ever::LocalName;
use html5ever::tokenizer::{
    BufferQueue, Tag, TagKind, Token, TokenSink, TokenSinkResult, Tokenizer,
};

use super::{MAX_ROWS, Paragraph, Result, Style, invalid, package, too_large};

#[derive(Default)]
pub(super) struct Body {
    pub paragraphs: Vec<Paragraph>,
    pub anchors: BTreeMap<String, usize>,
    current: Paragraph,
    styles: Vec<(LocalName, Style)>,
    skip: Option<LocalName>,
    space: bool,
    spans: usize,
}

pub(super) fn parse(text: &str, path: &str) -> Result<Body> {
    let input = BufferQueue::default();
    input.push_back(text.into());
    let parser = Tokenizer::new(
        Sink {
            path,
            body: RefCell::default(),
        },
        Default::default(),
    );
    if !matches!(parser.feed(&input), html5ever::TokenizerResult::Done) {
        return Err(invalid());
    }
    parser.end();
    let mut body = parser.sink.body.into_inner();
    body.flush();
    // A paragraph is one layout unit. Bound the shaping work for a single
    // visible row even if an entire chapter arrived without any breaks.
    if body.full() || body.paragraphs.iter().any(|p| p.text.len() > 64 * 1024) {
        return Err(too_large());
    }
    Ok(body)
}

struct Sink<'a> {
    path: &'a str,
    body: RefCell<Body>,
}

impl TokenSink for Sink<'_> {
    type Handle = ();

    fn process_token(&self, token: Token, _: u64) -> TokenSinkResult<()> {
        let mut body = self.body.borrow_mut();
        if !body.full() {
            match token {
                Token::TagToken(tag) => body.tag(tag, self.path),
                Token::CharacterTokens(s) if body.skip.is_none() => body.append(&s),
                Token::CharacterTokens(_)
                | Token::CommentToken(_)
                | Token::DoctypeToken(_)
                | Token::NullCharacterToken
                | Token::ParseError(_)
                | Token::EOFToken => {}
            }
        }
        TokenSinkResult::Continue
    }
}

impl Body {
    fn full(&self) -> bool {
        self.paragraphs.len() >= MAX_ROWS || self.spans > 200_000 || self.anchors.len() > 100_000
    }

    fn flush(&mut self) {
        let paragraph = std::mem::take(&mut self.current);
        if !paragraph.text.is_empty() {
            self.paragraphs.push(paragraph);
        }
        self.space = false;
    }

    fn style(&self) -> Style {
        self.styles
            .last()
            .map(|(_, style)| *style)
            .unwrap_or_default()
    }

    fn append(&mut self, text: &str) {
        let style = self.style();
        let p = &mut self.current;
        let mut start = p.text.len();
        for ch in text.chars() {
            if ch.is_whitespace() {
                self.space = !p.text.is_empty();
            } else {
                if self.space {
                    if start == p.text.len() {
                        start += 1;
                    }
                    p.text.push(' ');
                    self.space = false;
                }
                p.text.push(ch);
            }
        }
        let end = p.text.len();
        if style != Style::default() && end > start {
            if let Some((range, previous)) = p.emphasis.last_mut()
                && range.end == start
                && *previous == style
            {
                range.end = end;
            } else {
                self.spans += 1;
                p.emphasis.push((start..end, style));
            }
        }
    }

    fn tag(&mut self, tag: Tag, path: &str) {
        let opening = tag.kind == TagKind::StartTag;
        if let Some(skip) = &self.skip {
            if !opening && skip == &tag.name {
                self.skip = None;
            }
            return;
        }
        let name = tag.name.as_ref();
        let attr = |key: &str| {
            tag.attrs
                .iter()
                .find(|a| AsRef::<str>::as_ref(&a.name.local) == key)
                .map(|a| a.value.as_ref())
        };
        if matches!(
            name,
            "script" | "style" | "head" | "title" | "template" | "iframe" | "object"
        ) || (opening && attr("hidden").is_some())
        {
            if opening && !tag.self_closing && !matches!(name, "img" | "br" | "input" | "hr") {
                self.skip = Some(tag.name);
            }
            return;
        }
        let heading = matches!(name, "h1" | "h2" | "h3" | "h4" | "h5" | "h6");
        if heading
            || matches!(
                name,
                "p" | "div"
                    | "li"
                    | "hr"
                    | "br"
                    | "section"
                    | "article"
                    | "blockquote"
                    | "aside"
                    | "pre"
                    | "figure"
                    | "figcaption"
                    | "tr"
                    | "td"
                    | "th"
                    | "dt"
                    | "dd"
                    | "body"
                    | "header"
                    | "footer"
            )
        {
            self.flush();
            self.current.heading = heading && opening;
        }
        if opening {
            if let Some(id) = attr("id").or_else(|| attr("name")) {
                self.anchors.insert(id.to_owned(), self.paragraphs.len());
            }
            if matches!(name, "img" | "image") {
                self.flush();
                let image = attr("src")
                    .or_else(|| attr("xlink:href"))
                    .or_else(|| attr("href"))
                    .and_then(|href| package::resolve(path, href));
                let text = attr("alt")
                    .filter(|s| !s.is_empty())
                    .unwrap_or("Image unavailable")
                    .to_owned();
                self.paragraphs.push(Paragraph {
                    text,
                    image,
                    ..Default::default()
                });
            }
        }
        if matches!(name, "em" | "i" | "strong" | "b") {
            if opening && !tag.self_closing && self.styles.len() < 128 {
                let mut style = self.style();
                style.bold |= matches!(name, "b" | "strong");
                style.italic |= matches!(name, "i" | "em");
                self.styles.push((tag.name, style));
            } else if !opening
                && let Some(i) = self.styles.iter().rposition(|(key, _)| *key == tag.name)
            {
                self.styles.truncate(i);
            }
        }
    }
}
