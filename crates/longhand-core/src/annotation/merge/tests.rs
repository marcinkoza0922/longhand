//! Tests for the three-way merge of annotations files.
use super::super::*;

const PROSE: &str = "Mara Voss came in on the evening tide. Nobody was waiting. The captain watched from the Gull.";

/// A comment by `author` with `body` at `range` of [`PROSE`], with a fixed id.
fn comment(set: &mut DocumentAnnotations, id: &str, range: Option<Range<usize>>, body: &str) {
    let mut a = Annotation::new(Kind::Comment, AUTHOR_HUMAN);
    a.body = body.into();
    let new = set.add(a, range, PROSE);
    set.update(&new, |a| a.id = id.into());
}

fn reply(set: &mut DocumentAnnotations, id: &str, to: &str, body: &str) {
    let mut a = Annotation::new(Kind::Comment, "agent:claude");
    a.reply_to = Some(to.into());
    a.body = body.into();
    let new = set.add(a, None, PROSE);
    set.update(&new, |a| a.id = id.into());
}

/// What a file holding `set` reads back as, attached to the prose: what
/// Longhand last read, or what the other process wrote.
fn on_disk(set: &DocumentAnnotations) -> DocumentAnnotations {
    let (mut read, bad) = DocumentAnnotations::parse(&set.to_jsonl(PROSE));
    assert!(bad.is_empty());
    read.attach(PROSE);
    read
}

/// `(id, body, status, quote)` of every annotation, in order.
fn summary(set: &DocumentAnnotations) -> Vec<(String, String, Status, Option<String>)> {
    set.iter()
        .map(|(a, r)| (a.id.clone(), a.body.clone(), a.status, r.map(|r| PROSE[r.clone()].to_owned())))
        .collect()
}

fn ids(set: &DocumentAnnotations) -> Vec<&str> {
    set.iter().map(|(a, _)| a.id.as_str()).collect()
}

/// Two comments, `a` on "evening tide" and `b` on "Nobody".
fn base() -> DocumentAnnotations {
    let mut set = DocumentAnnotations::default();
    comment(&mut set, "a", Some(25..37), "Which tide?");
    comment(&mut set, "b", Some(39..45), "Really nobody?");
    on_disk(&set)
}

#[test]
fn additions_on_both_sides_are_kept() {
    let base = base();
    let mut ours = base.clone();
    comment(&mut ours, "ours", Some(0..9), "Her full name?");
    let mut theirs = base.clone();
    comment(&mut theirs, "theirs", Some(88..92), "A ship?");
    let theirs = on_disk(&theirs);

    ours.merge(&base, &theirs, PROSE);
    assert_eq!(ids(&ours), ["a", "b", "theirs", "ours"], "their order first, then ours");
    assert_eq!(ours.range("theirs"), Some(88..92));
    assert_eq!(ours.range("ours"), Some(0..9));
}

#[test]
fn a_change_on_one_side_takes_that_side() {
    let base = base();
    let mut ours = base.clone();
    ours.update("a", |a| a.body = "Which tide? Morning?".into());
    let mut theirs = base.clone();
    theirs.set_status("b", Status::Resolved);
    let theirs = on_disk(&theirs);

    ours.merge(&base, &theirs, PROSE);
    let s = summary(&ours);
    assert_eq!(s[0].1, "Which tide? Morning?");
    assert_eq!(s[0].2, Status::Open);
    assert_eq!(s[1].1, "Really nobody?");
    assert_eq!(s[1].2, Status::Resolved);
}

#[test]
fn a_change_on_both_sides_takes_ours() {
    let base = base();
    let mut ours = base.clone();
    ours.update("a", |a| a.body = "mine".into());
    let mut theirs = base.clone();
    theirs.update("a", |a| a.body = "theirs".into());
    theirs.set_status("a", Status::Resolved);
    let theirs = on_disk(&theirs);

    ours.merge(&base, &theirs, PROSE);
    let a = ours.get("a").unwrap();
    assert_eq!((a.body.as_str(), a.status), ("mine", Status::Open));
}

