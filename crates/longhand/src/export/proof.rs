//! Freeze the material shown in Export. The file chooser and background
//! writer never have to read a live scene, template or cover to render it.

use std::path::Path;
use std::sync::Arc;

use longhand_core::Project;
use longhand_core::export::{self, EpubOptions, Format, ManuscriptFont, PageSize};
use longhand_core::manuscript::sample::{Sample, Selection};
use longhand_core::vcs::snapshot::submission::{Summary, fingerprint};

use super::{PdfLayout, Request, is_manuscript, read_cover};

type Cover = Result<Option<(Vec<u8>, String)>, String>;

#[derive(Clone)]
pub(crate) struct Proof {
    pub request: Request,
    pub sample: Arc<Sample>,
    cover: Arc<Cover>,
    #[cfg(feature = "pdf")]
    pub pdf: Option<Arc<longhand_pdf::Preview>>,
}

impl Request {
    fn print_edition(&self) -> Option<&longhand_core::project::edition::Edition> {
        self.edition.as_ref().ok()?.as_deref()
    }

    pub fn same_selection(&self, other: &Self) -> bool {
        self.book_id == other.book_id
            && self.collation == other.collation
            && self.chapters == other.chapters
            && self.limit == other.limit
            && self.min_status == other.min_status
            && self.highlights == other.highlights
            && self.standard() == other.standard()
            && self.print_edition().map(|e| &e.styles) == other.print_edition().map(|e| &e.styles)
    }

    pub fn word_limit(&self) -> Result<Option<usize>, String> {
        if self.limit.is_empty() {
            return Ok(None);
        }
        let value = self
            .limit
            .parse::<usize>()
            .ok()
            .filter(|&n| n > 0)
            .ok_or("Enter a positive whole number or leave the word limit blank.")?;
        Ok(Some(value))
    }

    pub fn standard(&self) -> bool {
        is_manuscript(self.format, self.pdf_layout) && !self.manuscript.draft
    }

    pub fn sample(&self, project: &Project) -> Result<Sample, String> {
        let selection = Selection {
            chapters: self.chapters.clone(),
            limit: self.word_limit()?,
            min_status: self.min_status,
            highlights: self.highlights,
            standard: self.standard(),
        };
        let base_styles = longhand_core::draft::effective_styles(&project.manifest.styles);
        let styles = if let Some(edition) = self.edition.as_ref().map_err(Clone::clone)? {
            edition.print_styles(&base_styles)
        } else {
            base_styles
        };
        let result = if let Some(overrides) = &self.collation {
            let plan = longhand_core::collation::CollationPlan::build_for_book(project, overrides, self.book_id.as_ref());
            Sample::from_collation_with_styles(project, &plan, &selection, &styles)
        } else {
            Sample::with_styles(project, self.book_id.as_ref(), &selection, &styles)
        };
        let mut sample = result.map_err(|e| e.to_string())?;
        if let Ok(Some(edition)) = self.edition.as_ref() {
            for item in edition.front.iter().chain(&edition.back) {
                let (longhand_core::project::edition::Matter::Plate { path, .. }
                | longhand_core::project::edition::Matter::Spread { path, .. }) = item
                else {
                    continue;
                };
                if sample.book.assets.contains_key(path) {
                    continue;
                }
                if let Ok(full) = longhand_core::media::file_path(project.root(), path)
                    && let Ok(bytes) = std::fs::read(&full)
                    && let Ok(metrics) = longhand_core::media::probe_bytes(&full, &bytes, None)
                {
                    sample.book.assets.insert(
                        path.clone(),
                        longhand_core::manuscript::BookAsset { path: path.clone(), bytes, metrics },
                    );
                } else if !sample.book.missing_assets.contains(path) {
                    sample.book.missing_assets.push(path.clone());
                }
            }
        }
        Ok(sample)
    }

    fn cover_data(&self) -> Cover {
        if self.format == Format::Epub { self.cover.as_deref().map(read_cover).transpose() } else { Ok(None) }
    }
}

