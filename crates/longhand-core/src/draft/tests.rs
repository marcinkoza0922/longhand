//! Follow a styled extract through the scene file, edits and reader copies.

use super::*;
use crate::{
    Project, Slug, export, import,
    manuscript::{Book, BookOptions},
    scene::{SceneFile, SceneMeta},
};
use edit::{Change, plan};
use projection::Projection;

fn props(attrs: &str) -> Properties {
    Properties::parse(attrs).unwrap().1
}

const LETTER: &str = "[]{.para style=letter}Dear [Mára]{.run highlight=#FFDDAA underline=yes}, *come home*.";

#[test]
fn paragraph_relationships_survive_html_and_hide_from_prose() {
    let text = "First.\n\n  *Second*\n   line  here.";
    let mut source = text.to_owned();
    for key in ["keep", "shape", "reveal"] {
        source = plan(&source, 0..source.len(), &Change::Layout(key, true)).apply(&source);
    }
    assert_eq!(Projection::new(&source).text, text);
    assert!(source.contains("keep=next reveal=yes shape=yes"));
    assert!(source.contains("keep=end shape=yes"));
    let first = source.find("First").unwrap();
    assert_eq!(crate::format::prose::fragment(&source, first..first + 6), source.split_once("\n\n").unwrap().0);
    let parsed = crate::manuscript::parse(&source);
    let [_, crate::manuscript::Block::Paragraph(items)] = parsed.blocks.as_slice() else { panic!("{parsed:?}") };
    assert!(items.contains(&crate::manuscript::Inline::LineBreak), "{items:?}");
    assert!(items.contains(&crate::manuscript::Inline::Text("   line  here.".into())), "{items:?}");
    let (open, _) = edit::split_markers(&source, source.find("First").unwrap() + 3);
    assert!(!open.contains("reveal"));
    assert!(open.contains("shape=yes"));
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("poem");
    let mut project = Project::create(&root, "Poem").unwrap();
    let id = project.structure.scenes().next().unwrap().clone();
    project.save_scene_prose(&id, &source).unwrap();
    assert_eq!(Project::open(&root).unwrap().scene(&id).unwrap().prose(), source);
    let book = Book::from_project(&project, None, &BookOptions::default()).unwrap();
    assert!(export::markdown(&book).contains("keep=next reveal=yes shape=yes"));
    let options = export::ManuscriptOptions { draft: true, ..Default::default() };
    for (file, name, markers) in [
        (export::docx(&book, &options).unwrap(), "word/document.xml", ["keepNext", "pageBreakBefore"]),
        (export::odt(&book, &options).unwrap(), "content.xml", ["keep-with-next", "break-before"]),
        (export::epub(&book, &Default::default()).unwrap(), "chapter-1.xhtml", ["break-after:avoid", "white-space:pre-wrap"]),
    ] {
        let mut zip = zip::ZipArchive::new(std::io::Cursor::new(file)).unwrap();
        let path = zip.file_names().flatten().find(|n| n.ends_with(name)).unwrap().into_owned();
        let xml = std::io::read_to_string(zip.by_name(&path).unwrap()).unwrap();
        assert!(markers.iter().all(|m| xml.contains(m)), "{xml}");
    }
}

#[test]
fn nested_spans_and_unsupported_markup_are_reversible() {
    for prose in [
        LETTER,
        "[a [🌳 *n*]{.run size=18} day]{.run font=Source+Serif+4}",
        "[]{.para first=-10 align=center}",
        "[Mara]{.run underline=yes  color=#AABBCC }",
        "x [*bad]{.run color=#22448A} cross* [oops]{.run size=0}",
        "[]please[\\[run\\]]{.run strike=yes}",
        "a [word]{.run color=url(bad)}",
        "[bad]{.run font=red\"onclick=\"run}",
        "[]{.run size=14}水",
    ] {
        let meta = SceneMeta::new(Slug::new("a").unwrap(), "A");
        let xml = SceneFile::new(meta.clone(), prose).unwrap().to_text();
        let reread = SceneFile::parse(std::path::Path::new("a.html"), &xml, || meta).unwrap();
        assert_eq!(reread.prose(), prose, "{xml}");
        if prose == LETTER {
            assert!(xml.contains("<p class=\"lh-letter\">Dear <span style="), "{xml}");
        }
    }
    assert!(Properties::parse(".run font=foo\"").is_none());
    assert!(Properties::parse(".para line=NaN").is_none());
    assert!(Properties::parse(".run left=5").is_none());
}

