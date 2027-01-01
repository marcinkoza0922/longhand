//! Remove private highlights and resolve project styles on the export copy.
//! No writer needs a project or access to the writer's fonts.

use std::borrow::Cow;
use std::ops::Range;

use super::{Properties, Styles, resolve};
use crate::manuscript::{Block, Inline};

/// Each edit's end in the reader's copy and the cumulative bytes removed.
/// Adjacent highlights can put several edits at the same position.
#[derive(Default)]
pub(crate) struct RemovedBytes(Vec<(usize, usize)>);

impl RemovedBytes {
    /// Keep ranges in the parser's coordinates.
    pub(crate) const EMPTY: Self = Self(Vec::new());

    fn record(&mut self, edits: &[(Range<usize>, String)]) {
        let mut removed = 0;
        for (range, replacement) in edits {
            removed += range.len().saturating_sub(replacement.len());
            self.0.push((range.end - removed, removed));
        }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// A sampled paragraph covers its original markup, including delimiters
    /// removed at either edge (docs/spec/interchange.md#io-017).
    pub(crate) fn paragraph_range(&self, range: &Range<usize>) -> Range<usize> {
        if self.is_empty() {
            return range.clone();
        }
        self.before(range.start)..self.after(range.end)
    }

    /// A visible selection excludes delimiters removed at either edge.
    pub(crate) fn visible_range(&self, range: Range<usize>) -> Range<usize> {
        self.after(range.start)..self.before(range.end)
    }

    /// Positions strictly inside one run in the reader's copy.
    pub(crate) fn boundaries(&self, range: &Range<usize>) -> impl Iterator<Item = usize> {
        self.0.iter()
            .skip(self.count_through(range.start))
            .map(|&(at, _)| at)
            .take_while(move |&at| at < range.end)
    }

    fn before(&self, at: usize) -> usize {
        at + self.removed(self.0.partition_point(|&(pos, _)| pos < at))
    }

    fn after(&self, at: usize) -> usize {
        at + self.removed(self.count_through(at))
    }

    fn count_through(&self, at: usize) -> usize {
        self.0.partition_point(|&(pos, _)| pos <= at)
    }

    fn removed(&self, count: usize) -> usize {
        count.checked_sub(1).and_then(|i| self.0.get(i)).map_or(0, |&(_, n)| n)
    }
}

pub(crate) fn reader_text(prose: &str, highlights: bool) -> Cow<'_, str> {
    redact(prose, highlights, None)
}

/// Keep the correspondence to the writer's original prose for selections.
pub(crate) fn mapped_text(prose: &str, highlights: bool) -> (Cow<'_, str>, RemovedBytes) {
    let mut offsets = RemovedBytes::default();
    let text = redact(prose, highlights, Some(&mut offsets));
    (text, offsets)
}

/// Remove private attributes before parsing. This also covers Markdown
/// the manuscript reader preserves verbatim, e.g. a list or code block.
fn redact<'a>(prose: &'a str, highlights: bool, offsets: Option<&mut RemovedBytes>) -> Cow<'a, str> {
    if highlights || !prose.contains("highlight=") {
        return prose.into();
    }
    let mut edits = Vec::new();
    for span in super::spans(prose) {
        if span.props.get("highlight").is_none() {
            continue;
        }
        let [open, close] = span.markers();
        let mut props = span.props;
        props.remove("highlight");
        if span.paragraph {
            edits.push((span.outer, props.prefix()));
        } else if props.is_empty() {
            edits.push((open, String::new()));
            edits.push((close, String::new()));
        } else {
            edits.push((close, format!("]{{{}}}", props.attrs(false))));
        }
    }
    edits.sort_by_key(|(range, _)| range.start);
    if let Some(offsets) = offsets {
        offsets.record(&edits);
    }
    let mut copy = Cow::Borrowed(prose);
    for (range, replacement) in edits.into_iter().rev() {
        copy.to_mut().replace_range(range, &replacement);
    }
    copy
}

