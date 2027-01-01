//! Staleness: records go stale when the scenes they were based on change.

use super::*;

#[test]
fn records_go_stale_when_their_scenes_change_or_go() {
    let (_dir, mut project) = project();
    let (dockside, letter) = (slug("dockside"), slug("the-letter"));
    let hash = project.document_hash(&dockside).unwrap();
    assert_eq!(hash, prose_hash("The ship came in."));
    assert_eq!(project.document_hash(&slug("nowhere")), None);
    let letter_hash = project.document_hash(&letter).unwrap();
    let arrival = record::<Event>(&mut project, "Arrival", |e| {
        e.provenance = Provenance::Agent;
        e.source_hashes.insert(dockside.clone(), hash.clone());
        e.source_hashes.insert(letter.clone(), letter_hash.clone());
    });
    let thread = record::<Thread>(&mut project, "Main", |t| {
        t.source_hashes.insert(letter.clone(), letter_hash.clone());
    });
    let mara = slug("mara-voss");
    let mut meta = project.entity(&mara).unwrap().meta().clone();
    meta.source_hashes.insert(dockside.clone(), hash.clone());
    project.overwrite_entity(meta, "").unwrap();
    assert!(project.stale_records().is_empty());
    assert_eq!(project.based_on(&dockside), [RecordRef::Entity(arrival.clone()), RecordRef::Entity(mara.clone())]);

    // Changing the frontmatter isn't changing the scene.
    let mut meta = project.document(&dockside).unwrap().meta().clone();
    meta.synopsis = "Arrival.".into();
    project.set_document_meta(meta).unwrap();
    assert!(project.stale_records().is_empty());

    project.save_document_prose(&dockside, "The ship came in late.").unwrap();
    project.delete_document(&letter).unwrap();
    let stale = project.stale_records();
    assert_eq!(
        stale,
        [
            StaleRecord {
                record: RecordRef::Entity(arrival.clone()),
                scenes: vec![(dockside.clone(), StaleReason::Changed), (letter.clone(), StaleReason::Missing)]
            },
            StaleRecord { record: RecordRef::Entity(mara.clone()), scenes: vec![(dockside.clone(), StaleReason::Changed)] },
            StaleRecord { record: RecordRef::Thread(thread.clone()), scenes: vec![(letter.clone(), StaleReason::Missing)] },
        ]
    );
    assert_eq!(project.staleness(&RecordRef::Entity(arrival.clone())), Some(stale[0].clone()));
    assert_eq!(project.staleness(&RecordRef::Fact(slug("nothing"))), None);

    // Marking up to date restamps and drops, and keeps provenance.
    project.mark_up_to_date(&RecordRef::Entity(arrival.clone())).unwrap();
    let event = project.record::<Event>(&arrival).unwrap();
    assert_eq!(event.provenance, Provenance::Agent);
    assert_eq!(event.source_hashes, [(dockside.clone(), project.document_hash(&dockside).unwrap())].into());
    project.mark_up_to_date(&RecordRef::Entity(mara.clone())).unwrap();
    assert_eq!(project.entity(&mara).unwrap().meta().provenance, Provenance::Human);
    project.mark_up_to_date(&RecordRef::Thread(thread.clone())).unwrap();
    assert!(project.record::<Thread>(&thread).unwrap().source_hashes.is_empty());
    assert!(project.stale_records().is_empty());
    assert!(project.mark_up_to_date(&RecordRef::Fact(slug("nothing"))).is_err());

    let reopened = Project::open(project.root()).unwrap();
    assert!(reopened.stale_records().is_empty());
    assert_eq!(reopened.based_on(&dockside).len(), 2);
}
