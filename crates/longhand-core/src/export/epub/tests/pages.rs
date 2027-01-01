//! EPUB tests for the pages: navigation, the title page, chapter prose,
//! footnotes as endnotes, and unique ids.
use std::collections::HashSet;

use super::*;

#[test]
fn hidden_chapters_stay_in_the_spine_and_keep_their_page_breaks() {
    use crate::structure::Opening;
    let dir = tempfile::tempdir().unwrap();
    let mut p = crate::Project::create(dir.path(), "Navigation").unwrap();
    let id = p.new_document("Hidden", None, None, None, "Still here.", |_| {}).unwrap();
    p.set_navigation(&id, Opening::Recto, false).unwrap();
    let book = Book::from_project(&p, None, &Default::default()).unwrap();
    let files = files(&write(&book, &options()).unwrap());
    assert!(!files["OEBPS/nav.xhtml"].contains("Hidden"));
    assert!(!files["OEBPS/toc.ncx"].contains("Hidden"));
    let page = files.iter().find(|(_, text)| text.contains("Still here.")).unwrap();
    assert!(page.1.contains("page-start"));
    let href = page.0.strip_prefix("OEBPS/").unwrap();
    let package = files.values().find(|text| text.contains("<spine")).unwrap();
    let opf = parse(package);
    let item = find(&opf, OPF_NS, "item").into_iter().find(|n| n.attribute("href") == Some(href)).unwrap();
    assert!(find(&opf, OPF_NS, "itemref").iter().any(|n| n.attribute("idref") == item.attribute("id")));
}

#[test]
fn reveal_at_a_document_boundary_requests_a_page_break() {
    use crate::structure::{CollationHint, Opening};
    let dir = tempfile::tempdir().unwrap();
    let mut p = crate::Project::create(dir.path(), "Navigation").unwrap();
    let chapter = p.new_folder("Chapter", None, None, Some(CollationHint::Chapter)).unwrap();
    p.new_document("Setup", Some(&chapter), None, None, "Question.", |_| {}).unwrap();
    let id = p.new_document("Reveal", Some(&chapter), None, None, "Answer.", |_| {}).unwrap();
    p.set_navigation(&id, Opening::RevealAfterPageTurn, true).unwrap();
    let book = Book::from_project(&p, None, &Default::default()).unwrap();
    let files = files(&write(&book, &options()).unwrap());
    let page = files.values().find(|text| text.contains("Answer.")).unwrap();
    assert!(page.contains("<div class=\"page-start\"></div>\n<p>Answer.</p>"), "{page}");
}

#[test]
fn navigation_lists_the_chapters() {
    let files = files(&write(&sample_book(), &options()).unwrap());
    let doc = parse(&files["OEBPS/nav.xhtml"]);
    let navs = find(&doc, XHTML_NS, "nav");
    let toc = navs.iter().find(|n| epub_type(n) == Some("toc")).unwrap();
    let links: Vec<_> = toc.descendants().filter(|n| n.has_tag_name((XHTML_NS, "a"))).collect();
    let hrefs: Vec<&str> = links.iter().map(|a| a.attribute("href").unwrap()).collect();
    assert_eq!(hrefs, ["chapter-1.xhtml", "chapter-2.xhtml"]);
    assert_eq!(texts(&links), ["Arrival & <Departure>", "Chapter 2"]);

    let landmarks = navs.iter().find(|n| epub_type(n) == Some("landmarks")).unwrap();
    let kinds: Vec<_> = landmarks.descendants().filter_map(|a| epub_type(&a)).collect();
    assert_eq!(kinds, ["landmarks", "titlepage", "toc", "bodymatter"]);

    let ncx = parse(&files["OEBPS/toc.ncx"]);
    let uid = find(&ncx, NCX_NS, "meta").into_iter().find(|m| m.attribute("name") == Some("dtb:uid")).unwrap();
    assert_eq!(uid.attribute("content"), Some("urn:uuid:6f1c1a8e-2b7d-4a3c-9e5f-0123456789ab"));
    let points = find(&ncx, NCX_NS, "navPoint");
    assert_eq!(texts(&points), ["Arrival & <Departure>", "Chapter 2"]);
    let order: Vec<_> = points.iter().map(|p| p.attribute("playOrder").unwrap()).collect();
    assert_eq!(order, ["1", "2"]);
    let sources: Vec<_> =
        find(&ncx, NCX_NS, "content").iter().map(|c| c.attribute("src").unwrap().to_owned()).collect();
    assert_eq!(sources, ["chapter-1.xhtml", "chapter-2.xhtml"]);
}

