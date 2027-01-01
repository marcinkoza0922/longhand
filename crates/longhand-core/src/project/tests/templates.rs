//! Template behavior across creation, moves, settings edits and exports.

use super::*;
use crate::draft::{Properties, Style};
use crate::export::{self, ManuscriptOptions};
use crate::manuscript::{Book, BookOptions};
use crate::scene::DocumentStatus;
use crate::structure::schema::LevelChange;
use crate::templates::{Heading, Kind, NumberStyle, Template};

fn named(name: &str) -> Template {
    Template { id: slug(name), name: name.into(), ..Template::default() }
}

fn define(p: &mut Project, kind: Kind, t: Template) {
    p.save_template(kind, Some(t), None, vec![]).unwrap();
}

fn xml(bytes: Vec<u8>, suffix: &str) -> String {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let path = zip.file_names().flatten().find(|name| name.ends_with(suffix)).unwrap().into_owned();
    let text = std::io::read_to_string(zip.by_name(&path).unwrap()).unwrap();
    roxmltree::Document::parse(&text.replace("<!DOCTYPE html>", "")).unwrap();
    text
}

#[test]
fn chapter_numbers_use_the_template_style_without_rewriting_titles() {
    let mut t = Template { heading: Heading::Number, ..Template::default() };
    assert_eq!(t.heading_text(4, "Arrival", ""), "4");
    assert!(!toml::to_string(&t).unwrap().contains("number_style"));
    t.number_style = NumberStyle::Roman;
    for (n, expected) in [
        (1, "I"), (4, "IV"), (9, "IX"), (44, "XLIV"), (99, "XCIX"), (400, "CD"),
        (1994, "MCMXCIV"), (3999, "MMMCMXCIX"), (4000, "4000"),
    ] {
        assert_eq!(t.heading_text(n, "Arrival", ""), expected);
        assert_eq!(t.chapter_title("Episode", n), format!("Episode {expected}"));
    }
    t.heading = Heading::Both;
    assert_eq!(t.heading_text(11, "Journey 2", ""), "XI\nJourney 2");
    t.heading = Heading::Title;
    assert_eq!(t.heading_text(11, "Chapter 3", ""), "Chapter 3");
    t.heading = Heading::Custom;
    t.custom = "Chapter {number} · {title} ({pov}, {number})".into();
    assert_eq!(t.heading_text(11, "{number}", "Emma"), "Chapter XI · {number} (Emma, XI)");
}

#[test]
fn roman_headings_follow_book_order_after_reopening_and_moving() {
    let (_dir, mut p) = temp_project();
    let scene = p.create_chapter_with_scene("The quay", None, Kind::Chapter, None).unwrap();
    p.save_document_prose(&scene, "A ship.").unwrap();
    let mut meta = p.document(&scene).unwrap().meta().clone();
    meta.status = DocumentStatus::Final;
    p.set_document_meta(meta).unwrap();
    let t = Template {
        heading: Heading::Custom,
        custom: "Chapter {number}".into(),
        number_style: NumberStyle::Roman,
        ..Template::default()
    };
    define(&mut p, Kind::Chapter, t);
    let mut p = Project::open(p.root()).unwrap();
    let options = BookOptions { min_status: Some(DocumentStatus::Final) };
    let book = Book::from_project(&p, None, &options).unwrap();
    assert_eq!(book.chapters[0].title, "The quay");
    assert_eq!(book.chapters[0].heading(), "Chapter II", "the first chapter was filtered out");
    assert!(export::markdown(&book).contains("# Chapter II"));
    assert!(xml(export::epub(&book, &Default::default()).unwrap(), "nav.xhtml").contains(">Chapter II<"));
    let draft = ManuscriptOptions { draft: true, ..Default::default() };
    assert!(xml(export::docx(&book, &draft).unwrap(), "document.xml").contains(">Chapter II<"));
    assert!(xml(export::odt(&book, &draft).unwrap(), "content.xml").contains(">Chapter II<"));
    assert!(xml(export::docx(&book, &Default::default()).unwrap(), "document.xml").contains(">The quay<"));
    p.step_section(&slug("the-quay"), true).unwrap();
    let book = Book::from_project(&p, None, &options).unwrap();
    assert_eq!(book.chapters[0].heading(), "Chapter I");
    assert_eq!(book.chapters[0].title, "The quay");
}

