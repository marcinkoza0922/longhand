//! The documented examples run through the same layout as the app and MCP.

use super::*;
use crate::fields::{Field, FieldKind};
use serde_json::json;

fn slug(s: &str) -> Slug {
    Slug::new(s).unwrap()
}

fn example(doc: &str) -> View {
    View::parse(doc.split_once("```toml").unwrap().1.split_once("```").unwrap().0).unwrap()
}

#[test]
fn word_axis_gaps_bounds_and_persistence() {
    let dir = tempfile::tempdir().unwrap();
    let mut p = crate::sample::create(dir.path()).unwrap();
    let view = example(include_str!("../../../../docs/design/improvements/custom-views.md"));
    assert!(view.preview(&p, None, &AtomicBool::default()).err().unwrap().contains("custom.tension"));
    p.set_fields(vec![Field::new("scene", "tension", "Tension", FieldKind::Number)]).unwrap();
    let ids = p.structure.scenes().cloned().collect::<Vec<_>>();
    for (i, n) in [(0, 2), (1, 6), (3, 4), (4, 12)] {
        p.set_scene_field(&ids[i], "tension", Some(json!(n))).unwrap();
    }
    let text = p.save_view(&view, None, None).unwrap();
    assert_eq!(View::parse(&text).unwrap(), view);
    let preview = view.preview(&p, None, &AtomicBool::default()).unwrap();
    assert_eq!(preview.graphic.hits.len(), 3);
    let hits = &preview.graphic.hits;
    assert!(hits[1].other.is_some());
    assert!(hits[2].other.is_none());
    assert!(hits[1].x < hits[2].x);
    assert!(preview.warnings.iter().any(|w| w.contains("outside")));
    let palette = Palette::default();
    let png = preview.graphic.png(&palette).unwrap();
    assert!(png.starts_with(b"\x89PNG"));
    // The only drawing below the X tick labels is the axis title. Check the
    // rendered glyphs too, since an unresolved family silently drops text.
    let pixels = resvg::tiny_skia::Pixmap::decode_png(&png).unwrap();
    assert!(pixels.pixels().chunks(1500).skip(725).flatten().any(|pixel| pixel.red() < 150));
    assert!(p.save_view(&view, None, None).is_err());
    std::fs::write(p.root().join("views/other.toml"), "version = 99").unwrap();
    let p = Project::open(p.root()).unwrap();
    assert_eq!(p.views().unwrap().len(), 2);
    assert!(p.views().unwrap()[0].definition.is_err());
    assert!(p.delete_view(&view.id, "wrong").is_err());
    p.delete_view(&view.id, &text).unwrap();
    assert_eq!(p.views().unwrap().len(), 1);
}

#[test]
fn shared_domains_resolve_references_and_omit_deleted_endpoints() {
    let dir = tempfile::tempdir().unwrap();
    let mut p = crate::sample::create(dir.path()).unwrap();
    let mut view = example(include_str!("../../../../docs/design/improvements/composable-graphics.md"));
    p.set_fields(vec![Field::new("scene", "payoff", "Payoff", FieldKind::Scene)]).unwrap();
    let a = slug("the-lantern");
    let b = slug("the-audience");
    p.set_scene_field(&a, "payoff", Some(json!(b))).unwrap();
    view.sources.insert("clues".into(), Query::default());
    view.layers.push(
        toml::from_str(
            r#"
source="clues"
mark="arrow"
x={field="scene",scale="position"}
x2={field="custom.payoff",scale="position"}
y={value="Clues",scale="person"}
"#,
        )
        .unwrap(),
    );
    let view = View::parse(&view.text().unwrap()).unwrap();
    let result = view.preview(&p, None, &AtomicBool::default()).unwrap();
    let arrow = result.graphic.hits.last().unwrap();
    assert_eq!(arrow.end.as_ref(), Some(&b));
    assert!(result.graphic.hits[0].source == "cast");
    assert!(result.tables["cast"].rows[0].sources[0].passage.is_some());
    assert!(result.graphic.svg(&Palette::default()).contains("Mara Voss"));
    let before = arrow.other.unwrap().0;
    p.place_scene(&b, Some((&slug("chapter-1"), 0))).unwrap();
    let moved = view.preview(&p, None, &AtomicBool::default()).unwrap();
    assert_ne!(moved.graphic.hits.last().unwrap().other.unwrap().0, before);
    p.delete_scene(&b).unwrap();
    let result = view.preview(&p, None, &AtomicBool::default()).unwrap();
    assert!(result.graphic.hits.iter().all(|h| h.end.is_none()));
    assert!(result.warnings.iter().any(|w| w.contains("endpoints")));
    assert!(view.preview(&p, None, &AtomicBool::new(true)).is_err());
    view_cycle_is_invalid();
}

fn view_cycle_is_invalid() {
    assert!(
        View::parse(
            r#"version=1
id="cycle"
name="Cycle"
[sources.a]
source="b"
[sources.b]
source="a"
"#
        )
        .is_err()
    );
}

#[test]
fn nearby_labels_leave_marks_and_source_rows_available() {
    let dir = tempfile::tempdir().unwrap();
    let p = crate::sample::create(dir.path()).unwrap();
    let mut v = View::new(slug("pace"), "Scene lengths".into(), Query::default());
    let mut chart = Chart::new(Kind::Line, "start_words".into(), "words".into());
    chart.point_color = Some("pov".into());
    v.chart = Some(chart);
    let result = v.preview(&p, None, &AtomicBool::default()).unwrap();
    let hits = &result.graphic.hits;
    assert_eq!(hits.len(), result.tables["data"].rows.len());
    assert!(hits[1].label == "Mara Voss" && hits[2].label.is_empty());
    assert!(result.warnings.iter().any(|s| s.contains("crowded")));
    assert!(hits.iter().all(|hit| !result.tables["data"].rows[hit.row].sources.is_empty()));
}

