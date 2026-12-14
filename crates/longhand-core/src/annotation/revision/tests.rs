//! Marking edits in a revision pass: typing, deleting, replacing across
//! marks, other passes, undo, accept and revert, and the file round trip.

use std::ops::Range;

use super::super::{Annotation, Kind, SceneAnnotations};
use super::MarkSnapshot;

const PASS: &str = "dialogue";
const OTHER: &str = "pacing";

/// Prose and its annotations, edited the way the editor edits them.
struct Doc {
    prose: String,
    set: SceneAnnotations,
    /// The pass edits are marked with; `None` edits without marking.
    pass: Option<&'static str>,
}

impl Doc {
    fn new(prose: &str) -> Self {
        Self { prose: prose.to_owned(), set: SceneAnnotations::default(), pass: Some(PASS) }
    }

    /// Replace `range` with `text`; returns the touched ids.
    fn edit(&mut self, range: Range<usize>, text: &str) -> Vec<String> {
        let touched = match self.pass {
            Some(pass) => self.set.mark_edit(&self.prose, range.clone(), text, pass),
            None => self.set.apply_edit(range.clone(), text.len()),
        };
        self.prose.replace_range(range, text);
        touched
    }

    /// Type `text` one character at a time from `at`.
    fn type_at(&mut self, mut at: usize, text: &str) {
        for c in text.chars() {
            self.edit(at..at, c.encode_utf8(&mut [0; 4]));
            at += c.len_utf8();
        }
    }