#[test]
fn mixed_povs_filter_before_resolving_the_opening_and_incoming_breaks() {
    let (_dir, mut p) = temp_project();
    let chapter = slug("chapter-1");
    p.rename_section(&chapter, "The letter").unwrap();
    let emma = p.create_entity(&slug("character"), "Emma").unwrap();
    let michael = p.create_entity(&slug("character"), "Michael").unwrap();
    let mut props = Properties::default();
    assert!(props.set("size", "19") && props.set("highlight", "#FFEEDD"));
    p.set_style("opening", Style { name: "Opening".into(), paragraph: true, properties: props }).unwrap();
    let t = Template {
        heading: Heading::Custom,
        custom: "{pov} · {number} · {title}".into(),
        style: Some("opening".into()),
        marker: Some("Middle".into()),
        ..Template::default()
    };
    define(&mut p, Kind::Chapter, t);
    define(&mut p, Kind::Scene, Template { marker: Some("◆ ◆ ◆".into()), pov: Some(emma), ..named("emma") });
    let first = first_scene(&p);
    p.save_document_prose(&first, "An earlier opening.").unwrap();
    let mut meta = p.document(&first).unwrap().meta().clone();
    meta.status = DocumentStatus::Idea;
    meta.pov = Some(michael);
    p.set_document_meta(meta).unwrap();
    for (i, (body, status)) in [
        ("The window.\n\n***\n\nStill light.", DocumentStatus::Final),
        ("Cut the middle.", DocumentStatus::Draft),
        ("", DocumentStatus::Final),
        ("Finally.", DocumentStatus::Final),
        ("", DocumentStatus::Final),
    ]
    .into_iter()
    .enumerate()
    {
        let choice = (i == 0 || i == 3).then(|| slug("emma"));
        let key = p.create_scene_from_template(&chapter, i + 1, choice).unwrap();
        p.save_document_prose(&key, body).unwrap();
        let mut meta = p.document(&key).unwrap().meta().clone();
        meta.status = status;
        p.set_document_meta(meta).unwrap();
    }
    let hidden = p.create_chapter("Secret").unwrap();
    let secret = p.append_document(&hidden, "Hidden").unwrap();
    p.save_document_prose(&secret, "There.").unwrap();
    let mut meta = p.document(&secret).unwrap().meta().clone();
    meta.status = DocumentStatus::Final;
    p.set_document_meta(meta).unwrap();
    define(&mut p, Kind::Chapter, Template { heading: Heading::Hidden, ..named("quiet") });
    p.assign_template(Kind::Chapter, &hidden, Some(slug("quiet"))).unwrap();
    let p = Project::open(p.root()).unwrap();
    let all = Book::from_project(&p, None, &BookOptions::default()).unwrap();
    assert_eq!(all.chapters[0].heading(), "Michael · 1 · The letter");
    assert!(export::markdown(&all).contains("Middle"));
    let book = Book::from_project(&p, None, &BookOptions { min_status: Some(DocumentStatus::Final) }).unwrap();
    assert_eq!(book.chapters[0].heading(), "Emma · 1 · The letter");
    assert_eq!(book.chapters[1].heading(), "");
    assert_eq!(book.chapters[1].navigation(), "Secret");
    let md = export::markdown(&book);
    assert!(md.contains("size=19") && md.contains("* * *") && !md.contains("# Secret"), "{md}");
    let epub = export::epub(&book, &Default::default()).unwrap();
    let page = xml(epub.clone(), "chapter-1.xhtml");
    assert!(page.contains("font-size:19pt") && page.contains("* * *"));
    assert!(xml(epub.clone(), "nav.xhtml").contains(">Secret<"));
    assert!(!xml(epub, "chapter-2.xhtml").contains("<h1"));
    let options = ManuscriptOptions { draft: true, ..Default::default() };
    let docx = xml(export::docx(&book, &options).unwrap(), "word/document.xml");
    let odt = xml(export::odt(&book, &options).unwrap(), "content.xml");
    assert!(docx.contains("w:vanish") && docx.contains("w:val=\"38\""));
    assert!(odt.contains("text:hidden-text") && odt.contains("19pt"));
    for text in [md, page, docx, odt] {
        assert_eq!(text.matches("◆ ◆ ◆").count(), 1, "{text}");
        assert!(text.contains("Emma · 1 · The letter"), "{text}");
        for absent in ["Middle", "FFEEDD", "Cut the middle.", "earlier opening"] {
            assert!(!text.contains(absent), "{text}");
        }
    }
    for text in [
        xml(export::docx(&book, &Default::default()).unwrap(), "document.xml"),
        xml(export::odt(&book, &Default::default()).unwrap(), "content.xml"),
    ] {
        assert!(text.contains(">The letter<") && text.contains(">Secret<") && text.contains(">#<"));
        assert!(!text.contains("Emma") && !text.contains('◆'));
    }
}

