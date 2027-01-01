//! Review order and local scope, independent of Issues filters.
use super::*;
use crate::story::issues_view::Group;
use longhand_core::{
    Slug,
    annotation::{Annotation, DocumentAnnotations, Status},
    language::Diagnostic,
    review::{Location, Summary},
};

fn row(doc: &Document, id: &str, kind: Kind, at: usize) -> Row {
    let loc = Location {
        document: doc.clone(),
        id: None,
        field: None,
        range: Some(at..at + 1),
        excerpt: String::new(),
        availability: Availability::Current,
    };
    Row {
        summary: Summary {
            key: ReviewKey::Record(id.into()),
            kind,
            outcome: Outcome::Open,
            author: String::new(),
            created: String::new(),
            decided_at: None,
            title: String::new(),
            excerpt: String::new(),
            locations: vec![loc],
            issue: None,
            uncertain: false,
            replies: 0,
            record: None,
            availability: Availability::Current,
        },
        group: Group::Feedback,
        kind: String::new(),
        author: String::new(),
        source: String::new(),
        title: String::new(),
        search: String::new(),
        scopes: vec![],
        order: (0, 0),
        labels: vec![],
        issue: None,
        note: None,
        proposal: None,
        diagnostic: None,
        linked: None,
        has_languages: false,
            ignored: None,
        stale: None,
        discussion: vec![],
        evidence: vec![],
        import: None,
        sections: HashMap::new(),
    }
}

#[test]
fn mixed_review_prefers_live_marks_and_counts_parents_once() {
    let scene = Slug::new("scene").unwrap();
    let doc = Document::Scene(scene.clone());
    let mut notes = DocumentAnnotations::default();
    let text = "one two three four";
    let first = notes.add(Annotation::new(Mark::Comment, "me"), Some(0..3), text);
    let mut reply = Annotation::new(Mark::Comment, "reader");
    reply.reply_to = Some(first.clone());
    notes.add(reply, None, text);
    let second = notes.add(Annotation::new(Mark::Comment, "me"), Some(4..7), text);
    let closed = notes.add(Annotation::new(Mark::Suggestion, "me"), Some(8..13), text);
    notes.set_status(&closed, Status::Rejected);
    notes.add(Annotation::new(Mark::NoLink, "me"), Some(8..13), text);
    notes.apply_edit(8..13, 0);
    let list = AnnotationList::new(&notes, "one two  four");
    let mut comment = row(&doc, "first", Kind::Comment, 15);
    comment.summary.key = ReviewKey::Scene(scene, first.clone());
    let mut issue = row(&doc, "issue", Kind::Issue, 6);
    issue.summary.key = ReviewKey::Issue(Slug::new("issue").unwrap());
    let mut loc = issue.summary.locations.first().unwrap().clone();
    loc.range = Some(1..2);
    loc.availability = Availability::Changed;
    issue.summary.locations.push(loc);
    let suggestion = Rc::new(row(&doc, "proposal", Kind::Suggestion, 0));
    let mut spelling = row(&doc, "spelling", Kind::Issue, 3);
    spelling.diagnostic = Some(Diagnostic {
        range: 3..4,
        kind: DiagnosticKind::Spelling,
        rule: String::new(),
        message: String::new(),
        fixes: vec![],
    });
    let mut grammar = spelling.clone();
    grammar.summary.key = ReviewKey::Record("grammar".into());
    grammar.diagnostic.as_mut().unwrap().kind = DiagnosticKind::Style;
    let mut linked = spelling.clone();
    linked.summary.key = ReviewKey::Record("linked".into());
    linked.linked = Some(suggestion.clone());
    let rows = vec![
        Rc::new(comment),
        Rc::new(issue),
        suggestion,
        Rc::new(spelling),
        Rc::new(grammar),
        Rc::new(linked),
    ];
    let passages = [6, 1]
        .into_iter()
        .enumerate()
        .map(|(passage, offset)| DocumentPassageRow {
            finding: Slug::new("issue").unwrap(),
            passage,
            offset: Some(offset),
            row: super::super::PassageRow {
                scene: "Scene".into(),
                quote: "words".into(),
                note: String::new(),
                changed: true,
                place: PassagePlace::Placed,
            },
        })
        .collect::<Vec<_>>();
    let groups = group(&doc, None, &[], &rows, Some(&list), &passages);
    assert_eq!(
        groups.iter().map(|(f, v)| (*f, v.len())).collect::<Vec<_>>(),
        vec![
            (Fold::Comments, 2),
            (Fold::Suggestions, 1),
            (Fold::Issues, 1),
            (Fold::Spelling, 1),
            (Fold::Grammar, 1),
            (Fold::Unplaced, 1),
            (Fold::Resolved, 1)
        ]
    );
    let comments = &groups[&Fold::Comments];
    assert_eq!(comments[0].mark.as_ref().unwrap().replies, 1);
    assert_eq!(comments[1].mark.as_ref().unwrap().id, second);
    assert_eq!(groups[&Fold::Issues][0].location, Some(1));
    assert_eq!(groups[&Fold::Issues][0].passages.len(), 2);
    assert_eq!(groups[&Fold::Issues][0].order, (0, 1));
}

#[test]
fn field_order_ties_and_lost_locations_are_local() {
    let doc = Document::Entry(Slug::new("entry").unwrap());
    let mut rows = Vec::new();
    for (id, field, at) in [
        ("a", "last", 0),
        ("b", "first", 9),
        ("c", "first", 9),
        ("d", "first", 2),
    ] {
        let mut item = row(&doc, id, Kind::Issue, at);
        item.summary.locations[0].field = Some(field.into());
        let mut lost = item.summary.locations[0].clone();
        lost.document = Document::Scene(Slug::new("elsewhere").unwrap());
        lost.availability = Availability::Unplaced;
        item.summary.locations.push(lost);
        rows.push(Rc::new(item));
    }
    let fields = ["first".into(), "last".into()];
    for (field, expected) in [(None, vec!["d", "b", "c", "a"]), (Some("first"), vec!["d", "b", "c"])] {
        for _ in 0..2 {
            let groups = group(&doc, field, &fields, &rows, None, &[]);
            assert_eq!(
                groups[&Fold::Issues].iter().map(|i| i.key.clone()).collect::<Vec<_>>(),
                expected
                    .iter()
                    .map(|id| ReviewKey::Record((*id).into()))
                    .collect::<Vec<_>>()
            );
        }
    }
}
