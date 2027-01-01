//! The manuscript model every export goes through
//! (`docs/design/import-export/export.md`): a [`Book`] built from
//! `structure.toml` and the manuscript documents. Each collated scene
//! holds [`Block`]s of [`Inline`]s.
//!
//! [`parse()`] reads one document's prose (Longhand's Markdown dialect, plus
//! Pandoc fenced divs and bracketed spans). [`Book::from_project`] collates
//! the documents, filters them by status and numbers the footnotes
//! through the book.

use std::ops::Range;

use uuid::Uuid;

use crate::scene::DocumentStatus;
use crate::{Project, Slug};

mod image;
pub(crate) mod parse;
mod opening;
pub use opening::visible_separator;
pub mod sample;
pub mod visible;
pub use image::{
    BookAsset, Figure, FitMode, ImageAlign, InlineImage, Placement, PlateImage, SpineMode, SpreadSide, SpreadSpine,
};
pub use opening::Opening;
pub use parse::images::prose_has_images;

/// The book to export.
#[derive(Debug, Clone, PartialEq)]
pub struct Book {
    pub navigation: crate::collation::Navigation,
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
    /// Loaded manuscript images referenced in this book, keyed by normalized
    /// project-relative path (`media/...`).
    pub assets: std::collections::BTreeMap<String, BookAsset>,
    /// Deduplicated, sorted list of referenced image paths that were missing
    /// or unreadable on disk.
    pub missing_assets: Vec<String>,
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
    pub status: DocumentStatus,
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
    /// An authored break that must remain visible even with a blank separator.
    VisibleBreak,
    /// `::: centered` … `:::`.
    Centered(Vec<Block>),
    /// Inline-promoted block figure, plate, panoramic spread or paired spread.
    Image(Figure),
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
    /// An inline image inside a paragraph.
    Image(InlineImage),
    /// A footnote reference. After [`parse()`], an index into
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

/// Which documents a [`Book`] includes.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BookOptions {
    /// Leave out documents below this status. `None` keeps all statuses.
    pub min_status: Option<DocumentStatus>,
}

impl BookOptions {
    /// The project's own filter, `[export] include`.
    pub fn for_project(project: &Project) -> Self {
        Self { min_status: project.manifest.export.include }
    }
}

/// Parse one document's prose (its Markdown, without the frontmatter).
/// Typographic characters are kept as written; syntax outside the dialect
/// is kept verbatim as [`Block::Raw`] or [`Inline::Raw`]; soft line breaks
/// inside a paragraph become spaces.
pub fn parse(prose: &str) -> SceneContent {
    parse::parse(prose)
}

impl Book {
    /// The sections and documents of `structure.toml`, in order, with the
    /// project's export settings, filtered by `options` (see
    /// [`BookOptions::for_project`] for the project's own filter). Unplaced
    /// documents and sections left without documents are omitted.
    pub fn from_project(project: &Project, manuscript: Option<&Slug>, options: &BookOptions) -> crate::Result<Book> {
        Self::for_reader(project, manuscript, options, false)
    }

    pub fn for_reader(
        project: &Project,
        manuscript: Option<&Slug>,
        options: &BookOptions,
        highlights: bool,
    ) -> crate::Result<Book> {
        let plan = crate::collation::CollationPlan::default_for(project, manuscript);
        let styles = crate::draft::effective_styles(&project.manifest.styles);
        Self::build(project, &plan, options, highlights, &styles, None)
    }

    /// Build a [`Book`] from a resolved [`crate::collation::CollationPlan`],
    /// including any ephemeral overrides from the Collate workspace.
    pub fn from_collation(
        project: &Project,
        plan: &crate::collation::CollationPlan,
        options: &BookOptions,
        highlights: bool,
    ) -> crate::Result<Book> {
        let styles = crate::draft::effective_styles(&project.manifest.styles);
        Self::build(project, plan, options, highlights, &styles, None)
    }