#[test]
fn changing_templates_does_not_reassign_a_character_or_touch_text_and_annotations() {
    let (_dir, p) = temp_project();
    let mut p = older_format(p);
    let emma = p.create_entity(&slug("character"), "Emma").unwrap();
    let scene_template = Template { marker: Some("Diamond".into()), pov: Some(emma.clone()), ..named("emma") };
    define(&mut p, Kind::Scene, scene_template.clone());
    let c = Template { heading: Heading::Both, first_scene: Some(slug("emma")), ..named("numbered") };
    define(&mut p, Kind::Chapter, c);
    let id = p.create_chapter_with_scene("Letter", None, Kind::Chapter, Some(slug("numbered"))).unwrap();
    let prose = "The first line.\n\nNext line.";
    p.save_document_prose(&id, prose).unwrap();
    let mut notes = p.annotations(&id);
    notes.add(crate::annotation::Annotation::new(crate::annotation::Kind::Comment, "human"), Some(0..3), prose);
    p.set_annotations(&id, notes).unwrap();
    let notes = fs::read(p.annotations_path(&id)).unwrap();
    let html = fs::read(p.document_path(&id)).unwrap();
    let mut renamed = scene_template;
    renamed.name = "Evening".into();
    renamed.pov = None;
    define(&mut p, Kind::Scene, renamed);
    let chapter = slug("letter");
    p.step_section(&chapter, true).unwrap();
    let mut p = Project::open(p.root()).unwrap();
    assert_eq!(fs::read(p.document_path(&id)).unwrap(), html);
    assert_eq!(fs::read(p.annotations_path(&id)).unwrap(), notes);
    assert_eq!(p.document(&id).unwrap().meta().pov, Some(emma.clone()));
    assert_eq!(p.document(&id).unwrap().meta().template, Some(slug("emma")));
    assert_eq!(p.chapter_template(p.structure.section(&chapter).unwrap()).first_scene, Some(slug("emma")));
    let book = Book::from_project(&p, None, &BookOptions::default()).unwrap();
    assert_eq!(book.chapters[0].heading(), "1\nLetter");
    let new = p.split_document(&id, prose.find("Next").unwrap(), "Next").unwrap();
    assert_eq!(p.document(&new).unwrap().meta().template, Some(slug("emma")));
    p.assign_template(Kind::Scene, &new, None).unwrap();
    p.merge_documents(&id, &new, false).unwrap();
    assert_eq!(p.template_uses(Kind::Scene, &slug("emma")).len(), 2);
    p.replace_template(Kind::Scene, &slug("emma"), &slug("default")).unwrap();
    p.replace_template(Kind::Chapter, &slug("numbered"), &slug("default")).unwrap();
    let p = Project::open(p.root()).unwrap();
    assert!(p.problems.is_empty(), "{:?}", p.problems);
    assert_eq!(p.document(&id).unwrap().meta().template, Some(slug("default")));
    assert_eq!(p.document(&id).unwrap().meta().pov, Some(emma));
    assert_eq!(p.structure.section(&chapter).unwrap().template, Some(slug("default")));
    assert_eq!(p.manifest.format, 7);
}

