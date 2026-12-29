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
    let mut events = Parser::new_ext(text, Options::ENABLE_FOOTNOTES).into_offset_iter();
    let mut input = Input::new(format);
    input.definitions(events.reference_definitions());
    while let Some((event, range)) = events.next() {
        input.record(text, &event, &range, events.reference_definitions());
    }
    input.resolve(text)
}

/// Offset data from the styling pass. Reference uses retain only a definition
/// key so an expanded destination is never copied for every occurrence.
pub struct Input {
    format: Format,
    excluded: Vec<Range<usize>>,
    definitions: Vec<(Range<usize>, String, String)>,
    links: Vec<(Range<usize>, Link)>,
    image_depth: usize,
    visible_end: usize,
    last_reference: Option<(String, usize)>,
}

enum Link {
    // The parser's decoded destination is the exact suffix before ')'.
    Simple(usize),
    Inline(String, String),
    Autolink(String),
    Reference(usize),
}

impl Input {
    pub(super) fn new(format: Format) -> Self {
        Self {
            format,
            excluded: Vec::new(),
            definitions: Vec::new(),
            links: Vec::new(),
            image_depth: 0,
            visible_end: 0,
            last_reference: None,
        }
    }

    pub(super) fn definitions(&mut self, defs: &pulldown_cmark::RefDefs<'_>) {
        for (_, def) in defs.iter() {
            self.excluded.push(def.span.clone());
            self.definitions.push((
                def.span.clone(),
                def.dest.to_string(),
                def.title.as_deref().unwrap_or_default().to_owned(),
            ));
        }
    }

    pub(super) fn record(
        &mut self,
        text: &str,
        event: &Event<'_>,
        range: &Range<usize>,
        defs: &pulldown_cmark::RefDefs<'_>,
    ) {
        // Pulldown skips definitions entirely, even duplicates discarded
        // by the label map. Track gaps between successive leaf events.
        if matches!(event, Event::Text(_) | Event::Code(_) | Event::Html(_) | Event::InlineHtml(_)
            | Event::Start(Tag::CodeBlock(_) | Tag::HtmlBlock | Tag::Image { .. } | Tag::Link { .. })) {
            self.exclude_gap(text, range.start);
            self.visible_end = self.visible_end.max(range.end);
        }
        match event {
            Event::Start(Tag::Image { .. }) => {
                self.image_depth += 1;
                self.excluded.push(range.clone());
            }
            Event::End(TagEnd::Image) => self.image_depth -= 1,
            Event::Start(Tag::Link { link_type, dest_url, title, id }) if self.image_depth == 0 => {
                let mut range = range.clone();
                if *link_type == LinkType::Collapsed
                    && text.get(range.end..).is_some_and(|s| s.starts_with("[]"))
                {
                    range.end += 2;
                }
                self.excluded.push(range.clone());
                let link = match link_type {
                    LinkType::Autolink => Link::Autolink(dest_url.to_string()),
                    LinkType::Inline if title.is_empty() && text.get(range.start..range.end - 1)
                        .is_some_and(|source| source.ends_with(dest_url.as_ref())) =>
                        Link::Simple(dest_url.len()),
                    LinkType::Inline => Link::Inline(dest_url.to_string(), title.to_string()),
                    LinkType::Reference | LinkType::Collapsed | LinkType::Shortcut => {
                        if let Some((label, key)) = &self.last_reference && label == id.as_ref() {
                            Link::Reference(*key)
                        } else {
                            let Some(def) = defs.get(id) else { return };
                            self.last_reference = Some((id.to_string(), def.span.start));
                            Link::Reference(def.span.start)
                        }
                    }
                    LinkType::Email | LinkType::ReferenceUnknown | LinkType::CollapsedUnknown
                    | LinkType::ShortcutUnknown | LinkType::WikiLink { .. } => return,
                };
                self.links.push((range, link));
            }
            Event::Start(Tag::CodeBlock(_) | Tag::HtmlBlock)
            | Event::Code(_) | Event::Html(_) | Event::InlineHtml(_)
                if self.format == Format::Markdown => self.excluded.push(range.clone()),
            Event::Start(_) | Event::End(_) | Event::Text(_) | Event::Code(_)
            | Event::Html(_) | Event::InlineHtml(_) | Event::InlineMath(_)
            | Event::DisplayMath(_) | Event::FootnoteReference(_) | Event::SoftBreak
            | Event::HardBreak | Event::Rule | Event::TaskListMarker(_) => {}
        }
    }

