//! Scopes over a real project, and replacing in documents that aren't open.

use std::fs;

use super::*;
use crate::annotation::{AUTHOR_HUMAN, Annotation, Kind};
use crate::story::{Event, Fact, Thread};
use crate::{Project, Slug};

fn slug(s: &str) -> Slug {
    Slug::new(s).unwrap()
}

/// A project with two chapters (scenes `b` then `a`, by reading order), an
/// unplaced scene, a character, an event, a fact, a thread and a note.
fn project() -> (tempfile::TempDir, Project) {
    let dir = tempfile::tempdir().unwrap();
    let mut project = Project::create(dir.path().join("novel"), "Novel").unwrap();
    let one = project.structure.sections[0].id.clone();
    let first = project.structure.scenes().next().unwrap().clone();
    project.save_scene_prose(&first, "Calder waited.").unwrap();
    let two = project.create_chapter("Chapter 2").unwrap();
    let b = project.create_scene(&two, "B").unwrap();
    project.save_scene_prose(&b, "Calder came in. The harbour was quiet; Calder’s ship lay at anchor.").unwrap();
    let a = project.create_scene(&one, "A").unwrap();
    project.save_scene_prose(&a, "Nobody spoke of Calder.").unwrap();
    project.structure.unplace(&a);
    project.save_structure().unwrap();

    let mara = project.create_entity(&slug("character"), "Mara Calder").unwrap();
    let mut meta = project.entity(&mara).unwrap().meta().clone();
    meta.aliases = vec!["Calder".into(), "the captain".into()];
    meta.extra.insert("summary".into(), "Calder’s daughter.".into());
    meta.extra.insert("role".into(), "calder".into());
    project.save_entity(meta, "Mara Calder runs the harbour.").unwrap();

    let event = project.create_record::<Event>("Calder arrives").unwrap();
    let mut e = project.record::<Event>(&event).unwrap().clone();
    e.summary = "The Gull docks; Calder is aboard.".into();
    project.save_record(e).unwrap();
    project.create_record::<Fact>("Calder is a smuggler").unwrap();
    project.create_record::<Thread>("Calder’s debt").unwrap();
    fs::create_dir_all(project.root().join("notes/old")).unwrap();
    fs::write(project.root().join("notes/old/names.md"), "Calder was Kade once.").unwrap();
    fs::write(project.root().join("notes/.hidden.md"), "Calder").unwrap();
    project.refresh();
    (dir, project)
}

fn titles(results: &Results) -> Vec<(String, usize)> {
    results.docs.iter().map(|d| (d.title.clone(), d.hits.len())).collect()
}

fn query(pattern: &str) -> Query {
    Query::new(pattern, Options::default()).unwrap()
}

#[test]
fn harbor_snapshots_survive_observation_replacement_restart_and_parent_move() {
    use crate::items::Section;
    use crate::note::web::{Excerpt, Source};

    let (_dir, mut project) = project();
    let root = project.root().to_owned();
    let manifest = fs::read(root.join("longhand.toml")).unwrap();
    let folder = project.create_research_folder(None, "Maps").unwrap();
    let mut source = Source {
        url: "https://example.test/a#map".into(),
        author: Some("Ada".into()),
        publication: Some("Port".into()),
        accessed: Some("2024-02-29".into()),
    };
    let page = project.create_bookmark(Section::Research, Some(&folder), "Chart", &source).unwrap();
    let mut snapshots = Vec::new();
    for index in 0..3 {
        let note = project.note(&page).unwrap();
        let mut header = note.bookmark().unwrap().clone();
        if index == 2 {
            source.url = "https://example.test/b".into();
            source.author = Some("Bea".into());
            header = header.with_source(&source).unwrap();
        }
        let excerpt = Excerpt {
            id: format!("3dc30c85-d183-4a70-b778-4d8a877c99c{index}"),
            text: "Tide at noon".into(),
            source: source.clone(),
        };
        let header = header.with_excerpt(&excerpt).unwrap();
        project.write_bookmark(&page, &note.to_text(), &header).unwrap();
        snapshots.push(excerpt);
    }
    let original = project.note(&page).unwrap().clone();
    project.save_text_page(&page, &original, "Tide at noon", false, false).unwrap();
    let target = DocRef::Note(page.to_project());
    let mut corpus = Corpus::build(&project, Scope::Everything);
    corpus.add_research_pages(&project);
    let edits = plan_doc(corpus.doc(&target).unwrap(), &query("Tide"), "Flood");
    assert_eq!(project.replace_text(&target, &edits).unwrap(), 1);
    drop(project);
    let mut reopened = Project::open(&root).unwrap();
    let moved = reopened.move_item(&folder, None, Section::Notes).unwrap();
    let path = page.moved(&folder, &moved).unwrap();
    let reopened = Project::open(&root).unwrap();
    let note = reopened.note(&path).unwrap();
    assert_eq!(note.prose(), "Flood at noon");
    assert_eq!(note.bookmark().unwrap().excerpts(), snapshots);
    assert_eq!(note.bookmark().unwrap().source(), &source);
    assert_eq!(fs::read(root.join("longhand.toml")).unwrap(), manifest);
}

