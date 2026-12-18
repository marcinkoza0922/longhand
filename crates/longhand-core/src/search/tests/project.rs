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
    assert_eq!(project.replace_text(&DocRef::Scene(b.clone()), &edits, None).unwrap(), 2);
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
fn replacements_in_a_revision_pass_are_marked() {
    let (_dir, mut project) = project();
    let pass = project.add_revision_pass("Names").unwrap();
    let b = slug("b");
    let corpus = Corpus::build(&project, Scope::Manuscript);
    let edits = plan_doc(corpus.doc(&DocRef::Scene(b.clone())).unwrap(), &query("calder"), "Kade");
    project.replace_text(&DocRef::Scene(b.clone()), &edits, Some(pass.as_str())).unwrap();
    let set = project.annotations(&b);
    assert_eq!(set.count_pass(pass.as_str()), 2);
    let text = project.scene(&b).unwrap().prose();
    let marks: Vec<(String, String)> =
        set.iter().map(|(a, r)| (text[r.unwrap().clone()].to_owned(), a.original.clone().unwrap())).collect();
    assert_eq!(marks, [("Kade".into(), "Calder".into()), ("Kade".into(), "Calder".into())]);
}

#[test]
fn replacing_a_stale_match_changes_nothing() {
    let (_dir, mut project) = project();
    let b = slug("b");
    let corpus = Corpus::build(&project, Scope::Manuscript);
    let edits = plan_doc(corpus.doc(&DocRef::Scene(b.clone())).unwrap(), &query("calder"), "Kade");
    project.save_scene_prose(&b, "Calder left. The harbour was empty.").unwrap();
    let err = project.replace_text(&DocRef::Scene(b.clone()), &edits, None).unwrap_err();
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
        project.replace_text(&doc, &edits, None).unwrap();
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
    assert!(project.replace_text(&DocRef::Note("../escape.md".into()), &[edit], None).is_err());
}

#[test]
fn planning_scope_searches_names_and_display_values_but_never_plans_replacements() {
    use crate::fields::{Field as PlanningField, FieldKind};
    let (_dir, mut project) = project();
    let chapter = project.structure.sections[0].id.clone();
    project.set_fields(vec![
        PlanningField::new("level:chapter", "arc", "Dramatic goal", FieldKind::Text),
        PlanningField::new("scene", "clue", "Witness", FieldKind::Ref),
    ]).unwrap();
    project.set_section_field(&chapter, "arc", Some("Rescue".into())).unwrap();
    project.set_scene_field(&slug("a"), "clue", Some("mara-calder".into())).unwrap();
    let corpus = Corpus::build(&project, Scope::Planning);
    assert_eq!(search(&corpus, &query("dramatic goal")).total_docs, 2);
    assert_eq!(search(&corpus, &query("witness")).total_docs, 3);
    assert_eq!(search(&corpus, &query("rescue")).docs[0].doc, DocRef::Section(chapter));
    let hit = search(&corpus, &query("Mara Calder"));
    assert_eq!(hit.docs[0].doc, DocRef::Scene(slug("a")));
    assert_eq!(hit.docs[0].hits[0].field, Field::Value("clue".into()));
    assert!(plan(&corpus, &query("Mara"), "Mina").is_empty());
    assert!(plan(&corpus, &query("Rescue"), "Retreat").is_empty());
    assert_eq!(search(&Corpus::build(&project, Scope::Everything), &query("rescue")).total_docs, 0);
}

#[test]
fn guidance_is_searchable_but_never_replaced() {
    use crate::editorial::Guide;
    use crate::generated::{BEGIN_MARKER, END_MARKER};

    let (_dir, mut project) = project();
    let root = project.root().to_owned();
    Guide::Style.save(&root, None, "Calder’s dock").unwrap();
    Guide::Standing.save(&root, None, "Refer to Calder").unwrap();
    let agents = format!("Calder\n{BEGIN_MARKER}\nCalder\n{END_MARKER}\nCalder");
    fs::write(root.join(Guide::Agents.path()), &agents).unwrap();
    let calder = query("Calder");
    let corpus = Corpus::build(&project, Scope::Editorial);
    let results = search(&corpus, &calder);
    assert_eq!((results.total, results.guide_matches, results.guide_docs), (4, 4, 3));
    assert_eq!(results.hit(3).unwrap().1.range.start, agents.rfind("Calder").unwrap());
    assert!(plan(&corpus, &calder, "Kader").is_empty());
    let all = Corpus::build(&project, Scope::Everything);
    let results = search(&all, &calder);
    assert_eq!(results.guide_matches, 4);
    let replacements = plan(&all, &calder, "Kader");
    assert_eq!(replacements.len(), results.total_docs - results.guide_docs);
    assert_eq!(replacements.iter().map(|(_, edits)| edits.len()).sum::<usize>(), results.total - 4);
    let edit = Replacement { field: Field::Prose, range: 0..6, found: "Calder".into(), with: "Kader".into() };
    assert!(project.replace_text(&DocRef::Guide(Guide::Style), &[edit], None).is_err());
    assert_eq!(Guide::Style.read(&root).unwrap().unwrap(), "Calder’s dock");
}
