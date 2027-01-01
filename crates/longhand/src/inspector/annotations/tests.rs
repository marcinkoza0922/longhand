//! Sorting and displaying the inspector’s annotation sections.
use longhand_core::annotation::{AUTHOR_HUMAN, Annotation, Kind, DocumentAnnotations, Status};

use super::AnnotationList;

#[test]
fn annotations_sort_into_sections() {
    let text = "Mara walked to Dockside. Her hands were cold.";
    let mut all = DocumentAnnotations::default();
    let comment = |body: &str| {
        let mut a = Annotation::new(Kind::Comment, AUTHOR_HUMAN);
        a.body = body.into();
        a
    };
    let late = all.add(comment("Second\nmore"), Some(25..28), text);
    let early = all.add(comment("First"), Some(0..4), text);
    let mut reply = comment("A reply");
    reply.reply_to = Some(early.clone());
    all.add(reply, None, text);
    let mut suggestion = Annotation::new(Kind::Suggestion, "harper");
    suggestion.replacement = Some("strode".into());
    let suggested = all.add(suggestion, Some(5..11), text);
    let done = all.add(comment("Done"), Some(15..23), text);
    all.set_status(&done, Status::Resolved);
    let gone = all.add(comment("Gone"), Some(29..34), text);
    // An edit that removes the whole of its text orphans it.
    all.apply_edit(29..35, 0);

    let list = AnnotationList::new(&all, text);
    let ids = |rows: &[super::AnnotationRow]| rows.iter().map(|r| r.id.clone()).collect::<Vec<_>>();
    assert_eq!(ids(&list.open), vec![early.clone(), suggested.clone(), late.clone()], "text order, no replies");
    assert_eq!(ids(&list.orphaned), vec![gone]);
    assert_eq!(ids(&list.closed), vec![done]);
    let first = &list.open[0];
    assert_eq!((first.excerpt.as_str(), first.summary.as_str(), first.replies), ("Mara", "First", 1));
    assert_eq!(first.author, "You");
    assert_eq!(list.open[1].summary, "→ strode");
    assert_eq!(list.open[1].author, "Harper");
    assert_eq!(list.open[2].summary, "Second", "the first line");
}
