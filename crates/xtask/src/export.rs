//! `cargo xtask export <format>`: export the sample project (or another)
//! headlessly, through the same functions as the app's Export dialog
//! (`longhand_core::export`, `longhand_pdf`), and print the file's path, for
//! looking at what the writers make (`docs/design/import-export/export.md`).

use std::fs;
use std::path::{Path, PathBuf};

use longhand_core::{Project, Slug};
use longhand_core::export::{self, Contact, EpubOptions, Format, ManuscriptFont, ManuscriptOptions, PageSize};
use longhand_core::manuscript::{Book, BookOptions};
use longhand_core::scene::DocumentStatus;

use crate::{Result, sample_project};

#[derive(Debug, PartialEq)]
pub struct ExportArgs {
    format: Format,
    out: Option<PathBuf>,
    project: Option<PathBuf>,
    manuscript: Option<Slug>,
    /// A PDF in the manuscript layout, not a book.
    manuscript_pdf: bool,
    a5: bool,
    page: PageSize,
    font: ManuscriptFont,
    /// `None`: the project's `[export] include`.
    include: Option<DocumentStatus>,
}

impl ExportArgs {
    pub fn parse(args: &[String]) -> Result<Self> {
        let mut args = args.iter();
        let format = match args.next().map(String::as_str) {
            Some("md" | "markdown") => Format::Markdown,
            Some("docx") => Format::Docx,
            Some("odt") => Format::Odt,
            Some("epub") => Format::Epub,
            Some("pdf") => Format::Pdf,
            Some(other) => return Err(format!("unknown format {other:?}: docx, odt, epub, pdf or md").into()),
            None => return Err("export needs a format: docx, odt, epub, pdf or md".into()),
        };
        let mut parsed = Self {
            format,
            out: None,
            project: None,
            manuscript: None,
            manuscript_pdf: false,
            a5: false,
            page: PageSize::Letter,
            font: ManuscriptFont::Times,
            include: None,
        };
        while let Some(arg) = args.next() {
            let mut value = |name: &str| args.next().cloned().ok_or_else(|| format!("{name} needs a value"));
            match arg.as_str() {
                "--out" => parsed.out = Some(value("--out")?.into()),
                "--manuscript" => parsed.manuscript = Some(Slug::new(value("--manuscript")?)?),
                "--project" => parsed.project = Some(value("--project")?.into()),
                "--layout" => match value("--layout")?.as_str() {
                    "book" => parsed.manuscript_pdf = false,
                    "manuscript" => parsed.manuscript_pdf = true,
                    other => return Err(format!("--layout must be book or manuscript, not {other:?}").into()),
                },
                "--trim" => match value("--trim")?.as_str() {
                    "digest" => parsed.a5 = false,
                    "a5" => parsed.a5 = true,
                    other => return Err(format!("--trim must be digest or a5, not {other:?}").into()),
                },
                "--page" => match value("--page")?.as_str() {
                    "letter" => parsed.page = PageSize::Letter,
                    "a4" => parsed.page = PageSize::A4,
                    other => return Err(format!("--page must be letter or a4, not {other:?}").into()),
                },
                "--font" => match value("--font")?.as_str() {
                    "times" => parsed.font = ManuscriptFont::Times,
                    "courier" => parsed.font = ManuscriptFont::Courier,
                    other => return Err(format!("--font must be times or courier, not {other:?}").into()),
                },
                "--include" => {
                    let status = value("--include")?;
                    parsed.include = Some(match status.as_str() {
                        "all" => DocumentStatus::Idea,
                        other => toml::Value::String(other.into()).try_into().map_err(|_| {
                            format!("--include must be all, idea, outline, draft, revised or final, not {other:?}")
                        })?,
                    });
                }
                other => return Err(format!("unknown option {other}").into()),
            }
        }
        Ok(parsed)
    }
}

