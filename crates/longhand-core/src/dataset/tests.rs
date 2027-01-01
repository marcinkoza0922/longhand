//! End-to-end queries against the unmodified sample and its edited versions.

use super::*;
use serde_json::json;

#[test]
fn issues_include_each_entry_and_scene_once() {
    use crate::{issue::IssueKind, review::Target};
    let root = tempfile::tempdir().unwrap();
    let mut p = crate::sample::create(root.path()).unwrap();
    let entry = slug("mara-voss");
    let issue = p.report_issue(IssueKind::Other, "Name", "human", &Target::Entry(entry.clone())).unwrap();
    p.add_issue_location(&issue, &Target::Field(entry, "name".into()), "").unwrap();
    let q = Query { source: Source::Issues, scope: Scope::Project, ..Query::default() };
    let values = |table: Table| table.rows.into_iter().find(|r| r.values["issue"] == issue.as_str()).unwrap().values;
    let row = values(table(&p, &q));
    assert_eq!(row["entries"], json!(["mara-voss"]));
    assert_eq!(row["scenes"], json!([]));
    let scene = slug("the-letter");
    p.add_issue_location(&issue, &Target::Scene(scene.clone(), 0..1), "").unwrap();
    p.add_issue_location(&issue, &Target::Scene(scene, 1..2), "").unwrap();
    assert_eq!(values(table(&p, &q))["scenes"], json!(["the-letter"]));
    assert!(toml::from_str::<Query>("source='findings'").is_err());
}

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
    assert_eq!(t.matched, 6);
    assert_eq!(t.total_rows, 4);
    assert_eq!(t.rows[0].values["chapter"], "chapter-1");
    assert_eq!(t.rows[0].values["value"].as_f64(), Some(610.));
    assert_eq!(t.rows[1].sources[0].id, "the-crossing");
    assert_eq!(t.rows[2].sources[0].id, "the-audience");
    assert_eq!(t.rows[3].sources[0].id, "the-counterfoil");
    q.group_by.clear();
    q.measure = Some("distance(words)".into());
    let gaps = table(&p, &q);
    assert!(gaps.rows[0].values["value"].is_null());
    assert_eq!(gaps.rows[2].sources[0].id, "the-lantern");
    assert_eq!(gaps.rows[2].values["value"], 119);
    assert_eq!(gaps.rows[3].values["value"], 82);
    assert_eq!(gaps.rows[3].sources[0].id, "the-crossing");
    p.place_document(&slug("the-summer-house"), Some((&slug("the-admiralty"), 2))).unwrap();
    assert_eq!(table(&p, &q).rows[3].values["value"], 0);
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
    let page = Page { offset: 3, limit: 1, source_limit: 1, source_offset: 1, ..Page::default() };
    let t = query(&p, &q, &page).unwrap();
    assert_eq!(t.total_rows, 4);
    assert_eq!(t.rows[0].source_count, 2);
    assert_eq!(t.rows[0].sources[0].id, "the-letter");
    q.group_by.clear();
    q.measure = Some("cumulative_sum(words)".into());
    let t = query(&p, &q, &Page { offset: 1, ..page.clone() }).unwrap();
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
    p.place_document(&slug("the-letter"), None).unwrap();
    p.convert_to_series("Harbour").unwrap();
    assert!(query(&p, &mara(), &Page::default()).is_err());
    let book = p.manuscripts().next().unwrap().id.clone();
    assert_eq!(table(&p, &Query { book: Some(book), ..mara() }).matched, 5);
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
        if source != Source::Reviews {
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
fn built_in_scene_location_and_author_columns_work() {
    let root = tempfile::tempdir().unwrap();
    let mut p = crate::sample::create(root.path()).unwrap();
    let mut meta = p.document(&slug("the-letter")).unwrap().meta().clone();
    meta.author = Some("Guest Author".into());
    p.set_document_meta(meta).unwrap();
    let q = Query { source: Source::Scenes, ..Query::default() };
    let t = table(&p, &q);
    assert!(t.columns.iter().any(|c| c.key == "location"));
    assert!(t.columns.iter().any(|c| c.key == "author"));
    let row = t.rows.iter().find(|r| r.values["scene"] == "the-letter").unwrap();
    assert_eq!(row.values["author"], "Guest Author");
}

#[test]
fn reopened_reviews_link_to_the_saved_scene_without_writes() {
    let root = tempfile::tempdir().unwrap();
    let mut p = crate::sample::create(root.path()).unwrap();
    let scene = slug("the-letter");
    let now = jiff::Timestamp::now();
    p.set_document_review(&scene, true, now).unwrap();
    let q = Query { source: Source::Reviews, ..Query::default() };
    assert_eq!(table(&p, &q).rows[0].values["changed"], false);
    p.save_document_prose(&scene, "Same *word* twice. Same word again.").unwrap();
    assert_eq!(table(&p, &q).rows[0].values["changed"], true);
    p.set_document_review(&scene, false, now).unwrap();
    let t = table(&p, &q);
    assert_eq!(t.total_rows, 1);
    assert_eq!(t.rows[0].values["finished"], false);
    std::fs::remove_file(p.root().join("AGENTS.md")).unwrap();
    let (_, saved) = preview_saved(p.root(), &q, &Page::default());
    assert_eq!(saved.unwrap(), t);
    assert!(!p.root().join("AGENTS.md").exists());
}

proptest::proptest! {
    #![proptest_config(proptest::test_runner::Config::with_cases(8))]

    // docs/spec/datasets.md#data-002 gives each scene its own row even when counts tie.
    #[test]
    fn scene_rows_preserve_membership_and_duplicates(
        counts in proptest::collection::vec(1usize..=5, 1..=8),
        wanted in 1usize..=6,
    ) {
        let root = tempfile::tempdir().unwrap();
        let mut project = Project::create(root.path(), "Test").unwrap();
        let chapter = project.chapters().next().unwrap().id.clone();
        let initial = project.structure.documents().next().unwrap().clone();
        let mut expected = Vec::new();
        for (i, &count) in counts.iter().enumerate() {
            let id = if i == 0 { initial.clone() } else { project.append_document(&chapter, "Again").unwrap() };
            project.save_document_prose(&id, &vec!["sea"; count].join(" ")).unwrap();
            expected.push((id.to_string(), count));
        }
        let project = Project::open(root.path()).unwrap();
        let mut q = Query { source: Source::Scenes, scope: Scope::Project, ..Query::default() };
        let read = |q: &Query| {
            table(&project, q).rows.into_iter().map(|row| (
                row.values["scene"].as_str().unwrap().to_owned(),
                row.values["words"].as_u64().unwrap() as usize,
            )).collect::<Vec<_>>()
        };
        expected.sort();
        for order in ["words", "-words"] {
            q.order = Some(order.into());
            let mut rows = read(&q);
            assert!(rows.windows(2).all(|w| if order == "words" { w[0].1 <= w[1].1 } else { w[0].1 >= w[1].1 }));
            rows.sort();
            assert_eq!(rows, expected);
        }
        q.filter.push(Condition { field: "words".into(), op: Op::Eq, value: json!(wanted) });
        let mut filtered = read(&q);
        filtered.sort();
        expected.retain(|(_, count)| *count == wanted);
        assert_eq!(filtered, expected);
    }
}
