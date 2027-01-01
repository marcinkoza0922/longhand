//! `annotations`: a document's comments and suggestions while the prose is
//! edited, saved and read back.

use std::ops::Range;

use longhand_core::annotation::{Annotation, DocumentAnnotations, Kind};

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
    let mut notes = DocumentAnnotations::default();
    let mut suggestion = Annotation::new(Kind::Suggestion, "human");
    suggestion.replacement = Some("New wording".into());
    let id = notes.add(suggestion, Some(0..prose.len()), prose);
    assert_eq!(notes.suggestion_edit(&id, prose), Ok((0..prose.len(), "New wording".into())));
    while !edits.is_empty() {
        let range = edits.range(&now);
        let typed = edits.pick(TYPED).unwrap_or_default();
        notes.add(Annotation::new(Kind::Comment, "human"), Some(range.clone()), &now);
        notes.apply_edit(range.clone(), typed.len());
        now = check::spliced(&now, &range, typed);
        in_prose(&notes, &now);
    }
    let saved = notes.to_jsonl(&now);
    let (mut again, bad) = DocumentAnnotations::parse(&saved);
    assert!(bad.is_empty(), "saved annotations did not parse: {bad:?}");
    again.attach(&now);
    in_prose(&again, &now);
    notes.reanchor(&now);
    assert_eq!(notes.iter().count(), again.iter().count(), "annotations lost on save");
    for ((before, range), (after, restored)) in notes.iter().zip(again.iter()) {
        assert_eq!(before, after);
        // An orphan can find its old quote again on disk.
        if range.is_some() {
            assert_eq!(range, restored, "placed annotation moved in {now:?}");
        }
    }
    // A relocated anchor cannot authorize replacing changed wording
    // (docs/spec/review.md#review-017).
    let suggestion = again.get(&id).expect("saved suggestion");
    assert_eq!(suggestion.expected.as_ref().map(|a| a.quote.as_str()), Some(prose));
    if let Ok((range, replacement)) = again.suggestion_edit(&id, &now) {
        assert_eq!(now.get(range), Some(prose));
        assert_eq!(replacement, "New wording");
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
