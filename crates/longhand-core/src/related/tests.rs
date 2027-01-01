//! Identity, storage and recovery across project operations.
use super::*;
use crate::{export::archive, research::media::Observation};
use std::fs;

fn project() -> (tempfile::TempDir, Project, Slug, ItemPath) {
    let dir = tempfile::tempdir().unwrap();
    let mut p = Project::create(dir.path().join("Novel"), "Test").unwrap();
    let scene = p.documents().next().unwrap().0.clone();
    let page = p.create_note(None, "Ford", None).unwrap();
    (dir, p, scene, ItemPath::from_note(&page).unwrap())
}
#[test]
fn related_items_survive_split_merge_id_changes_and_archive() {
    let (dir, mut p, scene, path) = project();
    assert!(!p.root().join(FILE).exists());
    p.save_document_prose(&scene, "One.\n\nTwo.").unwrap();
    assert!(p.relate(Kind::Scene, scene.clone(), &path, None).unwrap());
    assert!(!p.relate(Kind::Scene, scene.clone(), &path, None).unwrap());
    let second = p.split_document(&scene, 6, "Second").unwrap();
    assert_eq!(Relations::read(p.root()).unwrap().rows()[0].owner, scene);
    p.relate(Kind::Scene, second.clone(), &path, None).unwrap();
    let other = p.create_research_page(None, "Chart", None).unwrap();
    p.relate(
        Kind::Scene,
        second.clone(),
        &ItemPath::from_note(&other).unwrap(),
        None,
    )
    .unwrap();
    p.merge_documents(&scene, &second, false).unwrap();
    let new = Slug::new("crossing").unwrap();
    p.change_document_id(&scene, &new).unwrap();
    let data = Relations::read(p.root()).unwrap();
    assert_eq!(data.rows().len(), 2);
    assert!(data.rows().iter().all(|r| r.owner == new));
    let zip = dir.path().join("Novel.longhand.zip");
    archive::write(p.root(), &zip, archive::ArchiveOptions::default()).unwrap();
    let copy = archive::unpack(&zip, &dir.path().join("copy")).unwrap();
    assert_eq!(Relations::read(&copy).unwrap(), data);
}

#[test]
fn entry_and_page_identity_survive_moves_and_reject_accidental_reuse() {
    let (_dir, mut p, _, path) = project();
    let ty = Slug::new("character").unwrap();
    let entry = p.create_entity(&ty, "Mara").unwrap();
    p.relate(Kind::Entry, entry.clone(), &path, None).unwrap();
    let new = Slug::new("eve").unwrap();
    p.change_entity_id(&entry, &new).unwrap();
    let note = p.entity_to_note(&new, None).unwrap();
    assert_ne!(p.create_entity(&ty, "Eve").unwrap(), new);
    assert_eq!(p.note_to_codex(&note, &ty).unwrap(), new);
    let moved = p.rename_note(&path.note_path().unwrap(), "Map").unwrap();
    let data = Relations::read(p.root()).unwrap();
    let row = data.rows()[0].clone();
    assert_eq!(row.owner, new);
    assert_eq!(
        Index::read(p.root())
            .unwrap()
            .find(&ItemPath::from_note(&moved).unwrap()),
        Some(row.item)
    );
    p.delete_note(&moved).unwrap();
    let replacement = p.create_note(None, "Map", None).unwrap();
    p.relate(
        Kind::Entry,
        new,
        &ItemPath::from_note(&replacement).unwrap(),
        None,
    )
    .unwrap();
    let latest = Relations::read(p.root()).unwrap();
    assert_ne!(latest.rows()[0].item, latest.rows()[1].item);
    assert!(data.remove(p.root(), &latest.rows()[0]).is_err());
    fs::write(p.root().join(FILE), "damaged").unwrap();
    assert!(latest.remove(p.root(), &row).is_err());
    assert!(Relations::read(p.root()).is_err());
}

#[test]
fn recording_and_observation_are_distinct_and_dangling_rows_are_removable() {
    let (_dir, mut p, scene, _) = project();
    fs::write(p.root().join("notes/test.wav"), b"reference").unwrap();
    p.refresh();
    let path = ItemPath::parse("notes/test.wav").unwrap();
    p.relate(Kind::Scene, scene.clone(), &path, None).unwrap();
    let item = Index::read(p.root()).unwrap().find(&path).unwrap();
    let id = Uuid::new_v4();
    let marks = Marks {
        observations: vec![Observation {
            id: id.to_string(),
            digest: "a".repeat(64),
            start_ms: 1100,
            end_ms: None,
            text: "Ferry".into(),
        }],
    };
    marks.save(p.root(), item, &Marks::default()).unwrap();
    p.relate(Kind::Scene, scene.clone(), &path, Some(id))
        .unwrap();
    Marks::default().save(p.root(), item, &marks).unwrap();
    assert!(p.relate(Kind::Scene, scene, &path, Some(id)).is_err());
    let data = Relations::read(p.root()).unwrap();
    assert_eq!(data.rows().len(), 2);
    let row = data.rows()[1].clone();
    data.remove(p.root(), &row).unwrap();
    assert_eq!(Relations::read(p.root()).unwrap().rows()[0].detail, None);
}

#[test]
fn stale_choices_do_not_upgrade_or_assign_ids() {
    let (_dir, mut p, scene, path) = project();
    let format = p.manifest.format;
    assert!(
        p.relate(Kind::Scene, scene.clone(), &path, Some(Uuid::new_v4()))
            .is_err()
    );
    fs::remove_file(p.document_path(&scene)).unwrap();
    assert!(p.relate(Kind::Scene, scene, &path, None).is_err());
    assert_eq!(p.manifest.format, format);
    assert!(Index::read(p.root()).unwrap().find(&path).is_none());
    assert!(!p.root().join(FILE).exists());
}

#[test]
fn ignored_relations_and_identities_cannot_silently_skip_history() {
    let (_dir, mut p, scene, path) = project();
    crate::vcs::ignore_file(p.root(), FILE).unwrap();
    assert!(Relations::check_history(p.root()).is_err());
    fs::write(p.root().join(".gitignore"), "/item-links/\n").unwrap();
    assert!(Relations::check_history(p.root()).is_ok());
    assert!(p.relate(Kind::Scene, scene, &path, None).is_err());
    assert!(!p.root().join(FILE).exists());
}
