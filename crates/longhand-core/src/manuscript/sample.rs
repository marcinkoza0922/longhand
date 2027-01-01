//! One reader copy, its word budget and the correspondence between its
//! rendered paragraphs and the source revision. Offsets are UTF-8 bytes
//! in SceneFile::prose(), including any original formatting.

use std::collections::BTreeSet;
use std::ops::Range;

use serde::{Deserialize, Serialize};

use super::{Block, Book, BookOptions, Inline, SceneContent, parse};
use crate::collation::{DraftMarkCounts, scene_draft_marks_in};
use crate::scene::SceneStatus;
use crate::{Error, Project, Result, Slug};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Selection {
    /// One-based chapter numbers and ranges, e.g. "1-3, 5". Blank means all.
    pub chapters: String,
    pub limit: Option<usize>,
    pub min_status: Option<SceneStatus>,
    pub highlights: bool,
    pub standard: bool,
}

#[derive(Debug, PartialEq)]
pub struct Sample {
    pub book: Book,
    pub draft_marks: DraftMarkCounts,
    pub unselected: usize,
    pub chapters: Vec<IncludedChapter>,
    pub filtered: usize,
    pub empty: usize,
    pub stopped: bool,
    /// Include even the part beyond the cap in the stale-preview check.
    source: blake3::Hash,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct IncludedChapter {
    pub id: Slug,
    pub number: usize,
    pub title: String,
    /// Part titles printed immediately before this chapter, outermost first.
    pub divisions: Vec<String>,
    pub heading: String,
    pub partial: bool,
    pub scenes: Vec<IncludedScene>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct IncludedScene {
    pub id: Slug,
    pub title: String,
    pub words: usize,
    pub marker: Option<String>,
    pub paragraphs: Vec<Paragraph>,
    pub notes: Vec<Footnote>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Footnote {
    pub number: usize,
    pub paragraphs: Vec<Paragraph>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Paragraph {
    pub source: Range<usize>,
    pub text: String,
    /// (byte position in text, book-wide footnote number).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub references: Vec<(usize, usize)>,
}

impl Paragraph {
    pub fn with_marks(&self) -> String {
        let mut line = self.text.clone();
        for &(pos, n) in self.references.iter().rev() {
            if line.is_char_boundary(pos) {
                line.insert_str(pos, &format!("[{n}]"));
            }
        }
        line
    }
}

impl Sample {
    pub fn new(project: &Project, manuscript: Option<&Slug>, selection: &Selection) -> Result<Self> {
        let styles = crate::draft::effective_styles(&project.manifest.styles);
        Self::with_styles(project, manuscript, selection, &styles)
    }

    /// Resolve named styles on the reader copy, including headings and notes.
    pub fn with_styles(
        project: &Project, manuscript: Option<&Slug>, selection: &Selection, styles: &crate::draft::Styles,
    ) -> Result<Self> {
        let plan = crate::collation::CollationPlan::default_for(project, manuscript);
        Self::from_collation_with_styles(project, &plan, selection, styles)
    }

    /// Reading mode needs one block list per source for selection and footnotes.
    pub fn for_reading(project: &Project, manuscript: Option<&Slug>) -> Result<Self> {
        let mut plan = crate::collation::CollationPlan::default_for(project, manuscript);
        for scene in plan.chapters.iter_mut().flat_map(|chapter| &mut chapter.scenes) {
            scene.continue_prev = false;
        }
        let styles = crate::draft::effective_styles(&project.manifest.styles);
        Self::from_collation_with_styles(project, &plan, &Selection::default(), &styles)
    }

    /// Build a reader sample from an explicit [`crate::collation::CollationPlan`].
    pub fn from_collation_with_styles(
        project: &Project,
        plan: &crate::collation::CollationPlan,
        selection: &Selection,
        styles: &crate::draft::Styles,
    ) -> Result<Self> {
        project.check_book_boundaries()?;
        let available: Vec<&Slug> = plan.chapters.iter().map(|c| &c.id).collect();
        let chosen = choose(&selection.chapters, available.len())?;
        let mut builder = Builder {
            selected: available
                .iter()
                .enumerate()
                .filter(|(i, _)| chosen.contains(&(i + 1)))
                .map(|(_, id)| (*id).clone())
                .collect(),
            remaining: selection.limit.unwrap_or(usize::MAX),
            ..Builder::default()
        };
        let options = BookOptions { min_status: selection.min_status };
        let mut book = Book::build(project, plan, &options, selection.highlights, styles, Some(&mut builder))?;
        // Document properties should only name the writer by the public byline.
        book.author.clone_from(&book.byline);
        if builder.stopped.is_some() && book.word_count() == 0 {
            return Err(Error::Invalid(
                "The first paragraph exceeds the word limit. Increase or clear the limit.".into(),
            ));
        }
        let mut draft_marks = DraftMarkCounts::default();
        let mut chapters = Vec::new();
        for (index, (chapter, mut scenes)) in book.chapters.iter().zip(builder.sources).enumerate() {
            let number =
                available.iter().position(|id| *id == &chapter.id).expect("only selected chapters are built") + 1;
            for scene in &mut scenes {
                if selection.standard && scene.marker.is_some() {
                    scene.marker = Some("#".into());
                }
                // Count a mark once even when it crosses a paragraph or the
                // word limit (docs/spec/interchange.md#io-017).
                draft_marks.add(scene_draft_marks_in(project, &scene.id, |range| {
                    scene.paragraphs.iter().chain(scene.notes.iter().flat_map(|n| &n.paragraphs))
                        .any(|p| !p.text.is_empty() && p.source.start < range.end && range.start < p.source.end)
                }));
            }
            chapters.push(IncludedChapter {
                id: chapter.id.clone(),
                number,
                title: chapter.title.clone(),
                divisions: book.divisions.iter().filter(|d| d.chapters.start == index)
                    .map(|d| d.title.clone()).collect(),
                heading: if selection.standard { chapter.title.trim() } else { chapter.heading() }.into(),
                partial: builder.stopped.as_ref() == Some(&chapter.id),
                scenes,
            });
        }
        Ok(Self {
            book,
            draft_marks,
            chapters,
            unselected: available.len() - chosen.len(),
            filtered: builder.filtered,
            empty: builder.empty,
            stopped: builder.stopped.is_some(),
            source: builder.hash.finalize(),
        })
    }

    pub fn scenes(&self) -> impl DoubleEndedIterator<Item = &IncludedScene> {
        self.chapters.iter().flat_map(|c| &c.scenes)
    }

    pub fn prose(&self) -> impl DoubleEndedIterator<Item = &Paragraph> {
        self.scenes().flat_map(|s| &s.paragraphs).filter(|p| !p.text.is_empty() || !p.references.is_empty())
    }
}

fn choose(input: &str, count: usize) -> Result<BTreeSet<usize>> {
    let invalid =
        || Error::Invalid(format!("Choose chapters from 1 to {count}, for example 1-3, 5, or leave blank for all."));
    if input.trim().is_empty() {
        return Ok((1..=count).collect());
    }
    let mut chosen = BTreeSet::new();
    for part in input.split(',') {
        let (a, b) = part.split_once('-').unwrap_or((part, part));
        let start = a.trim().parse::<usize>().map_err(|_| invalid())?;
        let end = b.trim().parse::<usize>().map_err(|_| invalid())?;
        if start == 0 || end < start || end > count {
            return Err(invalid());
        }
        chosen.extend(start..=end);
    }
    Ok(chosen)
}

#[derive(Default)]
pub(super) struct Builder {
    selected: BTreeSet<Slug>,
    remaining: usize,
    pub(super) filtered: usize,
    empty: usize,
    stopped: Option<Slug>,
    pub(super) sources: Vec<Vec<IncludedScene>>,
    hash: blake3::Hasher,
}

impl Builder {
    pub(super) fn includes(&self, id: &Slug) -> bool {
        self.selected.contains(id)
    }

    pub(super) fn scene(
        &mut self,
        chapter: &Slug,
        id: &Slug,
        source: &str,
        highlights: bool,
    ) -> Option<(SceneContent, usize, Cut)> {
        for text in [chapter.as_str(), id.as_str(), source] {
            self.hash.update(&text.len().to_le_bytes()).update(text.as_bytes());
        }
        if self.stopped.is_some() {
            return None;
        }
        let mut cut = Cut { remaining: self.remaining, ..Cut::default() };
        let prose = crate::draft::output::mapped_text(source, highlights, Some(&mut cut.offsets));
        let content = parse::mapped(&prose, Some(&mut cut));
        if cut.stopped {
            self.stopped = Some(chapter.clone());
        }
        if content.blocks.is_empty() {
            if !cut.stopped {
                self.empty += 1;
            }
            return None;
        }
        let words = self.remaining - cut.remaining;
        self.remaining = cut.remaining;
        Some((content, words, cut))
    }
}

#[derive(Default)]
pub(super) struct Cut {
    pub(super) remaining: usize,
    pub(super) stopped: bool,
    pub(super) body: Vec<Range<usize>>,
    pub(super) notes: Vec<Vec<Range<usize>>>,
    pub(super) offsets: Vec<(usize, usize)>,
    pub(super) visible: Option<Vec<super::visible::Fragment>>,
}

impl Cut {
    pub(super) fn included(
        self, scene: &super::Scene, marker: Option<String>, notes: &[super::Note], offset: usize,
    ) -> IncludedScene {
        let notes = notes.iter().enumerate().skip(offset).zip(self.notes)
            .map(|((index, note), ranges)| Footnote {
                number: index + 1,
                paragraphs: paragraphs(&note.blocks, &ranges, &self.offsets),
            })
            .collect();
        IncludedScene {
            id: scene.id.clone(),
            title: scene.title.clone(),
            words: scene.words,
            marker,
            paragraphs: paragraphs(&scene.blocks, &self.body, &self.offsets),
            notes,
        }
    }

    pub(super) fn trim(&mut self, blocks: &mut Vec<Block>) {
        blocks.retain_mut(|block| {
            if self.stopped {
                return false;
            }
            if let Block::Quote(inner) | Block::Centered(inner) = block {
                self.trim(inner);
                return !inner.is_empty();
            }
            let text = paragraph(block, 0..0).text;
            let words = text.split_whitespace().filter(|w| w.chars().any(char::is_alphanumeric)).count();
            if words > self.remaining {
                self.stopped = true;
                return false;
            }
            self.remaining -= words;
            true
        });
        if self.stopped {
            while matches!(blocks.last(), Some(Block::VisibleBreak | Block::SceneBreak)) {
                blocks.pop();
            }
        }
    }
}

/// Today's text in the same coordinates as a submission, without a word cap.
pub(crate) fn body_paragraphs(prose: &str) -> Vec<Paragraph> {
    let mut cut = Cut { remaining: usize::MAX, ..Cut::default() };
    let body = parse::mapped(prose, Some(&mut cut));
    paragraphs(&body.blocks, &cut.body, &[])
}

pub(super) fn paragraphs(blocks: &[Block], ranges: &[Range<usize>], offsets: &[(usize, usize)]) -> Vec<Paragraph> {
    fn visit(blocks: &[Block], emit: &mut impl FnMut(&Block)) {
        for block in blocks {
            match block {
                Block::Quote(inner) | Block::Centered(inner) => visit(inner, emit),
                Block::Heading { .. }
                | Block::Paragraph(_)
                | Block::Image(_)
                | Block::Raw(_)
                | Block::VisibleBreak | Block::SceneBreak => emit(block),
            }
        }
    }
    let original = |pos: usize, end: bool| {
        let index = offsets.partition_point(|&(at, _)| at < pos || (end && at == pos));
        pos + index.checked_sub(1).and_then(|i| offsets.get(i)).map_or(0, |&(_, removed)| removed)
    };
    let mut out = Vec::new();
    let mut ranges = ranges.iter();
    visit(blocks, &mut |block| {
        let r = ranges.next().expect("the parser collected a range per leaf");
        out.push(paragraph(block, original(r.start, false)..original(r.end, true)));
    });
    out
}

fn paragraph(block: &Block, source: Range<usize>) -> Paragraph {
    fn append(items: &[Inline], p: &mut Paragraph) {
        for item in items {
            match item {
                Inline::Text(text) | Inline::Raw(text) => p.text.push_str(text),
                Inline::Image(_) => {}
                Inline::LineBreak => p.text.push('\n'),
                Inline::Note(n) => p.references.push((p.text.len(), *n)),
                Inline::Styled(_, _, inner)
                | Inline::Emphasis(inner)
                | Inline::Strong(inner)
                | Inline::SmallCaps(inner) => append(inner, p),
            }
        }
    }
    let mut p = Paragraph { source, text: String::new(), references: Vec::new() };
    match block {
        Block::Paragraph(items) | Block::Heading { content: items, .. } => append(items, &mut p),
        Block::Raw(text) => p.text.clone_from(text),
        Block::VisibleBreak | Block::SceneBreak | Block::Quote(_) | Block::Centered(_) | Block::Image(_) => {}
    }
    p
}

#[cfg(test)]
mod tests;
