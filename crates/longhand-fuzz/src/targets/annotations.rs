//! `annotations`: a document's comments and suggestions while the prose is
//! edited, saved and read back.

use std::ops::Range;

use longhand_core::annotation::{Annotation, Kind, DocumentAnnotations};

use crate::check;
use crate::input::{Input, SEPARATOR};

const EDITS: usize = 8;

/// What an edit types.
const TYPED: &[&str] = &["", "a", " ", "“Yes,” she said.", "\n\n", "é", "the ", "…"];

/// Input: edits (5 bytes each: a range and what is typed), then an
/// annotations file and the prose, separated.
pub fn run(data: &[u8]) {
    let mut input = Input::new(data);
    let edits = input.header(5 * EDITS);
    let Some(rest) = input.text() else { return };
    let (jsonl, prose) = rest.split_once(SEPARATOR).unwrap_or(("", rest));
    file(jsonl, prose);
    moving(prose, edits);
}

/// A file read and written back loses nothing, and its anchors find the same
/// places again.
fn file(jsonl: &str, prose: &str) {
    let (mut annotations, bad) = DocumentAnnotations::parse(jsonl);
    annotations.attach(prose);
    in_prose(&annotations, prose);
    let saved = annotations.to_jsonl(prose);
    let (mut again, still_bad) = DocumentAnnotations::parse(&saved);
    assert_eq!(bad.len(), still_bad.len(), "saving changed how many lines parse:\n{jsonl}\n---\n{saved}");
    again.attach(prose);
    assert_eq!(places(&annotations), places(&again), "saving moved an annotation in {prose:?}:\n{saved}");
    assert_eq!(again.to_jsonl(prose), saved, "saving twice gives the same file");

    let mut merged = annotations.clone();
    merged.merge(&annotations, &again, prose);
    in_prose(&merged, prose);
}

/// Edits move comments and suggestions to places that exist.
fn moving(prose: &str, mut edits: Input) {
    let mut now = prose.to_owned();
    let mut comments = DocumentAnnotations::default();
    let mut suggestions = DocumentAnnotations::default();
    suggestions.add(Annotation::new(Kind::Suggestion, "human"), Some(0..prose.len()), prose);
    while !edits.is_empty() {
        let range = edits.range(&now);
        let typed = edits.pick(TYPED).unwrap_or_default();
        comments.add(Annotation::new(Kind::Comment, "human"), Some(range.clone()), &now);
        comments.apply_edit(range.clone(), typed.len());
        suggestions.apply_edit(range.clone(), typed.len());
        now = check::spliced(&now, &range, typed);
        in_prose(&comments, &now);
        in_prose(&suggestions, &now);
    }
    let saved = comments.to_jsonl(&now);
    let (mut again, _) = DocumentAnnotations::parse(&saved);
    again.attach(&now);
    for (before, after) in places(&comments).into_iter().zip(places(&again)) {
        assert!(before.1.is_none() || before == after, "{before:?} came back as {after:?} in {now:?}");
    }


}

fn places(annotations: &DocumentAnnotations) -> Vec<(String, Option<Range<usize>>)> {
    annotations.iter().map(|(a, r)| (a.id.clone(), r.cloned())).collect()
}

fn in_prose(annotations: &DocumentAnnotations, prose: &str) {
    for (a, range) in annotations.iter() {
        if let Some(range) = range {
            check::in_text(prose, range, &format!("{:?} annotation", a.kind));
        }
    }
}
