//! End-to-end queries against the unmodified sample and its edited versions.

use super::*;
use serde_json::json;
use crate::structure::schema::LevelChange;

fn slug(id: &str) -> Slug {
    Slug::new(id).unwrap()
}

fn mara() -> Query {
    toml::from_str(r#"
source = "scenes"
scope = "current-book"
filter = [{ field = "pov", op = "eq", value = "mara-voss" }]
group_by = ["chapter"]
measure = "sum(words)"
order = "manuscript"
"#).unwrap()
}

fn table(p: &Project, q: &Query) -> Table {
    query(p, q, &Page::default()).unwrap()
}

#[test]
fn harbour_positions_survive_filtering_and_totals_survive_a_move() {
    let root = tempfile::tempdir().unwrap();
    let mut p = crate::sample::create(root.path()).unwrap();
    let mut q = mara();
    let t = table(&p, &q);
    assert_eq!(t.matched, 4);
    assert_eq!(t.total_rows, 2);
    assert_eq!(t.rows[0].values["chapter"], "chapter-1");
    assert_eq!(t.rows[0].values["value"].as_f64(), Some(610.));
    assert_eq!(t.rows[1].values["value"].as_f64(), Some(129.));
    assert_eq!(t.rows[1].sources[0].id, "the-audience");
    q.group_by.clear();
    q.measure = Some("distance(words)".into());
    let gaps = table(&p, &q);
    assert!(gaps.rows[0].values["value"].is_null());
    assert_eq!(gaps.rows[2].values["value"], 82);
    assert_eq!(gaps.rows[2].sources[0].id, "the-lantern");
    p.place_scene(&slug("the-summer-house"), Some((&slug("the-admiralty"), 3))).unwrap();
    assert_eq!(table(&p, &q).rows[2].values["value"], 0);
    let after = table(&p, &mara());
    assert_ne!(t.revision, after.revision);
    assert_eq!(t.rows, after.rows);
    assert!(query(&p, &mara(), &Page { revision: Some(t.revision), ..Page::default() }).is_err());
}

#[test]
fn pages_and_running_measures_cover_the_full_input() {
    let root = tempfile::tempdir().unwrap();
    let p = crate::sample::create(root.path()).unwrap();
    let mut q = mara();
    let page = Page { offset: 1, limit: 1, source_limit: 1, source_offset: 1, ..Page::default() };
    let t = query(&p, &q, &page).unwrap();
    assert_eq!(t.total_rows, 2);
    assert_eq!(t.rows[0].source_count, 2);
    assert_eq!(t.rows[0].sources[0].id, "the-letter");
    q.group_by.clear();
    q.measure = Some("cumulative_sum(words)".into());
    let t = query(&p, &q, &page).unwrap();
    assert_eq!(t.rows[0].values["value"].as_f64(), Some(610.));
    q.measure = Some("moving_average(words)".into());
    q.window = Some(2);
    assert_eq!(table(&p, &q).rows[1].values["value"].as_f64(), Some(305.));
    q.order = None;
    assert!(query(&p, &q, &page).is_err());
}

#[test]
fn missing_is_distinct_from_zero_and_empty_sets_do_not_invent_a_measurement() {
    let root = tempfile::tempdir().unwrap();
    let p = Project::create(root.path(), "Novel").unwrap();
    let mut q = Query { group_by: vec!["pov".into()], measure: Some("count()".into()), ..Query::default() };
    let t = table(&p, &q);
    assert!(t.rows[0].values["pov"].is_null());
    assert_eq!(t.rows[0].values["value"], 1);
    q.measure = Some("count(pov)".into());
    assert_eq!(table(&p, &q).rows[0].values["value"], 0);
    q.group_by.clear();
    q.measure = Some("sum(words)".into());
    assert_eq!(table(&p, &q).rows[0].values["value"].as_f64(), Some(0.));
    q.filter.push(Condition { field: "words".into(), op: Op::Gt, value: json!(0) });
    assert!(table(&p, &q).rows[0].values["value"].is_null());
    q.filter[0].value = json!("0");
    assert!(query(&p, &q, &Page::default()).is_err());
    q.filter.clear();
    q.columns.push("custom.gone".into());
    assert!(query(&p, &q, &Page::default()).unwrap_err().contains("custom.gone"));
}

#[test]
fn unplaced_has_no_coordinates_and_a_series_needs_an_explicit_book() {
    let root = tempfile::tempdir().unwrap();
    let mut p = crate::sample::create(root.path()).unwrap();
    p.place_scene(&slug("the-letter"), None).unwrap();
    p.change_levels(&LevelChange::Series { title: "Harbour".into() }).unwrap();
    assert!(query(&p, &mara(), &Page::default()).is_err());
    let book = p.manuscripts().next().unwrap().id.clone();
    assert_eq!(table(&p, &Query { book: Some(book), ..mara() }).matched, 3);
    let t = table(&p, &Query { scope: Scope::Unplaced, ..Query::default() });
    assert_eq!(t.matched, 1);
    assert!(t.rows[0].values["position"].is_null());
    assert!(t.rows[0].values["start_words"].is_null());
}

#[test]
fn list_expansion_is_explicit_and_shared_records_link_back_once() {
    let root = tempfile::tempdir().unwrap();
    let p = crate::sample::create(root.path()).unwrap();
    let mut q = Query { source: Source::Events, ..Query::default() };
    let t = table(&p, &q);
    assert_eq!(t.matched, p.records::<crate::story::Event>().len());
    let total: usize = t.rows.iter().map(|r| r.values["participants"].as_array().unwrap().len()).sum();
    q.group_by.push("participants".into());
    q.measure = Some("count()".into());
    assert!(query(&p, &q, &Page::default()).is_err());
    q.expand = Some("participants".into());
    assert_eq!(table(&p, &q).matched, total);
    for source in Source::ALL {
        let t = table(&p, &Query { source, ..Query::default() });
        if !matches!(source, Source::Reviews | Source::LocalChecks) {
            assert!(!t.rows.is_empty(), "{source:?}");
        }
        for row in t.rows {
            assert_eq!(row.source_count, 1);
            for col in &t.columns {
                if !col.optional {
                    assert!(!row.values[&col.key].is_null(), "{source:?} {}", col.key);
                }
            }
        }
    }
}

#[test]
fn configured_fields_are_typed_on_their_own_level() {
    use crate::fields::{Field, FieldKind};
    let root = tempfile::tempdir().unwrap();
    let mut p = crate::sample::create(root.path()).unwrap();
    p.set_fields(vec![
        Field::new("scene", "value", "Tension", FieldKind::Number),
        Field::new("scene", "date", "Date", FieldKind::Date),
        Field::new("level:chapter", "value", "Payoff", FieldKind::Bool),
    ]).unwrap();
    p.set_scene_field(&slug("the-letter"), "value", Some(json!(0))).unwrap();
    p.set_section_field(&slug("chapter-1"), "value", Some(json!(false))).unwrap();
    let q = Query { measure: Some("count(custom.value)".into()), ..Query::default() };
    assert_eq!(table(&p, &q).rows[0].values["value"], 1);
    p.set_scene_field(&slug("the-letter"), "date", Some(json!({"at":"1182-02-14"}))).unwrap();
    let by_date = |value| Query {
        filter: vec![Condition { field: "custom.date".into(), op: Op::Ge, value }], ..Query::default()
    };
    assert_eq!(table(&p, &by_date(json!("1182-02-14"))).matched, 1);
    assert_eq!(table(&p, &by_date(json!({"at":"1182-02-15"}))).matched, 0);
    assert!(query(&p, &by_date(json!("bad date")), &Page::default()).is_err());
    let q = Query { source: Source::Sections, level: Some(slug("chapter")), ..Query::default() };
    let t = table(&p, &q);
    assert_eq!(t.rows[0].values["custom.value"], false);
    assert!(t.rows[1].values["custom.value"].is_null());
    assert_eq!(t.columns.last().unwrap().label, "Payoff");
}

#[test]
fn local_hits_and_reopened_reviews_link_to_the_saved_scene_without_writes() {
    use crate::rules::{self, Rule, Rules};
    let root = tempfile::tempdir().unwrap();
    let mut p = crate::sample::create(root.path()).unwrap();
    let scene = slug("the-letter");
    let pass = slug("trim");
    let now = jiff::Timestamp::now();
    p.set_scene_review(&scene, &pass, true, now).unwrap();
    let q = Query { source: Source::Reviews, ..Query::default() };
    assert_eq!(table(&p, &q).rows[0].values["changed"], false);
    p.save_scene_prose(&scene, "Same *word* twice. Same word again.").unwrap();
    assert_eq!(table(&p, &q).rows[0].values["changed"], true);
    p.set_scene_review(&scene, &pass, false, now).unwrap();
    let t = table(&p, &q);
    assert_eq!(t.total_rows, 1);
    assert_eq!(t.rows[0].values["finished"], false);
    let rule = Rule::literal("same word", &Rules::default());
    rules::save(root.path(), None, &Rules::with_rule("", &rule).unwrap()).unwrap();
    let q = Query { source: Source::LocalChecks, ..Query::default() };
    let t = table(&p, &q);
    assert_eq!(t.total_rows, 2);
    assert_eq!(t.rows[0].sources[0].scene, Some(scene));
    assert_eq!(t.rows[0].sources[0].passage, Some(0..10));
    assert_eq!(t.rows[0].values["word_offset"], 610 + 82 + p.scene_word_count(&slug("the-audience")));
    assert!(t.rows[0].sources[0].current("Same *word* twice. Same word again."));
    assert!(!t.rows[0].sources[0].current("Edit. Same *word* twice. Same word again."));
    std::fs::remove_file(p.root().join("AGENTS.md")).unwrap();
    let (_, saved) = preview_saved(p.root(), &q, &Page::default());
    assert_eq!(saved.unwrap(), t);
    assert!(!p.root().join("AGENTS.md").exists());
}

#[test]
fn checked_findings_keep_their_attribution_when_a_check_is_retired() {
    use crate::editorial::{Check, Evidence};
    use crate::finding::FindingKind;
    let root = tempfile::tempdir().unwrap();
    let mut p = Project::create(root.path(), "Novel").unwrap();
    let check = Check::compose(None, slug("voice"), "Voice", true, "Listen for a change.").unwrap();
    p.save_check(None, &check).unwrap();
    let scene = slug("untitled-scene");
    p.save_scene_prose(&scene, "Mara shivered.").unwrap();
    let id = p.create_review_finding(FindingKind::Other, "A shift", "human", &[(scene, 0..4, String::new())],
        Vec::new(), Evidence { check: Some(check.id.clone()), ..Evidence::default() }).unwrap();
    p.delete_check(&check).unwrap();
    let t = table(&p, &Query { source: Source::Findings, ..Query::default() });
    assert_eq!(t.rows[0].sources[0].id, id.as_str());
    assert_eq!(t.rows[0].values["check"], "voice");
}

#[test]
fn choice_order_is_the_same_as_in_the_outline_and_missing_stays_last() {
    use crate::fields::{Field, FieldKind};
    let root = tempfile::tempdir().unwrap();
    let mut p = crate::sample::create(root.path()).unwrap();
    let mut field = Field::new("scene", "purpose", "Purpose", FieldKind::Enum);
    field.options = vec!["Setup".into(), "Clue".into()];
    p.set_fields(vec![field]).unwrap();
    p.set_scene_field(&slug("the-lantern"), "purpose", Some(json!("Clue"))).unwrap();
    p.set_scene_field(&slug("the-letter"), "purpose", Some(json!("Setup"))).unwrap();
    for (key, first) in [("custom.purpose", "Setup"), ("-custom.purpose", "Clue")] {
        let t = table(&p, &Query { order: Some(key.to_owned()), ..Query::default() });
        assert_eq!(t.rows[0].values["custom.purpose"], first);
        assert!(t.rows[2].values["custom.purpose"].is_null());
    }
}
