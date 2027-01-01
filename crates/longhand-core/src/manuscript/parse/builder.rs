//! Turning pulldown-cmark's events into the manuscript's blocks and
//! inlines: grouping the fenced divs, resolving the bracketed spans,
//! cutting raw syntax from the source, and numbering the footnotes.

use std::collections::HashMap;
use std::ops::Range;

use pulldown_cmark::{Event, Tag};

use super::div_group::group_divs;
use super::divs::Div;
use super::helpers::{
    breaks_to_spaces, for_each_note, heading_level, map_notes, push_text, strip_prefixes, trim, undefined_notes,
};
use super::images::{ImageAttrs, build_figure, build_inline_image, parse_leading_attrs};
use super::spans::{Piece, Span, pieces};
use crate::manuscript::{Block, Inline, SceneContent};

/// A container whose line prefixes raw text must lose.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Container {
    Quote,
    Note,
}

pub(super) struct Builder<'s, 'e> {
    /// The writer's prose with the div fences blanked, which raw syntax is
    /// cut from.
    pub(super) source: &'s str,
    pub(super) events: &'e [(Event<'e>, Range<usize>)],
    pub(super) pos: usize,
    pub(super) shaped: bool,
    pub(super) divs: Vec<Div>,
    pub(super) spans: Vec<Span>,
    /// Footnote labels as first written, by id.
    pub(super) labels: Vec<String>,
    /// Footnote label (lowercased) to id. Until [`Self::number_notes`],
    /// [`Inline::Note`] holds these ids.
    pub(super) label_ids: HashMap<String, usize>,
    pub(super) definitions: HashMap<usize, Vec<Block>>,
    pub(super) ranges: Option<Vec<Range<usize>>>,
    pub(super) note_ranges: HashMap<usize, Vec<Range<usize>>>,
}

