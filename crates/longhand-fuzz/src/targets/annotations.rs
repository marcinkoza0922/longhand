//! `annotations`: a scene's comments and revision marks while the prose is
//! edited, saved and read back.

use std::ops::Range;

use longhand_core::annotation::{Annotation, Kind, SceneAnnotations};

use crate::check;
use crate::input::{Input, SEPARATOR};

const EDITS: usize = 8;
const PASS: &str = "trim";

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
    let (mut annotations, bad) = SceneAnnotations::parse(jsonl);
    annotations.attach(prose);
    in_prose(&annotations, prose);
    let saved = annotations.to_jsonl(prose);
    let (mut again, still_bad) = SceneAnnotations::parse(&saved);
    assert_eq!(bad.len(), still_bad.len(), "saving changed how many lines parse:\n{jsonl}\n---\n{saved}");
    again.attach(prose);
    assert_eq!(places(&annotations), places(&again), "saving moved an annotation in {prose:?}:\n{saved}");
    assert_eq!(again.to_jsonl(prose), saved, "saving twice gives the same file");

    let mut merged = annotations.clone();
    merged.merge(&annotations, &again, prose);
    in_prose(&merged, prose);
}

/// Edits move annotations to places that exist, and marks of a revision pass
/// remember the prose as it was: reverting all of them gives it back.
fn moving(prose: &str, mut edits: Input) {
    let mut now = prose.to_owned();
    let mut comments = SceneAnnotations::default();
    let mut marks = SceneAnnotations::default();
    while !edits.is_empty() {
        let range = edits.range(&now);
        let typed = edits.pick(TYPED).unwrap_or_default();
        comments.add(Annotation::new(Kind::Comment, "human"), Some(range.clone()), &now);
        comments.apply_edit(range.clone(), typed.len());
        marks.mark_edit(&now, range.clone(), typed, PASS);
        now = check::spliced(&now, &range, typed);
        in_prose(&comments, &now);
        in_prose(&marks, &now);
    }
    let saved = comments.to_jsonl(&now);
    let (mut again, _) = SceneAnnotations::parse(&saved);
    again.attach(&now);
    for (before, after) in places(&comments).into_iter().zip(places(&again)) {
        assert!(before.1.is_none() || before == after, "{before:?} came back as {after:?} in {now:?}");
    }

    while let Some(id) = marks.marks_of_pass(PASS).last().map(|(a, _)| a.id.clone()) {
        let (range, original) = marks.revert_edit(&id).expect("a placed mark can be reverted");
        marks.apply_edit(range.clone(), original.len());
        marks.accept_mark(&id);
        now = check::spliced(&now, &range, &original);
    }
    assert_eq!(now, prose, "reverting every mark gives the prose back");
}

fn places(annotations: &SceneAnnotations) -> Vec<(String, Option<Range<usize>>)> {
    annotations.iter().map(|(a, r)| (a.id.clone(), r.cloned())).collect()
}

fn in_prose(annotations: &SceneAnnotations, prose: &str) {
    for (a, range) in annotations.iter() {
        if let Some(range) = range {
            check::in_text(prose, range, &format!("{:?} annotation", a.kind));
        }
    }
}
