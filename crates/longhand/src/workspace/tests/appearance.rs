//! Tests for Character Appearance fields and per-species appearance tables.

use gpui::TestAppContext;
use longhand_core::entity::{
    APPEARANCE_KEY, APPEARANCE_TABLE_KEY, AppearanceFeature, AppearanceTraitDef, AppearanceValue,
    SPECIES_KEY, appearance_table_to_json,
};
use longhand_core::{Project, Slug};
use serde_json::json;

use super::{init, open_with_root as open};
use crate::ui_state::UiStateStore;
use crate::workspace::Doc;

fn slug(s: &str) -> Slug {
    Slug::new(s).unwrap()
}

#[gpui::test]
fn character_appearance_defaults_to_human_and_uses_custom_species_table(cx: &mut TestAppContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let root = Project::create(dir.path().join("novel"), "Novel").unwrap().root().to_path_buf();
    let (workspace, cx) = open(cx, &root, UiStateStore::none());

    let mara = workspace.update(cx, |ws, _| ws.project.create_entity(&slug("character"), "Mara Voss").unwrap());
    workspace.update_in(cx, |ws, window, cx| ws.open_entity(mara.clone(), true, window, cx));
    cx.run_until_parked();

    let sheet = workspace.read_with(cx, |ws, _| match &ws.pane.open.as_ref().unwrap().doc {
        Doc::Entity(sheet) => sheet.clone(),
        _ => panic!("expected open entity sheet"),
    });

    // Default table is Human (height, build, eye_color, hair_color, hair_style, skin_color).
    sheet.read_with(cx, |s, _| {
        let table = s.appearance_table();
        assert!(!table.is_custom);
        assert_eq!(table.source_name, "Human (default)");
        assert!(table.traits.iter().any(|t| t.key == "height"));
        assert!(table.traits.iter().any(|t| t.key == "eye_color"));
        assert!(table.traits.iter().any(|t| t.key == "hair_color"));
        assert!(table.traits.iter().any(|t| t.key == "skin_color"));
    });

    // Open the Appearance menu modal for the character's Appearance field.
    let app_ix = sheet.read_with(cx, |s, _| {
        let mut ix = None;
        for i in 0..20 {
            if let Some((label, _)) = s.appearance_value(i)
                && label == "Appearance"
            {
                ix = Some(i);
                break;
            }
        }
        ix.expect("Character has an Appearance field")
    });
    workspace.update_in(cx, |ws, window, cx| ws.edit_appearance(sheet.clone(), app_ix, window, cx));
    cx.run_until_parked();
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();

    // Saving traits + distinguishing features stores them cleanly in frontmatter.
    let mut val = AppearanceValue::default();
    val.traits.insert("height".into(), "5'9\"".into());
    val.traits.insert("eye_color".into(), "hazel".into());
    val.features.push(AppearanceFeature::new("Scar", "Across left eyebrow"));
    sheet.update(cx, |s, cx| s.set_appearance(app_ix, val.clone(), cx));
    workspace.update(cx, |ws, cx| {
        ws.save_now(cx);
    });
    cx.run_until_parked();

    let reopened = Project::open(&root).unwrap();
    let stored = reopened.entity(&mara).unwrap().meta().extra.get(APPEARANCE_KEY).cloned().unwrap();
    assert_eq!(AppearanceValue::from_json(&stored).unwrap(), val);

    // Define a separate appearance table for another species and link Mara to it.
    let dragonkin = workspace.update(cx, |ws, cx| {
        let id = ws.project.create_entity(&slug("species"), "Dragonkin").unwrap();
        let mut sp_meta = ws.project.entity(&id).unwrap().meta().clone();
        let custom = vec![
            AppearanceTraitDef::new("scale_color", "Scale color", "e.g. iridescent bronze"),
            AppearanceTraitDef::new("horn_shape", "Horn shape", "e.g. swept back"),
            AppearanceTraitDef::new("wing_span", "Wing span", "e.g. 14 ft"),
        ];
        sp_meta.extra.insert(APPEARANCE_TABLE_KEY.into(), appearance_table_to_json(&custom).unwrap());
        ws.project.save_entity(sp_meta, "").unwrap();
        let mut m_meta = ws.project.entity(&mara).unwrap().meta().clone();
        m_meta.extra.insert(SPECIES_KEY.into(), json!(id.as_str()));
        ws.project.save_entity(m_meta, "").unwrap();
        ws.codex_changed(cx);
        id
    });
    cx.run_until_parked();

    // Open the updated character sheet: it now resolves to Dragonkin's custom appearance table.
    workspace.update_in(cx, |ws, window, cx| {
        ws.pane.open = None;
        ws.open_entity(mara.clone(), true, window, cx);
    });
    cx.run_until_parked();
    let refreshed = workspace.read_with(cx, |ws, _| match &ws.pane.open.as_ref().unwrap().doc {
        Doc::Entity(sheet) => sheet.clone(),
        _ => panic!("expected open entity sheet"),
    });
    refreshed.read_with(cx, |s, _| {
        let table = s.appearance_table();
        assert!(table.is_custom);
        assert_eq!(table.source_name, "Dragonkin");
        assert_eq!(table.species_id.as_ref(), Some(&dragonkin));
        let keys: Vec<&str> = table.traits.iter().map(|t| t.key.as_str()).collect();
        assert_eq!(keys, ["scale_color", "horn_shape", "wing_span"]);
    });
}