#[test]
fn edits_are_only_markers_and_keep_visible_offsets() {
    let prose = "Dear *Mára*,\n\nA letter.";
    let before = "Dear *Mára*,\n\nA letter.";
    let all = plan(prose, 0..prose.len(), &Change::Character(props(".run color=#2456AB")));
    let styled = all.apply(prose);
    assert_eq!(Projection::new(&styled).text, before);
    assert_eq!(crate::text::word_count(&styled), 4);
    assert_eq!(spans(&styled).len(), 4, "{styled}");
    let range = styled.find("Mára").unwrap();
    let p = plan(&styled, range..range, &Change::Paragraph(props(".para align=center")));
    let centered = p.apply(&styled);
    assert_eq!(centered.matches(".para").count(), 1);
    let cleared = plan(&centered, 0..centered.len(), &Change::Clear).apply(&centered);
    assert_eq!(cleared, "Dear Mára,\n\nA letter.");
    let typed = plan("A ", 2..2, &Change::Character(props(".run size=20")));
    assert_eq!(typed.apply("A "), "A []{.run size=20}");
    assert_eq!(typed.selection, 3..3);
}

#[test]
fn first_use_inherits_later_edits_to_a_new_style() {
    let prose = "[]{.para align=right}[Dear Mara]{.run color=#111111}";
    let mut style =
        Style { name: "Letter".into(), paragraph: true, properties: props(".para align=right color=#111111") };
    let create = Change::Create { id: "letter".into(), style: style.clone() };
    let applied = plan(prose, 0..prose.len(), &create).apply(prose);
    assert_eq!(applied, "[]{.para style=letter}Dear Mara");
    let run = "[Dear Mara]{.run color=#111111}";
    let select = plan(run, 1..10, &create);
    assert_eq!(select.apply(run), applied);
    assert!(select.edits.windows(2).all(|pair| pair[0].0.start != pair[1].0.start));
    style.properties.set("color", "#222222");
    let styles = Styles::from([("letter".to_owned(), style)]);
    let runs = edit::runs(&applied, &styles);
    assert_eq!(runs[0].effective.get("color"), Some("#222222"));
    let props = props(".run size=22");
    let combined = Change::Both(props, Properties::parse(".para align=center").unwrap().1);
    let empty = plan("", 0..0, &combined);
    let text = empty.apply("");
    assert_eq!(text, "[]{.para align=center}[]{.run size=22}");
    assert_eq!(plan(&text, empty.selection, &Change::Clear).apply(&text), "");
}

#[test]
fn cross_color_boundary_and_copy() {
    let t = "[blue sea]{.run color=#0000FF} [red sun]{.run color=#FF0000}";
    let r = t.find("sea").unwrap()..t.find(" sun").unwrap();
    assert_eq!(crate::format::prose::fragment(t, r.clone()), "[sea]{.run color=#0000FF} [red]{.run color=#FF0000}");
    let edited = crate::format::prose::replace(t, r, "", None).apply(t);
    assert_eq!(edited, "[blue]{.run color=#0000FF}  [sun]{.run color=#FF0000}");
    let at = t.find("sea").unwrap();
    let split = crate::format::prose::replace(t, at..at, "\n\n", None).apply(t);
    assert!(split.starts_with("[blue]{.run color=#0000FF}\n\n[sea]{.run color=#0000FF}"), "{split}");
}

