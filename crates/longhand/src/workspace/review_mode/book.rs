//! Flatten a compiled book into Review mode order. Keeps visible,
//! non-selectable scene delimiters, Jump to targets for divisions, chapters
//! and scenes, single-scene selection clamping, and editorial mark spans.

use std::collections::BTreeMap;
use std::ops::Range;
use std::sync::Arc;

use gpui_kit::*;
use longhand_core::annotation::{HighlightColor, Kind};
use longhand_core::manuscript::{
    Block, Figure, Inline,
    sample::Sample,
    visible::{self, VisibleParagraph},
};
use longhand_core::{Project, Slug};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Point {
    pub row: usize,
    pub byte: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum JumpKind {
    Division,
    Chapter,
    Scene,
}

#[derive(Clone, Debug)]
pub(super) struct JumpTarget {
    pub label: String,
    pub detail: String,
    pub row: usize,
    pub kind: JumpKind,
    pub id: Option<Slug>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum MarkKind {
    Comment,
    Suggestion,
    Finding,
    Todo,
    Provisional,
    Revision,
}

#[derive(Clone, Debug)]
pub(super) struct MarkSpan {
    pub range: Range<usize>,
    pub kind: MarkKind,
}

#[derive(Default)]
pub(super) struct Content {
    pub rows: Vec<Row>,
    pub chapters: Vec<(String, usize)>,
    pub jump_targets: Vec<JumpTarget>,
    pub notes: BTreeMap<usize, usize>,
    pub sources: BTreeMap<Slug, String>,
    /// Shared highlights (always drawn).
    pub highlights: BTreeMap<Slug, Vec<(Range<usize>, HighlightColor)>>,
    /// Open editorial marks (drawn when `show_marks` is on).
    pub marks: BTreeMap<Slug, Vec<MarkSpan>>,
    /// Decoded manuscript images for Review mode rendering.
    pub assets: BTreeMap<String, Arc<Image>>,
}

#[derive(Default)]
pub(super) struct Row {
    pub text: String,
    pub styles: Vec<(Range<usize>, HighlightStyle)>,
    pub center: bool,
    pub section: Option<Slug>,
    /// Visible, non-selectable delimiter emitted at the start of every scene.
    pub delimiter: Option<(Slug, String)>,
    /// Block figure, plate, or spread rendered inline in Review mode.
    pub figure: Option<Figure>,
    pub passage: Option<(Slug, VisibleParagraph)>,
    pub references: Vec<(Range<usize>, usize)>,
    pub is_note: bool,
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

    fn delimiter(scene: Slug, title: String) -> Self {
        Self {
            delimiter: Some((scene, title)),
            ..Self::default()
        }
    }

    pub fn scene(&self) -> Option<&Slug> {
        self.passage
            .as_ref()
            .map(|(id, _)| id)
            .or_else(|| self.delimiter.as_ref().map(|(id, _)| id))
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
                Inline::Image(img) => self.push(&format!("[{}]", img.alt), style),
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
    pub fn refresh_marks(&mut self, project: &Project, scene: &Slug) {
        let mut highlights = Vec::new();
        let mut marks = Vec::new();
        for (a, r) in project.annotations(scene).iter() {
            let Some(range) = r.cloned().filter(|r| !r.is_empty()) else { continue };
            match a.kind {
                Kind::ReaderHighlight => highlights.push((range, a.highlight_color())),
                Kind::Comment if a.status.is_open() && !a.is_reply() => {
                    marks.push(MarkSpan { range, kind: MarkKind::Comment });
                }
                Kind::Suggestion if a.status.is_open() => {
                    marks.push(MarkSpan { range, kind: MarkKind::Suggestion });
                }
                Kind::Todo if a.status.is_open() => {
                    marks.push(MarkSpan { range, kind: MarkKind::Todo });
                }
                Kind::Provisional if a.status.is_open() => {
                    marks.push(MarkSpan { range, kind: MarkKind::Provisional });
                }
                Kind::Revision if a.status.is_open() => {
                    marks.push(MarkSpan { range, kind: MarkKind::Revision });
                }
                Kind::Comment
                | Kind::Suggestion
                | Kind::Todo
                | Kind::Provisional
                | Kind::Revision
                | Kind::Link
                | Kind::NoLink
                | Kind::NextTime
                | Kind::Cut
                | Kind::SceneVersion
                | Kind::Other(_) => {}
            }
        }
        for passage in project.scene_passages(scene) {
            if let Some(range) = passage.range.filter(|r| !r.is_empty()) {
                marks.push(MarkSpan { range, kind: MarkKind::Finding });
            }
        }
        if highlights.is_empty() {
            self.highlights.remove(scene);
        } else {
            self.highlights.insert(scene.clone(), highlights);
        }
        if marks.is_empty() {
            self.marks.remove(scene);
        } else {
            self.marks.insert(scene.clone(), marks);
        }
    }

    pub fn compile(project: &Project, sample: &Sample) -> Self {
        let mut content = Self {
            assets: super::images::decode_assets(&sample.book.assets),
            ..Self::default()
        };
        let mut notes = BTreeMap::new();
        let book = &sample.book;
        for (index, (ch, chapter)) in book.chapters.iter().zip(&sample.chapters).enumerate() {
            for division in book.divisions.iter().filter(|d| d.chapters.start == index) {
                let row = content.rows.len();
                content.jump_targets.push(JumpTarget {
                    label: division.title.clone(),
                    detail: "Division".to_owned(),
                    row,
                    kind: JumpKind::Division,
                    id: Some(division.id.clone()),
                });
                content.rows.push(Row::title(&division.title, Some(division.id.clone())));
            }
            let ch_row = content.rows.len();
            let ch_label = ch.navigation().to_owned();
            content.chapters.push((ch_label.clone(), ch_row));
            content.jump_targets.push(JumpTarget {
                label: ch_label.clone(),
                detail: "Chapter".to_owned(),
                row: ch_row,
                kind: JumpKind::Chapter,
                id: Some(ch.id.clone()),
            });
            if !ch.heading().is_empty() {
                content.rows.push(Row::title(ch.heading(), Some(ch.id.clone())));
            }
            for (scene, included) in ch.scenes.iter().zip(&chapter.scenes) {
                let Some(file) = project.scene(&scene.id) else { continue };
                let map = visible::scene(file.prose());
                content.sources.insert(scene.id.clone(), file.prose().to_owned());
                content.refresh_marks(project, &scene.id);
                let title = file.meta().title.clone();
                let scene_row = content.rows.len();
                content.jump_targets.push(JumpTarget {
                    label: if title.is_empty() { "Untitled scene".to_owned() } else { title.clone() },
                    detail: ch_label.clone(),
                    row: scene_row,
                    kind: JumpKind::Scene,
                    id: Some(scene.id.clone()),
                });
                content.rows.push(Row::delimiter(scene.id.clone(), title));
                content.append(&scene.blocks, &scene.id, &mut map.body.into_iter(), false, false);
                for (note, maps) in included.notes.iter().zip(map.notes) {
                    notes.insert(note.number, (scene.id.clone(), maps));
                }
            }
        }
        for (index, note) in book.notes.iter().enumerate() {
            let n = index + 1;
            let Some((id, maps)) = notes.remove(&n) else { continue };
            content.notes.insert(n, content.rows.len());
            let mut header = Row::title(&format!("Note {n}"), None);
            header.is_note = true;
            content.rows.push(header);
            content.append(&note.blocks, &id, &mut maps.into_iter(), false, true);
        }
        content
    }

    fn append(
        &mut self,
        blocks: &[Block],
        id: &Slug,
        maps: &mut impl Iterator<Item = VisibleParagraph>,
        center: bool,
        is_note: bool,
    ) {
        for block in blocks {
            let mut row = Row {
                center,
                is_note,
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
                Block::Image(fig) => {
                    self.rows.push(Row {
                        figure: Some(fig.clone()),
                        ..Default::default()
                    });
                    continue;
                }
                Block::SceneBreak => row = Row::title("⁂", None),
                Block::Centered(children) | Block::Quote(children) => {
                    self.append(children, id, maps, center || matches!(block, Block::Centered(_)), is_note);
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

    pub fn scene_start_row(&self, scene: &Slug) -> Option<usize> {
        self.rows
            .iter()
            .position(|r| r.delimiter.as_ref().is_some_and(|(id, _)| id == scene))
            .or_else(|| self.rows.iter().position(|r| r.passage.as_ref().is_some_and(|(id, _)| id == scene)))
    }

    pub fn scene_at_row(&self, row: usize) -> Option<&Slug> {
        if let Some(id) = self.rows.get(row).and_then(Row::scene) {
            return Some(id);
        }
        self.rows
            .iter()
            .skip(row)
            .find_map(Row::scene)
            .or_else(|| self.rows.iter().take(row).rev().find_map(Row::scene))
    }

    /// The chapter/scene context label at `row` for progress tooltips.
    pub fn context_at_row(&self, row: usize) -> Option<String> {
        let target = self
            .jump_targets
            .iter()
            .rev()
            .find(|t| t.row <= row)?;
        if target.kind == JumpKind::Scene && !target.detail.is_empty() {
            Some(format!("{} · {}", target.detail, target.label))
        } else {
            Some(target.label.clone())
        }
    }

    /// Clamp `target` so a selection starting at `anchor` cannot cross a scene
    /// delimiter or between prose and footnotes.
    pub fn clamp_to_scene(&self, anchor: Point, target: Point) -> Point {
        let Some(anchor_row) = self.rows.get(anchor.row) else { return anchor };
        let Some((scene, _)) = &anchor_row.passage else { return anchor };
        let is_note = anchor_row.is_note;
        let mut first = anchor.row;
        while first > 0 {
            let prev = first - 1;
            let same = self.rows.get(prev).is_some_and(|r| {
                r.is_note == is_note && r.passage.as_ref().is_some_and(|(id, _)| id == scene)
            });
            if same {
                first = prev;
            } else {
                break;
            }
        }
        let mut last = anchor.row;
        while last + 1 < self.rows.len() {
            let next = last + 1;
            let same = self.rows.get(next).is_some_and(|r| {
                r.is_note == is_note && r.passage.as_ref().is_some_and(|(id, _)| id == scene)
            });
            if same {
                last = next;
            } else {
                break;
            }
        }
        if target.row < first {
            Point { row: first, byte: 0 }
        } else if target.row > last {
            let len = self.rows.get(last).map_or(0, |r| r.text.len());
            Point { row: last, byte: len }
        } else {
            let len = self.rows.get(target.row).map_or(0, |r| r.text.len());
            Point { row: target.row, byte: target.byte.min(len) }
        }
    }

    pub fn locate(&self, scene: &Slug, source: usize) -> Option<Point> {
        let mut last = None;
        for (row, p) in self.rows.iter().enumerate() {
            if !p.is_note && p.passage.as_ref().is_some_and(|(id, _)| id == scene) {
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

    /// Resolve a clamped single-scene selection into `(scene, source_range)`.
    pub fn anchor(&self, range: Range<Point>) -> Result<(Slug, Range<usize>), String> {
        let mut result: Option<(Slug, Range<usize>)> = None;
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
            match &mut result {
                None => result = Some((scene.clone(), source)),
                Some((id, existing)) if id == scene && source.start >= existing.end => {
                    existing.end = source.end;
                }
                Some(_) => {
                    return Err("Selections cannot cross scene boundaries.".into());
                }
            }
        }
        result.ok_or_else(|| "Select some of the book’s words first.".into())
    }
}