impl<'e> Builder<'_, 'e> {
    fn peek(&self) -> Option<&'e (Event<'e>, Range<usize>)> {
        self.events.get(self.pos)
    }

    /// `range` of the source, or nothing if it isn't on character
    /// boundaries (pulldown-cmark's offsets always are).
    fn text(&self, range: Range<usize>) -> &str {
        self.source.get(range).unwrap_or_default()
    }

    /// Skip past the end of the element whose start was just read.
    fn skip_element(&mut self) {
        let mut depth = 1;
        while let Some((event, _)) = self.peek() {
            self.pos += 1;
            match event {
                Event::Start(_) => depth += 1,
                Event::End(_) => {
                    depth -= 1;
                    if depth == 0 {
                        return;
                    }
                }
                Event::Text(_)
                | Event::Code(_)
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
    }

    /// Read blocks up to the end of the enclosing element (left unread),
    /// in `range` of the source, `depth` block quotes deep.
    pub(super) fn blocks(&mut self, containers: &mut Vec<Container>, range: Range<usize>, depth: usize) -> Vec<Block> {
        let mut items: Vec<(usize, Block)> = Vec::new();
        while let Some((event, r)) = self.peek() {
            let r = r.clone();
            if matches!(event, Event::End(_)) {
                break;
            }
            self.pos += 1;
            let block = match event {
                Event::Start(Tag::Paragraph) => {
                    let mut raw_image_attrs: Option<ImageAttrs> = None;
                    self.shaped = self.source.get(r.start..).and_then(|s| s.strip_prefix("[]{"))
                        .and_then(|s| s.split_once('}'))
                        .and_then(|(attrs, _)| crate::draft::Properties::parse(attrs))
                        .is_some_and(|(para, p)| para && p.on("shape"));
                    let content = self.inlines_with_image_attrs(containers, &mut raw_image_attrs);
                    self.shaped = false;
                    self.pos += 1;
                    if content.is_empty() {
                        continue;
                    }
                    if let [Inline::Image(img)] = content.as_slice() {
                        let figure = build_figure(img.path.clone(), img.alt.clone(), raw_image_attrs.as_ref());
                        Block::Image(figure)
                    } else if content == [Inline::Text("#".into())] {
                        Block::SceneBreak
                    } else {
                        Block::Paragraph(content)
                    }
                }
                Event::Start(Tag::Heading { level, .. }) => {
                    let content = self.inlines(containers);
                    self.pos += 1;
                    let level = heading_level(*level);
                    // `#` alone on a line is a scene break, not an empty
                    // chapter heading.
                    if level == 1 && content.is_empty() && self.text(r.clone()).trim_start().starts_with('#') {
                        Block::SceneBreak
                    } else {
                        // A heading is one line (a setext one may have had more).
                        Block::Heading { level: level.max(2), content: trim(breaks_to_spaces(content)) }
                    }
                }
                Event::Start(Tag::BlockQuote(_)) => {
                    containers.push(Container::Quote);
                    let blocks = self.blocks(containers, r.clone(), depth + 1);
                    containers.pop();
                    self.pos += 1;
                    if blocks.is_empty() {
                        continue;
                    }
                    Block::Quote(blocks)
                }
                Event::Start(Tag::FootnoteDefinition(label)) => {
                    let body = self.ranges.take();
                    self.ranges = body.as_ref().map(|_| Vec::new());
                    containers.push(Container::Note);
                    let blocks = self.blocks(containers, r.clone(), depth);
                    containers.pop();
                    self.pos += 1;
                    let id = self.label_id(label);
                    if let Some(ranges) = self.ranges.take() {
                        self.note_ranges.entry(id).or_insert(ranges);
                    }
                    self.ranges = body;
                    self.definitions.entry(id).or_insert(blocks);
                    continue;
                }
                Event::Rule if self.text(r.clone()).trim() == crate::markdown::VISIBLE_BREAK => Block::VisibleBreak,
                Event::Rule => Block::SceneBreak,
                Event::Start(_) => {
                    self.skip_element();
                    Block::Raw(self.raw_block(r.clone(), containers))
                }
                Event::End(_)
                | Event::Text(_)
                | Event::Code(_)
                | Event::InlineMath(_)
                | Event::DisplayMath(_)
                | Event::Html(_)
                | Event::InlineHtml(_)
                | Event::FootnoteReference(_)
                | Event::SoftBreak
                | Event::HardBreak
                | Event::TaskListMarker(_) => Block::Raw(self.raw_block(r.clone(), containers)),
            };
            if !matches!(block, Block::Quote(_)) && let Some(ranges) = &mut self.ranges {
                ranges.push(r.clone());
            }
            items.push((r.start, block));
        }
        group_divs(self.source, &self.divs, items, range, depth)
    }

    /// Read inlines up to the end of the enclosing element (left unread).
    fn inlines(&mut self, containers: &[Container]) -> Vec<Inline> {
        let mut unused = None;
        self.inlines_with_image_attrs(containers, &mut unused)
    }

    fn inlines_with_image_attrs(
        &mut self,
        containers: &[Container],
        first_image_attrs: &mut Option<ImageAttrs>,
    ) -> Vec<Inline> {
        let mut out = Vec::new();
        let mut skip_until = 0usize;
        while let Some((event, r)) = self.peek() {
            let r = r.clone();
            if matches!(event, Event::End(_)) {
                break;
            }
            self.pos += 1;
            if r.end <= skip_until {
                continue;
            }
            let end = r.end;
            let inline = match event {
                Event::Text(text) => {
                    let s = if r.start < skip_until {
                        let drop = skip_until - r.start;
                        text.get(drop..).unwrap_or_default()
                    } else {
                        text.as_ref()
                    };
                    if s.is_empty() {
                        continue;
                    }
                    Inline::Text(s.to_owned())
                }
                Event::SoftBreak if self.shaped => Inline::LineBreak,
                Event::SoftBreak => Inline::Text(" ".into()),
                Event::HardBreak => Inline::LineBreak,
                Event::FootnoteReference(label) => Inline::Note(self.label_id(label)),
                Event::Start(tag @ (Tag::Emphasis | Tag::Strong)) => {
                    let content = self.inlines(containers);
                    self.pos += 1;
                    if matches!(tag, Tag::Emphasis) { Inline::Emphasis(content) } else { Inline::Strong(content) }
                }
                Event::Start(Tag::Image { dest_url, .. }) => {
                    let alt = self.collect_plain_alt();
                    let img_end = self.peek().map_or(r.end, |(_, end_r)| end_r.end);
                    self.pos += 1;
                    let mut attrs = None;
                    if let Some(after) = self.source.get(img_end..)
                        && let Some((parsed, consumed)) = parse_leading_attrs(after)
                    {
                        attrs = Some(parsed);
                        skip_until = img_end + consumed;
                    }
                    if first_image_attrs.is_none() {
                        *first_image_attrs = attrs.clone();
                    }
                    Inline::Image(build_inline_image(dest_url.to_string(), alt, attrs.as_ref()))
                }
                Event::Start(_) => {
                    self.skip_element();
                    Inline::Raw(self.raw_inline(r, containers))
                }
                Event::End(_)
                | Event::Code(_)
                | Event::InlineMath(_)
                | Event::DisplayMath(_)
                | Event::Html(_)
                | Event::InlineHtml(_)
                | Event::Rule
                | Event::TaskListMarker(_) => Inline::Raw(self.raw_inline(r, containers)),
            };
            if self.shaped && matches!(inline, Inline::LineBreak)
                && let Some((_, next)) = self.peek()
                && let Some(indent) = self.source.get(end..next.start)
                && !indent.is_empty() && indent.chars().all(|c| matches!(c, ' ' | '\t'))
            {
                out.push(inline);
                out.push(Inline::Text(indent.into()));
                continue;
            }
            out.push(inline);
        }
        self.resolve_spans(out, containers)
    }

    fn collect_plain_alt(&mut self) -> String {
        let mut alt = String::new();
        while let Some((event, _)) = self.peek() {
            if matches!(event, Event::End(_)) {
                break;
            }
            self.pos += 1;
            match event {
                Event::Text(t) | Event::Code(t) => alt.push_str(t),
                Event::SoftBreak | Event::HardBreak => alt.push(' '),
                Event::Start(_) | Event::End(_) => {}
                Event::InlineMath(_)
                | Event::DisplayMath(_)
                | Event::Html(_)
                | Event::InlineHtml(_)
                | Event::FootnoteReference(_)
                | Event::Rule
                | Event::TaskListMarker(_) => {}
            }
        }
        alt
    }

    /// Turn span markers into [`Inline::SmallCaps`] (or raw spans), merge
    /// neighbouring text, and keep footnote references with no definition
    /// as raw.
    fn resolve_spans(&self, items: Vec<Inline>, containers: &[Container]) -> Vec<Inline> {
        let mut out: Vec<Inline> = Vec::new();
        let mut opens: Vec<usize> = Vec::new();
        for item in items {
            let Inline::Text(text) = &item else {
                out.push(item);
                continue;
            };
            // With no spans, any control characters are the writer's own.
            if self.spans.is_empty() {
                push_text(&mut out, text);
                continue;
            }
            for piece in pieces(text) {
                match piece {
                    // Text after an opening marker must not merge into the
                    // text before it.
                    Piece::Text(t) if opens.last() == Some(&out.len()) => {
                        if !t.is_empty() {
                            out.push(Inline::Text(t.to_owned()));
                        }
                    }
                    Piece::Text(t) => push_text(&mut out, t),
                    Piece::Open => opens.push(out.len()),
                    Piece::Close(i) => {
                        let Some(span) = self.spans.get(i) else { continue };
                        match opens.pop() {
                            Some(at) if let Some((paragraph, properties)) = self.source
                                .get(span.close.start+2..span.close.end-1).and_then(crate::draft::Properties::parse)
                                && (!paragraph || at == 0 && out.is_empty()) => {
                                let content = out.drain(at..).collect();
                                out.push(Inline::Styled(paragraph, properties, content));
                            }
                            Some(at) if span.smallcaps => {
                                let content = out.drain(at..).collect();
                                out.push(Inline::SmallCaps(content));
                            }
                            Some(at) => {
                                out.truncate(at);
                                out.push(Inline::Raw(self.raw_inline(span.open..span.close.end, containers)));
                            }
                            None => push_text(&mut out, self.text(span.close.clone())),
                        }
                    }
                }
            }
        }
        for at in opens.into_iter().rev() {
            out.insert(at, Inline::Text("[".into()));
        }
        let mut merged: Vec<Inline> = Vec::with_capacity(out.len());
        for inline in out {
            match inline {
                Inline::Text(t) => push_text(&mut merged, &t),
                other @ (Inline::Emphasis(_)
                | Inline::Strong(_)
                | Inline::Styled(..)
                | Inline::SmallCaps(_)
                | Inline::Image(_)
                | Inline::Note(_)
                | Inline::LineBreak
                | Inline::Raw(_)) => merged.push(other),
            }
        }
        merged.into_iter().flat_map(undefined_notes).collect()
    }

    fn label_id(&mut self, label: &str) -> usize {
        let next = self.labels.len();
        let id = *self.label_ids.entry(label.to_lowercase()).or_insert(next);
        if id == next {
            self.labels.push(label.to_owned());
        }
        id
    }

    /// A block's source, from the start of its line when only container
    /// prefixes and spaces come before it (an indented code block keeps
    /// its indent), without the container prefixes on each line.
    fn raw_block(&self, range: Range<usize>, containers: &[Container]) -> String {
        let line_start = self.text(0..range.start).rfind('\n').map_or(0, |i| i + 1);
        let first = self.text(line_start..self.source.len()).split('\n').next().unwrap_or_default();
        let content = line_start + (first.len() - strip_prefixes(first, containers).len());
        let start = if content <= range.start && self.text(content..range.start).trim().is_empty() {
            content
        } else {
            range.start
        };
        let mut lines: Vec<&str> = self.text(start..range.end).lines().collect();
        for line in lines.iter_mut().skip(1) {
            *line = strip_prefixes(line, containers);
        }
        while lines.last().is_some_and(|l| l.trim().is_empty()) {
            lines.pop();
        }
        lines.join("\n")
    }

    /// An inline's source, without the container prefixes of the lines it
    /// continues on.
    fn raw_inline(&self, range: Range<usize>, containers: &[Container]) -> String {
        let text = self.text(range);
        if !text.contains('\n') {
            return text.to_owned();
        }
        let mut lines = text.split('\n');
        let mut out = lines.next().unwrap_or_default().to_owned();
        for line in lines {
            out.push('\n');
            out.push_str(strip_prefixes(line, containers));
        }
        out
    }

    /// Number the footnotes in order of first reference (main text first,
    /// then references inside notes), drop the unreferenced ones, and
    /// leave references with no definition as raw.
    pub(super) fn number_notes(mut self, mut blocks: Vec<Block>, cut: Option<&mut crate::manuscript::sample::Cut>) -> SceneContent {
        let mut order: Vec<usize> = Vec::new();
        let mut number: HashMap<usize, usize> = HashMap::new();
        let mut visit = |id: usize, order: &mut Vec<usize>| {
            if self.definitions.contains_key(&id) && !number.contains_key(&id) {
                number.insert(id, order.len());
                order.push(id);
            }
        };
        for_each_note(&blocks, &mut |id| visit(id, &mut order));
        let mut next = 0;
        while let Some(id) = order.get(next) {
            let mut found = Vec::new();
            if let Some(note) = self.definitions.get(id) {
                for_each_note(note, &mut |id| found.push(id));
            }
            for id in found {
                visit(id, &mut order);
            }
            next += 1;
        }
        let labels = std::mem::take(&mut self.labels);
        let renumber = |blocks: &mut Vec<Block>| {
            map_notes(blocks, &|id| match number.get(&id) {
                Some(&n) => Inline::Note(n),
                None => Inline::Raw(format!("[^{}]", labels.get(id).map_or("", String::as_str))),
            })
        };
        renumber(&mut blocks);
        if let Some(cut) = cut {
            cut.notes = order.iter().map(|id| self.note_ranges.remove(id).unwrap_or_default()).collect();
        }
        let notes = order
            .iter()
            .map(|id| {
                let mut note = self.definitions.remove(id).expect("numbered notes are defined");
                renumber(&mut note);
                note
            })
            .collect();
        SceneContent { blocks, notes }
    }
}
