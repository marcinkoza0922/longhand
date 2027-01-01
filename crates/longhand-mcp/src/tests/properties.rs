//! Compare substantive writes across provenance using reopened records.

use super::*;
use longhand_core::entity::EntityFile;
use proptest::prelude::*;

proptest! {
    #![proptest_config(ProptestConfig::with_cases(8))]

    // docs/spec/agents.md#agent-014
    #[test]
    fn entry_update_respects_provenance_and_private_highlights(summary in "[a-z]{3,20}") {
        for provenance in [Provenance::Human, Provenance::Confirmed, Provenance::Agent] {
            let dir = tempfile::tempdir().unwrap();
            let root = dir.path().join("novel");
            let mut project = Project::create(&root, "Novel").unwrap();
            let id = project.create_entity(&slug("character"), "Mara").unwrap();
            project.set_entity_provenance(&id, provenance).unwrap();
            let document = project.reading_order().first().unwrap().clone();
            project.save_document_prose(&document, "Mara waits.").unwrap();
            let mut notes = project.annotations(&document);
            let private = notes.add(Annotation::new(Kind::ReaderHighlight, "human"), Some(0..4), "Mara waits.");
            let mut comment = Annotation::new(Kind::Comment, "human");
            comment.body = "Check the timing".into();
            notes.add(comment, Some(5..10), "Mara waits.");
            project.set_annotations(&document, notes).unwrap();
            let files: Vec<_> = project.documents().map(|(id, _)| project.document_path(id))
                .map(|path| (fs::read(&path).unwrap(), path)).collect();
            let path = project.entity_path(&id).unwrap();
            let base = fs::read_to_string(&path).unwrap();
            let mut h = Harness::serve(dir, root, project, Options::default());
            h.ok("upsert_entry", json!({"type":"character", "id":id, "fields":{"summary":summary}}));
            for args in [json!({}), json!({"scene":document,"include_closed":true})] {
                let listed = h.ok("list_annotations", args);
                prop_assert!(listed.contains("Check the timing"));
                prop_assert!(!listed.contains(&private));
            }
            let reopened = Project::open(&h.root).unwrap();
            prop_assert!(reopened.annotations(&document).get(&private).is_some());
            let suggestions = reopened.open_record_suggestions().0;
            let saved = fs::read_to_string(&path).unwrap();
            let meta = reopened.entity(&id).unwrap().meta();
            if provenance == Provenance::Agent {
                prop_assert!(suggestions.is_empty());
                prop_assert_eq!(meta.field("summary"), Some(json!(summary)));
            } else {
                prop_assert_eq!(meta.field("summary"), None);
                prop_assert_eq!(saved, base.clone());
                prop_assert_eq!(suggestions.len(), 1);
                let suggestion = suggestions.first().unwrap();
                prop_assert_eq!(&suggestion.target, &Target::Entity(id));
                prop_assert_eq!(&suggestion.base, &base);
                let proposed = EntityFile::parse(&path, &suggestion.proposed, || panic!("missing entity metadata")).unwrap();
                prop_assert_eq!(proposed.meta().field("summary"), Some(json!(summary)));
            }
            for (bytes, path) in files {
                prop_assert_eq!(fs::read(path).unwrap(), bytes);
            }
        }
    }
}