#[test]
fn the_paragraph_marker_stays_before_the_words() {
    use crate::format::prose::replace;
    let prose = "[]{.para style=letter}one\n\n[]{.para align=right}two";
    let at = prose.find("\n\n").unwrap();
    assert_eq!(replace(prose, at..at + 2, "", None).apply(prose), "[]{.para style=letter}onetwo");
    assert_eq!(replace(prose, 0..0, "A ", None).apply(prose), prose.replace("one", "A one"));
    let pasted = replace(prose, at..at, "\n\nend", None).apply(prose);
    assert_eq!(pasted, prose.replace("one", "one\n\nend"));
}

#[test]
fn matches_names_and_search_across_a_run() {
    let id = Slug::new("mara").unwrap();
    let linker = crate::mentions::Linker::new([(&id, "Mára Voss", &[][..])]);
    let t = "[Mára]{.run font=Mára+Voss} Voss arrived.";
    let m = linker.find(t);
    assert_eq!(m.len(), 1);
    assert_eq!(&t[m[0].range.clone()], "Mára]{.run font=Mára+Voss} Voss");
    let query = crate::search::Query::new("Mára Voss", Default::default()).unwrap();
    assert_eq!(query.find(t), [m[0].range.clone()]);
    let re = crate::search::Query::new("(Mára) (Voss)", crate::search::Options { regex: true, ..Default::default() })
        .unwrap();
    assert_eq!(re.replacement(t, &m[0].range, "$2 $1"), "Voss Mára");
    assert!(crate::search::Query::new("font", Default::default()).unwrap().find(t).is_empty());
}

#[test]
fn save_split_merge_and_reopen_with_a_missing_font() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("letter");
    let mut project = Project::create(&root, "Letters").unwrap();
    let id = project.structure.scenes().next().unwrap().clone();
    project.save_scene_prose(&id, "Plain.").unwrap();
    let mut project = crate::project::older_format(project);
    assert_eq!(project.manifest.format, 4);
    let prose = "[]{.para style=heading}[Mára waited]{.run font=Uninstalled+Serif}.";
    project.save_scene_prose(&id, prose).unwrap();
    assert_eq!(project.manifest.format, 6);
    let b = project.split_scene(&id, prose.find("waited").unwrap(), "Later").unwrap();
    assert_eq!(project.scene(&b).unwrap().prose(), "[]{.para style=heading}[waited]{.run font=Uninstalled+Serif}.");
    project.merge_scenes(&id, &b, false).unwrap();
    let project = Project::open(&root).unwrap();
    assert_eq!(project.style_uses("heading"), 2);
    assert_eq!(project.scene(&id).unwrap().prose().matches("Uninstalled+Serif").count(), 2);
}

#[test]
fn change_a_style_once_and_keep_highlights_private() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("novel");
    let mut project = Project::create(&root, "Letters").unwrap();
    let id = project.structure.scenes().next().unwrap().clone();
    for size in [14, 17] {
        let properties = props(&format!(".para font=Missing+Face size={size} color=#3456AB left=20 first=-8 line=1.5"));
        project.set_style("letter", Style { name: "Letter".into(), paragraph: true, properties }).unwrap();
    }
    project.save_scene_prose(&id, LETTER).unwrap();
    let project = Project::open(root).unwrap();
    let book = Book::from_project(&project, None, &BookOptions::default()).unwrap();
    let markdown = export::markdown(&book);
    assert!(!markdown.contains("highlight"), "{markdown}");
    assert!(markdown.contains("size=17") && markdown.contains("underline=yes"), "{markdown}");
    let public = Book::for_reader(&project, None, &BookOptions::default(), true).unwrap();
    assert!(export::markdown(&public).contains("highlight=#FFDDAA"));
    for (book, highlights) in [(&book, false), (&public, true)] {
        for draft in [true, false] {
            let options = export::ManuscriptOptions { draft, ..Default::default() };
            let docx = export::docx(book, &options).unwrap();
            let odt = export::odt(book, &options).unwrap();
            for doc in [import::docx::read(&docx).unwrap(), import::odt::read(&odt).unwrap()] {
                let text = &doc.blocks.iter().find(|b| b.text.contains("Mára")).unwrap().text;
                assert_eq!(text.contains("Missing+Face"), draft, "{text}");
                assert_eq!(text.contains("highlight=#FFDDAA"), draft && highlights, "{text}");
                assert!(text.contains("*come home*"), "{text}");
            }
        }
        let epub = export::epub(book, &Default::default()).unwrap();
        let mut zip = zip::ZipArchive::new(std::io::Cursor::new(epub)).unwrap();
        let path = zip.file_names().flatten().find(|n| n.ends_with("chapter-1.xhtml")).unwrap().into_owned();
        let chapter = std::io::read_to_string(zip.by_name(&path).unwrap()).unwrap();
        assert!(chapter.contains("font-size:17pt"), "{chapter}");
        assert_eq!(chapter.contains("#FFDDAA"), highlights);
    }
    assert_eq!(project.scene(&id).unwrap().prose(), LETTER);
}