#[test]
fn a_book_without_chapters_is_still_valid() {
    let book = Book {
        chapters: Vec::new(),
        notes: Vec::new(),
        title: String::new(),
        language: String::new(),
        ..sample_book()
    };
    let files = files(&write(&book, &options()).unwrap());
    let opf = parse(&files["OEBPS/content.opf"]);
    assert_eq!(texts(&find(&opf, DC_NS, "title")), ["Untitled"]);
    assert_eq!(texts(&find(&opf, DC_NS, "language")), ["und"]);
    let nav = parse(&files["OEBPS/nav.xhtml"]);
    let hrefs: Vec<_> = find(&nav, XHTML_NS, "a").iter().map(|a| a.attribute("href").unwrap().to_owned()).collect();
    assert_eq!(hrefs, ["title.xhtml", "title.xhtml", "nav.xhtml#toc"]);
    let ncx = parse(&files["OEBPS/toc.ncx"]);
    assert_eq!(find(&ncx, NCX_NS, "navPoint").len(), 1);
}

#[test]
fn title_page() {
    let files = files(&write(&sample_book(), &options()).unwrap());
    let doc = parse(&files["OEBPS/title.xhtml"]);
    assert_eq!(texts(&find(&doc, XHTML_NS, "h1")), ["Harbour <Lights> & Co"]);
    assert_eq!(texts(&find(&doc, XHTML_NS, "p")), ["M. K. Hale"]);
    assert_eq!(texts(&find(&doc, XHTML_NS, "title")), ["Harbour <Lights> & Co"]);
}

#[test]
fn chapter_prose() {
    let files = files(&write(&sample_book(), &options()).unwrap());
    let page = &files["OEBPS/chapter-1.xhtml"];
    let doc = parse(page);
    let body = find(&doc, XHTML_NS, "body")[0];
    assert_eq!(epub_type(&body), Some("bodymatter"));
    assert_eq!(texts(&find(&doc, XHTML_NS, "title")), ["Arrival & <Departure>"]);
    assert_eq!(texts(&find(&doc, XHTML_NS, "h1")), ["Arrival & <Departure>"]);
    assert_eq!(texts(&find(&doc, XHTML_NS, "h2")), ["The Letter"]);
    assert_eq!(texts(&find(&doc, XHTML_NS, "h6")), ["Too deep"], "levels are clamped to 6");

    let quote = find(&doc, XHTML_NS, "blockquote");
    let quotes: Vec<String> = texts(&quote).iter().map(|t| t.trim().to_owned()).collect();
    assert_eq!(quotes, ["All the sea's a stage.— Anon", "Quoted note"], "the epigraph, and one in a note");
    assert_eq!(find(&doc, XHTML_NS, "br").len(), 1 + 2, "a line break, and the raw table's two");
    assert_eq!(texts(&find(&doc, XHTML_NS, "em")), ["Mara", "still", "real"]);
    assert_eq!(texts(&find(&doc, XHTML_NS, "strong")), ["very still"]);
    let small_caps: Vec<_> =
        find(&doc, XHTML_NS, "span").into_iter().filter(|s| s.attribute("class") == Some("smallcaps")).collect();
    assert_eq!(texts(&small_caps), ["The End"]);
    let centered: Vec<_> =
        find(&doc, XHTML_NS, "div").into_iter().filter(|s| s.attribute("class") == Some("centered")).collect();
    assert_eq!(texts(&centered).iter().map(|t| t.trim()).collect::<Vec<_>>(), ["The End"]);

    // Text and raw syntax arrive as text, never as markup.
    assert!(page.contains("&amp; &quot;quiet&quot; &lt;here&gt;."));
    assert!(page.contains("It read: &lt;b&gt;{raw}&lt;/b&gt;"));
    assert!(find(&doc, XHTML_NS, "b").is_empty());
    let raw: Vec<_> = find(&doc, XHTML_NS, "p").into_iter().filter(|p| p.attribute("class") == Some("raw")).collect();
    assert_eq!(texts(&raw), ["| a | b ||---|---|| <1> | 2 |"]);

    // The written scene break and the one between scenes, but none for
    // the empty scene.
    let breaks: Vec<_> =
        find(&doc, XHTML_NS, "p").into_iter().filter(|p| p.attribute("class") == Some("break")).collect();
    assert_eq!(texts(&breaks), ["~ ❦ ~", "~ ❦ ~"]);
    assert!(breaks.iter().all(|b| b.attribute("role") == Some("separator")));

    // A chapter without a title has no heading, only a document title.
    let two = parse(&files["OEBPS/chapter-2.xhtml"]);
    assert!(find(&two, XHTML_NS, "h1").is_empty());
    assert_eq!(texts(&find(&two, XHTML_NS, "title")), ["Chapter 2"]);
}