#[test]
fn bars_include_whole_groups_in_reading_order() {
    let dir = tempfile::tempdir().unwrap();
    let p = crate::sample::create(dir.path()).unwrap();
    let mut v = View::new(
        slug("words"),
        "Words".into(),
        Query { group_by: vec!["chapter".into()], measure: Some("sum(words)".into()), ..Default::default() },
    );
    v.chart = Some(Chart::new(Kind::Bar, "chapter".into(), "value".into()));
    let a = v.preview(&p, None, &AtomicBool::default()).unwrap();
    let rows = &a.tables["data"].rows;
    assert_eq!(a.graphic.hits.len(), rows.len());
    assert_eq!(rows[0].sources.len(), 2);
    v.expose(&a.tables["data"].columns).unwrap();
    let b = v.preview(&p, None, &AtomicBool::default()).unwrap();
    assert_eq!(a.graphic.svg(&Palette::default()), b.graphic.svg(&Palette::default()));
    assert_eq!(a.tables, b.tables);
}

#[test]
fn relative_scope_pins_and_typed_references_follow_id_changes() {
    use crate::structure::schema::LevelChange;
    let dir = tempfile::tempdir().unwrap();
    let mut p = crate::sample::create(dir.path()).unwrap();
    p.change_levels(&LevelChange::Series { title: "Harbour".into() }).unwrap();
    let book = p.manuscripts().next().unwrap().id.clone();
    let mut v = View::parse(
        r#"
version=1
name="Mara"
id="mara"
source="scenes"
filter=[{field="pov",op="eq",value="mara-voss"},{field="title",op="ne",value="mara-voss"}]
"#,
    )
    .unwrap();
    assert!(v.preview(&p, None, &AtomicBool::default()).is_err());
    let t = v.preview(&p, Some(&book), &AtomicBool::default()).unwrap();
    assert_eq!(t.tables["data"].matched, 4);
    v.query.book = Some(book.clone());
    p.save_view(&v, None, None).unwrap();
    p.change_entity_id(&slug("mara-voss"), &slug("mara")).unwrap();
    p.change_section_id(&book, &slug("one")).unwrap();
    let saved = p.views().unwrap().remove(0).definition.unwrap();
    assert_eq!(saved.query.book, Some(slug("one")));
    assert_eq!(saved.query.filter[0].value, "mara");
    assert_eq!(saved.query.filter[1].value, "mara-voss");
    assert_eq!(saved.preview(&p, None, &AtomicBool::default()).unwrap().tables["data"].matched, 4);
}

#[test]
fn charts_keep_rows_and_links_and_escape_labels() {
    let dir = tempfile::tempdir().unwrap();
    let mut p = crate::sample::create(dir.path()).unwrap();
    let id = p.structure.scenes().next().unwrap().clone();
    p.rename_scene(&id, "<script>&").unwrap();
    for kind in Kind::ALL {
        let mut v = View::new(slug("sample"), "Question".into(), Query::default());
        let (x, y) = match kind {
            Kind::Line | Kind::Scatter => ("start_words", "words"),
            Kind::Timeline | Kind::Swimlane => ("position", "chapter"),
            Kind::Network | Kind::Matrix | Kind::Heatmap => ("chapter", "pov"),
            _ => ("title", "words"),
        };
        v.chart = Some(Chart::new(kind, x.into(), y.into()));
        let preview = v.preview(&p, None, &AtomicBool::default()).unwrap();
        let t = &preview.tables["data"];
        assert_eq!(t.matched, p.structure.scenes().count());
        if kind != Kind::Table {
            assert_eq!(preview.graphic.hits.len(), t.rows.len());
        }
        let svg = preview.graphic.svg(&Palette::default());
        assert!(!svg.contains("<script>"));
        assert!(!svg.contains("NaN"));
        assert!(t.rows.iter().all(|r| !r.sources.is_empty()));
    }
}

#[test]
fn reject_declarative_errors_and_limit_work_before_painting() {
    let dir = tempfile::tempdir().unwrap();
    let p = crate::sample::create(dir.path()).unwrap();
    let mut v = example(include_str!("../../../../docs/design/improvements/composable-graphics.md"));
    let mut t = v.preview(&p, None, &AtomicBool::default()).unwrap().tables;
    let rows = &mut t.get_mut("cast").unwrap().rows;
    rows.resize(MAX_MARKS + 1, rows[0].clone());
    let error = layout::build(&v, &t, &p, &mut vec![], &AtomicBool::default()).err().unwrap();
    assert!(error.contains("marks"));
    v.layers[0].x.scale = Some("absent".into());
    let e = v.preview(&p, None, &AtomicBool::default()).err().unwrap();
    assert!(e.contains("Layer 1") && e.contains("absent"));
    v.layers[0].x.scale = Some("position".into());
    v.scales.get_mut("position").unwrap().min = Some(f64::NAN);
    assert!(v.preview(&p, None, &AtomicBool::default()).is_err());
    let bad = "version=1\nid='bad'\nname='Bad'\nsource='scenes'\nscript='command'";
    assert!(View::parse(bad).is_err());
}
