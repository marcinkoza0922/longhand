//! Tests for entity types, default schemas, fields and references.

use serde_json::json;

use super::*;

#[test]
fn default_types_parse() {
    for (id, text) in DEFAULT_TYPES {
        let ty: EntityType = toml::from_str(text).unwrap_or_else(|e| panic!("{id}: {e}"));
        if ty.parent.is_none() {
            assert!(!ty.fields.is_empty(), "{id} should have fields");
        }
    }
    let by_id = |id: &str| -> EntityType {
        let text = DEFAULT_TYPES.iter().find(|(k, _)| *k == id).unwrap().1;
        toml::from_str(text).unwrap()
    };
    let character = by_id("character");
    assert!(character.parent.is_none());
    let main = by_id("character-main");
    assert_eq!(main.parent.as_ref().map(Slug::as_str), Some("character"));
    assert!(main.fields.is_empty());
    let role = character.fields.iter().find(|f| f.key == "role").unwrap();
    assert!(!role.options.is_empty());
    let appearance = character.fields.iter().find(|f| f.key == "appearance").unwrap();
    assert_eq!(appearance.kind, FieldKind::Appearance);
    let race = by_id("race");
    let app_table = race.fields.iter().find(|f| f.key == "appearance_table").unwrap();
    assert_eq!(app_table.kind, FieldKind::AppearanceTable);
    assert!(by_id("creature").fields.iter().any(|f| f.key == "habitat"));
    assert!(by_id("plant").fields.iter().any(|f| f.key == "uses"));
    assert!(by_id("magic").fields.iter().any(|f| f.key == "source"));
    assert!(by_id("technology").fields.iter().any(|f| f.key == "era"));
    assert!(by_id("culture").fields.iter().any(|f| f.key == "customs"));
    let rels = character.fields.iter().find(|f| f.key == "relationships").unwrap();
    assert_eq!((rels.kind, rels.category.as_deref()), (FieldKind::Facts, Some("relationships")));
    let faction = by_id("faction");
    let aff = faction.fields.iter().find(|f| f.key == "affiliations").unwrap();
    assert_eq!((aff.kind, aff.category.as_deref()), (FieldKind::Facts, Some("affiliations")));
    let location = by_id("location");
    let within = location.fields.iter().find(|f| f.key == "within").unwrap();
    assert_eq!(within.to.as_ref().map(Slug::as_str), Some("location"));
    let institution = by_id("institution");
    assert_eq!(institution.plural.as_str(), "institutions");
    let item = by_id("item");
    let ownership = item.fields.iter().find(|f| f.key == "affiliations").unwrap();
    assert_eq!((ownership.kind, ownership.category.as_deref()), (FieldKind::Facts, Some("affiliations")));
}

fn meta() -> EntityMeta {
    EntityMeta::new(Slug::new("mara").unwrap(), Slug::new("character").unwrap(), "Mara")
}

#[test]
fn aliases_are_a_field() {
    let mut m = meta();
    assert_eq!(m.field("aliases"), None);
    m.set_field("aliases", Some(json!(["Mara Voss", "  the Voss girl ", "", 7])));
    assert_eq!(m.aliases, vec!["Mara Voss", "the Voss girl", "7"]);
    assert_eq!(m.field("aliases"), Some(json!(["Mara Voss", "the Voss girl", "7"])));
    assert!(!m.extra.contains_key("aliases"));
    m.set_field("aliases", Some(json!("Miss Voss")));
    assert_eq!(m.aliases, vec!["Miss Voss"]);
    m.set_field("aliases", Some(json!([])));
    assert!(m.aliases.is_empty());
    assert_eq!(m.field("aliases"), None);
}

#[test]
fn set_and_clear_fields() {
    let mut m = meta();
    m.set_field("role", Some(json!("protagonist")));
    m.set_field("age", Some(json!(32)));
    assert_eq!(m.field("role"), Some(json!("protagonist")));
    assert_eq!(m.field("age"), Some(json!(32)));
    m.set_field("role", Some(json!("  ")));
    m.set_field("age", None);
    m.set_field("tags", Some(json!(["a"])));
    m.set_field("tags", Some(json!([])));
    assert!(m.extra.is_empty(), "{:?}", m.extra);
}

#[test]
fn reserved_keys_are_ignored() {
    let mut m = meta();
    for key in RESERVED_KEYS {
        m.set_field(key, Some(json!("changed")));
    }
    assert_eq!(m, meta());
    assert_eq!(m.field("name"), None);
}

#[test]
fn refs_of_ref_fields() {
    let ty: EntityType = toml::from_str(
        r#"
            name = "Faction"
            plural = "factions"

            [[field]]
            key = "leader"
            kind = "ref"

            [[field]]
            key = "members"
            kind = "ref"
            multiple = true

            [[field]]
            key = "motto"
            kind = "text"
        "#,
    )
    .unwrap();
    let mut m = meta();
    m.set_field("leader", Some(json!("mara")));
    m.set_field("members", Some(json!(["tobin", "Not An Id", 3, "reyes"])));
    m.set_field("motto", Some(json!("not-a-ref")));
    let refs: Vec<_> = m.refs(&ty).into_iter().map(|(k, s)| (k, s.to_string())).collect();
    assert_eq!(
        refs,
        vec![("leader", "mara".into()), ("members", "tobin".into()), ("members", "reyes".into())]
    );
}
