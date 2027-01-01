//! Field-level Codex diffs, decomposed full-name links, date field links,
//! explicit alias renames, and the final preflight.

use std::collections::BTreeMap;
use std::fs;

use serde_json::json;

use super::*;
use crate::annotation::{AUTHOR_HUMAN, Annotation, Kind};
use crate::entity::{FIRST_NAME_KEY, LAST_NAME_KEY, sync_parts_from_name};
use crate::search::DocRef;

fn slug(s: &str) -> Slug {
    Slug::new(s).unwrap()
}

fn names_for(p: &mut Project, id: &Slug, name: &str, aliases: &[&str]) {
    let mut meta = p.entity(id).unwrap().meta().clone();
    let prev = meta.name.clone();
    let ty = p.resolved_entity_type(&meta.kind);
    meta.name = name.into();
    sync_parts_from_name(&mut meta, ty.as_ref(), &prev);
    meta.aliases = aliases.iter().map(|s| s.to_string()).collect();
    p.save_entity(meta, "").unwrap();
}

fn snapshot(p: &Project, id: &Slug) -> EntrySnapshot {
    EntrySnapshot { meta: p.entity(id).unwrap().meta().clone(), linker: p.linker().clone() }
}

fn rename(p: &mut Project, id: &Slug) -> Review {
    let before = snapshot(p, id);
    names_for(p, id, "Marina Kader", &["the sailor", "Kai", "Kader"]);
    let alias_renames = BTreeMap::from([("the pilot".into(), "the sailor".into()), ("Cal".into(), "Kai".into())]);
    Review::capture(p, id, &before, &alias_renames).unwrap()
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
    p.save_document_prose(&scene, text).unwrap();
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
    assert_eq!(
        review.hits.iter().map(|h| h.proposed.as_deref()).collect::<Vec<_>>(),
        [Some("Marina Kader"), Some("The sailor"), Some("Kai")]
    );
    assert!(review.hits[0].context.after.starts_with("’s,"));
    let choices: BTreeMap<usize, String> = review
        .hits
        .iter()
        .enumerate()
        .filter_map(|(i, h)| Some((i, h.proposed.clone()?)))
        .collect();
    let batch = review.plan(&p, &choices).unwrap();
    for (id, edits) in batch {
        p.replace_text(&DocRef::Scene(id), &edits).unwrap();
    }
    let p = Project::open(dir.path()).unwrap();
    let saved = p.document(&scene).unwrap().prose();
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
fn first_name_only_edit_updates_only_first_name_in_full_and_standalone_mentions() {
    let dir = tempfile::tempdir().unwrap();
    let mut p = Project::create(dir.path(), "Novel").unwrap();
    let id = p.create_entity(&slug("character"), "Michael Reinford").unwrap();
    let scene = slug("untitled-scene");
    p.save_document_prose(&scene, "Michael Reinford laughed. Michael waved. Reinford left.").unwrap();

    let before = snapshot(&p, &id);
    let mut meta = p.entity(&id).unwrap().meta().clone();
    meta.set_field(FIRST_NAME_KEY, Some(json!("David")));
    meta.name = "David Reinford".into();
    p.save_entity(meta, "").unwrap();

    let review = Review::capture(&p, &id, &before, &BTreeMap::new()).unwrap();
    assert_eq!(review.hits.iter().map(|h| h.context.matched.as_str()).collect::<Vec<_>>(), ["Michael", "Michael"]);
    assert_eq!(review.hits.iter().map(|h| h.field_label.as_str()).collect::<Vec<_>>(), ["First name", "First name"]);
    let choices: BTreeMap<usize, String> = review
        .hits
        .iter()
        .enumerate()
        .filter_map(|(i, h)| Some((i, h.proposed.clone()?)))
        .collect();
    for (sid, edits) in review.plan(&p, &choices).unwrap() {
        p.replace_text(&DocRef::Scene(sid), &edits).unwrap();
    }
    assert_eq!(p.document(&scene).unwrap().prose(), "David Reinford laughed. David waved. Reinford left.");
}

#[test]
fn manual_field_link_updates_birthdate_preserving_yearless_style() {
    let dir = tempfile::tempdir().unwrap();
    let mut p = Project::create(dir.path(), "Novel").unwrap();
    let id = p.create_entity(&slug("character"), "Michael Reinford").unwrap();
    let mut meta = p.entity(&id).unwrap().meta().clone();
    meta.set_field("born", Some(json!("1990-04-10")));
    p.save_entity(meta, "").unwrap();

    let scene = slug("untitled-scene");
    let text = "His birthday was April 10, not April 10, 1990.";
    p.save_document_prose(&scene, text).unwrap();
    let mut notes = p.annotations(&scene);
    let first = text.find("April 10").unwrap();
    let mut link1 = Annotation::new(Kind::Link, AUTHOR_HUMAN);
    link1.target = Some(id.clone());
    link1.field = Some("born".into());
    notes.add(link1, Some(first..first + "April 10".len()), text);
    let second = text.find("April 10, 1990").unwrap();
    let mut link2 = Annotation::new(Kind::Link, AUTHOR_HUMAN);
    link2.target = Some(id.clone());
    link2.field = Some("born".into());
    notes.add(link2, Some(second..second + "April 10, 1990".len()), text);
    p.set_annotations(&scene, notes).unwrap();

    let before = snapshot(&p, &id);
    let mut meta = p.entity(&id).unwrap().meta().clone();
    meta.set_field("born", Some(json!("1990-06-03")));
    p.save_entity(meta, "").unwrap();

    let review = Review::capture(&p, &id, &before, &BTreeMap::new()).unwrap();
    assert_eq!(review.hits.len(), 2);
    assert_eq!(review.hits[0].proposed.as_deref(), Some("June 3"));
    assert_eq!(review.hits[1].proposed.as_deref(), Some("3 June 1990"));
    let choices: BTreeMap<usize, String> = BTreeMap::from([(0, "June 3".into()), (1, "June 3, 1990".into())]);
    for (sid, edits) in review.plan(&p, &choices).unwrap() {
        p.replace_text(&DocRef::Scene(sid), &edits).unwrap();
    }
    assert_eq!(p.document(&scene).unwrap().prose(), "His birthday was June 3, not June 3, 1990.");
    // Both field links stay anchored on the updated dates.
    let overrides = p.annotations(&scene).link_overrides();
    assert_eq!(overrides.len(), 2);
    assert!(overrides.iter().all(|o| o.field.as_deref() == Some("born")));
}

#[test]
fn formatting_book_order_and_unplaced_scenes() {
    let dir = tempfile::tempdir().unwrap();
    let mut p = Project::create(dir.path(), "Novel").unwrap();
    let id = p.create_entity(&slug("character"), "Mara Calder").unwrap();
    let first = slug("untitled-scene");
    p.save_document_prose(&first, "*Mara Calder*’s.").unwrap();
    let chapter = p.structure.sections[0].id.clone();
    let loose = p.append_document(&chapter, "Loose").unwrap();
    p.save_document_prose(&loose, "Mara Calder").unwrap();
    p.place_document(&loose, None).unwrap();
    p.convert_to_series("Harbour").unwrap();
    let book = p.create_section(&slug("manuscript"), "Open Water", Some(&slug("harbour"))).unwrap();
    let next = p.create_chapter("Departure").unwrap();
    let sequel = p.append_document(&next, "Sea").unwrap();
    p.save_document_prose(
        &sequel,
        "**[Mara Calder]{.run color=#aa1133}**. Mara [Calder]{.run italic=yes}! [Mara]{.run bold=yes} Calder.",
    )
    .unwrap();
    let review = rename(&mut p, &id);
    assert_eq!(
        review.scenes.iter().map(|s| s.book.clone()).collect::<Vec<_>>(),
        [Book::Manuscript(slug("harbour")), Book::Manuscript(book), Book::Unplaced]
    );
    let choices: BTreeMap<usize, String> = (0..4).map(|i| (i, "Marina Kader".into())).collect();
    let batch = review.plan(&p, &choices).unwrap();
    assert_eq!(batch.len(), 2);
    for (id, edits) in batch {
        p.replace_text(&DocRef::Scene(id), &edits).unwrap();
    }
    let p = Project::open(dir.path()).unwrap();
    assert_eq!(p.document(&first).unwrap().prose(), "*Marina Kader*’s.");
    assert_eq!(
        p.document(&sequel).unwrap().prose(),
        "**[Marina Kader]{.run color=#aa1133}**. Marina [Kader]{.run italic=yes}! [Marina]{.run bold=yes} Kader."
    );
    assert_eq!(p.document(&loose).unwrap().prose(), "Mara Calder");
}

#[test]
fn validate_entry_scene_and_overrides_even_before_the_watcher_runs() {
    let dir = tempfile::tempdir().unwrap();
    let mut p = Project::create(dir.path(), "Novel").unwrap();
    let id = p.create_entity(&slug("character"), "Mara Calder").unwrap();
    let scene = slug("untitled-scene");
    let text = "Mara Calder left.";
    p.save_document_prose(&scene, text).unwrap();
    let review = rename(&mut p, &id);
    let selected = BTreeMap::from([(0, "Marina Kader".into())]);
    for path in [p.entity_path(&id).unwrap(), p.document_path(&scene)] {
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
    p.reload_document(&scene).unwrap();
    assert!(review.plan(&p, &selected).is_err());
    assert_eq!(p.document(&scene).unwrap().prose(), text);
}

#[test]
fn a_new_competing_entry_cannot_steal_or_free_a_match_during_autosave() {
    let dir = tempfile::tempdir().unwrap();
    let mut p = Project::create(dir.path(), "Novel").unwrap();
    let id = p.create_entity(&slug("character"), "Mara Calder").unwrap();
    let scene = slug("untitled-scene");
    p.save_document_prose(&scene, "Mara Calder left.").unwrap();
    let before = snapshot(&p, &id);
    names_for(&mut p, &id, "Mara K", &[]);
    let other = p.create_entity(&slug("character"), "Mara Calder").unwrap();
    names_for(&mut p, &id, "Mara Kader", &[]);
    let review = Review::capture(&p, &id, &before, &BTreeMap::new()).unwrap();
    assert!(review.hits.is_empty());
    names_for(&mut p, &id, "Mara Calder", &[]);
    let ambiguous = snapshot(&p, &id);
    names_for(&mut p, &other, "Mary Hudson", &[]);
    names_for(&mut p, &id, "Mara Kader", &[]);
    assert!(Review::capture(&p, &id, &ambiguous, &BTreeMap::new()).unwrap().hits.is_empty());
}

#[test]
fn last_name_edit_leaves_first_name_alone() {
    let dir = tempfile::tempdir().unwrap();
    let mut p = Project::create(dir.path(), "Novel").unwrap();
    let id = p.create_entity(&slug("character"), "Michael Reinford").unwrap();
    let scene = slug("untitled-scene");
    p.save_document_prose(&scene, "Michael Reinford and Reinford talked to Michael.").unwrap();

    let before = snapshot(&p, &id);
    let mut meta = p.entity(&id).unwrap().meta().clone();
    meta.set_field(LAST_NAME_KEY, Some(json!("Vance")));
    meta.name = "Michael Vance".into();
    p.save_entity(meta, "").unwrap();

    let review = Review::capture(&p, &id, &before, &BTreeMap::new()).unwrap();
    assert_eq!(review.hits.iter().map(|h| h.context.matched.as_str()).collect::<Vec<_>>(), ["Reinford", "Reinford"]);
    let choices: BTreeMap<usize, String> = review
        .hits
        .iter()
        .enumerate()
        .filter_map(|(i, h)| Some((i, h.proposed.clone()?)))
        .collect();
    for (sid, edits) in review.plan(&p, &choices).unwrap() {
        p.replace_text(&DocRef::Scene(sid), &edits).unwrap();
    }
    assert_eq!(p.document(&scene).unwrap().prose(), "Michael Vance and Vance talked to Michael.");
}
