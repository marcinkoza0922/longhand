//! Opt-in checks of exported files with real readers, when they're installed.
//! They're `#[ignore]`d, so `cargo nextest` stays fast; run them with
//! `cargo nextest run -p longhand-core --run-ignored all external_checks`.
//!
//! - DOCX and ODT: WordCraft (`wordcraft-cli`) validates the DOCX, reads
//!   both and renders their first pages; LibreOffice (`soffice`) converts
//!   both to PDF. Together they catch files that are well-formed but that a
//!   word processor rejects or lays out wrongly.
//! - EPUB: epubcheck (`epubcheck`, or `java -jar $EPUBCHECK_JAR`), the
//!   reference validator; and calibre's Check Book (`calibre-debug`).
//!
//! A check whose tool is missing says so on stderr and passes; set
//! `LONGHAND_REQUIRE_CHECKERS=1` to make it fail instead. Set
//! `LONGHAND_EXPORT_KEEP` to a folder to keep the files, PDFs and page
//! renders for a look.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use super::smf::{sample_book, sample_book_in_parts, sample_options};
use super::{EpubOptions, docx, epub, odt};

/// Whether `program` runs (with `--version`, or `--help` for tools without it).
fn installed(program: &str) -> bool {
    ["--version", "--help"].iter().any(|arg| Command::new(program).arg(arg).output().is_ok_and(|o| o.status.success()))
}

/// Note a missing tool, or fail if every checker is required.
fn missing(what: &str) {
    assert!(std::env::var_os("LONGHAND_REQUIRE_CHECKERS").is_none(), "{what} isn't installed");
    eprintln!("{what} isn't installed; skipping");
}

/// Where the files go: `LONGHAND_EXPORT_KEEP`, else the temp dir.
fn out_dir(temp: &Path) -> PathBuf {
    let out = std::env::var_os("LONGHAND_EXPORT_KEEP").map_or_else(|| temp.to_owned(), PathBuf::from);
    std::fs::create_dir_all(&out).unwrap();
    out
}

fn report(out: &Output) -> String {
    format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr))
}

/// The standard manuscripts, of the sample book and of it in parts, written
/// into `out`: a DOCX and an ODT of each.
fn manuscripts(out: &Path) -> [PathBuf; 4] {
    let (book, in_parts, options) = (sample_book(), sample_book_in_parts(), sample_options());
    let files = [
        ("manuscript-docx.docx", docx(&book, &options).unwrap()),
        ("manuscript-odt.odt", odt(&book, &options).unwrap()),
        ("parts-docx.docx", docx(&in_parts, &options).unwrap()),
        ("parts-odt.odt", odt(&in_parts, &options).unwrap()),
    ];
    files.map(|(name, bytes)| {
        let path = out.join(name);
        std::fs::write(&path, bytes).unwrap();
        path
    })
}

#[test]
#[ignore = "needs WordCraft (wordcraft-cli) installed"]
fn wordcraft_reads_both_manuscripts() {
    if !installed("wordcraft-cli") {
        return missing("WordCraft (wordcraft-cli)");
    }
    let temp = tempfile::tempdir().unwrap();
    let out = out_dir(temp.path());
    let [docx, odt, parts_docx, parts_odt] = manuscripts(&out);

    // `validate` checks a Word package; an ODT has none of its parts.
    for docx in [&docx, &parts_docx] {
        let validated = Command::new("wordcraft-cli").arg("validate").arg(docx).output().unwrap();
        assert!(validated.status.success() && report(&validated).contains("PASS"), "{}", report(&validated));
    }

    for path in [&docx, &odt, &parts_docx, &parts_odt] {
        let info = Command::new("wordcraft-cli").arg("info").arg(path).output().unwrap();
        assert!(info.status.success(), "{}: {}", path.display(), report(&info));
        let info: serde_json::Value = serde_json::from_slice(&info.stdout).unwrap();
        // The cover, then the text: a page of its own each.
        assert!(info["pages"].as_u64().is_some_and(|p| p >= 2), "{}: {info}", path.display());
        assert_eq!(info["properties"]["title"], sample_book().title.as_str(), "{}", path.display());
        for page in [1, 2] {
            let png = path.with_extension(format!("{}.page{page}.png", path.extension().unwrap().to_string_lossy()));
            let rendered = Command::new("wordcraft-cli")
                .arg("render")
                .arg(path)
                .arg(&png)
                .args(["--page", &page.to_string(), "--strict"])
                .output()
                .unwrap();
            assert!(rendered.status.success(), "{} page {page}: {}", path.display(), report(&rendered));
        }
    }
}