#[test]
fn web_replacement_checks_the_whole_page_before_moving_it() {
    let (_dir, mut project) = project();
    let header = "```longhand-web-v99\r\n{\"url\":\"https://example.test/harbor\",\"id\":\"harbor\",\"author\":\"harbor\",\"text\":\"harbor\"}\r\n```\r\n";
    let raw = format!("{header}harbor");
    for root in ["notes", "research"] {
        let file = project.root().join(root).join("harbor.md");
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(&file, &raw).unwrap();
        project.refresh();
        let target = DocRef::Note(format!("{root}/harbor.md"));
        let mut corpus = Corpus::build(&project, Scope::Everything);
        assert_eq!(corpus.doc(&target).is_some(), root == "notes");
        corpus.add_research_pages(&project);
        let doc = corpus.doc(&target).unwrap();
        assert_eq!(doc.protected_end, header.len());
        let matches = search(&Corpus { docs: vec![doc.clone()] }, &query("harbor"));
        assert_eq!(matches.total, 6);
        let edits = plan_doc(doc, &query("harbor"), "port");
        assert_eq!(edits.len(), 2);
        for range in [0..3, header.len()-2..header.len(), header.len()-1..header.len()+1] {
            let mut forged = edits.clone();
            forged.push(Replacement { field: Field::Prose, found: raw[range.clone()].into(), range, with: "x".into() });
            assert!(project.replace_text(&target, &forged).is_err());
            assert_eq!(fs::read_to_string(&file).unwrap(), raw);
        }
        let mut stale = edits.clone();
        stale[0].found = "stale".into();
        assert!(project.replace_text(&target, &stale).is_err());
        assert_eq!(fs::read_to_string(&file).unwrap(), raw);
        assert_eq!(project.replace_text(&target, &edits).unwrap(), 2);
        let renamed = file.with_file_name("port.md");
        assert_eq!(fs::read_to_string(&renamed).unwrap(), format!("{header}port"));
        project = Project::open(project.root()).unwrap();
        let path = crate::note::NotePath::page_path(&format!("{root}/port.md")).unwrap();
        assert_eq!(project.note(&path).unwrap().protected_range(), Some(0..header.len()));
        let valid = "```longhand-web-v1\r\n{\"url\":\"https://example.test/port\",\"extra\":42}\r\n```\r\n";
        project.save_note(&path, None, &format!("{valid}port")).unwrap();
        let target = DocRef::Note(path.to_project());
        let mut corpus = Corpus::build(&project, Scope::Everything);
        corpus.add_research_pages(&project);
        let edits = plan_doc(corpus.doc(&target).unwrap(), &query("port"), "bay");
        assert_eq!(edits.len(), 2);
        assert_eq!(project.replace_text(&target, &edits[1..]).unwrap(), 1);
        assert_eq!(fs::read_to_string(&renamed).unwrap(), format!("{valid}bay"));
    }
}

