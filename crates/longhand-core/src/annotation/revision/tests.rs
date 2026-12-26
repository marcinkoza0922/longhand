//! Retained marks, undo, keep and revert, and the file round trip.

use std::ops::Range;

use super::super::{Annotation, SceneAnnotations};
use super::MarkSnapshot;

const PASS: &str = "dialogue";
const OTHER: &str = "pacing";

/// Prose and its annotations, edited the way the editor edits them.
struct Doc {
    prose: String,
    set: SceneAnnotations,
}

impl Doc {
    fn new(prose: &str) -> Self {
        Self { prose: prose.to_owned(), set: SceneAnnotations::default() }
    }

    /// Replace `range` with `text`; returns the touched ids.
    fn edit(&mut self, range: Range<usize>, text: &str) -> Vec<String> {
        let touched = self.set.apply_edit(range.clone(), text.len());
        self.prose.replace_range(range, text);
        touched
    }

    /// Every revision mark as (its text now, its original, its pass), in
    /// text order.
    fn marks(&self) -> Vec<(String, String, String)> {
        let mut marks: Vec<_> = self
            .set
            .iter()
            .filter(|(a, _)| a.is_revision())
            .map(|(a, r)| {
                let r = r.cloned().expect("revision marks are never orphaned in the app");
                (r.start, self.prose[r].to_owned(), a.original.clone().unwrap(), a.pass.clone().unwrap())
            })
            .collect();
        marks.sort();
        marks.into_iter().map(|(_, now, original, pass)| (now, original, pass)).collect()
    }

    fn ranges(&self) -> Vec<Range<usize>> {
        let mut ranges: Vec<_> =
            self.set.iter().filter(|(a, _)| a.is_revision()).filter_map(|(_, r)| r.cloned()).collect();
        ranges.sort_by_key(|r| (r.start, r.end));
        ranges
    }

    /// Put a mark of `pass` on `range` (as if made earlier).
    fn premark(&mut self, range: Range<usize>, original: &str, pass: &str) -> String {
        self.set.add(Annotation::revision(pass, original), Some(range), &self.prose)
    }
}

fn mark(now: &str, original: &str) -> (String, String, String) {
    (now.into(), original.into(), PASS.into())
}

#[test]
fn without_a_pass_marks_move_and_grow_but_are_never_orphaned() {
    let mut doc = Doc::new("The tide was out.");
    doc.premark(4..8, "sea", PASS);
    doc.edit(0..0, "And ");
    assert_eq!(doc.ranges(), vec![8..12], "moved");
    doc.edit(10..10, "XX");
    assert_eq!(doc.marks(), vec![mark("tiXXde", "sea")], "grown");
    doc.edit(14..14, "s");
    assert_eq!(doc.marks(), vec![mark("tiXXde", "sea")], "typing at its end isn't marked");
    doc.edit(6..20, "");
    assert_eq!(doc.prose, "And Thout.");
    assert_eq!(doc.marks(), vec![mark("", "sea")], "deleted with its surroundings: empty, where they were");
    assert_eq!(doc.ranges(), vec![6..6]);
}

#[test]
fn undo_restores_the_touched_marks_from_a_snapshot() {
    let mut doc = Doc::new("Nobody was waiting at the dock.");
    doc.premark(0..6, "No one", PASS);
    doc.premark(26..30, "quay", OTHER);
    let start: MarkSnapshot = doc.set.revision_marks();
    let before = doc.prose.clone();
    // One step: replace "was waiting at" (meets nothing) then extend the
    // first mark, as an editor's coalesced edits would.
    let mut touched = doc.edit(7..21, "stood by");
    touched.extend(doc.edit(6..6, ","));
    assert_eq!(doc.prose, "Nobody, stood by the dock.");
    assert_eq!(doc.marks().len(), 2);

    // Undo: the editor replays the inverse edits without marking, then
    // puts the touched marks back.
    doc.edit(6..7, "");
    doc.edit(7..15, "was waiting at");
    assert_eq!(doc.prose, before);
    doc.set.restore_revision_marks(&touched, &start);
    let mut now = doc.set.revision_marks();
    let mut then = start.clone();
    now.sort_by(|a, b| a.0.id.cmp(&b.0.id));
    then.sort_by(|a, b| a.0.id.cmp(&b.0.id));
    assert_eq!(now, then);
}

#[test]
fn accept_keeps_the_text_and_revert_puts_the_original_back() {
    let mut doc = Doc::new("Nobody was waiting. The tide was out.");
    doc.edit(0..18, "Nobody came");
    doc.premark(0..11, "Nobody was waiting", PASS);
    doc.edit(17..21, "sea");
    doc.premark(17..20, "tide", PASS);
    assert_eq!(doc.prose, "Nobody came. The sea was out.");
    let ids: Vec<String> = {
        let mut marks: Vec<_> = doc.set.iter().map(|(a, r)| (r.unwrap().start, a.id.clone())).collect();
        marks.sort();
        marks.into_iter().map(|(_, id)| id).collect()
    };
    assert!(doc.set.accept_mark(&ids[0]));
    assert_eq!(doc.marks(), vec![mark("sea", "tide")]);
    assert!(!doc.set.accept_mark(&ids[0]), "already gone");

    let (range, original) = doc.set.revert_edit(&ids[1]).unwrap();
    assert_eq!((range.clone(), original.as_str()), (17..20, "tide"));
    // The editor makes the edit unmarked, then drops the mark.
    doc.set.apply_edit(range.clone(), original.len());
    doc.prose.replace_range(range, &original);
    doc.set.accept_mark(&ids[1]);
    assert_eq!(doc.prose, "Nobody came. The tide was out.");
    assert!(doc.set.is_empty());
}

#[test]
fn marks_round_trip_through_the_file() {
    let mut doc = Doc::new("Nobody was waiting. The tide was out.");
    doc.edit(0..18, "Nobody came");
    doc.premark(0..11, "Nobody was waiting", PASS);
    doc.edit(16..21, "");
    doc.premark(16..16, " tide", PASS);
    assert_eq!(doc.prose, "Nobody came. The was out.");
    let jsonl = doc.set.to_jsonl(&doc.prose);
    assert!(jsonl.contains(r#""kind":"revision""#), "{jsonl}");
    assert!(jsonl.contains(r#""pass":"dialogue""#), "{jsonl}");
    assert!(jsonl.contains(r#""original":"Nobody was waiting""#), "{jsonl}");
    assert!(jsonl.contains(r#""original":" tide""#), "{jsonl}");
    assert!(jsonl.contains(r#""quote":"""#), "an empty mark's quote: {jsonl}");

    let (mut read, bad) = SceneAnnotations::parse(&jsonl);
    assert!(bad.is_empty());
    read.attach(&doc.prose);
    let ranges = |set: &SceneAnnotations| set.iter().map(|(_, r)| r.cloned()).collect::<Vec<_>>();
    assert_eq!(ranges(&read), ranges(&doc.set));
    assert_eq!(read.to_jsonl(&doc.prose), jsonl);

    // Edited outside the app before the empty mark: found by its suffix.
    let changed = "Somebody came. The was out.";
    let mut read = SceneAnnotations::parse(&jsonl).0;
    read.attach(changed);
    let empty = read.iter().find(|(a, _)| a.original.as_deref() == Some(" tide")).unwrap();
    assert_eq!(empty.1, None, "a moved deletion needs confirmation");
}
