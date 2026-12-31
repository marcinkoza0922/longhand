//! Tests for books in parts: each part's title on a page of its own, above
//! the chapters in the outline.
use longhand_core::manuscript::Division;

use super::*;

/// [`sample`] with its last two chapters in a part.
fn in_a_part() -> Book {
    let id = Slug::new("part-one").unwrap();
    let division = Division { id, title: "Part \"One\"".into(), level: 1, chapters: 1..3 };
    Book { divisions: vec![division], ..sample() }
}

#[test]
fn explicit_pages_follow_front_matter_and_reuse_an_eligible_recto() {
    use longhand_core::structure::Opening;
    use longhand_core::project::edition::{Edition, Matter};
    let dir = tempfile::tempdir().unwrap();
    let mut p = longhand_core::Project::create(dir.path(), "Pagination").unwrap();
    let id = p.new_document("New start", None, None, None, "First line.", |_| {}).unwrap();
    p.set_navigation(&id, Opening::Recto, false).unwrap();
    let book = Book::from_project(&p, None, &Default::default()).unwrap();
    for count in [1, 2] {
        let edition = Edition { recto: false, front: vec![Matter::Blank; count], ..Default::default() };
        let layout = Layout::Edition(Box::new(edition));
        let document = compile(&book, &layout).unwrap();
        let page = (0..document.pages().len()).find(|&i| page_text(&document, i).contains("First line.")).unwrap();
        assert_eq!(page, 2, "front matter pages {count}");
    }
}

#[test]
fn markup_puts_parts_above_the_chapters() {
    for layout in [book_layout(), Layout::Manuscript(manuscript_options())] {
        let source = typst_source(&in_a_part(), &layout);
        assert!(source.contains("#let lh-level = 2"), "{source}");
        let at = |s: &str| source.find(s).unwrap_or_else(|| panic!("missing {s} in {source}"));
        let part = at(r#"#lh-part(1, "Part \"One\"")"#);
        assert!(at(r#"#lh-chapter("Arrival")"#) < part && part < at(r#"#lh-chapter("The Log")"#));
        assert!(typst_source(&sample(), &layout).contains("#let lh-level = 1"));
    }
}

#[test]
fn a_part_has_a_page_of_its_own() {
    let document = compile(&in_a_part(), &book_layout()).unwrap();
    let texts: Vec<String> = (0..document.pages().len()).map(|p| page_text(&document, p)).collect();
    let part = texts.iter().position(|t| t == "Part \"One\"").expect("a page with only the title");
    assert_eq!(part % 2, 0, "on the right");
    assert_eq!(texts[part + 1], "", "a blank verso");
    assert!(texts[part + 2].starts_with("The Log"), "{}", texts[part + 2]);

    let document = compile(&in_a_part(), &Layout::Manuscript(manuscript_options())).unwrap();
    let texts: Vec<String> = (0..document.pages().len()).map(|p| page_text(&document, p)).collect();
    let part = texts.iter().position(|t| t.ends_with("Part \"One\"")).expect("a page ending with the title");
    assert!(texts[part].starts_with("Hale / HARBOUR / "), "{}", texts[part]);
    assert!(texts[part + 1].contains("The Log"), "{}", texts[part + 1]);
    let mut lines = Vec::new();
    baselines(&document.pages()[part].frame, Point::zero(), &mut lines);
    let title = lines.iter().find(|(_, t)| t.starts_with("Part")).expect("the part's title");
    assert!((title.0 / 72.0 - 5.5).abs() < 0.5, "title at {} in", title.0 / 72.0);
}
