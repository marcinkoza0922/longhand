//! Old links, context, explicit aliases and the final preflight.

use super::*;
use crate::annotation::{AUTHOR_HUMAN, Annotation, Kind};
use crate::search::DocRef;
use crate::structure::schema::LevelChange;
use std::fs;

fn slug(s: &str) -> Slug {
    Slug::new(s).unwrap()
}

fn names_for(p: &mut Project, id: &Slug, name: &str, aliases: &[&str]) {
    let mut meta = p.entity(id).unwrap().meta().clone();
    meta.name = name.into();
    meta.aliases = aliases.iter().map(|s| s.to_string()).collect();
    p.save_entity(meta, "").unwrap();
}

fn rename(p: &mut Project, id: &Slug) -> Review {
    let before = p.linker().clone();
    let meta = p.entity(id).unwrap().meta();
    let old = Names::new(&meta.name, &meta.aliases);
    names_for(p, id, "Marina Kader", &["the sailor", "Kai", "Kader"]);
    Review::capture(p, id, old, &before).unwrap()
}

#[test]
fn only_linked_spellings_and_explicitly_chosen_aliases_change() {
    let dir = tempfile::tempdir().unwrap();
    let mut p = Project::create(dir.path(), "Novel").unwrap();
    let kind = slug("character");
    let id = p.create_entity(&kind, "Mara Calder").unwrap();
    names_for(&mut p, &id, "Mara Calder", &["Mara", "Calder", "the pilot", "Cal"]);
    let other = p.create_entity(&kind, "Mara White").unwrap();
    names_for(&mut p, &other, "Mara White", &["Mara", "Calder", "Cal"]);
    let scene = slug("untitled-scene");
    let text = "Mara Calder’s, Mara White's. Mara, Calder and Cal. The pilot left.\n\nCal saw the captain. Mara Calder! Mara Calder?";
    p.save_scene_prose(&scene, text).unwrap();
    let mut notes = p.annotations(&scene);
    for (needle, target) in [
        ("Cal saw", Some(id.clone())),
        ("the captain", Some(id.clone())),
        ("Mara Calder!", Some(other.clone())),
        ("Mara Calder?", None),
    ] {
        let start = text.find(needle).unwrap();
        let len = needle.trim_end_matches(['!', '?']).trim_end_matches(" saw").len();
        let mut note = Annotation::new(if target.is_some() { Kind::Link } else { Kind::NoLink }, AUTHOR_HUMAN);
        note.target = target;
        notes.add(note, Some(start..start + len), text);
    }
    p.set_annotations(&scene, notes).unwrap();
    let review = rename(&mut p, &id);
    assert_eq!(
        review.hits.iter().map(|h| h.context.matched.as_str()).collect::<Vec<_>>(),
        ["Mara Calder", "The pilot", "Cal"]
    );
    assert!(review.hits[0].context.after.starts_with("’s,"));
    let batch = review.plan(&p, &BTreeMap::from([(0, 0), (1, 1), (2, 2)])).unwrap();
    for (id, edits) in batch {
        p.replace_text(&DocRef::Scene(id), &edits, None).unwrap();
    }
    let p = Project::open(dir.path()).unwrap();
    let saved = p.scene(&scene).unwrap().prose();
    assert_eq!(
        saved,
        "Marina Kader’s, Mara White's. Mara, Calder and Cal. The sailor left.\n\nKai saw the captain. Mara Calder! Mara Calder?"
    );
    let overrides = p.annotations(&scene).link_overrides();
    let linked: Vec<_> =
        p.linker().find_with(saved, &overrides).into_iter().map(|m| (&saved[m.range], m.entity)).collect();
    assert!(linked.contains(&("Kai", id.clone())));
    assert!(linked.contains(&("the captain", id)));
    assert!(linked.contains(&("Mara Calder", other)));
}