    /// Backspace `n` characters before `at`, one at a time.
    fn backspace(&mut self, mut at: usize, n: usize) {
        for _ in 0..n {
            let prev = self.prose[..at].chars().next_back().map_or(0, char::len_utf8);
            self.edit(at - prev..at, "");
            at -= prev;
        }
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

fn mark_of(now: &str, original: &str, pass: &str) -> (String, String, String) {
    (now.into(), original.into(), pass.into())
}

#[test]
fn typing_char_by_char_makes_one_mark() {
    let mut doc = Doc::new("She left.");
    doc.type_at(3, " quietly");
    assert_eq!(doc.prose, "She quietly left.");
    assert_eq!(doc.marks(), vec![mark(" quietly", "")]);
    // Typing on at its end, after a pause, extends it.
    doc.type_at(11, ",");
    assert_eq!(doc.marks(), vec![mark(" quietly,", "")]);
    // So does typing at its start.
    doc.type_at(3, "!");
    assert_eq!(doc.marks(), vec![mark("! quietly,", "")]);
    assert_eq!(doc.set.iter().count(), 1, "one mark, not one per keystroke");
}

#[test]
fn typing_and_deleting_it_again_leaves_nothing() {
    let mut doc = Doc::new("She left.");
    doc.type_at(3, " slowly");
    doc.backspace(10, 7);
    assert_eq!(doc.prose, "She left.");
    assert!(doc.marks().is_empty(), "the text is its original again");
    assert!(doc.set.is_empty(), "and the mark is gone from the file");
}

#[test]
fn a_pure_deletion_leaves_an_empty_mark_that_typing_fills() {
    let mut doc = Doc::new("Nobody was waiting there.");
    doc.edit(7..11, "");
    assert_eq!(doc.prose, "Nobody waiting there.");
    assert_eq!(doc.marks(), vec![mark("", "was ")]);
    assert_eq!(doc.ranges(), vec![7..7]);
    // Typing where the text was replaces it.
    doc.type_at(7, "is ");
    assert_eq!(doc.marks(), vec![mark("is ", "was ")]);
}

#[test]
fn backspacing_into_text_before_a_mark_extends_it() {
    let mut doc = Doc::new("The tide was out.");
    doc.type_at(4, "low ");
    assert_eq!(doc.marks(), vec![mark("low ", "")]);
    // Backspace from the mark's start into "The ".
    doc.backspace(4, 4);
    assert_eq!(doc.prose, "low tide was out.");
    assert_eq!(doc.marks(), vec![mark("low ", "The ")]);
    // Backspacing on from inside the mark trims it; its original stays.
    doc.backspace(4, 1);
    assert_eq!(doc.marks(), vec![mark("low", "The ")]);
}

#[test]
fn deleting_a_marks_whole_text_leaves_an_empty_mark_with_its_original() {
    let mut doc = Doc::new("Nobody was waiting.");
    doc.edit(0..18, "Nobody came");
    assert_eq!(doc.marks(), vec![mark("Nobody came", "Nobody was waiting")]);
    doc.edit(0..11, "");
    assert_eq!(doc.prose, ".");
    assert_eq!(doc.marks(), vec![mark("", "Nobody was waiting")]);
    // Typing the original back: nothing to review.
    doc.edit(0..0, "Nobody was waiting");
    assert!(doc.marks().is_empty());
}

#[test]
fn replacing_across_a_mark_boundary_merges_and_keeps_the_original() {
    let mut doc = Doc::new("One two three four.");
    doc.edit(4..7, "2");
    assert_eq!(doc.prose, "One 2 three four.");
    // Select from inside the mark to the middle of "three", replace.
    doc.edit(4..8, "TWO");
    assert_eq!(doc.prose, "One TWOree four.");
    assert_eq!(doc.marks(), vec![mark("TWO", "two th")]);
    // From before the mark into it.
    doc.edit(2..5, "e-");
    assert_eq!(doc.prose, "One-WOree four.");
    assert_eq!(doc.marks(), vec![mark("e-WO", "e two th")]);
}

#[test]
fn an_edit_spanning_two_marks_makes_one() {
    let mut doc = Doc::new("alpha beta gamma delta");
    doc.edit(0..5, "A");
    doc.edit(13..18, "D");
    assert_eq!(doc.prose, "A beta gamma D");
    assert_eq!(doc.marks(), vec![mark("A", "alpha"), mark("D", "delta")]);
    doc.edit(0..14, "all");
    assert_eq!(doc.marks(), vec![mark("all", "alpha beta gamma delta")]);
    // A deletion between two marks joins them too.
    let mut doc = Doc::new("alpha beta gamma");
    doc.edit(0..5, "A");
    doc.edit(7..12, "G");
    assert_eq!(doc.prose, "A beta G");
    doc.edit(1..7, "");
    assert_eq!(doc.prose, "AG");
    assert_eq!(doc.marks(), vec![mark("AG", "alpha beta gamma")]);
}

#[test]
fn edits_beside_a_mark_of_another_pass_leave_it_alone() {
    let mut doc = Doc::new("The tide was out.");
    doc.premark(4..8, "sea", OTHER);
    // Typing right after it: a mark of its own, of the active pass.
    doc.type_at(8, "s");
    assert_eq!(doc.marks(), vec![mark_of("tide", "sea", OTHER), mark("s", "")]);
    // Right before it too.
    doc.type_at(4, "low ");
    assert_eq!(doc.prose, "The low tides was out.");
    assert_eq!(doc.marks(), vec![mark("low ", ""), mark_of("tide", "sea", OTHER), mark("s", "")]);
}

#[test]
fn edits_inside_a_mark_of_another_pass_take_it_over_with_its_original() {
    let mut doc = Doc::new("The tide was out.");
    doc.premark(4..8, "sea", OTHER);
    doc.type_at(6, "X");
    assert_eq!(doc.prose, "The tiXde was out.");
    assert_eq!(doc.marks(), vec![mark("tiXde", "sea")], "now the active pass's, still from the original");
    // Overlapping one side.
    let mut doc = Doc::new("The tide was out.");
    doc.premark(4..8, "sea", OTHER);
    doc.edit(6..12, "me is");
    assert_eq!(doc.prose, "The time is out.");
    assert_eq!(doc.marks(), vec![mark("time is", "sea was")]);
    // An empty mark of another pass inside a deletion.
    let mut doc = Doc::new("The tide was out.");
    doc.premark(8..8, " high", OTHER);
    doc.edit(4..12, "");
    assert_eq!(doc.marks(), vec![mark("", "tide high was")]);
}

#[test]
fn an_empty_mark_of_the_same_pass_merges_at_its_point() {
    let mut doc = Doc::new("One two three.");
    doc.edit(3..7, "");
    assert_eq!(doc.prose, "One three.");
    // Deleting the next word as well: one empty mark for both.
    doc.edit(3..9, "");
    assert_eq!(doc.prose, "One.");
    assert_eq!(doc.marks(), vec![mark("", " two three")]);
    // Deleting before it.
    doc.edit(1..3, "");
    assert_eq!(doc.marks(), vec![mark("", "ne two three")]);
}

#[test]
fn unicode_is_handled_on_char_boundaries() {
    let mut doc = Doc::new("«Zoë» said nothing.");
    doc.type_at(8, "é");
    doc.backspace(10, 1);
    assert!(doc.marks().is_empty());
    doc.edit(4..6, "é");
    assert_eq!(doc.prose, "«Zoé» said nothing.");
    assert_eq!(doc.marks(), vec![mark("é", "ë")]);
    doc.backspace(6, 2);
    assert_eq!(doc.prose, "«Z» said nothing.");
    assert_eq!(doc.marks(), vec![mark("", "oë")]);
}

#[test]
fn without_a_pass_marks_move_and_grow_but_are_never_orphaned() {
    let mut doc = Doc::new("The tide was out.");
    doc.premark(4..8, "sea", PASS);
    doc.pass = None;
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
    assert_eq!(doc.marks().len(), 3);

    // Undo: the editor replays the inverse edits without marking, then
    // puts the touched marks back.
    doc.pass = None;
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
    doc.edit(17..21, "sea");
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
    doc.pass = Some(PASS);
    // The editor makes the edit unmarked, then drops the mark.
    doc.set.apply_edit(range.clone(), original.len());
    doc.prose.replace_range(range, &original);
    doc.set.accept_mark(&ids[1]);
    assert_eq!(doc.prose, "Nobody came. The tide was out.");
    assert!(doc.set.is_empty());
}

#[test]
fn accepting_a_pass_drops_only_its_marks() {
    let mut doc = Doc::new("One two three.");
    doc.premark(0..3, "1", PASS);
    doc.premark(4..7, "2", OTHER);
    doc.premark(8..8, "x", PASS);
    let mut comment = Annotation::new(Kind::Comment, "human");
    comment.body = "Hm".into();
    doc.set.add(comment, Some(8..13), &doc.prose.clone());
    assert_eq!(doc.set.count_pass(PASS), 2);
    assert_eq!(doc.set.marks_of_pass(PASS).iter().map(|(_, r)| r.clone()).collect::<Vec<_>>(), vec![0..3, 8..8]);
    assert_eq!(doc.set.accept_pass(PASS).len(), 2);
    assert_eq!(doc.marks(), vec![mark_of("two", "2", OTHER)]);
    assert_eq!(doc.set.iter().count(), 2, "the comment stays");
}

#[test]
fn marks_round_trip_through_the_file() {
    let mut doc = Doc::new("Nobody was waiting. The tide was out.");
    doc.edit(0..18, "Nobody came");
    doc.edit(16..21, "");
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
    assert_eq!(empty.1, Some(&(18..18)));
}

#[test]
fn a_noop_edit_marks_nothing() {
    let mut doc = Doc::new("Same.");
    assert!(doc.edit(2..2, "").is_empty());
    assert!(doc.set.is_empty());
}

#[test]
fn touched_ids_name_what_changed() {
    let mut doc = Doc::new("One two three four five.");
    let far = doc.premark(19..23, "5", PASS);
    let touched = doc.edit(0..3, "1");
    assert_eq!(touched.len(), 1, "the new mark only, not the one it moved");
    assert!(!touched.contains(&far));
    let touched = doc.edit(16..17, "");
    assert!(touched.contains(&far), "a deletion meeting it: {touched:?}");
}
