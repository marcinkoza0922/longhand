//! Flatten a compiled book into reading order. Keep generated headings
//! separate from source paragraphs. Numbers inserted by the exporter have
//! a navigation target but no independent text in the manuscript.

use std::collections::BTreeMap;
use std::ops::Range;

use gpui_kit::*;
use longhand_core::manuscript::{
    Block, Inline,
    sample::Sample,
    visible::{self, VisibleParagraph},
};
use longhand_core::{Project, Slug};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Point {
    pub row: usize,
    pub byte: usize,
}

#[derive(Default)]
pub(super) struct Content {
    pub rows: Vec<Row>,
    pub chapters: Vec<(String, usize)>,
    pub notes: BTreeMap<usize, usize>,
    pub sources: BTreeMap<Slug, String>,
    pub highlights: BTreeMap<Slug, Vec<Range<usize>>>,
}

#[derive(Default)]
pub(super) struct Row {
    pub text: String,
    pub styles: Vec<(Range<usize>, HighlightStyle)>,
    pub center: bool,
    pub section: Option<Slug>,
    pub passage: Option<(Slug, VisibleParagraph)>,
    pub references: Vec<(Range<usize>, usize)>,
}

impl Row {
    fn title(text: &str, section: Option<Slug>) -> Self {
        let mut row = Self {
            section,
            center: true,
            ..Self::default()
        };
        row.push(
            text,
            HighlightStyle {
                font_weight: Some(FontWeight::BOLD),
                ..Default::default()
            },
        );
        row
    }

    fn push(&mut self, s: &str, style: HighlightStyle) {
        if !s.is_empty() {
            let start = self.text.len();
            self.text.push_str(s);
            self.styles.push((start..self.text.len(), style));
        }
    }

    fn inlines(&mut self, items: &[Inline], style: HighlightStyle) {
        for item in items {
            let mut nested = style;
            match item {
                Inline::Text(t) | Inline::Raw(t) => self.push(t, style),
                Inline::LineBreak => self.push("\n", style),
                Inline::Note(number) => {
                    let start = self.text.len();
                    nested.font_weight = Some(FontWeight::BOLD);
                    self.push(&format!("[{number}]"), nested);
                    self.references.push((start..self.text.len(), *number));
                }
                Inline::Emphasis(items) => {
                    nested.font_style = Some(FontStyle::Italic);
                    self.inlines(items, nested);
                }
                Inline::Strong(items) | Inline::SmallCaps(items) => {
                    nested.font_weight = Some(FontWeight::BOLD);
                    self.inlines(items, nested);
                }
                Inline::Styled(_, p, items) => {
                    if p.on("italic") {
                        nested.font_style = Some(FontStyle::Italic);
                    }
                    if p.on("bold") {
                        nested.font_weight = Some(FontWeight::BOLD);
                    }
                    self.inlines(items, nested);
                }
            }
        }
    }

    fn without_numbers(&self, at: usize) -> usize {
        at.saturating_sub(
            self.references
                .iter()
                .map(|(r, _)| at.min(r.end).saturating_sub(r.start))
                .sum(),
        )
    }

    pub fn shown(&self, source: usize) -> Option<usize> {
        let (_, map) = self.passage.as_ref()?;
        let mut byte = map.visible(source);
        for (range, _) in &self.references {
            if range.start <= byte {
                byte += range.len();
            }
        }
        Some(byte)
    }

    pub fn source(&self, displayed: Range<usize>) -> Option<Range<usize>> {
        let (_, map) = self.passage.as_ref()?;
        map.source(self.without_numbers(displayed.start)..self.without_numbers(displayed.end))
    }
}

impl Content {
    pub fn refresh_highlights(&mut self, project: &Project, scene: &Slug) {
        let ranges = project
            .annotations(scene)
            .iter()
            .filter(|(a, _)| a.kind == longhand_core::annotation::Kind::ReaderHighlight)
            .filter_map(|(_, r)| r.cloned())
            .collect::<Vec<_>>();
        if ranges.is_empty() {
            self.highlights.remove(scene);
        } else {
            self.highlights.insert(scene.clone(), ranges);
        }
    }

