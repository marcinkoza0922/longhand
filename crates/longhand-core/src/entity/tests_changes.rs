//! Tests for structured character names, time-spanned Codex/note changes,
//! resolution across story time and reading order, auto-linking, anachronism
//! detection, and ID retargeting.

use serde_json::json;

use crate::entity::{
    ChangeAnchor, FIRST_NAME_KEY, FieldChange, FieldDef, FieldKind, LAST_NAME_KEY, NAME_KEY, StoryPoint, compose_name,
    link_names, split_person_name, sync_name_from_parts,
};
use crate::note::NotePath;
use crate::story::time::DateText;
use crate::story::{Event, TimeSpec};
use crate::{Project, Slug};

fn slug(s: &str) -> Slug {
    Slug::new(s).unwrap()
}

#[test]
fn person_name_split_and_compose() {
    assert_eq!(split_person_name("Mara Voss"), (Some("Mara".into()), Some("Voss".into())));
    assert_eq!(split_person_name("Mary Jane Watson"), (Some("Mary Jane".into()), Some("Watson".into())));
    assert_eq!(split_person_name("Sauron"), (Some("Sauron".into()), None));
    assert_eq!(split_person_name("   "), (None, None));
    assert_eq!(compose_name(Some("Mara"), Some("Kader")), Some("Mara Kader".into()));
    assert_eq!(compose_name(Some("Mara"), None), Some("Mara".into()));
    assert_eq!(compose_name(None, Some("Voss")), Some("Voss".into()));
    assert_eq!(compose_name(Some(" "), Some("")), None);
}

#[test]
fn creating_character_populates_first_and_last_name_and_syncs() {
    let dir = tempfile::tempdir().unwrap();
    let mut project = Project::create(dir.path().join("novel"), "Novel").unwrap();
    let mut item_ty = project.entity_type(&slug("item")).unwrap().clone();
    item_ty.fields.push(FieldDef::new("owner", FieldKind::Ref));
    project.save_entity_type(&slug("item"), item_ty).unwrap();

    let mara = project.create_entity(&slug("character"), "Mara Voss").unwrap();
    let mut meta = project.entity(&mara).unwrap().meta().clone();
    assert_eq!(meta.field(FIRST_NAME_KEY), Some(json!("Mara")));
    assert_eq!(meta.field(LAST_NAME_KEY), Some(json!("Voss")));

    // Editing last_name syncs `name` while it matches the previous composed value.
    let prev = crate::entity::entity_composed_name(&meta);
    meta.set_field(LAST_NAME_KEY, Some(json!("Kader")));
    sync_name_from_parts(&mut meta, prev.as_deref());
    assert_eq!(meta.name, "Mara Kader");

    // Non-character types do not get first_name / last_name.
    let harbour = project.create_entity(&slug("location"), "Port Calder").unwrap();
    let hmeta = project.entity(&harbour).unwrap().meta();
    assert_eq!(hmeta.field(FIRST_NAME_KEY), None);
    assert_eq!(hmeta.field(LAST_NAME_KEY), None);
}

