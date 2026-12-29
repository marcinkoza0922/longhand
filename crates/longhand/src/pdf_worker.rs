//! One PDFium request per child process. The editor never loads native PDF code.
use anyhow::{Context as _, Result, ensure};
use pdfium_render::prelude::{PdfDocument, PdfRenderConfig, Pdfium};
use std::{env, fs, io::Write as _, path::Path};

const LIBRARY: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/pdfium.bin"));
pub(crate) fn supported() -> bool {
    !LIBRARY.is_empty()
}

pub(crate) fn licenses() {
    let notices = include_bytes!(concat!(env!("OUT_DIR"), "/pdfium-notices.txt"));
    if let Err(e) = std::io::stdout().lock().write_all(notices) {
        eprintln!("Couldn’t print PDFium notices: {e}");
    }
}

#[derive(Clone, Copy, serde::Serialize, serde::Deserialize)]
pub(crate) enum Request {
    Count,
    Render(usize),
    Outline,
    Text(usize),
    Search,
}

impl Request {
    pub(crate) fn limit(self) -> usize {
        match self {
            Self::Count => 32,
            Self::Render(_) => 2048 * 2048 * 4 + 8,
            Self::Outline => 4 * 1024 * 1024,
            Self::Text(_) => 1024 * 1024,
            Self::Search => 8 * 1024 * 1024,
        }
    }
}

// Tests launch their own executable too, through the Rust harness.
#[cfg(test)]
#[test]
#[ignore = "only launched by the PDF reader"]
fn child() {
    run();
}

pub(crate) fn run() {
    if env::var_os("LONGHAND_PDF_REQUEST").is_none() {
        return;
    }
    if let Err(e) = process() {
        // A missing response also signals failure if the temporary directory filled up.
        fs::File::create_new("error")
            .and_then(|mut f| write!(f, "{e}"))
            .ok();
    }
}

fn process() -> Result<()> {
    let request: Request = serde_json::from_str(&env::var("LONGHAND_PDF_REQUEST")?)?;
    let input = env::var_os("LONGHAND_PDF_INPUT").context("Missing PDF file.")?;
    limits()?;
    // Only load bytes built into this executable. Never search the project or PATH.
    // The parent removes the enclosing directory after exit, even for a locked DLL.
    let private = tempfile::tempdir_in(env::current_dir()?)?;
    let library = private.path().join(Pdfium::pdfium_platform_library_name());
    fs::write(&library, LIBRARY)?;
    let bindings =
        Pdfium::bind_to_library(&library).context("Couldn’t load the bundled PDF reader.")?;
    let pdfium = Pdfium::new(bindings);
    let document = pdfium
        .load_pdf_from_file(Path::new(&input), None)
        .context("Couldn’t open the PDF. It may be locked or damaged.")?;
    let data = read(&document, request)?;
    ensure!(
        data.len() <= request.limit(),
        "PDF output exceeds the reader limit."
    );
    fs::File::create_new("result")?.write_all(&data)?;
    Ok(())
}

#[cfg(unix)]
fn limits() -> Result<()> {
    use rustix::process::{Resource, Rlimit, getrlimit, setrlimit};
    let cap = |resource, limit: u64| {
        let old = getrlimit(resource);
        let max = old.maximum.unwrap_or(limit).min(limit);
        setrlimit(
            resource,
            Rlimit {
                current: Some(old.current.unwrap_or(max).min(max)),
                maximum: Some(max),
            },
        )
    };
    cap(Resource::Cpu, 8)?;
    cap(Resource::Core, 0)?;
    cap(Resource::Fsize, 32 * 1024 * 1024)?;
    #[cfg(target_os = "linux")]
    cap(Resource::As, 512 * 1024 * 1024)?;
    Ok(())
}

#[cfg(not(unix))]
fn limits() -> Result<()> {
    Ok(())
}

fn read(doc: &PdfDocument<'_>, request: Request) -> Result<Vec<u8>> {
    let pages = doc.pages();
    let count = pages.len();
    ensure!((1..=1_000_000).contains(&count), "Invalid PDF page count.");
    match request {
        Request::Count => Ok(count.to_string().into_bytes()),
        Request::Render(n) => {
            let page = pages.get(i32::try_from(n)? - 1)?;
            let (w, h) = (page.width().value, page.height().value);
            ensure!(
                w.is_finite() && h.is_finite() && w > 0. && h > 0.,
                "Invalid PDF page dimensions."
            );
            let config = PdfRenderConfig::new()
                .set_maximum_width(2048)
                .set_maximum_height(2048);
            let config = if w > h {
                config.set_target_width(2048)
            } else {
                config.set_target_height(2048)
            };
            let bitmap = page.render_with_config(&config)?;
            let mut bytes = Vec::new();
            for size in [bitmap.width(), bitmap.height()] {
                ensure!((1..=2048).contains(&size), "Invalid bitmap dimensions.");
                bytes.extend(size.to_le_bytes());
            }
            bytes.extend(bitmap.as_rgba_bytes());
            Ok(bytes)
        }
        Request::Outline => {
            let mut rows = Vec::new();
            for (i, bookmark) in doc.bookmarks().iter().enumerate() {
                ensure!(i < 5000, "This outline exceeds 5,000 entries.");
                let index = bookmark
                    .destination()
                    .and_then(|d| d.page_index().ok())
                    .or_else(|| {
                        let action = bookmark.action()?;
                        action
                            .as_local_destination_action()?
                            .destination()
                            .ok()?
                            .page_index()
                            .ok()
                    });
                if let (Some(index), Some(title)) = (index, bookmark.title())
                    && (0..count).contains(&index)
                    && !title.trim().is_empty()
                {
                    rows.push((
                        index + 1,
                        title.trim().chars().take(180).collect::<String>(),
                    ));
                }
            }
            ensure!(!rows.is_empty(), "No page destinations in this outline.");
            Ok(serde_json::to_vec(&rows)?)
        }
        Request::Text(n) => {
            let text = pages.get(i32::try_from(n)? - 1)?.text()?.all();
            ensure!(!text.trim().is_empty(), "No selectable text. Try OCR page…");
            Ok(text.into_bytes())
        }
        Request::Search => {
            let mut bytes = Vec::new();
            for index in 0..count {
                let text = pages.get(index)?.text()?.all();
                ensure!(
                    bytes.len() + text.len() < request.limit(),
                    "Search exceeds 8 MiB of PDF text."
                );
                bytes.extend(text.bytes().map(|b| if b == 12 { b' ' } else { b }));
                bytes.push(12);
            }
            Ok(bytes)
        }
    }
}
