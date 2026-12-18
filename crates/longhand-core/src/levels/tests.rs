//! Tests of the project's structural levels: tree hierarchy, legacy linear
//! upgrades, multi-branch manuscripts and validation.

use super::*;

fn slug(s: &str) -> Slug {
    Slug::new(s).unwrap()
}

fn read(text: &str) -> std::result::Result<Levels, toml::de::Error> {
    toml::from_str::<ManuscriptSettings>(text).map(|s| s.levels)
}

#[test]
fn no_table_means_part_chapter_and_scene() {
    let levels = read("").unwrap();
    assert_eq!(levels, Levels::default());
    assert_eq!(levels.iter().map(|l| l.name.as_str()).collect::<Vec<_>>(), ["Part", "Chapter", "Scene"]);
    assert_eq!(levels.get(&slug("chapter")).unwrap().parent, Some(slug("part")));
    assert_eq!(levels.get(&slug("scene")).unwrap().parent, Some(slug("chapter")));
    assert!(!levels.get(&slug("scene")).unwrap().in_book);
    assert_eq!(read("level = []").unwrap(), Levels::default());
    assert_eq!(toml::to_string(&ManuscriptSettings::default()).unwrap(), "");
}

#[test]
fn legacy_linear_levels_upgrade_to_parent_chain() {
    let text = r#"
[[level]]
id = "book"
name = "Book"
required = true

[[level]]
id = "part"
name = "Part"

[[level]]
id = "chapter"
name = "Chapter"
"#;
    let levels = read(text).unwrap();
    assert_eq!(levels.get(&slug("book")).unwrap().parent, None);
    assert_eq!(levels.get(&slug("part")).unwrap().parent, Some(slug("book")));
    assert_eq!(levels.get(&slug("chapter")).unwrap().parent, Some(slug("part")));
    assert!(levels.get(&slug("book")).unwrap().extra.is_empty(), "legacy required stripped");
}

#[test]
fn branching_tree_and_multiple_manuscript_branches_round_trip() {
    let mut book = Level::under(slug("book"), "Book", slug("trilogy"));
    book.role = Some(Role::Manuscript);
    let mut story = Level::under(slug("story"), "Story", slug("anthology"));
    story.role = Some(Role::Manuscript);
    let levels = Levels::try_from(vec![
        Level::new(slug("trilogy"), "Trilogy"),
        book,
        Level::under(slug("chapter"), "Chapter", slug("book")),
        Level::new(slug("anthology"), "Anthology"),
        story,
    ])
    .unwrap();

    assert!(levels.allows(Some(&slug("trilogy")), &slug("book")));
    assert!(!levels.allows(Some(&slug("trilogy")), &slug("chapter")), "cannot skip manuscript");
    assert!(levels.allows(Some(&slug("book")), &slug("chapter")));
    assert!(levels.allows(Some(&slug("anthology")), &slug("story")));
    assert!(!levels.allows(Some(&slug("trilogy")), &slug("story")), "different branch");
    assert!(levels.is_leaf(&slug("chapter")));
    assert!(levels.is_leaf(&slug("story")));
    assert!(!levels.is_leaf(&slug("book")));

    let settings = ManuscriptSettings { levels: levels.clone(), ..Default::default() };
    let toml = toml::to_string(&settings).unwrap();
    let parsed: ManuscriptSettings = toml::from_str(&toml).unwrap();
    assert_eq!(parsed.levels, levels);
}

#[test]
fn sibling_roots_round_trip_with_tree_flag() {
    let levels = Levels::try_from(vec![
        Level::new(slug("novel"), "Novel"),
        Level::new(slug("essay"), "Essay"),
    ])
    .unwrap();
    let settings = ManuscriptSettings {
        level_tree: levels.needs_tree_flag(),
        levels: levels.clone(),
        ..Default::default()
    };
    let toml = toml::to_string(&settings).unwrap();
    assert!(toml.contains("level_tree = true"), "{toml}");
    let parsed: ManuscriptSettings = toml::from_str(&toml).unwrap();
    assert_eq!(parsed.levels, levels);
}

#[test]
fn bad_schemas_are_refused() {
    let level = |id: &str, name: &str| format!("[[level]]\nid = \"{id}\"\nname = \"{name}\"\n");
    let twice = level("part", "Part") + &level("part", "Chapter");
    assert!(read(&twice).unwrap_err().to_string().contains("two levels have the id part"));
    assert!(read(&level("part", " ")).unwrap_err().to_string().contains("needs a name"));
    let six: String = ["a", "b", "c", "d", "e", "f"].iter().map(|id| level(id, id)).collect();
    assert!(read(&six).unwrap_err().to_string().contains("at most 5 levels"));

    let nested_ms = r#"
[[level]]
id = "series"
name = "Series"
role = "manuscript"

[[level]]
id = "book"
name = "Book"
parent = "series"
role = "manuscript"
"#;
    assert!(read(nested_ms).unwrap_err().to_string().contains("cannot be nested"));
}

#[test]
fn plurals() {
    for (one, many) in [("part", "parts"), ("story", "stories"), ("day", "days"), ("branch", "branches"), ("y", "ys")] {
        assert_eq!(plural(one), many);
    }
    let levels = Levels::default();
    assert_eq!(levels.lowest().count(1), "1 scene");
    assert_eq!(levels.lowest().count(0), "0 scenes");
    assert_eq!(levels.chapter_level().count(1), "1 chapter");
    assert_eq!(levels.chapter_level().count(0), "0 chapters");
}

#[test]
fn presets_use_act_and_volume_and_attach_special_leaves() {
    assert_eq!(ProjectPreset::ALL.len(), 4);
    assert_eq!(
        ProjectPreset::ActChapter.levels().iter().map(|l| l.name.as_str()).collect::<Vec<_>>(),
        ["Act", "Chapter", "Scene"]
    );
    assert_eq!(
        ProjectPreset::BookActChapter.levels().iter().map(|l| l.name.as_str()).collect::<Vec<_>>(),
        ["Book", "Act", "Chapter", "Scene"]
    );
    let series = ProjectPreset::Series.levels();
    assert_eq!(series.iter().map(|l| l.name.as_str()).collect::<Vec<_>>(), ["Volume", "Act", "Chapter", "Scene"]);
    assert_eq!(series.manuscript().map(|l| l.id.as_str()), Some("volume"));

    // Special leaves attach at root for single-novel presets and inside Volume for Series.
    let single = ProjectPreset::ActChapter.levels_with(&[SpecialLeaf::Epilogue, SpecialLeaf::Prologue]);
    assert_eq!(single.chapter_level().id.as_str(), "chapter");
    assert_eq!(single.lowest().id.as_str(), "scene");
    assert!(single.is_leaf(&slug("prologue")));
    assert!(single.is_leaf(&slug("epilogue")));
    assert_eq!(single.get(&slug("prologue")).unwrap().parent, None);
    assert!(single.get(&slug("prologue")).unwrap().in_book);

    let series_special = ProjectPreset::Series.levels_with(&[SpecialLeaf::Foreword, SpecialLeaf::Denouement]);
    assert_eq!(series_special.get(&slug("foreword")).unwrap().parent, Some(slug("volume")));
    assert_eq!(series_special.get(&slug("denouement")).unwrap().parent, Some(slug("volume")));
    assert_eq!(series_special.chapter_level().id.as_str(), "chapter");
    assert_eq!(series_special.lowest().id.as_str(), "scene");
}
