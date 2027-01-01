//! Draft layout and document navigation tests.
use super::{Project, ReadingView, Row, Slug};
use gpui::{AppContext as _, TestAppContext};
use longhand_core::templates::{Heading, Kind, Template};

#[gpui::test]
fn read_uses_the_opening_and_the_incoming_scene_even_after_a_gap(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let mut p = Project::create(dir.path(), "Letters").unwrap();
    let chapter = p.chapters().next().unwrap().id.clone();
    let start = p.structure.documents().next().unwrap().clone();
    p.save_document_prose(&start, "First.").unwrap();
    let template = Template { heading: Heading::Number, marker: Some("Wrong".into()), ..Default::default() };
    p.save_template(Kind::Chapter, Some(template), None, vec![]).unwrap();
    let empty = p.append_document(&chapter, "Empty").unwrap();
    let id = Slug::new("emma").unwrap();
    let t = Template { id: id.clone(), name: "Emma".into(), marker: Some("◆".into()), ..Default::default() };
    p.save_template(Kind::Scene, Some(t), None, vec![]).unwrap();
    let last = p.create_scene_from_template(&chapter, 2, Some(id)).unwrap();
    p.save_document_prose(&last, "Last.").unwrap();
    let view = cx.new(|cx| ReadingView::new(&p, Some(chapter), cx));
    view.read_with(cx, |view, _| {
        let (before, after) = view.document_neighbours(&start);
        assert_eq!(before, None);
        assert_eq!(after, view.row_of(1, None));
        assert_eq!(view.document_neighbours(&empty).0, view.row_of(0, None));
        assert!(matches!(&view.rows[0], Row::Section { title, .. } if title == "1"));
        let marks: Vec<_> = view.rows.iter().filter_map(|r| match r {
            Row::DocumentTitle { marker: Some(m), .. } => Some(m.as_ref()),
            Row::DocumentTitle { marker: None, .. } | Row::Section { .. } | Row::Text { .. } | Row::Editor { .. } => None,
        }).collect();
        assert_eq!(marks, ["◆"]);
    });
}
