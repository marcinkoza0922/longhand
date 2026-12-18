//! The manuscript model every export goes through
//! (`docs/design/import-export/export.md`): a [`Book`] built from
//! `structure.toml` and the scenes, whose scenes hold [`Block`]s of
//! [`Inline`]s.
//!
//! [`parse`] reads one scene's prose (Longhand's Markdown dialect, plus the
//! Pandoc fenced divs and bracketed spans); [`Book::from_project`] puts the
//! scenes in order, filters them by status and numbers the footnotes
//! through the book.

use std::ops::Range;

use uuid::Uuid;

use crate::scene::SceneStatus;
use crate::{Project, Slug};

mod parse;
mod opening;
pub mod sample;
pub mod visible;
pub use opening::Opening;

/// The book to export.
#[derive(Debug, Clone, PartialEq)]
pub struct Book {
    pub id: Uuid,
    pub title: String,
    /// The manifest's `author`.
    pub author: String,
    /// The name on the cover: `[export] byline`, else the author.
    pub byline: String,
    /// BCP 47, from `[language] dialect` (`british` is `en-GB`; `en-US`
    /// when unset).
    pub language: String,
    /// Between scenes of a chapter, outside a standard manuscript:
    /// `[export] scene_break`, default `* * *`.
    pub scene_break: String,
    pub chapters: Vec<Chapter>,
    /// The parts and the like that the chapters are in, in reading order,
    /// one before those inside it.
    pub divisions: Vec<Division>,
    /// Footnotes, numbered through the book: [`Inline::Note`]`(n)` refers
    /// to `notes[n - 1]`.
    pub notes: Vec<Note>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Chapter {
    pub opening: Option<Opening>,
    pub id: Slug,
    pub title: String,
    pub scenes: Vec<Scene>,
}

/// A section above the chapters, such as a part, of a level that is in the
/// book.
#[derive(Debug, Clone, PartialEq)]
pub struct Division {
    pub id: Slug,
    pub title: String,
    /// Its heading's level, from 1: how far down its level is among those
    /// the book uses.
    pub level: u8,
    /// The chapters in it, as indices in [`Book::chapters`]; never empty.
    pub chapters: Range<usize>,
}

/// What a book is made of, as [`Book::contents`] lists it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Item<'a> {
    Division(&'a Division),
    Chapter(&'a Chapter),
}

impl Chapter {
    /// The scenes with something in them. An empty one is left out of an
    /// export, with the scene break it would get.
    pub fn written_scenes(&self) -> impl Iterator<Item = &Scene> {
        self.scenes.iter().filter(|s| !s.blocks.is_empty())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Scene {
    /// Override between scenes. None uses the book marker, Some("") leaves space.
    pub marker: Option<String>,
    pub id: Slug,
    /// The writer's label; not exported as a heading.
    pub title: String,
    pub status: SceneStatus,
    pub blocks: Vec<Block>,
    pub words: usize,
}

/// A footnote's text, and the chapter its reference is in (an EPUB puts
/// the notes at the end of each chapter).
#[derive(Debug, Clone, PartialEq)]
pub struct Note {
    /// Index into [`Book::chapters`].
    pub chapter: usize,
    pub blocks: Vec<Block>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Block {
    Paragraph(Vec<Inline>),
    /// A heading inside a scene: levels 2 to 6 (`#` is the chapter's).
    Heading { level: u8, content: Vec<Inline> },
    /// Epigraphs and letters.
    Quote(Vec<Block>),
    /// `***`, `* * *`, `---` or `#` on a line by itself.
    SceneBreak,
    /// `::: centered` … `:::`.
    Centered(Vec<Block>),
    /// Syntax outside the dialect, kept verbatim (lists, tables, HTML…).
    Raw(String),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Inline {
    Text(String),
    Emphasis(Vec<Inline>),
    Strong(Vec<Inline>),
    /// `[The End]{.smallcaps}`.
    SmallCaps(Vec<Inline>),
    /// True for the empty marker at the beginning of a paragraph.
    Styled(bool, crate::draft::Properties, Vec<Inline>),
    /// A footnote reference. After [`parse`], an index into
    /// [`SceneContent::notes`]; in a [`Book`], the note's number (from 1).
    Note(usize),
    /// A hard line break (two trailing spaces or a backslash), as in
    /// letters and verse.
    LineBreak,
    /// Inline syntax outside the dialect, kept verbatim.
    Raw(String),
}

/// One scene's prose, parsed.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SceneContent {
    pub blocks: Vec<Block>,
    /// The scene's footnotes in the order of their first reference;
    /// [`Inline::Note`]`(i)` refers to `notes[i]`. Definitions nobody
    /// refers to are dropped; a reference with no definition stays as
    /// [`Inline::Raw`] (`[^x]`).
    pub notes: Vec<Vec<Block>>,
}

/// Which scenes a [`Book`] holds.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BookOptions {
    /// Leave out scenes below this status; `None` keeps them all.
    pub min_status: Option<SceneStatus>,
}

impl BookOptions {
    /// The project's own filter, `[export] include`.
    pub fn for_project(project: &Project) -> Self {
        Self { min_status: project.manifest.export.include }
    }
}

/// Parse one scene's prose (its Markdown, without the frontmatter).
/// Typographic characters are kept as written; syntax outside the dialect
/// is kept verbatim as [`Block::Raw`] or [`Inline::Raw`]; soft line breaks
/// inside a paragraph become spaces.
pub fn parse(prose: &str) -> SceneContent {
    parse::parse(prose)
}

impl Book {
    /// The sections and scenes of `structure.toml`, in order, with the
    /// project's export settings, filtered by `options` (see
    /// [`BookOptions::for_project`] for the project's own filter). Scenes
    /// outside the structure are never included; a section left with no
    /// scene is dropped.
    pub fn from_project(project: &Project, manuscript: Option<&Slug>, options: &BookOptions) -> crate::Result<Book> {
        Self::for_reader(project, manuscript, options, false)
    }

    pub fn for_reader(
        project: &Project,
        manuscript: Option<&Slug>,
        options: &BookOptions,
        highlights: bool,
    ) -> crate::Result<Book> {
        Self::build(project, manuscript, options, highlights, &project.manifest.styles, None)
    }

    fn build(
        project: &Project,
        manuscript: Option<&Slug>,
        options: &BookOptions,
        highlights: bool,
        styles: &crate::draft::Styles,
        mut sample: Option<&mut sample::Builder>,
    ) -> crate::Result<Book> {
        project.check_book_boundaries()?;
        let scope = project.book_section(manuscript)?;
        let sections = match scope {
            Some(book) => project.structure.subtree(&book.id).and_then(|range| project.structure.sections.get(range))
                .ok_or_else(|| crate::Error::Invalid(format!("missing manuscript {}", book.id)))?,
            None => &project.structure.sections,
        };
        let manifest = &project.manifest;
        let settings = &manifest.export;
        let min_status = options.min_status;
        let mut book = Book {
            id: scope.map_or_else(|| Uuid::new_v5(&manifest.id, b"longhand:publication"), |s| project.book_uuid(&s.id)),
            title: scope.map_or(&manifest.title, |s| &s.title).clone(),
            author: manifest.author.clone(),
            byline: project.book_settings(manuscript).and_then(|b| b.byline.clone())
                .unwrap_or_else(|| if settings.byline.is_empty() { manifest.author.clone() } else { settings.byline.clone() }),
            language: language_tag(manifest.language.dialect.as_deref()),
            scene_break: settings.scene_break.clone().unwrap_or_else(|| "* * *".into()),
            chapters: Vec::new(),
            divisions: Vec::new(),
            notes: Vec::new(),
        };
        // The level of each division, as its place in the schema.
        let mut depths: Vec<usize> = Vec::new();
        let mut consumed: std::collections::HashSet<Slug> = std::collections::HashSet::new();
        for chapter in sections {
            if consumed.contains(&chapter.id) {
                continue;
            }
            let levels = project.levels();
            let is_chapter = levels.is_chapter_level(&chapter.level);
            let scene_ids: Vec<Slug> = if is_chapter {
                if levels.is_leaf(&chapter.level) {
                    chapter.scenes.clone()
                } else {
                    let mut ids = chapter.scenes.clone();
                    if let Some(sub) = project.structure.subtree(&chapter.id) {
                        for inner in project.structure.sections.get(sub.start + 1..sub.end).unwrap_or_default() {
                            if levels.is_chapter_level(&inner.level) {
                                break;
                            }
                            let prints_heading = levels.get(&inner.level).is_some_and(|l| l.in_book || l.role.is_some());
                            if levels.is_leaf(&inner.level) && !prints_heading {
                                consumed.insert(inner.id.clone());
                                ids.extend(inner.scenes.iter().cloned());
                            }
                        }
                    }
                    ids
                }
            } else if !chapter.scenes.is_empty() {
                chapter.scenes.clone()
            } else {
                continue;
            };
            if let Some(sample) = &mut sample && !sample.includes(&chapter.id) {
                continue;
            }
            let template = project.template(crate::templates::Kind::Chapter, manuscript, chapter.template.as_ref());
            let mut scenes = Vec::new();
            for id in &scene_ids {
                let Some(file) = project.scene(id) else {
                    if sample.is_some() {
                        return Err(crate::Error::Invalid(format!("Check the missing scene “{id}” before exporting.")));
                    }
                    continue;
                };
                let meta = file.meta();
                if min_status.is_some_and(|min| meta.status < min) {
                    if let Some(sample) = &mut sample { sample.filtered += 1; }
                    continue;
                }
                let (mut content, words) = if let Some(sample) = &mut sample {
                    let Some(scene) = sample.scene(&chapter.id, id, file.prose(), highlights) else { continue };
                    scene
                } else {
                    let prose = crate::draft::output::reader_text(file.prose(), highlights);
                    (parse(&prose), project.scene_word_count(id))
                };
                crate::draft::output::prepare(&mut content.blocks, styles, highlights);
                for note in &mut content.notes { crate::draft::output::prepare(note, styles, highlights); }
                let offset = book.notes.len();
                let index = book.chapters.len();
                book.notes.extend(content.notes.into_iter().map(|mut blocks| {
                    // A note may refer to another of the scene's notes.
                    renumber_notes(&mut blocks, offset);
                    Note { chapter: index, blocks }
                }));
                let mut blocks = content.blocks;
                renumber_notes(&mut blocks, offset);
                scenes.push(Scene {
                    marker: project.scene_marker(template, manuscript, meta).map(str::to_owned),
                    id: id.clone(),
                    title: meta.title.clone(),
                    status: meta.status,
                    blocks,
                    words,
                });
            }
            if !scenes.is_empty() {
                let first = scenes.iter().find(|s| !s.blocks.is_empty()).map(|s| &s.id);
                let opening = project.styled_opening(chapter, first, highlights, styles);
                book.chapters.push(Chapter { opening, id: chapter.id.clone(), title: chapter.title.clone(), scenes });
                let end = book.chapters.len();
                let ancestors = project.structure.ancestors(&chapter.id);
                let inside = match scope {
                    Some(book_sec) => match ancestors.iter().position(|s| s.id == book_sec.id) {
                        Some(pos) => ancestors.get(pos + 1..).unwrap_or_default(),
                        None => &[],
                    },
                    None => ancestors.as_slice(),
                };
                for section in inside {
                    let levels = project.levels();
                    let Some(level) = levels.get(&section.level) else { continue };
                    if !(level.role.is_none() && level.in_book) {
                        continue;
                    }
                    let depth = levels.ancestors(&section.level).len();
                    if let Some(division) = book.divisions.iter_mut().find(|d| d.id == section.id) {
                        division.chapters.end = end;
                        continue;
                    }
                    let (id, title) = (section.id.clone(), section.title.clone());
                    book.divisions.push(Division { id, title, level: 1, chapters: end - 1..end });
                    depths.push(depth);
                }
            }
        }
        let used: std::collections::BTreeSet<usize> = depths.iter().copied().collect();
        for (division, depth) in book.divisions.iter_mut().zip(depths) {
            division.level = u8::try_from(used.range(..=depth).count()).unwrap_or(u8::MAX);
        }
        Ok(book)
    }

    /// The divisions and chapters in reading order, each with how many
    /// divisions it is in.
    pub fn contents(&self) -> Vec<(usize, Item<'_>)> {
        let mut out = Vec::new();
        for (index, chapter) in self.chapters.iter().enumerate() {
            let mut around = 0;
            for division in self.divisions.iter().filter(|d| d.chapters.contains(&index)) {
                if division.chapters.start == index {
                    out.push((around, Item::Division(division)));
                }
                around += 1;
            }
            out.push((around, Item::Chapter(chapter)));
        }
        out
    }

    /// The level of the chapters' headings: 1, or below the divisions'.
    pub fn chapter_level(&self) -> u8 {
        self.divisions.iter().map(|d| d.level).max().unwrap_or(0) + 1
    }

    /// The words of the scenes it holds.
    pub fn word_count(&self) -> usize {
        self.chapters.iter().flat_map(|c| &c.scenes).map(|s| s.words).sum()
    }
}

/// The BCP 47 tag for `[language] dialect`, which names an English
/// spelling (`american`, `british`…); a dialect that is already a tag
/// (`en-NZ`) is kept.
fn language_tag(dialect: Option<&str>) -> String {
    let dialect = dialect.map(str::trim).unwrap_or_default();
    let tag = match dialect.to_ascii_lowercase().as_str() {
        "" | "american" => "en-US",
        "british" => "en-GB",
        "canadian" => "en-CA",
        "australian" => "en-AU",
        "indian" => "en-IN",
        _ if dialect.starts_with(|c: char| c.is_ascii_alphabetic())
            && dialect.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') =>
        {
            dialect
        }
        _ => "en-US",
    };
    tag.to_owned()
}

/// Turn a scene's note indices (from 0) into book numbers (from `offset + 1`).
pub(crate) fn renumber_notes(blocks: &mut [Block], offset: usize) {
    fn inlines(content: &mut [Inline], offset: usize) {
        for inline in content {
            match inline {
                Inline::Note(n) => *n += offset + 1,
                Inline::Emphasis(c) | Inline::Strong(c) | Inline::Styled(_, _, c) | Inline::SmallCaps(c) => inlines(c, offset),
                Inline::Text(_) | Inline::LineBreak | Inline::Raw(_) => {}
            }
        }
    }
    for block in blocks {
        match block {
            Block::Paragraph(c) | Block::Heading { content: c, .. } => inlines(c, offset),
            Block::Quote(b) | Block::Centered(b) => renumber_notes(b, offset),
            Block::SceneBreak | Block::Raw(_) => {}
        }
    }
}

#[cfg(test)]
mod tests;