#[test]
fn deletions_go_through_unless_the_other_side_changed_it() {
    let base = base();

    // Deleted by them, unchanged by us: deleted. Deleted by us: deleted.
    let mut ours = base.clone();
    ours.remove("a");
    let mut theirs = base.clone();
    theirs.remove("b");
    ours.merge(&base, &on_disk(&theirs), PROSE);
    assert!(ours.is_empty(), "{:?}", summary(&ours));

    // Deleted by them, changed by us: ours wins, it stays.
    let mut ours = base.clone();
    ours.update("b", |a| a.body = "Not even the harbourmaster?".into());
    ours.merge(&base, &on_disk(&theirs), PROSE);
    assert_eq!(ids(&ours), ["a", "b"]);
    assert_eq!(ours.get("b").unwrap().body, "Not even the harbourmaster?");

    // Deleted by us, changed by them: ours wins, it stays deleted.
    let mut ours = base.clone();
    ours.remove("a");
    let mut theirs = base.clone();
    theirs.set_status("a", Status::Resolved);
    ours.merge(&base, &on_disk(&theirs), PROSE);
    assert_eq!(ids(&ours), ["b"]);
}

#[test]
fn moving_in_our_prose_is_not_a_change() {
    // The writer typed before "evening": ours moved, and an agent resolved
    // the comment meanwhile. Their status, our place.
    let base = base();
    let prose = format!("Oh. {PROSE}");
    let mut ours = base.clone();
    ours.apply_edit(0..0, 4);
    let mut theirs = base.clone();
    theirs.set_status("a", Status::Resolved);
    let mut theirs = on_disk(&theirs);
    theirs.attach(&prose);

    ours.merge(&base, &theirs, &prose);
    assert_eq!(ours.get("a").unwrap().status, Status::Resolved);
    assert_eq!(ours.range("a"), Some(29..41));
    assert_eq!(&prose[29..41], "evening tide");
}

#[test]
fn a_place_changed_only_by_them_is_theirs() {
    let base = base();
    let mut ours = base.clone();
    let mut theirs = base.clone();
    theirs.place("b", 46..57, PROSE); // "was waiting"
    ours.merge(&base, &on_disk(&theirs), PROSE);
    assert_eq!(ours.range("b"), Some(46..57));

    // Placed by both: ours.
    let mut ours = base.clone();
    ours.place("b", 59..70, PROSE); // "The captain"
    ours.merge(&base, &on_disk(&theirs), PROSE);
    assert_eq!(ours.range("b"), Some(59..70));
}

#[test]
fn replies_merge_like_any_annotation() {
    let base = base();
    let mut ours = base.clone();
    reply(&mut ours, "r-ours", "a", "The evening one.");
    let mut theirs = base.clone();
    reply(&mut theirs, "r-theirs", "a", "Or the morning one.");
    ours.merge(&base, &on_disk(&theirs), PROSE);
    let replies: Vec<&str> = ours.replies("a").map(|r| r.id.as_str()).collect();
    assert_eq!(replies, ["r-theirs", "r-ours"]);
    assert_eq!(ours.range("r-theirs"), Some(25..37), "a reply sits with its thread");

    // We deleted the thread while they replied to it: the reply goes too.
    let mut ours = base.clone();
    ours.remove("a");
    ours.merge(&base, &on_disk(&theirs), PROSE);
    assert_eq!(ids(&ours), ["b"]);

    // They deleted the thread while we replied to it: it stays.
    let mut ours = base.clone();
    reply(&mut ours, "r-ours", "a", "The evening one.");
    let mut theirs = base.clone();
    theirs.remove("a");
    ours.merge(&base, &on_disk(&theirs), PROSE);
    assert_eq!(ids(&ours), ["b", "a", "r-ours"]);
}

#[test]
fn unparsed_lines_of_theirs_are_kept_in_place() {
    let base = base();
    let mut ours = base.clone();
    comment(&mut ours, "ours", Some(0..4), "Mara?");
    let text = base.to_jsonl(PROSE);
    let (first, rest) = text.split_once('\n').unwrap();
    let theirs_text = format!("{first}\n{{not json\n{rest}");
    let (mut theirs, bad) = DocumentAnnotations::parse(&theirs_text);
    assert_eq!(bad.len(), 1);
    theirs.attach(PROSE);

    ours.merge(&base, &theirs, PROSE);
    let out = ours.to_jsonl(PROSE);
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines.len(), 4, "{out}");
    assert_eq!(lines[1], "{not json");
    assert!(lines[3].contains("\"ours\""));
}

#[test]
fn merging_an_unchanged_file_changes_nothing() {
    let base = base();
    let mut ours = base.clone();
    ours.update("a", |a| a.body = "mine".into());
    comment(&mut ours, "c", Some(0..4), "Mara?");
    let before = ours.clone();
    ours.merge(&base, &base, PROSE);
    assert_eq!(ours.to_jsonl(PROSE), before.to_jsonl(PROSE));
}
