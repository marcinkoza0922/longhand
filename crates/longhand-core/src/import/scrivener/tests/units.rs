//! Scrivener import tests of the small pieces on their own: the status
//! table, safe and unique file names, and counting comments.
use super::*;
use crate::import::scrivener::importer::documents::count_comments;
use crate::filename::safe_name;
use crate::import::scrivener::names::{NOTES, Names, RESEARCH};

#[test]
fn status_table() {
    for (name, status) in [
        ("To Do", DocumentStatus::Idea),
        ("idea", DocumentStatus::Idea),
        ("OUTLINE", DocumentStatus::Outline),
        ("In Progress", DocumentStatus::Draft),
        ("First Draft", DocumentStatus::Draft),
        ("Revised Draft", DocumentStatus::Revised),
        ("Final Draft", DocumentStatus::Final),
        (" Done ", DocumentStatus::Final),
    ] {
        assert_eq!(map_status(name), Some(status), "{name}");
    }
    assert_eq!(map_status("Needs Work"), None);
    assert_eq!(map_status("No Status"), None);
}

#[test]
fn safe_file_names() {
    assert_eq!(safe_name("Ships/Boats: a list"), "Ships-Boats- a list");
    assert_eq!(safe_name("  .hidden.  "), "hidden");
    assert_eq!(safe_name("a\tb\nc"), "a-b-c");
    assert_eq!(safe_name("CON"), "CON_");
    assert_eq!(safe_name("com1"), "com1_");
    assert_eq!(safe_name("Comet"), "Comet");
    assert_eq!(safe_name("..."), "Untitled");
    assert_eq!(safe_name(&"x".repeat(300)).len(), 100);
    assert_eq!(safe_name("Café “Noir”"), "Café “Noir”");
}

#[test]
fn long_names_fit_in_a_file_system() {
    for title in ["港".repeat(90), "é".repeat(300), "a港".repeat(80), "🌊".repeat(90)] {
        let name = safe_name(&title);
        assert!(title.starts_with(&name) && name.chars().count() >= 45, "{name}");
        // With a number, the longest extension, and what an atomic write
        // adds to its temporary file's name.
        assert!(name.len() + " 1000".len() + ".abcdefghijklmnop".len() + 32 <= 255, "{} bytes", name.len());
    }
}

#[test]
fn names_are_unique_case_insensitively() {
    let mut names = Names::default();
    assert_eq!(names.file(NOTES, Path::new(""), "A", ".md"), Path::new("A.md"));
    assert_eq!(names.file(NOTES, Path::new(""), "a", ".md"), Path::new("a 2.md"));
    // Another space: no clash.
    assert_eq!(names.file(RESEARCH, Path::new(""), "A", ".md"), Path::new("A.md"));
    assert_eq!(names.dir(Path::new(""), "A"), Path::new("A"));
    assert_eq!(names.dir(Path::new(""), "A"), Path::new("A 2"));
    assert_eq!(names.file(RESEARCH, Path::new("A"), "x", ""), Path::new("A/x"));
}

#[test]
fn counting_comments_beside_a_document() {
    let scrivener_3 =
        br#"<Comments><Comment ID="1"/><Comment ID="2" Footnote="Yes"/><Comment ID="3" Footnote="No"/></Comments>"#;
    assert_eq!(count_comments(scrivener_3), Some((2, 1)));
    let scrivener_2 = br#"<Links><CommentsAndFootnotes><Comment IsFootnote="Yes"/></CommentsAndFootnotes></Links>"#;
    assert_eq!(count_comments(scrivener_2), Some((0, 1)));
    assert_eq!(count_comments(b"not xml <"), None);
}
