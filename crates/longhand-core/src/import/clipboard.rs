//! Clipboard prose. Use the same inline renderer as DOCX and ODT. Only
//! accept markup that describes the plain text the writer actually copied.

use std::cell::RefCell;

use html5ever::tokenizer::{BufferQueue, Tag, TagKind, Token, TokenSink, TokenSinkResult, Tokenizer};
use html5ever::LocalName;

use super::inline::{self, Fmt, Piece};

/// A single newline from a plain-text clipboard starts a paragraph on the
/// formatted page. Leave existing paragraphs and explicit line breaks alone.
pub fn prose(plain: &str, html: Option<&str>) -> String {
    let plain = plain.replace("\r\n", "\n").replace('\r', "\n");
    if let Some(html) = html.filter(|s| s.len() <= 4 * 1024 * 1024)
        && let Some(text) = formatted(&plain, html)
    {
        return text;
    }
    let mut out = String::new();
    let mut lines = plain.split('\n').peekable();
    while let Some(line) = lines.next() {
        out.push_str(line);
        if let Some(next) = lines.peek() {
            if !line.is_empty() && !next.is_empty() && !line.ends_with('\\') {
                out.push('\n');
            }
            out.push('\n');
        }
    }
    out
}

fn formatted(plain: &str, html: &str) -> Option<String> {
    let input = BufferQueue::default();
    input.push_back(html.into());
    let parser = Tokenizer::new(FragmentSink(RefCell::new(Fragment::default())), Default::default());
    if !matches!(parser.feed(&input), html5ever::TokenizerResult::Done) {
        return None;
    }
    parser.end();
    let mut fragment = parser.sink.0.into_inner();
    fragment.flush();
    if fragment.paragraphs.is_empty() || !fragment.plain.split_whitespace().eq(plain.split_whitespace()) {
        return None;
    }
    let prefix = plain.get(..plain.len() - plain.trim_start().len())?;
    let suffix = plain.get(plain.trim_end().len()..)?;
    Some(format!("{prefix}{}{suffix}", fragment.paragraphs.join("\n\n")))
}

#[derive(Default)]
struct Fragment {
    plain: String,
    paragraphs: Vec<String>,
    pieces: Vec<Piece>,
    stack: Vec<(LocalName, Fmt, crate::draft::Properties)>,
    paragraph: crate::draft::Properties,
    skip: Option<LocalName>,
}

impl Fragment {
    fn flush(&mut self) {
        if !self.pieces.is_empty() {
            let text = inline::render(&self.pieces, false);
            self.pieces.clear();
            if !text.is_empty() {
                self.paragraphs.push(format!("{}{text}",self.paragraph.prefix()));
                self.plain.push('\n');
            }
        }
    }

    fn style(&self) -> Fmt {
        self.stack.last().map(|(_, style, _)| *style).unwrap_or_default()
    }

    fn tag(&mut self, tag: Tag) {
        let opening = tag.kind == TagKind::StartTag;
        if let Some(skip) = &self.skip {
            if !opening && skip == &tag.name {
                self.skip = None;
            }
            return;
        }
        let name = tag.name.as_ref();
        if matches!(name, "head" | "script" | "style" | "title" | "template") {
            if opening && !tag.self_closing {
                self.skip = Some(tag.name);
            }
            return;
        }
        if name == "br" && opening {
            self.pieces.push(Piece::Break);
            self.plain.push('\n');
            return;
        }
        let block = matches!(name, "p" | "div" | "li" | "blockquote" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6");
        if block {
            self.flush();
        } else if !matches!(name, "span" | "b" | "i" | "em" | "strong" | "font" | "a" | "u" | "s" | "del" | "strike" | "mark") {
            return;
        }
        if !opening {
            if let Some(index) = self.stack.iter().rposition(|(key, _, _)| key == &tag.name) {
                self.stack.truncate(index);
            }
        } else if !tag.self_closing && self.stack.len() < 128 {
            let mut style = self.style();
            style.bold |= matches!(name, "b" | "strong");
            style.italic |= matches!(name, "i" | "em");
            if let Some(css) = tag.attrs.iter().find(|a| AsRef::<str>::as_ref(&a.name.local) == "style") {
                apply_css(&mut style, &css.value);
            }
            let mut p = self.stack.last().map(|(_,_,p)| p.clone()).unwrap_or_default();
            match name {
                "u" => { p.set("underline","yes"); }
                "s" | "del" | "strike" => { p.set("strike","yes"); }
                "mark" => { p.set("highlight","#FFFF00"); }
                _ => {}
            }
            for attr in &tag.attrs {
                match AsRef::<str>::as_ref(&attr.name.local) {
                    "style" => for field in attr.value.split(';') {
                        if let Some((k,v)) = field.split_once(':') { super::draft::css(&mut p,&k.trim().to_lowercase(),v); }
                    }
                    key @ ("face" | "color") => { super::draft::css(&mut p,key,&attr.value); }
                    "align" if block => { p.set("align",&attr.value); }
                    _ => {}
                }
            }
            if block {
                self.paragraph = p.clone();
                for key in crate::draft::CHARACTER { self.paragraph.remove(key); }
            }
            self.stack.push((tag.name, style, p));
        }
    }
}

fn apply_css(style: &mut Fmt, css: &str) {
    for property in css.to_ascii_lowercase().split(';') {
        let Some((key, value)) = property.split_once(':') else { continue };
        match (key.trim(), value.trim()) {
            ("font-weight", "bold" | "bolder" | "600" | "700" | "800" | "900") => style.bold = true,
            ("font-weight", "normal" | "400") => style.bold = false,
            ("font-style", "italic" | "oblique") => style.italic = true,
            ("font-style", "normal") => style.italic = false,
            _ => {}
        }
    }
}

struct FragmentSink(RefCell<Fragment>);

impl TokenSink for FragmentSink {
    type Handle = ();

    fn process_token(&self, token: Token, _: u64) -> TokenSinkResult<()> {
        let mut fragment = self.0.borrow_mut();
        match token {
            Token::TagToken(tag) => fragment.tag(tag),
            Token::CharacterTokens(text) if fragment.skip.is_none() => {
                fragment.plain.push_str(&text);
                let fmt = fragment.style();
                let props = fragment.stack.last().map(|(_,_,p)| p.character()).unwrap_or_default();
                super::draft::push(&mut fragment.pieces, text.to_string(), fmt, &props);
            }
            Token::CharacterTokens(_) | Token::CommentToken(_) | Token::DoctypeToken(_)
            | Token::NullCharacterToken | Token::ParseError(_) | Token::EOFToken => {}
        }
        TokenSinkResult::Continue
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writer_fragment() {
        let html = r#"<html><head><style>p { margin: 0 }</style></head><body>
            <p>Wait <i>here</i> &amp; <span style="font-weight: 700">listen</span>.</p>
            <p><font><b><span style="font-style: italic">Now</span></b></font><br>Go.</p>
            </body></html>"#;
        assert_eq!(prose("Wait here & listen.\r\nNow\nGo.", Some(html)), "Wait *here* & **listen**.\n\n***Now***\\\nGo.");
        assert_eq!(prose(" only ", Some("<i>only</i>")), " *only* ");
    }

    #[test]
    fn unrelated_or_incomplete_markup_falls_back_to_the_original_words() {
        let plain = "One\r\nTwo\n\nThree\\\nFour";
        for html in [None, Some("<p>One</p>"), Some("<script>One</script>")] {
            assert_eq!(prose(plain, html), "One\n\nTwo\n\nThree\\\nFour");
        }
    }
}
