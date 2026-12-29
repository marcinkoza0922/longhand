//! Web addresses in editable page bodies, with byte offsets into the original text.

use std::{collections::HashMap, ops::Range, sync::Arc};

use pulldown_cmark::{Event, LinkType, Options, Parser, Tag, TagEnd};

use crate::web::WebAddress;

mod bare;
mod edit;
pub use edit::replacement;
#[cfg(test)]
mod tests;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Markdown,
    Literal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Form {
    Bare,
    Autolink,
    Inline,
    Reference,
}

/// Definitions share this allocation across all resolved uses.
#[derive(Debug, PartialEq, Eq)]
pub struct Target {
    pub address: Arc<WebAddress>,
    /// Encoded source, excluding any surrounding angle brackets.
    pub destination: Range<usize>,
    pub title: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Occurrence {
    pub form: Form,
    pub range: Range<usize>,
    /// Label source without brackets, or the address itself.
    pub display: Range<usize>,
    pub target: Arc<Target>,
}

pub fn occurrences(text: &str, format: Format) -> Vec<Occurrence> {
    let parser = Parser::new_ext(text, Options::ENABLE_FOOTNOTES);
    let mut events = parser.into_offset_iter();
    let mut excluded = Vec::new();
    let mut targets = HashMap::new();
    let mut addresses = HashMap::new();
    for (_, def) in events.reference_definitions().iter() {
        excluded.push(def.span.clone());
        let Some(source) = text.get(def.span.clone()) else {
            continue;
        };
        let Some((_, rest)) = source.split_once("]:") else {
            continue;
        };
        let start = def.span.end - rest.len();
        if let Some(target) = target(
            &mut addresses,
            text,
            start..def.span.end,
            &def.dest,
            def.title.as_deref().unwrap_or_default(),
        ) {
            targets.insert(def.span.start, target);
        }
    }

    let mut hits = Vec::new();
    let mut image_depth = 0;
    while let Some((event, mut range)) = events.next() {
        match event {
            Event::Start(Tag::Image { .. }) => {
                image_depth += 1;
                excluded.push(range);
            }
            Event::End(TagEnd::Image) => image_depth -= 1,
            Event::Start(Tag::Link {
                link_type,
                dest_url,
                title,
                id,
            }) if image_depth == 0 => {
                // Pulldown's collapsed offset ends at the first closing bracket.
                if link_type == LinkType::Collapsed
                    && text.get(range.end..).is_some_and(|s| s.starts_with("[]"))
                {
                    range.end += 2;
                }
                excluded.push(range.clone());
                let Some(source) = text.get(range.clone()) else {
                    continue;
                };
                let (form, display, target) = match link_type {
                    LinkType::Autolink => {
                        let display = range.start + 1..range.end - 1;
                        (
                            Form::Autolink,
                            display.clone(),
                            target(&mut addresses, text, display, &dest_url, &title),
                        )
                    }
                    LinkType::Inline => {
                        let Some(end) = label_end(source) else {
                            continue;
                        };
                        let end = range.start + end;
                        let token = end + 2..range.end - 1;
                        (
                            Form::Inline,
                            range.start + 1..end,
                            target(&mut addresses, text, token, &dest_url, &title),
                        )
                    }
                    LinkType::Reference | LinkType::Collapsed | LinkType::Shortcut => {
                        let Some(end) = label_end(source) else {
                            continue;
                        };
                        let shared = events
                            .reference_definitions()
                            .get(&id)
                            .and_then(|def| targets.get(&def.span.start));
                        (
                            Form::Reference,
                            range.start + 1..range.start + end,
                            shared.cloned(),
                        )
                    }
                    LinkType::Email
                    | LinkType::ReferenceUnknown
                    | LinkType::CollapsedUnknown
                    | LinkType::ShortcutUnknown
                    | LinkType::WikiLink { .. } => continue,
                };
                if let Some(target) = target {
                    hits.push(Occurrence {
                        form,
                        range,
                        display,
                        target,
                    });
                }
            }
            Event::Start(Tag::CodeBlock(_) | Tag::HtmlBlock)
            | Event::Code(_)
            | Event::Html(_)
            | Event::InlineHtml(_)
                if format == Format::Markdown =>
            {
                excluded.push(range)
            }
            Event::Start(_)
            | Event::End(_)
            | Event::Text(_)
            | Event::Code(_)
            | Event::Html(_)
            | Event::InlineHtml(_)
            | Event::InlineMath(_)
            | Event::DisplayMath(_)
            | Event::FootnoteReference(_)
            | Event::SoftBreak
            | Event::HardBreak
            | Event::Rule
            | Event::TaskListMarker(_) => {}
        }
    }
    bare::scan(text, excluded, &mut hits);
    hits.sort_unstable_by_key(|hit| hit.range.start);
    hits
}

fn label_end(source: &str) -> Option<usize> {
    let mut depth = 0usize;
    for (offset, ch) in unescaped(source) {
        match ch {
            '[' => depth += 1,
            ']' => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    return Some(offset);
                }
            }
            _ => {}
        }
    }
    None
}

fn unescaped(source: &str) -> impl Iterator<Item = (usize, char)> + '_ {
    let mut chars = source.char_indices();
    std::iter::from_fn(move || {
        let item = chars.next()?;
        if item.1 == '\\' {
            chars.next();
        }
        Some(item)
    })
}

fn target(
    addresses: &mut HashMap<String, Arc<WebAddress>>,
    text: &str,
    range: Range<usize>,
    decoded: &str,
    title: &str,
) -> Option<Arc<Target>> {
    let address = if let Some(address) = addresses.get(decoded) {
        address.clone()
    } else {
        let address = Arc::new(WebAddress::parse(decoded).ok()?);
        addresses.insert(decoded.to_owned(), address.clone());
        address
    };
    let source = text.get(range.clone())?;
    let token = source.trim_start();
    let start = range.end - token.len();
    let destination = if let Some(inner) = token.strip_prefix('<') {
        let end = unescaped(inner).find(|(_, ch)| *ch == '>')?.0;
        start + 1..start + 1 + end
    } else {
        let end = token.find(char::is_whitespace).unwrap_or(token.len());
        start..start + end
    };
    Some(Arc::new(Target {
        address,
        destination,
        title: title.to_owned(),
    }))
}
