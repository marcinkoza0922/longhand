//! Our Typst [`World`]: the standard library, the bundled fonts, one main
//! source and no files. Nothing is read from disk or the network, so the
//! output depends only on the markup and the bundled fonts.

use std::sync::{LazyLock, OnceLock};

use longhand_core::num::LossyFrom;
use typst::diag::{FileError, FileResult, Severity, SourceDiagnostic};
use typst::foundations::{Bytes, Datetime, Duration};
use typst::syntax::{FileId, RootedPath, Source, VirtualPath, VirtualRoot};
use typst::text::{Font, FontBook};
use typst::utils::LazyHash;
use typst::{Library, LibraryExt, World, WorldExt};
use typst_layout::PagedDocument;

/// Courier Prime (OFL; `fonts/README.md`), for the manuscript layout.
const COURIER_PRIME: [&[u8]; 4] = [
    include_bytes!("../fonts/CourierPrime-Regular.ttf"),
    include_bytes!("../fonts/CourierPrime-Italic.ttf"),
    include_bytes!("../fonts/CourierPrime-Bold.ttf"),
    include_bytes!("../fonts/CourierPrime-BoldItalic.ttf"),
];

struct Fonts {
    book: LazyHash<FontBook>,
    fonts: Vec<Font>,
}

/// The bundled fonts, loaded once: Typst's own (Libertinus Serif, New
/// Computer Modern, DejaVu Sans Mono, as fallbacks too) and Courier Prime.
fn fonts() -> &'static Fonts {
    static FONTS: OnceLock<Fonts> = OnceLock::new();
    FONTS.get_or_init(|| {
        let fonts: Vec<Font> =
            typst_assets::fonts().chain(COURIER_PRIME).flat_map(|data| Font::iter(Bytes::new(data))).collect();
        Fonts { book: LazyHash::new(FontBook::from_fonts(&fonts)), fonts }
    })
}

fn library() -> &'static LazyHash<Library> {
    static LIBRARY: OnceLock<LazyHash<Library>> = OnceLock::new();
    LIBRARY.get_or_init(|| LazyHash::new(Library::default()))
}

pub(crate) fn available(family: &str) -> bool {
    fonts().book.contains_family(&family.to_lowercase())
}

/// The main file's id (interned once; ids are global in Typst).
static MAIN: LazyLock<FileId> = LazyLock::new(|| {
    RootedPath::new(VirtualRoot::Project, VirtualPath::new("main.typ").expect("a valid path")).intern()
});

struct LonghandWorld {
    main: Source,
}

impl World for LonghandWorld {
    fn library(&self) -> &LazyHash<Library> {
        library()
    }

    fn book(&self) -> &LazyHash<FontBook> {
        &fonts().book
    }

    fn main(&self) -> FileId {
        self.main.id()
    }

    fn source(&self, id: FileId) -> FileResult<Source> {
        if id == self.main.id() { Ok(self.main.clone()) } else { Err(not_found(id)) }
    }

    fn file(&self, id: FileId) -> FileResult<Bytes> {
        if id == self.main.id() { Ok(Bytes::from_string(self.main.text().to_owned())) } else { Err(not_found(id)) }
    }

    fn font(&self, index: usize) -> Option<Font> {
        fonts().fonts.get(index).cloned()
    }

    fn today(&self, offset: Option<Duration>) -> Option<Datetime> {
        let now = jiff::Timestamp::now();
        let date = match offset {
            None => now.to_zoned_datetime(jiff::tz::TimeZone::system()).date(),
            Some(offset) => {
                let seconds = offset.seconds();
                if !seconds.is_finite() || seconds.abs() > 86_400.0 {
                    return None;
                }
                let offset = jiff::tz::Offset::from_seconds(i32::lossy_from(seconds)).ok()?;
                now.to_zoned_datetime(jiff::tz::TimeZone::fixed(offset)).date()
            }
        };
        Datetime::from_ymd(date.year().into(), u8::try_from(date.month()).ok()?, u8::try_from(date.day()).ok()?)
    }
}

fn not_found(id: FileId) -> FileError {
    FileError::NotFound(id.get().vpath().get_with_slash().into())
}

/// Compile `markup` to pages. Warnings are dropped; errors come back as
/// readable text, one per line, with the markup's line where known.
pub(crate) fn compile(markup: String) -> Result<PagedDocument, String> {
    let world = LonghandWorld { main: Source::new(*MAIN, markup) };
    let result = typst::compile::<PagedDocument>(&world).output;
    // Typst memoizes through a global cache; drop what this export left,
    // so a long-running app doesn't keep a book's layout around.
    typst::comemo::evict(0);
    result.map_err(|errors| report(&world, &errors))
}

fn report(world: &LonghandWorld, errors: &[SourceDiagnostic]) -> String {
    let text = world.main.text();
    let mut lines = Vec::new();
    for error in errors.iter().filter(|e| e.severity == Severity::Error) {
        let mut line = error.message.to_string();
        if let Some(range) = world.range(error.span)
            && let Some(before) = text.get(..range.start.min(text.len()))
        {
            let number = before.matches('\n').count() + 1;
            let line_start = before.rfind('\n').map_or(0, |i| i + 1);
            let source_line = text.get(line_start..).unwrap_or("").lines().next().unwrap_or("").trim();
            let source_line: String = source_line.chars().take(100).collect();
            line = format!("line {number}: {line} (in `{source_line}`)");
        }
        for hint in &error.hints {
            line.push_str("; hint: ");
            line.push_str(&hint.v);
        }
        lines.push(line);
    }
    if lines.is_empty() { "Typst failed with no message".to_owned() } else { lines.join("\n") }
}