#[test]
fn web_replacement_skips_crossing_matches_and_protects_unterminated_headers() {
    let (_dir, project) = project();
    let path = crate::note::NotePath::new("map.md").unwrap();
    let raw = "```longhand-web-v2\n*harbor*\n```\nharbor";
    let doc = Doc::note(&project, &path, None, raw);
    let crossing = Query::new(r"(?s)harbor.*harbor", opts(true, false, true)).unwrap();
    assert_eq!(plan_matches(&doc, &crossing, "port"), (vec![], 1));
    let missing = raw.replace("```\n", "``` ");
    let doc = Doc::note(&project, &path, None, &missing);
    assert_eq!(doc.protected_end, missing.len());
    assert_eq!(plan_matches(&doc, &query("harbor"), "port"), (vec![], 2));
    let literal = crate::note::NotePath::new("map.txt").unwrap();
    assert_eq!(Doc::note(&project, &literal, None, raw).protected_end, 0);

    // Isolate the post-formatting check with a boundary inside a styled run.
    let mut styled = Doc::note(&project, &path, None, "[harbor]{.run bold=yes}tail");
    let suffix = query("harbortail");
    assert_eq!(plan_doc(&styled, &suffix, "port")[0].range.start, 0);
    styled.protected_end = 1;
    assert_eq!(plan_matches(&styled, &suffix, "port"), (vec![], 1));
}

#[test]
fn scopes_cover_their_documents_in_order() {
    let (_dir, project) = project();
    let calder = query("calder");
    let manuscript = search(&Corpus::build(&project, Scope::Manuscript), &calder);
    assert_eq!(
        titles(&manuscript),
        [("Untitled scene".into(), 1), ("B".into(), 2), ("A".into(), 1)],
        "reading order, unplaced last"
    );
    assert_eq!(manuscript.docs[0].group, "Chapter 1");
    assert_eq!(manuscript.docs[2].group, "Unplaced scenes");
    // Frontmatter isn't searched: every scene has `id:` and `title:`.
    assert!(search(&Corpus::build(&project, Scope::Manuscript), &query("title:")).docs.is_empty());

    let codex = search(&Corpus::build(&project, Scope::Codex), &calder);
    assert_eq!(
        titles(&codex),
        [
            ("Mara Calder".into(), 5),
            ("Calder arrives".into(), 2),
            ("Calder is a smuggler".into(), 1),
            ("Calder’s debt".into(), 1),
        ]
    );
    let fields: Vec<String> = codex.docs[0].hits.iter().map(|h| h.field.label()).collect();
    assert_eq!(fields, ["Name", "Aliases", "Last name", "Summary", ""], "the enum field isn't text; prose last");

    let everything = search(&Corpus::build(&project, Scope::Everything), &calder);
    assert_eq!(everything.total_docs, 3 + 4 + 1);
    let note = everything.docs.last().unwrap();
    assert_eq!((note.doc.clone(), note.title.as_str()), (DocRef::Note("notes/old/names.md".into()), "old/names.md"));
}

#[test]
fn open_documents_text_replaces_the_saved_one() {
    let (_dir, project) = project();
    let mut corpus = Corpus::build(&project, Scope::Manuscript);
    let first = project.structure.scenes().next().unwrap().clone();
    assert!(corpus.set_text(&DocRef::Scene(first.clone()), &Field::Prose, "Unsaved Calder, Calder."));
    assert!(!corpus.set_text(&DocRef::Scene(first), &Field::Name, "x"));
    assert_eq!(search(&corpus, &query("calder")).docs[0].hits.len(), 2);
}