#[test]
fn per_book_availability_import_defaults_and_cross_book_moves() {
    let (_dir, p) = temp_project();
    let mut p = older_format(p);
    let pov = p.create_entity(&slug("character"), "Emma").unwrap();
    define(&mut p, Kind::Scene, Template { pov: Some(pov.clone()), ..named("emma") });
    define(&mut p, Kind::Chapter, Template { heading: Heading::Number, marker: Some("Sea".into()), ..named("voyage") });
    p.convert_to_series("First").unwrap();
    let first = slug("first");
    let second = p.create_section(&slug("manuscript"), "Second", Some(&first)).unwrap();
    p.save_template(Kind::Scene, None, Some(&second), vec![slug("emma")]).unwrap();
    p.save_template(Kind::Chapter, None, Some(&second), vec![slug("voyage")]).unwrap();
    let plan = crate::import::ImportPlan {
        chapters: vec![crate::import::PlannedChapter {
            title: "Arrival".into(),
            scenes: vec![crate::import::PlannedScene {
                title: "Home".into(),
                prose: "Ice.".into(),
                ..Default::default()
            }],
        }],
        ..Default::default()
    };
    crate::import::apply_into(&mut p, &plan, "sample.md", Some(&second)).unwrap();
    p.change_section_id(&second, &slug("sequel")).unwrap();
    let mut p = Project::open(p.root()).unwrap();
    let second = slug("sequel");
    assert_eq!(p.manifest.format, 7);
    assert_eq!(p.templates(Kind::Scene, Some(&first)).len(), 2);
    assert_eq!(p.templates(Kind::Scene, Some(&second)).len(), 1);
    assert_eq!(p.document(&slug("home")).unwrap().meta().pov, Some(pov));
    let scene = p.structure.documents_in(&first).next().unwrap().clone();
    p.save_document_prose(&scene, "Storm.").unwrap();
    p.assign_template(Kind::Scene, &scene, Some(slug("default"))).unwrap();
    p.place_document(&scene, Some((&slug("arrival"), 1))).unwrap();
    let book = Book::from_project(&p, Some(&second), &BookOptions::default()).unwrap();
    assert_eq!(book.chapters[0].heading(), "1");
    assert!(export::markdown(&book).contains("Sea"));
    assert_eq!(p.document(&scene).unwrap().meta().template, Some(slug("default")));
    p.replace_template(Kind::Scene, &slug("emma"), &slug("default")).unwrap();
    assert_eq!(p.templates(Kind::Scene, Some(&second))[0].id, slug("default"));
    p.change_levels(&LevelChange::Manuscript { level: slug("manuscript"), on: false }).unwrap();
    assert_eq!(p.manifest.format, 7);
}

#[test]
fn missing_templates_are_reported_and_survive_saves_and_reordering() {
    let (_dir, p) = temp_project();
    let mut p = older_format(p);
    let first = first_scene(&p);
    let chapter = slug("chapter-1");
    p.create_chapter("Second").unwrap();
    p.assign_template(Kind::Chapter, &chapter, Some(slug("default"))).unwrap();
    let mut meta = p.document(&first).unwrap().meta().clone();
    meta.template = Some(slug("missing"));
    p.set_document_meta(meta).unwrap();
    let path = p.root().join(STRUCTURE_FILE);
    let text = fs::read_to_string(&path).unwrap();
    fs::write(path, text.replace("template = \"default\"", "template = \"unknown\"")).unwrap();
    let mut p = Project::open(p.root()).unwrap();
    assert_eq!(p.problems.len(), 2, "{:?}", p.problems);
    p.step_section(&chapter, false).unwrap();
    p.save_document_prose(&first, "[Still here]{.run bold=yes}").unwrap();
    let p = Project::open(p.root()).unwrap();
    assert_eq!(p.manifest.format, 7);
    assert_eq!(p.structure.section(&chapter).unwrap().template, Some(slug("unknown")));
    assert_eq!(p.document(&first).unwrap().meta().template, Some(slug("missing")));
    let manifest = fs::read_to_string(p.root().join(MANIFEST_FILE)).unwrap();
    assert!(
        Project::open(p.root()).unwrap().write_manifest_text(&manifest.replace("format = 7", "format = 6")).is_err()
    );
}