pub fn prepare(blocks: &mut [Block], styles: &Styles, highlights: bool) {
    for block in blocks {
        match block {
            Block::Paragraph(content) | Block::Heading { content, .. } => {
                let mut base = Properties::default();
                if let Some(Inline::Styled(true, p, _)) = content.first() {
                    base = p.clone();
                }
                let mut para = resolve(styles, &base, &Properties::default());
                if !highlights {
                    para.remove("highlight");
                }
                let mut out = Vec::new();
                if !para.is_empty() {
                    out.push(Inline::Styled(true, para.clone(), Vec::new()));
                }
                flatten(std::mem::take(content), &mut out, &para.character(), styles, highlights);
                *content = out;
            }
            Block::Quote(children) | Block::Centered(children) => prepare(children, styles, highlights),
            Block::Image(crate::manuscript::Figure::PairedSpread { verso, recto, .. }) => {
                for side in [verso, recto] {
                    match side {
                        crate::manuscript::SpreadSide::Text(children) => prepare(children, styles, highlights),
                        crate::manuscript::SpreadSide::Image(_) => {}
                    }
                }
            }
            Block::Image(
                crate::manuscript::Figure::Block { .. }
                | crate::manuscript::Figure::Plate { .. }
                | crate::manuscript::Figure::PanoramicSpread { .. },
            )
            | Block::VisibleBreak | Block::SceneBreak
            | Block::Raw(_) => {}
        }
    }
}

fn flatten(items: Vec<Inline>, out: &mut Vec<Inline>, base: &Properties, styles: &Styles, highlights: bool) {
    for mut item in items {
        match &mut item {
            Inline::Styled(true, _, children) => flatten(std::mem::take(children), out, base, styles, highlights),
            Inline::Styled(false, p, children) => {
                let mut nested = base.clone();
                if let Some(style) = p.get("style").and_then(|id| styles.get(id)).filter(|s| !s.paragraph) {
                    nested.overlay(&style.properties);
                }
                nested.overlay(p);
                nested.remove("style");
                if !highlights {
                    nested.remove("highlight");
                }
                flatten(std::mem::take(children), out, &nested, styles, highlights);
            }
            Inline::Emphasis(children) | Inline::Strong(children) | Inline::SmallCaps(children) => {
                flatten(std::mem::take(children), children, base, styles, highlights);
                out.push(item);
            }
            Inline::Text(_) | Inline::Raw(_) if !base.is_empty() => {
                out.push(Inline::Styled(false, base.clone(), vec![item]))
            }
            Inline::Text(_) | Inline::Image(_) | Inline::Raw(_) | Inline::Note(_) | Inline::LineBreak => out.push(item),
        }
    }
}

pub fn paragraph(items: &[Inline]) -> Option<&Properties> {
    if let Some(Inline::Styled(true, props, _)) = items.first() { Some(props) } else { None }
}

impl Properties {
    pub fn ink(&self, key: &str) -> Option<&str> {
        let value = self.get(key)?;
        if let Some(slot) = crate::color_palette::Slot::parse(value) {
            return Some(slot.print(key == "highlight"));
        }
        value.starts_with('#').then_some(value)
    }

    pub(crate) fn for_print(&self) -> Self {
        let mut p = self.clone();
        for key in ["color", "highlight"] {
            if let Some(value) = self.ink(key) {
                p.set(key, value);
            }
        }
        p
    }

    pub fn css(&self) -> String {
        let mut css = String::new();
        for (key, property) in [
            ("size", "font-size"),
            ("left", "margin-left"),
            ("right", "margin-right"),
            ("above", "margin-top"),
            ("below", "margin-bottom"),
            ("first", "text-indent"),
        ] {
            if let Some(n) = self.number(key) {
                css.push_str(&format!("{property}:{n}pt;"));
            }
        }
        for (key, property) in
            [("color", "color"), ("highlight", "background-color"), ("align", "text-align"), ("line", "line-height")]
        {
            if let Some(v) = self.ink(key).or_else(|| self.get(key)).filter(|v| *v != "auto") {
                css.push_str(&format!("{property}:{v};"));
            }
        }
        if let Some(name) = self.get("font") {
            css.push_str(&format!("font-family:'{name}';"));
        }
        for (key, property) in
            [("bold", "font-weight:bold;"), ("italic", "font-style:italic;"), ("caps", "font-variant:small-caps;")]
        {
            if self.on(key) {
                css.push_str(property);
            }
        }
        if self.on("underline") || self.on("strike") {
            css.push_str("text-decoration:");
            if self.on("underline") {
                css.push_str(" underline");
            }
            if self.on("strike") {
                css.push_str(" line-through");
            }
            css.push(';');
        }
        css
    }
}