#[test]
fn replacing_a_closed_scene_moves_its_annotations_exactly() {
    let (_dir, mut project) = project();
    let b = slug("b");
    let prose = project.scene(&b).unwrap().prose().to_owned();
    let mut set = project.annotations(&b);
    // On "The harbour was quiet", after the first match; on the second
    // "Calder" itself; and on "ship", after both.
    let on = |s: &str| prose.find(s).map(|i| i..i + s.len()).unwrap();
    set.add(Annotation::new(Kind::Comment, "agent:claude"), Some(on("The harbour was quiet")), &prose);
    set.add(Annotation::new(Kind::Comment, AUTHOR_HUMAN), Some(on("Calder’s")), &prose);
    set.add(Annotation::new(Kind::Comment, AUTHOR_HUMAN), Some(on("ship")), &prose);
    project.set_annotations(&b, set).unwrap();

    let corpus = Corpus::build(&project, Scope::Manuscript);
    let edits = plan_doc(corpus.doc(&DocRef::Scene(b.clone())).unwrap(), &query("calder"), "Kaderly");
    assert_eq!(project.replace_text(&DocRef::Scene(b.clone()), &edits).unwrap(), 2);
    let text = project.scene(&b).unwrap().prose().to_owned();
    assert_eq!(text, "Kaderly came in. The harbour was quiet; Kaderly’s ship lay at anchor.");
    let quotes: Vec<String> =
        project.annotations(&b).iter().map(|(_, r)| text[r.unwrap().clone()].to_owned()).collect();
    assert_eq!(quotes, ["The harbour was quiet", "Kaderly’s", "ship"]);
    // Saved, anchors and all.
    let reopened = Project::open(project.root()).unwrap();
    assert!(reopened.scene(&b).unwrap().prose().starts_with("Kaderly came in."));
    let saved = fs::read_to_string(project.annotations_path(&b)).unwrap();
    assert!(saved.contains("\"quote\":\"Kaderly’s\""), "{saved}");
}

#[test]
fn replacements_create_no_previous_edits() {
    let (_dir, mut project) = project();
    let b = slug("b");
    let corpus = Corpus::build(&project, Scope::Manuscript);
    let edits = plan_doc(corpus.doc(&DocRef::Scene(b.clone())).unwrap(), &query("calder"), "Kade");
    project.replace_text(&DocRef::Scene(b.clone()), &edits).unwrap();
    assert!(project.annotations(&b).revision_marks().is_empty());
}

#[test]
fn replacing_a_stale_match_changes_nothing() {
    let (_dir, mut project) = project();
    let b = slug("b");
    let corpus = Corpus::build(&project, Scope::Manuscript);
    let edits = plan_doc(corpus.doc(&DocRef::Scene(b.clone())).unwrap(), &query("calder"), "Kade");
    project.save_scene_prose(&b, "Calder left. The harbour was empty.").unwrap();
    let err = project.replace_text(&DocRef::Scene(b.clone()), &edits).unwrap_err();
    assert!(err.to_string().contains("changed since the search"), "{err}");
    assert_eq!(project.scene(&b).unwrap().prose(), "Calder left. The harbour was empty.");
}

#[test]
fn replacing_in_the_codex_and_notes() {
    let (_dir, mut project) = project();
    let corpus = Corpus::build(&project, Scope::Everything);
    let calder = query("calder");
    for (doc, edits) in plan(&corpus, &calder, "kade") {
        if matches!(doc, DocRef::Scene(_)) {
            continue;
        }
        project.replace_text(&doc, &edits).unwrap();
    }
    let mara = project.entity(&slug("mara-calder")).unwrap();
    assert_eq!(mara.meta().name, "Mara Kade");
    assert_eq!(mara.meta().aliases, ["Kade", "the captain"]);
    assert_eq!(mara.meta().extra["summary"], "Kade’s daughter.");
    assert_eq!(mara.meta().extra["role"], "calder", "not a text field");
    assert_eq!(mara.prose(), "Mara Kade runs the harbour.");
    let event = project.records::<Event>().values().next().unwrap();
    assert_eq!((event.title.as_str(), event.summary.as_str()), ("Kade arrives", "The Gull docks; Kade is aboard."));
    assert_eq!(project.records::<Fact>().values().next().unwrap().statement, "Kade is a smuggler");
    assert_eq!(project.records::<Thread>().values().next().unwrap().title, "Kade’s debt");
    assert_eq!(fs::read_to_string(project.root().join("notes/old/names.md")).unwrap(), "Kade was Kade once.");
    assert_eq!(fs::read_to_string(project.root().join("notes/.hidden.md")).unwrap(), "Calder", "hidden: not a note");
    // Saved to disk.
    let reopened = Project::open(project.root()).unwrap();
    assert_eq!(reopened.entity(&slug("mara-calder")).unwrap().meta().name, "Mara Kade");
    // A path outside notes/ is refused.
    let edit = Replacement { field: Field::Prose, range: 0..1, found: "x".into(), with: "y".into() };
    assert!(project.replace_text(&DocRef::Note("../escape.md".into()), &[edit]).is_err());
}