#[test]
fn footnotes_are_endnotes_linked_both_ways() {
    let files = files(&write(&sample_book(), &options()).unwrap());
    for (name, expected_notes) in [("OEBPS/chapter-1.xhtml", vec![1, 2]), ("OEBPS/chapter-2.xhtml", vec![3])] {
        let doc = parse(&files[name]);
        let ids: HashSet<&str> = doc.descendants().filter_map(|n| n.attribute("id")).collect();

        let refs: Vec<_> = find(&doc, XHTML_NS, "a").into_iter().filter(|a| epub_type(a) == Some("noteref")).collect();
        for r in &refs {
            let target = r.attribute("href").unwrap().strip_prefix('#').unwrap();
            assert!(ids.contains(target), "{name}: {target} exists");
            assert_eq!(r.parent().unwrap().tag_name().name(), "sup");
        }

        let section = doc.descendants().find(|n| epub_type(n) == Some("endnotes")).unwrap();
        assert_eq!(section.attribute("role"), Some("doc-endnotes"));
        let asides: Vec<_> = section.children().filter(|n| n.has_tag_name((XHTML_NS, "aside"))).collect();
        let numbers: Vec<usize> =
            asides.iter().map(|a| a.attribute("id").unwrap().strip_prefix("fn").unwrap().parse().unwrap()).collect();
        assert_eq!(numbers, expected_notes);
        for aside in &asides {
            assert_eq!(epub_type(aside), Some("footnote"));
            let back = aside.descendants().find(|n| n.attribute("role") == Some("doc-backlink")).unwrap();
            let target = back.attribute("href").unwrap().strip_prefix('#').unwrap();
            assert!(ids.contains(target), "{name}: back link {target} exists");
            let n = aside.attribute("id").unwrap().strip_prefix("fn").unwrap();
            assert_eq!(target, format!("fnref{n}"));
        }
    }

    let one = parse(&files["OEBPS/chapter-1.xhtml"]);
    let notes = one.descendants().find(|n| epub_type(n) == Some("endnotes")).unwrap();
    let text: String = notes.descendants().filter(|d| d.is_text()).filter_map(|d| d.text()).collect();
    assert!(text.contains("1. A real ship."), "{text}");
    assert!(text.contains("Quoted note") && text.contains("Second <para>."), "{text}");
    assert_eq!(notes.descendants().filter(|n| n.has_tag_name((XHTML_NS, "blockquote"))).count(), 1);

    // Note 3 is referenced twice: the ids stay unique, and the note's
    // own reference to note 1 is shown but not linked.
    let two = &files["OEBPS/chapter-2.xhtml"];
    assert!(two.contains("id=\"fnref3\"") && two.contains("id=\"fnref3-2\""));
    assert!(two.contains("Twice referenced<sup>1</sup>"));
}

#[test]
fn ids_are_unique_in_every_page() {
    let options = EpubOptions { cover: Some((vec![1], "image/jpeg".into())), ..options() };
    let files = files(&write(&sample_book(), &options).unwrap());
    for (name, text) in &files {
        if name.ends_with(".xhtml") || name.ends_with(".opf") || name.ends_with(".ncx") {
            let doc = parse(text);
            let ids: Vec<&str> = doc.descendants().filter_map(|n| n.attribute("id")).collect();
            let unique: HashSet<_> = ids.iter().collect();
            assert_eq!(unique.len(), ids.len(), "{name}: {ids:?}");
        }
    }
}