#[test]
fn timed_marriage_resolves_across_story_time_links_and_flags_anachronisms() {
    let dir = tempfile::tempdir().unwrap();
    let mut project = Project::create(dir.path().join("novel"), "Novel").unwrap();
    let mut item_ty = project.entity_type(&slug("item")).unwrap().clone();
    item_ty.fields.push(FieldDef::new("owner", FieldKind::Ref));
    project.save_entity_type(&slug("item"), item_ty).unwrap();

    let mara = project.create_entity(&slug("character"), "Mara Voss").unwrap();
    let mut meta = project.entity(&mara).unwrap().meta().clone();
    meta.aliases = vec!["Mara".into()];

    // Create a wedding event on 1182-06-15.
    let wedding_id = project.create_record::<Event>("The Wedding").unwrap();
    let mut wedding = project.record::<Event>(&wedding_id).unwrap().clone();
    wedding.time = Some(TimeSpec { at: Some(DateText("1182-06-15".into())), ..Default::default() });
    project.save_record(wedding).unwrap();

    // Create three scenes: before, on, and after the wedding.
    let ch1 = project.create_chapter("One").unwrap();
    let s_before = project.append_document(&ch1, "Before").unwrap();
    let s_after = project.append_document(&ch1, "After").unwrap();
    let mut m_before = project.document(&s_before).unwrap().meta().clone();
    m_before.time = Some(TimeSpec { at: Some(DateText("1182-03-01".into())), ..Default::default() });
    project.set_document_meta(m_before).unwrap();
    project.save_document_prose(&s_before, "Mara Voss met Mara Kader at the pier.").unwrap();

    let mut m_after = project.document(&s_after).unwrap().meta().clone();
    m_after.time = Some(TimeSpec { at: Some(DateText("1182-09-01".into())), ..Default::default() });
    project.set_document_meta(m_after).unwrap();
    project.save_document_prose(&s_after, "Mara Kader saw Mara Voss in the mirror, and Mara smiled.").unwrap();

    // Add marriage change on last_name from event: the-wedding, plus a temporary role override.
    meta.set_field("role", Some(json!("ally")));
    meta.changes = vec![
        FieldChange {
            field: LAST_NAME_KEY.into(),
            from: ChangeAnchor::event(slug("the-wedding")),
            until: None,
            value: json!("Kader"),
            note: "Married Tobin Kader".into(),
        },
        FieldChange {
            field: "role".into(),
            from: ChangeAnchor::date("1182-02-01", None),
            until: Some(ChangeAnchor::date("1182-05-01", None)),
            value: json!("rival"),
            note: "Temporary quarrel".into(),
        },
    ];
    project.save_entity(meta.clone(), "").unwrap();

    // Linker recognizes both "Mara Voss" and "Mara Kader".
    let names = link_names(project.entity(&mara).unwrap().meta());
    assert!(names.contains(&"Mara Voss".to_owned()), "{names:?}");
    assert!(names.contains(&"Mara Kader".to_owned()), "{names:?}");

    // Resolution before wedding: Mara Voss, role = rival (inside temporary span).
    let before = project.resolve_entity_at(&mara, &StoryPoint::Scene(s_before.clone())).unwrap();
    assert_eq!(before.display_name, "Mara Voss");
    assert!(!before.name_changed);
    assert_eq!(before.field_value(LAST_NAME_KEY), Some(&json!("Voss")));
    assert_eq!(before.field_value("role"), Some(&json!("rival")));

    // Resolution after wedding: Mara Kader, role reverted to ally!
    let after = project.resolve_entity_at(&mara, &StoryPoint::Scene(s_after.clone())).unwrap();
    assert_eq!(after.display_name, "Mara Kader");
    assert!(after.name_changed);
    assert_eq!(after.field_value(LAST_NAME_KEY), Some(&json!("Kader")));
    assert_eq!(after.field_value("role"), Some(&json!("ally")));

    // Resolution by explicit date.
    let mid = project.resolve_entity_at(&mara, &StoryPoint::Date { at: "1182-06-15".into(), calendar: None }).unwrap();
    assert_eq!(mid.display_name, "Mara Kader");

    // Anachronisms: "Mara Kader" flagged before the wedding; "Mara Voss" flagged after (but "Mara" is OK).
    let anach_before = project.document_anachronisms(&s_before);
    assert_eq!(anach_before.len(), 1, "{anach_before:?}");
    assert_eq!(anach_before[0].matched, "Mara Kader");
    assert_eq!(anach_before[0].expected_name, "Mara Voss");

    let anach_after = project.document_anachronisms(&s_after);
    assert_eq!(anach_after.len(), 1, "{anach_after:?}");
    assert_eq!(anach_after[0].matched, "Mara Voss");
    assert_eq!(anach_after[0].expected_name, "Mara Kader");

    // Persistence round-trip on disk.
    let reopened = Project::open(project.root()).unwrap();
    assert_eq!(reopened.entity(&mara).unwrap().meta().changes.len(), 2);
}