impl Proof {
    pub fn new(request: Request, sample: Arc<Sample>) -> Self {
        Self {
            cover: Arc::new(request.cover_data()),
            request,
            sample,
            #[cfg(feature = "pdf")]
            pdf: None,
        }
    }

    pub fn matches(&self, project: &Project) -> bool {
        let r = &self.request;
        let cover = project.book_cover(r.book_id.as_ref()).map(|name| project.root().join(name));
        cover == r.cover
            && r.cover_data() == *self.cover
            && r.sample(project).is_ok_and(|sample| sample == *self.sample)
    }

    pub fn save(&self, path: &Path) -> Result<Option<Summary>, String> {
        let book = &self.sample.book;
        let core = |e: longhand_core::Error| e.to_string();
        let output: std::borrow::Cow<'_, [u8]> = match self.request.format {
            #[cfg(feature = "pdf")]
            Format::Pdf => {
                std::borrow::Cow::Borrowed(self.pdf.as_ref().ok_or("Wait for the PDF preview.")?.bytes.as_slice())
            }
            #[cfg(not(feature = "pdf"))]
            Format::Pdf => return Err("This build has no PDF support.".into()),
            Format::Docx => std::borrow::Cow::Owned(export::docx(book, &self.request.manuscript).map_err(core)?),
            Format::Odt => std::borrow::Cow::Owned(export::odt(book, &self.request.manuscript).map_err(core)?),
            Format::Markdown => std::borrow::Cow::Owned(export::markdown(book).into_bytes()),
            Format::Epub => {
                let options = EpubOptions { cover: self.cover.as_ref().clone()?, modified: None };
                std::borrow::Cow::Owned(export::epub(book, &options).map_err(core)?)
            }
        };
        export::write_file(path, &output).map_err(core)?;
        Ok(self.request.record.then(|| self.summary(&output)))
    }

    fn summary(&self, output: &[u8]) -> Summary {
        let r = &self.request;
        let manuscript = is_manuscript(r.format, r.pdf_layout);
        let layout = if r.standard() {
            "Standard manuscript"
        } else if manuscript {
            "Draft"
        } else {
            "Book"
        };
        let paper = if manuscript {
            Some(match r.manuscript.page {
                PageSize::Letter => "Letter",
                PageSize::A4 => "A4",
            })
        } else if r.format == Format::Pdf && r.pdf_layout == PdfLayout::Book {
            Some(r.trim.key())
        } else {
            None
        };
        let font = manuscript.then(|| {
            match r.manuscript.font {
                ManuscriptFont::Times => "Times New Roman",
                ManuscriptFont::Courier if r.format == Format::Pdf => "Courier Prime",
                ManuscriptFont::Courier => "Courier New",
            }
            .to_owned()
        });
        let book = &self.sample.book;
        Summary {
            manuscript: r.book_id.clone(),
            title: book.title.clone(),
            byline: book.byline.clone(),
            language: book.language.clone(),
            preset: r.preset.into(),
            format: r.format.extension().into(),
            layout: r.print_edition().map_or_else(|| layout.into(), |e| format!("Book · {}", e.name)),
            paper: r.print_edition().map(|e| format!("{} × {} in", e.width, e.height)).or_else(|| paper.map(str::to_owned)),
            font: r.print_edition().map(|e| format!("{} · {} pt", e.font, e.points)).or(font),
            contact_included: r.manuscript.contact != Default::default(),
            highlights: r.highlights,
            cover_blake3: self.cover.as_ref().as_ref().ok().and_then(Option::as_ref).map(|(data, _)| fingerprint(data)),
            min_status: r.min_status,
            selection: r.chapters.clone(),
            limit: r.word_limit().ok().flatten(),
            words: book.word_count(),
            chapters: self.sample.chapters.iter().map(|c| c.title.clone()).collect(),
            partial: self.sample.chapters.iter().any(|c| c.partial),
            output_blake3: fingerprint(output),
            sent_at: None,
        }
    }
}