#[test]
fn planning_scope_searches_built_in_author_without_planning_replacements() {
    let (_dir, mut project) = project();
    let chapter = project.structure.sections[0].id.clone();
    project.set_section_author(&chapter, Some("Rescue Author".into())).unwrap();
    let corpus = Corpus::build(&project, Scope::Planning);
    assert_eq!(search(&corpus, &query("Rescue Author")).docs[0].doc, DocRef::Section(chapter));
    assert!(plan(&corpus, &query("Rescue"), "Retreat").is_empty());
    assert_eq!(search(&Corpus::build(&project, Scope::Everything), &query("Rescue Author")).total_docs, 0);
}

#[test]
fn bookmark_search_keeps_snapshots_distinct_and_read_only() {
    let (_dir, mut project) = project();
    let header = concat!(
        "```longhand-web-v1\r\n",
        r#"{ "url":"https://example.test/tide","author":"Tide","publication":"Tide","accessed":"2024-02-29","unknown":"hidden" }"#, "\r\n",
        r#"{"id":"12345678-abcd-4abc-8def-123456789abc","text":"Tide\nTide","url":"https://example.test/tide","author":"Tide","publication":"Tide","accessed":"2024-02-29"}"#, "\r\n",
        r#"{"id":"12345678-abcd-4abc-8def-123456789abd","text":"Tide\nTide","url":"https://example.test/tide","author":"Tide","publication":"Tide","accessed":"2024-02-29"}"#, "\r\n",
        "```\r\n"
    );
    let raw = format!("{header}Tide");
    for root in ["notes", "research"] {
        let file = project.root().join(root).join("Tide.md");
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(&file, &raw).unwrap();
    }
    project.refresh();
    let desktop = Corpus::build_in(&project, SearchIn::ALL);
    let q = query("tide");
    assert_eq!(search(&desktop, &q).total, 30);
    assert_eq!(search(&desktop, &query("2024-02-29")).total, 6);
    assert_eq!(search(&desktop, &query("hidden")).total, 0);
    assert_eq!(search(&Corpus::build(&project, Scope::Everything), &q).total, 2);
    for root in ["notes", "research"] {
        let path = format!("{root}/Tide.md");
        let file = project.root().join(&path);
        let target = DocRef::Note(path);
        let doc = desktop.doc(&target).unwrap();
        let (edits, protected) = plan_matches(doc, &q, "Port");
        assert_eq!(protected, 13);
        assert_eq!(edits.len(), 2);
        assert_eq!(plan_doc(doc, &q, "Port"), edits);
        let mut ids = Vec::new();
        for (field, value) in &doc.fields {
            let Field::Web(web) = field else { continue };
            if web.part == WebPart::Text {
                ids.push(web.excerpt_id.as_ref().unwrap());
                assert_eq!(value, "Tide\nTide");
            }
            let range = 0..value.len();
            assert!(doc.replacement(field, range.clone(), &q, "Port").is_none());
            let mut forged = edits.clone();
            forged.push(Replacement { field: field.clone(), range, found: value.clone(), with: "Port".into() });
            assert!(project.replace_text(&target, &forged).is_err());
            assert_eq!(fs::read_to_string(&file).unwrap(), raw);
        }
        assert_eq!(ids.len(), 2);
        assert_ne!(ids.first(), ids.last());
        let mut stale = edits.clone();
        stale.last_mut().unwrap().found = "Old!".into();
        assert!(project.replace_text(&target, &stale).is_err());
        assert_eq!(fs::read_to_string(&file).unwrap(), raw);
        assert_eq!(project.replace_text(&target, &edits).unwrap(), 2);
        assert_eq!(fs::read_to_string(file.with_file_name("Port.md")).unwrap(), format!("{header}Port"));
    }
}