#[test]
fn formatting_book_order_and_unplaced_scenes() {
    let dir = tempfile::tempdir().unwrap();
    let mut p = Project::create(dir.path(), "Novel").unwrap();
    let id = p.create_entity(&slug("character"), "Mara Calder").unwrap();
    let first = slug("untitled-scene");
    p.save_scene_prose(&first, "*Mara Calder*’s.").unwrap();
    let chapter = p.structure.sections[0].id.clone();
    let loose = p.create_scene(&chapter, "Loose").unwrap();
    p.save_scene_prose(&loose, "Mara Calder").unwrap();
    p.structure.sections[0].scenes.retain(|s| s != &loose);
    p.save_structure().unwrap();
    p.change_levels(&LevelChange::Series { title: "Harbour".into() }).unwrap();
    let book = p.create_section(&slug("manuscript"), "Open Water", Some(&slug("harbour"))).unwrap();
    let next = p.create_chapter("Departure").unwrap();
    let sequel = p.create_scene(&next, "Sea").unwrap();
    p.save_scene_prose(
        &sequel,
        "**[Mara Calder]{.run color=#aa1133}**. Mara [Calder]{.run italic=yes}! [Mara]{.run bold=yes} Calder.",
    )
    .unwrap();
    let review = rename(&mut p, &id);
    assert_eq!(
        review.scenes.iter().map(|s| s.book.clone()).collect::<Vec<_>>(),
        [Book::Manuscript(slug("harbour")), Book::Manuscript(book), Book::Unplaced]
    );
    let batch = review.plan(&p, &BTreeMap::from([(0, 0), (1, 0), (2, 0), (3, 0)])).unwrap();
    assert_eq!(batch.len(), 2);
    for (id, edits) in batch {
        p.replace_text(&DocRef::Scene(id), &edits, None).unwrap();
    }
    let p = Project::open(dir.path()).unwrap();
    assert_eq!(p.scene(&first).unwrap().prose(), "*Marina Kader*’s.");
    assert_eq!(
        p.scene(&sequel).unwrap().prose(),
        "**[Marina Kader]{.run color=#aa1133}**. Marina [Kader]{.run italic=yes}! [Marina]{.run bold=yes} Kader."
    );
    assert_eq!(p.scene(&loose).unwrap().prose(), "Mara Calder");
}

#[test]
fn validate_entry_scene_and_overrides_even_before_the_watcher_runs() {
    let dir = tempfile::tempdir().unwrap();
    let mut p = Project::create(dir.path(), "Novel").unwrap();
    let id = p.create_entity(&slug("character"), "Mara Calder").unwrap();
    let scene = slug("untitled-scene");
    let text = "Mara Calder left.";
    p.save_scene_prose(&scene, text).unwrap();
    let review = rename(&mut p, &id);
    let selected = BTreeMap::from([(0, 0)]);
    for path in [p.entity_path(&id).unwrap(), p.scene_path(&scene)] {
        let bytes = fs::read(&path).unwrap();
        fs::write(&path, "Changed").unwrap();
        assert!(review.plan(&p, &selected).is_err());
        fs::remove_file(&path).unwrap();
        assert!(review.plan(&p, &selected).is_err());
        fs::write(&path, bytes).unwrap();
    }
    assert!(review.plan(&p, &selected).is_ok());
    let mut outside = Project::open(dir.path()).unwrap();
    let mut notes = outside.annotations(&scene);
    notes.add(Annotation::new(Kind::NoLink, AUTHOR_HUMAN), Some(0..11), text);
    outside.set_annotations(&scene, notes).unwrap();
    assert!(review.plan(&p, &selected).is_err());
    p.reload_scene(&scene).unwrap();
    assert!(review.plan(&p, &selected).is_err());
    assert_eq!(p.scene(&scene).unwrap().prose(), text);
}

#[test]
fn a_new_competing_entry_cannot_steal_or_free_a_match_during_autosave() {
    let dir = tempfile::tempdir().unwrap();
    let mut p = Project::create(dir.path(), "Novel").unwrap();
    let id = p.create_entity(&slug("character"), "Mara Calder").unwrap();
    let scene = slug("untitled-scene");
    p.save_scene_prose(&scene, "Mara Calder left.").unwrap();
    let old = Names::new("Mara Calder", &[]);
    let before = p.linker().clone();
    names_for(&mut p, &id, "Mara K", &[]);
    let other = p.create_entity(&slug("character"), "Mara Calder").unwrap();
    names_for(&mut p, &id, "Mara Kader", &[]);
    let review = Review::capture(&p, &id, old.clone(), &before).unwrap();
    assert!(review.hits.is_empty());
    names_for(&mut p, &id, "Mara Calder", &[]);
    let ambiguous = p.linker().clone();
    names_for(&mut p, &other, "Mary Hudson", &[]);
    names_for(&mut p, &id, "Mara Kader", &[]);
    assert!(Review::capture(&p, &id, old, &ambiguous).unwrap().hits.is_empty());
}