#[test]
fn timed_changes_work_on_non_character_entries_and_typed_notes_and_retarget_ids() {
    let dir = tempfile::tempdir().unwrap();
    let mut project = Project::create(dir.path().join("novel"), "Novel").unwrap();
    let mut item_ty = project.entity_type(&slug("item")).unwrap().clone();
    item_ty.fields.push(FieldDef::new("owner", FieldKind::Ref));
    project.save_entity_type(&slug("item"), item_ty).unwrap();

    let mara = project.create_entity(&slug("character"), "Mara Voss").unwrap();
    let tobin = project.create_entity(&slug("character"), "Tobin Kader").unwrap();
    let key = project.create_entity(&slug("item"), "Iron Key").unwrap();
    let city = project.create_entity(&slug("location"), "St. Petersburg").unwrap();

    let ch1 = project.create_chapter("Act 1").unwrap();
    let s1 = project.append_document(&ch1, "Opening").unwrap();
    let s2 = project.append_document(&ch1, "Handoff").unwrap();

    // Undated scenes fall back to reading order!
    let mut key_meta = project.entity(&key).unwrap().meta().clone();
    key_meta.set_field("owner", Some(json!(mara.as_str())));
    key_meta.changes = vec![FieldChange {
        field: "owner".into(),
        from: ChangeAnchor::document(s2.clone()),
        until: None,
        value: json!(tobin.as_str()),
        note: "Given to Tobin".into(),
    }];
    project.save_entity(key_meta, "").unwrap();

    let at_s1 = project.resolve_entity_at(&key, &StoryPoint::Scene(s1.clone())).unwrap();
    assert_eq!(at_s1.field_value("owner"), Some(&json!(mara.as_str())));
    let at_s2 = project.resolve_entity_at(&key, &StoryPoint::Scene(s2.clone())).unwrap();
    assert_eq!(at_s2.field_value("owner"), Some(&json!(tobin.as_str())));

    // Location renamed over time via virtual `name` field.
    let mut city_meta = project.entity(&city).unwrap().meta().clone();
    city_meta.changes = vec![FieldChange {
        field: NAME_KEY.into(),
        from: ChangeAnchor::date("1914-08-31", None),
        until: Some(ChangeAnchor::date("1924-01-26", None)),
        value: json!("Petrograd"),
        note: String::new(),
    }];
    project.save_entity(city_meta, "").unwrap();
    let at_1915 = project.resolve_entity_at(&city, &StoryPoint::Date { at: "1915-05-01".into(), calendar: None }).unwrap();
    assert_eq!(at_1915.display_name, "Petrograd");
    let at_1995 = project.resolve_entity_at(&city, &StoryPoint::Date { at: "1995-01-01".into(), calendar: None }).unwrap();
    assert_eq!(at_1995.display_name, "St. Petersburg");

    // Retargeting Tobin's ID updates the timed `owner` reference!
    let tobin_new = slug("tobin-hale");
    project.change_entity_id(&tobin, &tobin_new).unwrap();
    assert_eq!(project.entity(&key).unwrap().meta().changes[0].value, json!("tobin-hale"));

    // Retargeting scene s2's ID updates the `from: { scene }` anchor!
    let s2_new = slug("the-handoff");
    project.change_document_id(&s2, &s2_new).unwrap();
    assert_eq!(project.entity(&key).unwrap().meta().changes[0].from, ChangeAnchor::document(s2_new.clone()));

    // Moving entity to Notes and back preserves timed `changes`!
    let note_path: NotePath = project.entity_to_note(&key, None).unwrap();
    assert_eq!(project.note(&note_path).unwrap().meta().unwrap().changes.len(), 1);
    let restored = project.note_to_codex(&note_path, &slug("item")).unwrap();
    assert_eq!(project.entity(&restored).unwrap().meta().changes.len(), 1);
    assert_eq!(project.entity(&restored).unwrap().meta().changes[0].value, json!("tobin-hale"));
}