    /// Build a [`Book`] from a [`crate::collation::CollationPlan`] with custom print styles.
    pub fn from_collation_with_styles(
        project: &Project,
        plan: &crate::collation::CollationPlan,
        options: &BookOptions,
        highlights: bool,
        styles: &crate::draft::Styles,
    ) -> crate::Result<Book> {
        Self::build(project, plan, options, highlights, styles, None)
    }

    fn build(
        project: &Project,
        plan: &crate::collation::CollationPlan,
        options: &BookOptions,
        highlights: bool,
        styles: &crate::draft::Styles,
        mut sample: Option<&mut sample::Builder>,
    ) -> crate::Result<Book> {
        project.check_book_boundaries()?;
        let manuscript = plan.root.as_ref();
        let scope = match manuscript {
            Some(id) => Some(
                project
                    .structure
                    .section(id)
                    .ok_or_else(|| crate::Error::Invalid(format!("there is no folder “{id}” in this project")))?,
            ),
            None => project.book_section(None)?,
        };
        let manifest = &project.manifest;
        let settings = &manifest.export;
        let min_status = options.min_status;
        let mut book = Book {
            id: scope.map_or_else(|| project.publication_uuid(), |s| project.book_uuid(&s.id)),
            title: scope.map_or(&manifest.title, |s| &s.title).clone(),
            author: manifest.author.clone(),
            byline: project.book_settings(manuscript).and_then(|b| b.byline.clone())
                .unwrap_or_else(|| if settings.byline.is_empty() { manifest.author.clone() } else { settings.byline.clone() }),
            language: language_tag(manifest.language.dialect.as_deref()),
            scene_break: settings.scene_break.clone().unwrap_or_else(|| "* * *".into()),
            chapters: Vec::new(),
            divisions: Vec::new(),
            navigation: Default::default(),
            notes: Vec::new(),
            assets: std::collections::BTreeMap::new(),
            missing_assets: Vec::new(),
        };
        let mut depths: Vec<usize> = Vec::new();
        let mut boundaries = Vec::new();
        for collated in &plan.chapters {
            if let Some(sample) = &mut sample && !sample.includes(&collated.id) {
                continue;
            }
            let section = project.structure.section(&collated.id);
            let template = project.template(
                crate::templates::Kind::Chapter,
                manuscript,
                section.and_then(|s| s.template.as_ref()),
            );
            let mut scenes: Vec<Scene> = Vec::new();
            let mut sources = Vec::new();
            for item in &collated.scenes {
                let id = &item.id;
                let Some(file) = project.document(id) else {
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
                let (mut content, words, cut) = if let Some(sample) = &mut sample {
                    let Some((content, words, cut)) = sample.scene(&collated.id, id, file.prose(), highlights) else { continue };
                    (content, words, Some(cut))
                } else {
                    let prose = crate::draft::output::reader_text(file.prose(), highlights);
                    (parse(&prose), project.document_word_count(id), None)
                };
                crate::draft::output::prepare(&mut content.blocks, styles, highlights);
                for note in &mut content.notes { crate::draft::output::prepare(note, styles, highlights); }
                let offset = book.notes.len();
                let index = book.chapters.len();
                book.notes.extend(content.notes.into_iter().map(|mut blocks| {
                    renumber_notes(&mut blocks, offset);
                    Note { chapter: index, blocks }
                }));
                let mut blocks = content.blocks;
                renumber_notes(&mut blocks, offset);
                let mut marker = project.scene_marker(template, manuscript, meta).map(str::to_owned);
                if meta.visible_break {
                    marker = Some(visible_separator(marker.as_deref().unwrap_or(&book.scene_break)).to_owned());
                }
                let scene = Scene {
                    marker,
                    id: id.clone(),
                    title: meta.title.clone(),
                    status: meta.status,
                    blocks,
                    words,
                };
                if let Some(cut) = cut {
                    // Continue joins the printed blocks, but annotations and
                    // recorded passages still belong to distinct source documents.
                    let separator = (scenes.iter().any(|s| !s.blocks.is_empty()) && !item.continue_prev)
                        .then(|| scene.marker.as_ref().unwrap_or(&book.scene_break).clone());
                    sources.push(cut.included(&scene, separator, &book.notes, offset));
                }
                if !scene.blocks.is_empty() {
                    let joined = scenes.last().filter(|_| item.continue_prev);
                    let (host, offset) = joined.map_or((id, 0), |prev| (&prev.id, prev.blocks.len()));
                    boundaries.push((book.chapters.len(), id.clone(), host.clone(), offset));
                }
                if item.continue_prev && let Some(prev) = scenes.last_mut() {
                    prev.blocks.extend(scene.blocks);
                    prev.words += words;
                } else {
                    scenes.push(scene);
                }
            }
            // An empty subtree cannot consume an opening or generate a page.
            if scenes.iter().any(|scene| !scene.blocks.is_empty()) {
                if let Some(sample) = &mut sample {
                    sample.sources.push(sources);
                }
                let first = scenes.iter().find(|s| !s.blocks.is_empty()).map(|s| &s.id);
                let opening = match (collated.numbered, section) {
                    (Some(number), Some(sec)) => {
                        project.styled_opening_numbered(sec, number, first, highlights, styles)
                    }
                    _ => None,
                };
                let title = if collated.print_title {
                    collated.title.clone()
                } else {
                    String::new()
                };
                book.chapters.push(Chapter { opening, id: collated.id.clone(), title, scenes });
                let end = book.chapters.len();
                for (depth, (div_id, div_title, _)) in collated.divisions.iter().enumerate() {
                    if let Some(division) = book.divisions.iter_mut().find(|d| &d.id == div_id) {
                        division.chapters.end = end;
                        continue;
                    }
                    book.divisions.push(Division {
                        id: div_id.clone(),
                        title: div_title.clone(),
                        level: 1,
                        chapters: end - 1..end,
                    });
                    depths.push(depth);
                }
            }
        }
        book.navigation = plan.navigation(&project.structure, &book, boundaries);
        let used: std::collections::BTreeSet<usize> = depths.iter().copied().collect();
        for (division, depth) in book.divisions.iter_mut().zip(depths) {
            division.level = u8::try_from(used.range(..=depth).count()).unwrap_or(u8::MAX);
        }
        let mut asset_paths = std::collections::BTreeSet::new();
        for chapter in &book.chapters {
            for scene in &chapter.scenes {
                image::collect_block_paths(&scene.blocks, &mut asset_paths);
            }
        }
        for note in &book.notes {
            image::collect_block_paths(&note.blocks, &mut asset_paths);
        }
        let (assets, missing_assets) = image::load_assets(project, &asset_paths);
        book.assets = assets;
        book.missing_assets = missing_assets;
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

    /// Generated navigation promotes children past hidden divisions.
    pub fn navigation_contents(&self) -> Vec<(usize, Item<'_>)> {
        let mut entries = Vec::new();
        for (index, chapter) in self.chapters.iter().enumerate() {
            let mut depth = 0;
            for division in self.divisions.iter().filter(|d| d.chapters.contains(&index) && self.navigation.visible(&d.id)) {
                if division.chapters.start == index {
                    entries.push((depth, Item::Division(division)));
                }
                depth += 1;
            }
            if self.navigation.visible(&chapter.id) {
                entries.push((depth, Item::Chapter(chapter)));
            }
        }
        entries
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
                Inline::Text(_) | Inline::Image(_) | Inline::LineBreak | Inline::Raw(_) => {}
            }
        }
    }
    for block in blocks {
        match block {
            Block::Paragraph(c) | Block::Heading { content: c, .. } => inlines(c, offset),
            Block::Quote(b) | Block::Centered(b) => renumber_notes(b, offset),
            Block::Image(Figure::PairedSpread { verso, recto, .. }) => {
                for side in [verso, recto] {
                    match side {
                        SpreadSide::Text(b) => renumber_notes(b, offset),
                        SpreadSide::Image(_) => {}
                    }
                }
            }
            Block::Image(Figure::Block { .. } | Figure::Plate { .. } | Figure::PanoramicSpread { .. })
            | Block::VisibleBreak | Block::SceneBreak
            | Block::Raw(_) => {}
        }
    }
}

#[cfg(test)]
mod tests;
