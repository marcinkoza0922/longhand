//! Imports: `import_rtf`, `import_docx`, `import_odt`, `import_markdown` (with the split
//! into chapters and scenes) and `import_scrivener`.

use std::fs;
use std::io::{Cursor, Write as _};

use longhand_core::import::split::{self, ChapterRule, SourceDoc, SplitRules};
use longhand_core::import::{ImportPlan, docx, odt, rtf, scrivener};
use longhand_core::{Slug, manuscript};
use zip::write::SimpleFileOptions;

use crate::input::{Input, SEPARATOR};

pub fn from_rtf(data: &[u8]) {
    let converted = rtf::to_markdown(data);
    manuscript::parse(&converted.markdown);
    rtf::decode_text(data);
}

/// Input: `document.xml`, `styles.xml`, `footnotes.xml` and `endnotes.xml`,
/// separated; or a whole DOCX file.
pub fn from_docx(data: &[u8]) {
    let names = ["word/document.xml", "word/styles.xml", "word/footnotes.xml", "word/endnotes.xml"];
    if let Some(doc) = office(data, &names, docx::read) {
        split_up(&doc, &split::guess_rules(&doc));
    }
}

const ODT_PARTS: &[&str] = &["content.xml", "styles.xml"];

/// Input: `content.xml` and optional `styles.xml`, separated; or a whole ODT file.
pub fn from_odt(data: &[u8]) {
    if let Some(doc) = office(data, ODT_PARTS, odt::read) {
        split_up(&doc, &split::guess_rules(&doc));
    }
}

fn office(data: &[u8], names: &[&str], read: fn(&[u8]) -> longhand_core::Result<SourceDoc>) -> Option<SourceDoc> {
    if data.starts_with(b"PK") {
        read(data).ok()
    } else {
        read(&package(Input::new(data).text()?, names)).ok()
    }
}

/// Input: the rules (4 bytes), a chapter pattern and the manuscript,
/// separated.
pub fn from_markdown(data: &[u8]) {
    let mut input = Input::new(data);
    let rule = input.choice(4);
    let flags = [input.flag(), input.flag(), input.flag()];
    let Some(text) = input.text() else { return };
    let (pattern, text) = text.split_once(SEPARATOR).unwrap_or(("Chapter #", text));
    let doc = split::read_markdown(text);
    let [scene_at_breaks, scene_at_headings, scene_at_page_breaks] = flags;
    let chapter = match rule {
        0 => return split_up(&doc, &split::guess_rules(&doc)),
        1 => ChapterRule::Heading(1),
        2 => ChapterRule::Heading(2),
        _ => ChapterRule::Pattern(pattern.to_owned()),
    };
    for parts in [true, false] {
        let chapter = chapter.clone();
        split_up(&doc, &SplitRules { chapter, scene_at_breaks, scene_at_headings, scene_at_page_breaks, parts });
    }
}

/// Input: a `.scrivx` file and, separated, a document of it as RTF.
pub fn from_scrivener(data: &[u8]) {
    let at = data.windows(SEPARATOR.len()).position(|w| w == SEPARATOR.as_bytes());
    let (binder, document) = at.and_then(|at| data.split_at_checked(at)).unwrap_or((data, b""));
    let document = document.strip_prefix(SEPARATOR.as_bytes()).unwrap_or(document);
    let dir = tempfile::tempdir().expect("a temporary folder");
    let scriv = dir.path().join("Fuzz.scriv");
    // The ids of the fixtures' first documents, in both file layouts.
    let new = scriv.join("Files/Data/A0000000-0000-4000-8000-000000000003");
    let old = scriv.join("Files/Docs");
    for folder in [&new, &old] {
        fs::create_dir_all(folder).expect("a temporary folder is writable");
    }
    for file in [scriv.join("Fuzz.scrivx"), new.join("content.rtf"), old.join("4.rtf"), old.join("4_notes.rtf")] {
        let contents = if file.extension().is_some_and(|e| e == "scrivx") { binder } else { document };
        fs::write(file, contents).expect("a temporary folder is writable");
    }
    if let Ok(plan) = scrivener::plan(&scriv) {
        usable(&plan);
        for file in &plan.research {
            assert!(file.source.starts_with(&scriv), "{:?} is outside the project", file.source);
        }
    }
}

fn split_up(doc: &SourceDoc, rules: &SplitRules) {
    let plan = split::split(doc, rules);
    assert!(plan.warnings.starts_with(&doc.warnings));
    usable(&plan);
    for chapter in &plan.chapters {
        assert!(!chapter.scenes.is_empty(), "chapters without scenes are dropped: {:?}", chapter.title);
    }
}

/// What `import::apply` does with a plan won't go wrong.
fn usable(plan: &ImportPlan) {
    plan.word_count();
    let mut after = 0;
    for section in &plan.sections {
        let inside = section.chapters.start < section.chapters.end && section.chapters.end <= plan.chapters.len();
        assert!(inside, "{section:?} isn't of the plan's {} chapters", plan.chapters.len());
        assert!(section.chapters.start >= after, "{section:?} overlaps the one before it");
        after = section.chapters.end;
    }
    for chapter in &plan.chapters {
        for title in chapter.scenes.iter().map(|s| &s.title).chain([&chapter.title]) {
            if let Some(id) = Slug::from_title(title) {
                assert!(Slug::new(id.as_str()).is_ok(), "{title:?} gives the id {id:?}, which isn't valid");
            }
        }
        for scene in &chapter.scenes {
            manuscript::parse(&scene.prose);
        }
    }
    for path in plan.notes.iter().map(|n| &n.path).chain(plan.research.iter().map(|f| &f.dest)) {
        let inside = path.components().all(|c| matches!(c, std::path::Component::Normal(_)));
        assert!(inside, "{path:?} leads outside its folder");
    }
}

fn package(parts: &str, names: &[&str]) -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    for (&name, xml) in names.iter().zip(parts.split(SEPARATOR)) {
        zip.start_file(name, options).expect("writing to memory");
        zip.write_all(xml.as_bytes()).expect("writing to memory");
    }
    zip.finish().expect("writing to memory").into_inner()
}

#[test]
fn odt_seeds_reach_the_splitter() {
    for seed in crate::seeds::odt() {
        let doc = office(&seed, ODT_PARTS, odt::read).expect("readable ODT seed");
        if seed.starts_with(b"PK") {
            continue;
        }
        assert!(!doc.blocks.is_empty());
        assert_eq!(doc.footnotes["1"], "Why?");
    }
}