#[test]
fn entity_id_changes_retarget_new_scene_defaults_and_explicit_povs() {
    let (_dir, mut p) = temp_project();
    let emma = p.create_entity(&slug("character"), "Emma").unwrap();
    define(&mut p, Kind::Scene, Template { pov: Some(emma.clone()), ..Template::default() });
    let chapter = slug("chapter-1");
    let before = p.append_document(&chapter, "Before").unwrap();
    let new = slug("emma-bell");
    p.change_entity_id(&emma, &new).unwrap();
    let mut p = Project::open(p.root()).unwrap();
    let after = p.append_document(&chapter, "After").unwrap();
    for scene in [before, after] {
        assert_eq!(p.document(&scene).unwrap().meta().pov.as_ref(), Some(&new));
    }
    let mut meta = p.document(&slug("after")).unwrap().meta().clone();
    meta.pov = None;
    p.set_document_meta(meta).unwrap();
    p.assign_template(Kind::Scene, &slug("after"), Some(slug("default"))).unwrap();
    assert!(p.document(&slug("after")).unwrap().meta().pov.is_none());
}

#[test]
fn editing_offers_keeps_unrecognized_ids_and_other_manifest_fields() {
    let (_dir, mut p) = temp_project();
    let choices = vec![slug("absent"), slug("default")];
    p.save_template(Kind::Scene, Some(named("stars")), None, choices.clone()).unwrap();
    let path = p.root().join(MANIFEST_FILE);
    let text = fs::read_to_string(&path).unwrap();
    let text = text.replace("[templates.offer]", "[templates.offer]\nextra = true # keep");
    fs::write(&path, text).unwrap();
    let mut ids = p.editable_offer(Kind::Scene, None);
    assert_eq!(ids, choices);
    ids.push(slug("stars"));
    p.save_template(Kind::Scene, None, None, ids.clone()).unwrap();
    let p = Project::open(p.root()).unwrap();
    assert_eq!(p.template_offer(Kind::Scene, None), ids);
    assert_eq!(p.templates(Kind::Scene, None).len(), 2);
    assert_eq!(p.problems.iter().filter(|p| p.is_template_warning()).count(), 1);
    assert!(fs::read_to_string(path).unwrap().contains("extra = true # keep"));
}

#[test]
fn replacing_the_first_of_three_unrestricted_templates_sets_the_requested_default() {
    let (_dir, mut p) = temp_project();
    define(&mut p, Kind::Chapter, named("second"));
    define(&mut p, Kind::Chapter, named("third"));
    p.replace_template(Kind::Chapter, &slug("default"), &slug("third")).unwrap();
    let p = Project::open(p.root()).unwrap();
    assert_eq!(p.template(Kind::Chapter, None, None).id, slug("third"));
}

#[test]
fn definition_edits_keep_comments_and_reject_concurrent_replacements() {
    let (_dir, mut p) = temp_project();
    let chapter = slug("chapter-1");
    let t = Template { marker: Some(String::new()), ..named("space") };
    define(&mut p, Kind::Scene, t.clone());
    let path = p.root().join(MANIFEST_FILE);
    let manifest = fs::read_to_string(&path).unwrap().replace("name = \"space\"", "name = \"space\" # an ornament");
    fs::write(&path, &manifest).unwrap();
    define(&mut p, Kind::Scene, Template { name: "Blank".into(), ..t });
    assert!(fs::read_to_string(&path).unwrap().contains("name = \"Blank\" # an ornament"));
    let a = p.create_scene_from_template(&chapter, 1, Some(slug("space"))).unwrap();
    let b = p.create_scene_from_template(&chapter, 2, Some(slug("space"))).unwrap();
    p.save_document_prose(&a, "End.").unwrap();
    p.save_document_prose(&b, "Start.").unwrap();
    let book = Book::from_project(&p, None, &BookOptions::default()).unwrap();
    assert_eq!(export::markdown(&book).matches("&nbsp;").count(), 1);
    let original = fs::read(p.document_path(&a)).unwrap();
    fs::write(p.document_path(&b), "<body><p>Elsewhere</p></body>").unwrap();
    assert!(matches!(p.replace_template(Kind::Scene, &slug("space"), &slug("default")), Err(Error::ChangedOnDisk(_))));
    assert_eq!(fs::read(p.document_path(&a)).unwrap(), original);
    assert_eq!(p.templates(Kind::Scene, None).len(), 2);
    let new = fs::read_to_string(&path).unwrap().replace("Blank", "Another");
    fs::write(&path, &new).unwrap();
    assert!(matches!(p.save_template(Kind::Scene, None, None, vec![slug("space")]), Err(Error::ChangedOnDisk(_))));
    assert_eq!(fs::read_to_string(&path).unwrap(), new);
}