    fn exclude_gap(&mut self, text: &str, end: usize) {
        if end.saturating_sub(self.visible_end) < 3 {
            return;
        }
        let gap = self.visible_end..end;
        if text.get(gap.clone()).is_some_and(|source| source.contains("]:")) {
            self.excluded.push(gap);
        }
    }

    pub fn resolve(self, text: &str) -> Vec<Occurrence> {
        self.resolve_links(text, false)
    }

    /// Include the editable destination on each definition line in the editor.
    pub fn editor_links(self, text: &str) -> Vec<Occurrence> {
        self.resolve_links(text, true)
    }

    fn resolve_links(mut self, text: &str, definitions: bool) -> Vec<Occurrence> {
        self.exclude_gap(text, text.len());
        let mut targets = HashMap::new();
        let mut addresses = HashMap::new();
        for (span, dest, title) in self.definitions {
            let Some(source) = text.get(span.clone()) else { continue };
            let Some((_, rest)) = source.split_once("]:") else { continue };
            let start = span.end - rest.len();
            if let Some(target) = target(&mut addresses, text, start..span.end, &dest, &title) {
                targets.insert(span.start, target);
            }
        }
        let mut hits = Vec::with_capacity(self.links.len());
        let mut previous = None;
        let mut reference = None;
        for (range, link) in self.links {
            let Some(source) = text.get(range.clone()) else { continue };
            let (form, display, target) = match link {
                Link::Simple(len) => {
                    let Some(end) = label_end(source) else { continue };
                    let end = range.start + end;
                    let destination = range.end - 1 - len..range.end - 1;
                    let Some(dest) = text.get(destination.clone()) else { continue };
                    let address = if let Some((last, address)) = &previous && *last == dest {
                        Arc::clone(address)
                    } else {
                        let Ok(address) = WebAddress::parse(dest) else { continue };
                        let address = Arc::new(address);
                        previous = Some((dest, address.clone()));
                        address
                    };
                    (Form::Inline, range.start + 1..end, Some(Arc::new(Target {
                        address, destination, title: String::new(),
                    })))
                }
                Link::Autolink(dest) => {
                    let display = range.start + 1..range.end - 1;
                    (Form::Autolink, display.clone(), target(&mut addresses, text, display, &dest, ""))
                }
                Link::Inline(dest, title) => {
                    let Some(end) = label_end(source) else { continue };
                    let end = range.start + end;
                    let token = end + 2..range.end - 1;
                    (Form::Inline, range.start + 1..end, target(&mut addresses, text, token, &dest, &title))
                }
                Link::Reference(key) => {
                    let Some(end) = label_end(source) else { continue };
                    if !matches!(reference, Some((last, _)) if last == key) {
                        reference = Some((key, targets.get(&key)));
                    }
                    let target = reference.and_then(|(_, target)| target).cloned();
                    (Form::Reference, range.start + 1..range.start + end, target)
                }
            };
            if let Some(target) = target {
                hits.push(Occurrence { form, range, display, target });
            }
        }
        if definitions {
            hits.extend(targets.into_values().map(|target| Occurrence {
                range: target.destination.clone(),
                display: target.destination.clone(),
                form: Form::Reference,
                target,
            }));
        }
        bare::scan(text, self.excluded, &mut hits);
        if hits.len() > 1 && !hits.is_sorted_by_key(|hit| hit.range.start) {
            hits.sort_unstable_by_key(|hit| hit.range.start);
        }
        hits
    }
}

fn label_end(source: &str) -> Option<usize> {
    if let Some(label) = source.strip_prefix('[')
        && let Some((prefix, _)) = label.split_once(']')
        && !prefix.contains('[') && !prefix.contains('\\') {
        return Some(prefix.len() + 1);
    }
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