pub fn run(args: ExportArgs) -> Result<()> {
    let out = match args.out.clone() {
        Some(out) => out,
        None => std::env::temp_dir().join(format!("longhand-export-{}", std::process::id())),
    };
    fs::create_dir_all(&out)?;
    let out = out.canonicalize()?;
    let root = match &args.project {
        Some(dir) => dir.canonicalize()?,
        None => sample_project(&out.join("Harbour"))?,
    };
    let project = Project::open(&root)?;
    let min_status = args.include.or(project.manifest.export.include);
    let book = Book::from_project(&project, args.manuscript.as_ref(), &BookOptions { min_status })?;
    let path = out.join(format!("{}.{}", book.title.replace(['/', '\\'], "-"), args.format.extension()));
    let bytes = write(&args, &book, &project)?;
    export::write_file(&path, &bytes)?;
    eprintln!("{} chapters, {} words", book.chapters.len(), book.word_count());
    println!("{}", path.display());
    Ok(())
}

/// A contact block to fill a manuscript's cover.
fn sample_contact() -> Contact {
    Contact {
        legal_name: "Margaret K. Hale".into(),
        lines: vec!["14 Ropewalk Lane".into(), "Port Calder CA1 2BT".into(), "mkhale@example.com".into()],
    }
}

fn write(args: &ExportArgs, book: &Book, project: &Project) -> Result<Vec<u8>> {
    let manuscript = ManuscriptOptions {
        draft: false,
        include_images: false,
        contact: sample_contact(),
        page: args.page,
        font: args.font,
    };
    Ok(match args.format {
        Format::Markdown => export::markdown(book).into_bytes(),
        Format::Docx => export::docx(book, &manuscript)?,
        Format::Odt => export::odt(book, &manuscript)?,
        Format::Epub => export::epub(book, &EpubOptions { cover: cover(project, args.manuscript.as_ref())?, modified: None })?,
        Format::Pdf => {
            let layout = if args.manuscript_pdf {
                longhand_pdf::Layout::Manuscript(manuscript)
            } else {
                longhand_pdf::Layout::Book {
                    trim: if args.a5 { longhand_pdf::Trim::A5 } else { longhand_pdf::Trim::Digest },
                }
            };
            longhand_pdf::pdf(book, &layout)?
        }
    })
}

/// `[export] cover`, read, with its media type.
fn cover(project: &Project, id: Option<&Slug>) -> Result<Option<(Vec<u8>, String)>> {
    let Some(cover) = project.book_cover(id) else { return Ok(None) };
    let path = project.root().join(cover);
    let extension = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    let media_type = match extension.as_str() {
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "webp" => "image/webp",
        "gif" => "image/gif",
        _ => return Err(format!("{}: not a JPEG, PNG, WebP or GIF picture", path.display()).into()),
    };
    Ok(Some((fs::read(&path).map_err(|e| format!("{}: {e}", Path::new(cover).display()))?, media_type.into())))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn parses_export_arguments() {
        let parsed =
            ExportArgs::parse(&args(&["pdf", "--layout", "manuscript", "--page", "a4", "--include", "revised"]))
                .unwrap();
        assert_eq!(parsed.format, Format::Pdf);
        assert!(parsed.manuscript_pdf);
        assert_eq!(parsed.page, PageSize::A4);
        assert_eq!(parsed.include, Some(DocumentStatus::Revised));
        assert_eq!(ExportArgs::parse(&args(&["md", "--include", "all"])).unwrap().include, Some(DocumentStatus::Idea));
        assert!(ExportArgs::parse(&args(&["rtf"])).is_err());
        assert!(ExportArgs::parse(&args(&["docx", "--include", "done"])).is_err());
        assert!(ExportArgs::parse(&[]).is_err());
    }

    #[test]
    fn exports_the_sample_as_markdown() {
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("out");
        run(ExportArgs::parse(&args(&["md", "--out", out.to_str().unwrap()])).unwrap()).unwrap();
        let text = fs::read_to_string(out.join("Harbour.md")).unwrap();
        assert!(text.contains("Port Calder"), "{text}");
    }
}
