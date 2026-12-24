//! Edition isolation, conflict detection and non-destructive print styles.
use super::*;
use crate::manuscript::sample::{Sample, Selection};

#[test]
fn editions_move_with_the_book_and_preserve_other_settings() {
    let dir = tempfile::tempdir().unwrap();
    let mut p = Project::create(dir.path(), "Series").unwrap();
    p.convert_to_series("First").unwrap();
    let first = Slug::new("first").unwrap();
    let next = p.create_section(&Slug::new("manuscript").unwrap(), "Second", None).unwrap();
    let edition = Edition {
        back: vec![Matter::Text { title: "Thanks".into(), body: "A\n#pagebreak()".into() }],
        ..Default::default()
    };
    let large = Edition { name: "Large print".into(), points: 18., ..edition.clone() };
    let key = p.save_edition(Some(&first), None, &edition).unwrap();
    let second = p.save_edition(Some(&first), None, &large).unwrap();
    let path = dir.path().join(MANIFEST_FILE);
    let manifest = std::fs::read_to_string(&path).unwrap();
    assert!(manifest.contains("[manuscript.books.first.editions.paperback]"));
    std::fs::write(&path, manifest.replacen("points = 11.0", "points = 11.0 # keep", 1)).unwrap();
    assert!(p.save_edition(Some(&first), None, &large).is_err());
    p.save_edition(Some(&next), None, &edition).unwrap();
    let new = Slug::new("volume-one").unwrap();
    p.change_section_id(&first, &new).unwrap();
    p.add_to_dictionary("houseword").unwrap();
    let mut p = Project::open(dir.path()).unwrap();
    let changed = Edition { width: 6., ..edition.clone() };
    p.save_edition(Some(&new), Some((&key, &edition)), &changed).unwrap();
    assert!(p.save_edition(Some(&new), Some((&key, &edition)), &edition).is_err());
    let books = p.editions(Some(&new)).unwrap();
    assert_eq!(books[&key], changed);
    assert_eq!(books[&second], large);
    assert_eq!(p.editions(Some(&next)).unwrap()[&key], edition);
    assert_eq!(p.manifest.language.dictionary, ["houseword"]);
    assert!(std::fs::read_to_string(&path).unwrap().contains("11.0 # keep"));
}

#[test]
fn a_future_edition_survives_project_writes() {
    let dir = tempfile::tempdir().unwrap();
    let mut p = Project::create(dir.path(), "Novel").unwrap();
    let path = dir.path().join(MANIFEST_FILE);
    let text = std::fs::read_to_string(&path).unwrap();
    p.write_manifest_text(&format!("{text}\n[editions.press]\nversion = 99\nnew = true # keep\n")).unwrap();
    assert!(p.editions(None).is_err());
    assert!(p.save_edition(None, None, &Edition::default()).is_err());
    p.add_to_dictionary("houseword").unwrap();
    assert!(std::fs::read_to_string(&path).unwrap().contains("new = true # keep"));
}

#[test]
fn print_mapping_precedes_direct_formatting_and_keeps_highlights_private() {
    let dir = tempfile::tempdir().unwrap();
    let mut p = Project::create(dir.path(), "Novel").unwrap();
    let id = Slug::new("untitled-scene").unwrap();
    let prose = "[]{.para style=letter}Once [again]{.run size=17}.[^1]\n\n[^1]: End.";
    p.save_scene_prose(&id, prose).unwrap();
    let mut properties = draft::Properties::default();
    properties.set("font", "Old");
    properties.set("highlight", "#ABCDEF");
    p.set_style("letter", draft::Style { name: "Letter".into(), paragraph: true, properties }).unwrap();
    let original = Sample::new(&p, None, &Selection::default()).unwrap();
    let mut edition = Edition::default();
    edition.styles.insert("letter".into(), PrintStyle { reset: false, font: "New".into(), size: "14".into() });
    p.save_edition(None, None, &edition).unwrap();
    let styles = edition.print_styles(&p.manifest.styles);
    let copy = Sample::with_styles(&p, None, &Selection::default(), &styles).unwrap();
    let text = crate::export::markdown(&copy.book);
    assert!(text.contains("font=New") && text.contains("size=14") && text.contains("size=17"), "{text}");
    assert!(!text.contains("ABCDEF"));
    assert_eq!(copy.chapters, original.chapters);
    assert_eq!(original, Sample::new(&p, None, &Selection::default()).unwrap());
    assert_eq!(p.scene(&id).unwrap().prose(), prose);
}

#[test]
fn impossible_print_areas_and_non_finite_lengths_are_rejected() {
    for edition in [
        Edition { sink: 9., ..Default::default() },
        Edition { width: f64::NAN, ..Default::default() },
        Edition { leading: f64::INFINITY, ..Default::default() },
        Edition { gutter: 5., ..Default::default() },
        Edition { bleed: -0.1, ..Default::default() },
        Edition { bleed: 0.75, ..Default::default() },
        Edition { bleed: f64::NAN, ..Default::default() },
        Edition {
            front: vec![Matter::Plate {
                path: "../secret.png".into(),
                alt: String::new(),
                caption: String::new(),
                fit: FitMode::Contain,
                bleed: false,
            }],
            ..Default::default()
        },
        Edition {
            back: vec![Matter::Spread {
                path: "research/sketch.png".into(),
                alt: String::new(),
                caption: String::new(),
                spine: SpreadSpine::Edition,
                fit: FitMode::Cover,
                bleed: true,
            }],
            ..Default::default()
        },
    ] {
        assert!(edition.validate().is_err());
    }
}

#[test]
fn bleed_spine_and_matter_plates_round_trip_and_upgrade_manifest() {
    let dir = tempfile::tempdir().unwrap();
    let mut p = Project::create(dir.path(), "Illustrated").unwrap();
    // A new single novel starts at format 4; saving an edition with bleed/matter upgrades it to 12.
    assert_eq!(p.manifest.format, crate::manifest::SINGLE_FORMAT);

    let edition = Edition {
        bleed: 0.125,
        spread_spine: SpineMode::Gutter,
        front: vec![
            Matter::Title,
            Matter::Plate {
                path: "media/frontispiece.png".into(),
                alt: "Frontispiece".into(),
                caption: "Plate I".into(),
                fit: FitMode::Cover,
                bleed: true,
            },
        ],
        back: vec![Matter::Spread {
            path: "media/map.png".into(),
            alt: "World map".into(),
            caption: String::new(),
            spine: SpreadSpine::Override(SpineMode::Overlap),
            fit: FitMode::Contain,
            bleed: false,
        }],
        ..Default::default()
    };
    assert!(edition.needs_image_format());
    let key = p.save_edition(None, None, &edition).unwrap();
    let reopened = Project::open(dir.path()).unwrap();
    assert_eq!(reopened.manifest.format, crate::manifest::IMAGE_FORMAT);
    assert_eq!(reopened.editions(None).unwrap()[&key], edition);
}