#[test]
#[ignore = "needs LibreOffice (soffice) installed"]
fn libreoffice_converts_both_manuscripts_to_pdf() {
    if !installed("soffice") {
        return missing("LibreOffice (soffice)");
    }
    let temp = tempfile::tempdir().unwrap();
    let out = out_dir(temp.path());
    for path in manuscripts(&out) {
        let converted = Command::new("soffice")
            .arg(format!("-env:UserInstallation=file://{}", temp.path().join("profile").display()))
            .args(["--headless", "--convert-to", "pdf", "--outdir"])
            .arg(&out)
            .arg(&path)
            .output()
            .unwrap();
        assert!(converted.status.success(), "{}: {}", path.display(), report(&converted));
        let pdf = path.with_extension("pdf");
        let pdf = std::fs::read(&pdf).unwrap_or_else(|e| panic!("{}: {e}", pdf.display()));
        assert!(pdf.starts_with(b"%PDF"), "{}", path.display());
    }
}

/// The sample book as an EPUB, with and without a cover, and in parts.
fn epubs(out: &Path) -> Vec<PathBuf> {
    let modified = Some(jiff::Timestamp::UNIX_EPOCH);
    let cases = [
        ("plain.epub", sample_book(), EpubOptions { cover: None, modified }),
        ("parts.epub", sample_book_in_parts(), EpubOptions { cover: None, modified }),
        ("cover.epub", sample_book(), EpubOptions { cover: Some((epub::tests::tiny_png(), "image/png".into())), modified }),
    ];
    cases
        .into_iter()
        .map(|(name, book, options)| {
            let path = out.join(name);
            std::fs::write(&path, epub(&book, &options).unwrap()).unwrap();
            path
        })
        .collect()
}

#[test]
#[ignore = "needs epubcheck (or EPUBCHECK_JAR)"]
fn epubcheck_accepts_it() {
    let command = || {
        if let Some(jar) = std::env::var_os("EPUBCHECK_JAR") {
            let mut c = Command::new("java");
            c.arg("-jar").arg(jar);
            Some(c)
        } else {
            installed("epubcheck").then(|| Command::new("epubcheck"))
        }
    };
    if command().is_none() {
        return missing("epubcheck (or EPUBCHECK_JAR)");
    }
    let temp = tempfile::tempdir().unwrap();
    for path in epubs(&out_dir(temp.path())) {
        let checked = command().unwrap().arg(&path).output().unwrap();
        let text = report(&checked);
        assert!(checked.status.success() && !text.contains("WARNING"), "{}:\n{text}", path.display());
    }
}

/// calibre's Check Book, run headless: one line per problem, then a count.
const CALIBRE_CHECK: &str = "
import sys
from calibre.ebooks.oeb.polish.container import get_container
from calibre.ebooks.oeb.polish.check.main import run_checks
problems = run_checks(get_container(sys.argv[-1], tweak_mode=True))
for p in problems: print(p.__class__.__name__, getattr(p, 'name', ''), getattr(p, 'line', ''), p.msg)
print(len(problems), 'problems')
";

#[test]
#[ignore = "needs calibre (calibre-debug) installed"]
fn calibre_check_book_finds_nothing() {
    if !installed("calibre-debug") {
        return missing("calibre (calibre-debug)");
    }
    let temp = tempfile::tempdir().unwrap();
    for path in epubs(&out_dir(temp.path())) {
        let checked = Command::new("calibre-debug").args(["-c", CALIBRE_CHECK, "--"]).arg(&path).output().unwrap();
        let text = report(&checked);
        assert!(checked.status.success() && text.lines().any(|l| l == "0 problems"), "{}:\n{text}", path.display());
    }
}