#[test]
fn embedded_draft_marks_and_escaped_punctuation() {
    let raw = "- [a [private]{.run highlight=#FFEEDD size=16} note]{.run highlight=#123456}";
    assert_eq!(output::reader_text(raw, false), "- a [private]{.run size=16} note");
    assert_eq!(output::reader_text(raw, true), raw);
    let t = r"Mára \* Voss[^1]";
    let change = Change::Both(props(".run underline=yes"), props(".para left=10"));
    let edit = plan(t, 0..t.len(), &change);
    let after = edit.apply(t);
    assert_eq!(Projection::new(&after).text, t, "{after}");
    assert!(after.contains(r"Mára \* Voss"));
    assert!(after.contains("[^1]"));
    let source = "Letter[^a].\n\n***\n\n[^a]: In blue ink.";
    let copy = plan(source, 0..source.len(), &change).apply(source);
    assert_eq!(Projection::new(&copy).text, source);
    assert!(copy.contains("\n\n***\n\n[^a]:"), "{copy}");
    assert_eq!(crate::manuscript::parse(&copy).notes.len(), 1, "{copy}");
}

#[test]
fn clipboard_only_imports_supported_properties() {
    let html = r#"<p style="text-align:right"><span style="font-family:'Book Face';font-size:17pt;color:rgb(20, 50, 90)"><u>Dear</u></span> Mara.</p>"#;
    let t = import::clipboard::prose("Dear Mara.", Some(html));
    assert_eq!(t, "[]{.para align=right}[Dear]{.run color=#14325A font=Book+Face size=17 underline=yes} Mara.");
}

#[test]
fn palette_attributes_round_trip_but_publish_with_print_colors() {
    for invalid in ["palette-8", "palette--1", "palette-00", "palette-"] {
        assert!(!Properties::default().set("color", invalid));
    }
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("novel");
    let mut project = Project::create(&root, "Colors").unwrap();
    let id = project.structure.scenes().next().unwrap().clone();
    let prose = "[Blue]{.run color=palette-0 highlight=palette-4} [Red]{.run color=#FF0000}";
    project.save_scene_prose(&id, prose).unwrap();
    let project = Project::open(root).unwrap();
    assert_eq!(project.scene(&id).unwrap().prose(), prose);
    let book = Book::for_reader(&project, None, &BookOptions::default(), true).unwrap();
    let markdown = export::markdown(&book);
    assert!(markdown.contains("color=#244989 highlight=#FFDF75"), "{markdown}");
    assert!(markdown.contains("color=#FF0000"));
    assert!(!markdown.contains("palette-"));
    let normal = Book::from_project(&project, None, &BookOptions::default()).unwrap();
    assert!(!export::markdown(&normal).contains("highlight="));
    let p = props(".run color=palette-0 highlight=palette-4");
    assert_eq!(p.css(), "color:#244989;background-color:#FFDF75;");
    assert_eq!(p.ink("color"), Some("#244989"));
}