#[test]
fn notes_with_odd_placement_are_never_lost() {
    let mut book = sample_book();
    // Note 3 claims a chapter the book doesn't have; note 1 is referenced
    // in chapter 1 but claims chapter 2; a reference to note 9 has no note.
    book.notes[2].chapter = 7;
    book.notes[0].chapter = 1;
    book.chapters[1].scenes[0].blocks.push(para(vec![text("Dangling"), Inline::Note(9)]));
    let files = files(&write(&book, &options()).unwrap());
    let one = &files["OEBPS/chapter-1.xhtml"];
    let two = &files["OEBPS/chapter-2.xhtml"];
    assert!(one.contains("href=\"chapter-2.xhtml#fn1\" id=\"fnref1\""), "{one}");
    assert!(
        two.contains("<a role=\"doc-backlink\" class=\"backlink\" href=\"chapter-1.xhtml#fnref1\">1.</a>"),
        "{two}"
    );
    assert!(two.contains("id=\"fn3\""));
    assert!(two.contains("Dangling<sup>9</sup>"));
    parse(one);
    parse(two);
}

/// Two parts, the second in a book of its own level, after a chapter in
/// neither: `(depth, title, href)` of every entry of the contents.
#[test]
fn parts_have_pages_and_hold_their_chapters_in_the_contents() {
    use crate::manuscript::Division;
    let mut book = sample_book();
    let more: Vec<_> = (book.chapters.iter().cloned().cycle().skip(1)).take(4).collect();
    book.chapters = more.into_iter().zip(["Prologue", "One", "Two", "Three"]).map(|(mut chapter, title)| {
        chapter.title = title.into();
        chapter
    }).collect();
    let division = |id: &str, title: &str, level, chapters| Division {
        id: Slug::new(id).unwrap(),
        title: title.into(),
        level,
        chapters,
    };
    book.divisions = vec![
        division("a", "Part <A>", 2, 1..2),
        division("b", "Book B", 1, 2..4),
        division("c", "Part C", 2, 2..3),
    ];
    let files = files(&write(&book, &options()).unwrap());
    let expected = [
        (0, "Prologue", "chapter-1.xhtml"),
        (0, "Part <A>", "part-1.xhtml"),
        (1, "One", "chapter-2.xhtml"),
        (0, "Book B", "part-2.xhtml"),
        (1, "Part C", "part-3.xhtml"),
        (2, "Two", "chapter-3.xhtml"),
        (1, "Three", "chapter-4.xhtml"),
    ];

    let nav = parse(&files["OEBPS/nav.xhtml"]);
    let toc = find(&nav, XHTML_NS, "nav").into_iter().find(|n| epub_type(n) == Some("toc")).unwrap();
    let entries: Vec<_> = (toc.descendants().filter(|n| n.has_tag_name((XHTML_NS, "a"))))
        .map(|a| {
            let depth = a.ancestors().filter(|n| n.has_tag_name((XHTML_NS, "ol"))).count() - 1;
            (depth, a.text().unwrap(), a.attribute("href").unwrap())
        })
        .collect();
    assert_eq!(entries, expected);

    let ncx = parse(&files["OEBPS/toc.ncx"]);
    let points = find(&ncx, NCX_NS, "navPoint");
    let entries: Vec<_> = (points.iter())
        .map(|p| {
            let depth = p.ancestors().skip(1).filter(|n| n.has_tag_name((NCX_NS, "navPoint"))).count();
            let child = |name: &str| p.children().find(|n| n.has_tag_name((NCX_NS, name))).unwrap();
            let title = child("navLabel").descendants().find_map(|n| n.text()).unwrap();
            (depth, title, child("content").attribute("src").unwrap())
        })
        .collect();
    assert_eq!(entries, expected);
    let order: Vec<_> = points.iter().map(|p| p.attribute("playOrder").unwrap().to_owned()).collect();
    assert_eq!(order, (1..=7).map(|n| n.to_string()).collect::<Vec<_>>());
    let depth = find(&ncx, NCX_NS, "meta").into_iter().find(|m| m.attribute("name") == Some("dtb:depth")).unwrap();
    assert_eq!(depth.attribute("content"), Some("3"));

    let opf = parse(&files["OEBPS/content.opf"]);
    let spine: Vec<_> = find(&opf, OPF_NS, "itemref").iter().map(|i| i.attribute("idref").unwrap().to_owned()).collect();
    assert_eq!(
        spine,
        ["title-page", "chapter-1", "part-1", "chapter-2", "part-2", "part-3", "chapter-3", "chapter-4"]
    );
    let page = parse(&files["OEBPS/part-1.xhtml"]);
    assert_eq!(texts(&find(&page, XHTML_NS, "h1")), ["Part <A>"]);
    assert_eq!(epub_type(&find(&page, XHTML_NS, "section")[0]), Some("part"));
}