    pub fn compile(project: &Project, sample: &Sample) -> Self {
        let mut content = Self::default();
        let mut notes = BTreeMap::new();
        let book = &sample.book;
        for (index, (ch, chapter)) in book.chapters.iter().zip(&sample.chapters).enumerate() {
            for division in book.divisions.iter().filter(|d| d.chapters.start == index) {
                content
                    .rows
                    .push(Row::title(&division.title, Some(division.id.clone())));
            }
            content.chapters.push((ch.navigation().to_owned(), content.rows.len()));
            if !ch.heading().is_empty() {
                content.rows.push(Row::title(ch.heading(), Some(ch.id.clone())));
            }
            for (scene, included) in ch.scenes.iter().zip(&chapter.scenes) {
                let Some(file) = project.scene(&scene.id) else { continue };
                let map = visible::scene(file.prose());
                content.sources.insert(scene.id.clone(), file.prose().to_owned());
                content.refresh_highlights(project, &scene.id);
                if let Some(marker) = &included.marker {
                    content.rows.push(Row::title(marker, None));
                }
                content.append(&scene.blocks, &scene.id, &mut map.body.into_iter(), false);
                for (note, maps) in included.notes.iter().zip(map.notes) {
                    notes.insert(note.number, (scene.id.clone(), maps));
                }
            }
        }
        for (index, note) in book.notes.iter().enumerate() {
            let n = index + 1;
            let Some((id, maps)) = notes.remove(&n) else { continue };
            content.notes.insert(n, content.rows.len());
            content.rows.push(Row::title(&format!("Note {n}"), None));
            content.append(&note.blocks, &id, &mut maps.into_iter(), false);
        }
        content
    }

    fn append(&mut self, blocks: &[Block], id: &Slug, maps: &mut impl Iterator<Item = VisibleParagraph>, center: bool) {
        for block in blocks {
            let mut row = Row {
                center,
                ..Default::default()
            };
            match block {
                Block::Paragraph(items) => row.inlines(items, HighlightStyle::default()),
                Block::Heading { content, .. } => {
                    row.inlines(
                        content,
                        HighlightStyle {
                            font_weight: Some(FontWeight::BOLD),
                            ..Default::default()
                        },
                    );
                }
                Block::Raw(t) => row.push(t, HighlightStyle::default()),
                Block::SceneBreak => row = Row::title("⁂", None),
                Block::Centered(children) | Block::Quote(children) => {
                    self.append(children, id, maps, center || matches!(block, Block::Centered(_)));
                    continue;
                }
            }
            if let Some(map) = maps.next()
                && !map.text.is_empty()
            {
                row.passage = Some((id.clone(), map));
            }
            self.rows.push(row);
        }
    }

    pub fn locate(&self, scene: &Slug, source: usize) -> Option<Point> {
        let mut last = None;
        for (row, p) in self.rows.iter().enumerate() {
            if p.passage.as_ref().is_some_and(|(id, _)| id == scene) {
                let byte = p.shown(source)?;
                let point = Point { row, byte };
                if p.source(0..p.text.len()).is_some_and(|range| range.contains(&source)) {
                    return Some(point);
                }
                if last.is_none() || byte > 0 {
                    last = Some(point);
                }
            }
        }
        last
    }

    pub fn displayed(&self, range: &Range<Point>, row: usize) -> Range<usize> {
        if row < range.start.row || row > range.end.row {
            return 0..0;
        }
        let start = if row == range.start.row { range.start.byte } else { 0 };
        let end = if row == range.end.row {
            range.end.byte
        } else {
            self.rows.get(row).map_or(0, |r| r.text.len())
        };
        start..end
    }

    pub fn anchors(&self, range: Range<Point>) -> Result<Vec<(Slug, Range<usize>)>, String> {
        let mut anchors: Vec<(Slug, Range<usize>)> = Vec::new();
        let first_note = self.notes.values().next().copied().unwrap_or(self.rows.len());
        if range.start.row < first_note && range.end.row >= first_note {
            return Err("Select the text and its footnote separately.".into());
        }
        for i in range.start.row..=range.end.row {
            let Some(row) = self.rows.get(i) else { break };
            let Some((scene, _)) = &row.passage else { continue };
            let part = self.displayed(&range, i);
            if row.without_numbers(part.start) == row.without_numbers(part.end) {
                continue;
            }
            let source = row
                .source(part)
                .ok_or("Select this passage directly in the editor to place a mark.")?;
            if let Some((id, previous)) = anchors.last_mut()
                && id == scene
                && source.start >= previous.end
            {
                previous.end = source.end;
            } else {
                anchors.push((scene.clone(), source));
            }
        }
        if anchors.is_empty() {
            return Err("Select some of the book’s words first.".into());
        }
        Ok(anchors)
    }
}
