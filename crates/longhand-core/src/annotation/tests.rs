//! Tests for annotations: parsing, saving, and following edits to the prose.
// One annotation is often all a test needs: `placed(prose, &[0..4])`.
#![expect(clippy::single_range_in_vec_init, reason = "a list of one annotation, not a range of indices")]

use super::*;

fn slug(s: &str) -> Slug {
    Slug::new(s).unwrap()
}

/// A set with one annotation of `kind` per range of `prose`, ids `a0`, `a1`…
fn placed(prose: &str, ranges: &[Range<usize>]) -> DocumentAnnotations {
    let mut set = DocumentAnnotations::default();
    for range in ranges {
        set.add(Annotation::new(Kind::Comment, AUTHOR_HUMAN), Some(range.clone()), prose);
    }
    set
}

/// The ranges of every annotation, in order.
fn ranges(set: &DocumentAnnotations) -> Vec<Option<Range<usize>>> {
    set.iter().map(|(_, r)| r.cloned()).collect()
}

/// One range after one edit.
fn after_edit(range: Range<usize>, edit: Range<usize>, new_len: usize) -> Option<Range<usize>> {
    let mut set = placed(&"x".repeat(100), &[range]);
    set.apply_edit(edit, new_len);
    ranges(&set)[0].clone()
}

#[test]
fn kinds_serialize_as_kebab_case_and_unknown_kinds_round_trip() {
    for (kind, json) in [
        (Kind::Comment, "\"comment\""),
        (Kind::Suggestion, "\"suggestion\""),
        (Kind::Link, "\"link\""),
        (Kind::NoLink, "\"no-link\""),
        (Kind::Other("revision".into()), "\"revision\""),
        (Kind::Todo, "\"todo\""),
        (Kind::Provisional, "\"provisional\""),
        (Kind::Other("highlight".into()), "\"highlight\""),
        (Kind::Other("No-Link".into()), "\"No-Link\""),
    ] {
        assert_eq!(serde_json::to_string(&kind).unwrap(), json);
        assert_eq!(serde_json::from_str::<Kind>(json).unwrap(), kind);
    }
    assert!(serde_json::from_str::<Kind>("3").is_err());
}

#[test]
fn round_trip_keeps_unknown_keys_kinds_and_bad_lines_in_place() {
    let prose = "The ship came in on the evening tide, and nobody was waiting.";
    let file = concat!(
        r#"{"id":"a1","kind":"comment","author":"human","created":"2026-12-13T10:02:00Z","anchor":{"quote":"evening tide","prefix":"came in on the ","suffix":", and nobody","hint":24,"type":"TextQuoteSelector"},"body":"Which tide?","mood":"wry"}"#,
        "\n",
        "{not json\n",
        "\n",
        r#"{"id":"a2","kind":"highlight","anchor":{"quote":"nobody","hint":0},"color":{"r":1}}"#,
        "\n",
        r#"{"id":"a3","kind":"comment","reply_to":"a1","body":"The evening one.","status":"resolved"}"#,
        "\n",
        r#"{"kind":"comment"}"#,
        "\n",
    );
    let (mut set, bad) = DocumentAnnotations::parse(file);
    assert_eq!(bad.iter().map(|b| b.line).collect::<Vec<_>>(), vec![2, 6]);
    assert!(bad[1].message.contains("id"), "{}", bad[1].message);
    set.attach(prose);
    assert_eq!(set.get("a2").unwrap().kind, Kind::Other("highlight".into()));
    assert_eq!(set.get("a1").unwrap().extra["mood"], serde_json::json!("wry"));
    assert_eq!(set.range("a1"), Some(24..36));
    assert_eq!(set.range("a2"), Some(42..48));
    assert_eq!(set.range("a3"), Some(24..36), "a reply is where its thread is");

    let out = set.to_jsonl(prose);
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines.len(), 5, "blank lines go, everything else stays:\n{out}");
    assert_eq!(lines[1], "{not json");
    assert_eq!(lines[4], r#"{"kind":"comment"}"#);
    let parsed = |line: &str| serde_json::from_str::<serde_json::Value>(line).unwrap();
    let a1 = parsed(lines[0]);
    assert_eq!(a1["mood"], "wry");
    assert_eq!(a1["anchor"]["type"], "TextQuoteSelector");
    assert_eq!(a1["anchor"]["quote"], "evening tide");
    let a2 = parsed(lines[2]);
    assert_eq!((a2["kind"].as_str(), a2["color"]["r"].as_i64()), (Some("highlight"), Some(1)));
    // Rewritten from the prose: the hint was wrong, the context missing.
    assert_eq!(a2["anchor"]["hint"], 42);
    assert_eq!(a2["anchor"]["prefix"], "ame in on the evening tide, and ");
    assert_eq!(a2["anchor"]["suffix"], " was waiting.");
    let a3 = parsed(lines[3]);
    assert_eq!((a3["status"].as_str(), a3.get("anchor")), (Some("resolved"), None));

    // Reading the output again gives the same set, and the same output.
    let (mut again, bad) = DocumentAnnotations::parse(&out);
    assert_eq!(bad.len(), 2);
    again.attach(prose);
    assert_eq!(again.to_jsonl(prose), out);
}

#[test]
fn a_reply_cycle_has_no_range_instead_of_overflowing() {
    // A hand-edited file can make replies point at each other.
    let prose = "The ship came in on the evening tide.";
    let file = concat!(
        r#"{"id":"a1","kind":"comment","reply_to":"a2","body":"One."}"#,
        "\n",
        r#"{"id":"a2","kind":"comment","reply_to":"a1","body":"Two."}"#,
        "\n",
        r#"{"id":"a3","kind":"comment","reply_to":"a3","body":"Itself."}"#,
        "\n",
        r#"{"id":"a4","kind":"comment","anchor":{"quote":"evening tide","hint":24},"body":"Root."}"#,
        "\n",
        r#"{"id":"a5","kind":"comment","reply_to":"a6","body":"Deep."}"#,
        "\n",
        r#"{"id":"a6","kind":"comment","reply_to":"a4","body":"Middle."}"#,
        "\n",
    );
    let (mut set, bad) = DocumentAnnotations::parse(file);
    assert!(bad.is_empty(), "{bad:?}");
    set.attach(prose);
    assert_eq!(set.range("a1"), None);
    assert_eq!(set.range("a2"), None);
    assert_eq!(set.range("a3"), None);
    assert_eq!(set.range("a5"), Some(24..36), "a chain of replies still reaches its root");
}

#[test]
fn orphans_keep_their_old_anchor() {
    let file = r#"{"id":"a1","kind":"comment","anchor":{"quote":"harbourmaster","prefix":"the ","suffix":" waved","hint":7},"body":"Cut?"}"#;
    let (mut set, _) = DocumentAnnotations::parse(file);
    let prose = "Nobody waved from the quay.";
    set.attach(prose);
    assert_eq!(set.orphans().map(|a| a.id.as_str()).collect::<Vec<_>>(), vec!["a1"]);
    let out = set.to_jsonl(prose);
    let a1: Annotation = serde_json::from_str(out.trim()).unwrap();
    assert_eq!(a1.anchor.as_ref().unwrap().quote, "harbourmaster");
    assert_eq!(a1.anchor.as_ref().unwrap().hint, 7);

    // Placing it rewrites the anchor.
    set.place("a1", 18..26, prose);
    assert_eq!(set.orphans().count(), 0);
    assert_eq!(set.get("a1").unwrap().anchor.as_ref().unwrap().quote, "the quay");
}

#[test]
fn new_annotations_are_appended_and_removing_keeps_bad_lines() {
    let prose = "One two three.";
    let (mut set, _) = DocumentAnnotations::parse("oops\n{\"id\":\"a1\",\"kind\":\"comment\",\"body\":\"x\"}\n");
    let id = set.add(Annotation::new(Kind::NoLink, AUTHOR_HUMAN), Some(4..7), prose);
    assert_eq!(id.len(), 6);
    assert!(id.chars().all(|c| c.is_ascii_hexdigit()));
    let out = set.to_jsonl(prose);
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines[0], "oops");
    assert!(lines[1].contains("\"a1\""));
    assert!(lines[2].contains(&id) && lines[2].contains("\"no-link\"") && lines[2].contains("\"quote\":\"two\""));

    set.remove("a1");
    set.remove(&id);
    assert!(!set.is_empty(), "the bad line is still there");
    assert_eq!(set.to_jsonl(prose), "oops\n");
    assert_eq!(DocumentAnnotations::default().to_jsonl(prose), "");
}

#[test]
fn edits_before_and_after() {
    // Before: shifts. After: stays.
    assert_eq!(after_edit(10..20, 2..4, 5), Some(13..23));
    assert_eq!(after_edit(10..20, 2..8, 0), Some(4..14));
    assert_eq!(after_edit(10..20, 25..30, 0), Some(10..20));
    // Touching: a deletion ending at the start, a replacement starting at the end.
    assert_eq!(after_edit(10..20, 5..10, 1), Some(6..16));
    assert_eq!(after_edit(10..20, 20..25, 9), Some(10..20));
}

#[test]
fn insertion_at_the_edges_does_not_grow_a_range() {
    assert_eq!(after_edit(10..20, 10..10, 3), Some(13..23), "at the start: shifts");
    assert_eq!(after_edit(10..20, 20..20, 3), Some(10..20), "at the end: stays");
    assert_eq!(after_edit(10..20, 11..11, 3), Some(10..23), "inside: grows");
    assert_eq!(after_edit(10..20, 19..19, 3), Some(10..23), "inside: grows");
}

#[test]
fn edits_inside_grow_or_shrink() {
    assert_eq!(after_edit(10..20, 12..15, 0), Some(10..17));
    assert_eq!(after_edit(10..20, 12..15, 10), Some(10..27));
    // Replacing its start or its end from inside: the new text is part of it.
    assert_eq!(after_edit(10..20, 10..14, 2), Some(10..18));
    assert_eq!(after_edit(10..20, 16..20, 1), Some(10..17));
}

#[test]
fn edits_over_one_side_trim_it() {
    // Starting before it: the start is trimmed, the new text is outside.
    assert_eq!(after_edit(10..20, 5..15, 0), Some(5..10));
    assert_eq!(after_edit(10..20, 5..15, 2), Some(7..12));
    // Ending after it.
    assert_eq!(after_edit(10..20, 15..25, 0), Some(10..15));
    assert_eq!(after_edit(10..20, 15..25, 7), Some(10..15));
}

#[test]
fn edits_that_remove_all_of_a_range_orphan_it() {
    assert_eq!(after_edit(10..20, 10..20, 0), None);
    assert_eq!(after_edit(10..20, 5..25, 0), None);
    assert_eq!(after_edit(10..20, 5..20, 3), None);
    assert_eq!(after_edit(10..20, 10..25, 3), None);
    // Replacing exactly its text keeps it on the new text.
    assert_eq!(after_edit(10..20, 10..20, 4), Some(10..14));

    // The annotation stays, as an orphan, and is written with its anchor.
    let prose = "Keep this. Lose this.";
    let mut set = placed(prose, &[11..15]);
    set.apply_edit(11..21, 0);
    let id = set.iter().next().unwrap().0.id.clone();
    assert_eq!(set.orphans().map(|a| a.id.clone()).collect::<Vec<_>>(), vec![id]);
    assert!(set.to_jsonl("Keep this. ").contains("\"quote\":\"Lose\""));
}

#[test]
fn points_move_like_starts() {
    assert_eq!(after_edit(10..10, 10..10, 2), Some(12..12));
    assert_eq!(after_edit(10..10, 10..12, 0), Some(10..10));
    assert_eq!(after_edit(10..10, 8..10, 0), Some(8..8));
    assert_eq!(after_edit(10..10, 8..12, 0), None);
}

#[test]
fn replies_have_no_range_to_move() {
    let prose = "Mara waited at the dock.";
    let mut set = placed(prose, &[0..4]);
    let parent = set.iter().next().unwrap().0.id.clone();
    let mut reply = Annotation::new(Kind::Comment, AUTHOR_HUMAN);
    reply.reply_to = Some(parent.clone());
    let reply = set.add(reply, None, prose);
    set.apply_edit(0..0, 4);
    assert_eq!(ranges(&set), vec![Some(4..8), None]);
    assert_eq!(set.range(&reply), Some(4..8));
    assert_eq!(set.orphans().count(), 0, "replies are not orphans");
    set.apply_edit(0..10, 0);
    assert_eq!(set.range(&reply), None);
    assert_eq!(set.orphans().count(), 1);
}

#[test]
fn edits_then_save_then_attach_agree() {
    let mut prose = String::from("The ship came in on the evening tide, and nobody was waiting.");
    let mut set = placed(&prose, &[24..36, 42..48, 4..8]);
    // Type inside the first, delete before the second, replace the third.
    for (range, new) in [(31..31, "ing"), (41..45, ""), (4..8, "boat")] {
        let start = range.start;
        let end = range.end;
        set.apply_edit(range, new.len());
        prose.replace_range(start..end, new);
    }
    assert_eq!(prose, "The boat came in on the eveninging tide, nobody was waiting.");
    let quotes: Vec<_> = set.iter().map(|(_, r)| &prose[r.unwrap().clone()]).collect();
    assert_eq!(quotes, vec!["eveninging tide", "nobody", "boat"]);

    // What's written is found again where it was.
    let (mut reread, bad) = DocumentAnnotations::parse(&set.to_jsonl(&prose));
    assert!(bad.is_empty());
    reread.attach(&prose);
    assert_eq!(ranges(&reread), ranges(&set));
}

#[test]
fn attach_after_an_outside_edit() {
    let before = "Mara Voss came in on the tide. Nobody was waiting. Mara sat down.";
    let mut set = placed(before, &[0..9, 31..49, 51..55]);
    let (mut reread, _) = DocumentAnnotations::parse(&set.to_jsonl(before));
    let after = "Later, Mara Voss came in on the tide. Nobody is waiting. Tobin sat down.";
    reread.attach(after);
    let quotes: Vec<_> = reread.iter().map(|(_, r)| r.map(|r| &after[r.clone()])).collect();
    assert_eq!(quotes, vec![Some("Mara Voss"), Some("Nobody is waiting"), None]);

    // In memory: reanchor, then attach to the new prose, as the project does.
    set.reanchor(before);
    set.attach(after);
    assert_eq!(ranges(&set), ranges(&reread));
}

#[test]
fn link_overrides_are_placed_links_and_no_links_sorted() {
    let prose = "Mara met the captain and Voss.";
    let mut set = DocumentAnnotations::default();
    let mut link = Annotation::new(Kind::Link, AUTHOR_HUMAN);
    link.target = Some(slug("reyes"));
    set.add(link, Some(9..20), prose);
    set.add(Annotation::new(Kind::NoLink, AUTHOR_HUMAN), Some(0..4), prose);
    set.add(Annotation::new(Kind::Link, AUTHOR_HUMAN), Some(25..29), prose); // no target: ignored
    set.add(Annotation::new(Kind::Comment, AUTHOR_HUMAN), Some(25..29), prose);
    let orphan = set.add(Annotation::new(Kind::NoLink, AUTHOR_HUMAN), Some(25..29), prose);
    set.apply_edit(24..29, 0);
    assert!(set.get(&orphan).is_some());
    assert_eq!(
        set.link_overrides(),
        vec![
            LinkOverride::no_link(0..4),
            LinkOverride::link(9..20, slug("reyes")),
        ]
    );
    assert_eq!(set.retarget(&slug("reyes"), &slug("holt")), 1);
    assert_eq!(set.link_overrides()[1].target, Some(slug("holt")));
}

#[test]
fn suggestions_apply_only_if_unchanged() {
    let prose = "Its a fine day.";
    let mut set = DocumentAnnotations::default();
    let mut s = Annotation::new(Kind::Suggestion, AUTHOR_HARPER);
    s.replacement = Some("It's".into());
    let id = set.add(s, Some(0..3), prose);
    assert_eq!(set.suggestion_edit(&id, prose), Ok((0..3, "It's".into())));
    let changed = "Ita a fine day.";
    assert_eq!(set.suggestion_edit(&id, changed), Err(ApplyError::Changed { now: "Ita".into() }));
    set.apply_edit(0..5, 0);
    assert_eq!(set.suggestion_edit(&id, "fine day."), Err(ApplyError::Orphaned));
    let comment = set.add(Annotation::new(Kind::Comment, AUTHOR_HUMAN), Some(0..4), prose);
    assert_eq!(set.suggestion_edit(&comment, prose), Err(ApplyError::NotASuggestion));
}

#[test]
fn threads_share_status() {
    let prose = "Mara waited.";
    let mut set = placed(prose, &[0..4]);
    let parent = set.iter().next().unwrap().0.id.clone();
    let mut reply = Annotation::new(Kind::Comment, AUTHOR_HUMAN);
    reply.reply_to = Some(parent.clone());
    let reply = set.add(reply, None, prose);
    assert_eq!(set.replies(&parent).map(|a| a.id.clone()).collect::<Vec<_>>(), vec![reply.clone()]);
    set.set_status(&parent, Status::Resolved);
    assert!(set.iter().all(|(a, _)| a.status == Status::Resolved));
    set.remove(&parent);
    assert!(set.is_empty());
}

#[test]
fn now_is_rfc3339_utc() {
    let now = now_rfc3339();
    assert_eq!(now.len(), 20, "{now}");
    assert!(now.ends_with('Z') && now.as_bytes()[10] == b'T', "{now}");
    assert!(now.as_str() > "2026-01-01");
}

/// A deterministic document of `words` words, for the big tests.
pub(crate) fn sample_prose(words: usize, seed: u64) -> String {
    const WORDS: &[&str] = &[
        "the", "tide", "Mara", "harbour", "gull", "rope", "and", "of", "waited", "said", "dock", "lantern", "a",
        "salt", "grey", "Voss", "captain", "letter", "coat", "night", "wind", "ship", "quietly", "never", "Zoë",
        "café", "over", "under", "her", "his", "was", "in", "nobody", "evening", "storm", "keel", "sails",
    ];
    let mut rng = seed;
    let mut out = String::new();
    for i in 0..words {
        rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        out.push_str(WORDS[(rng >> 33) as usize % WORDS.len()]);
        out.push_str(if i % 13 == 12 { ".\n\n" } else if i % 7 == 6 { ", " } else { " " });
    }
    out
}

#[test]
fn big_scene_attaches_after_shifts_and_small_edits() {
    let prose = sample_prose(8_000, 7);
    // 300 annotations of 2 to 9 words each, spread over the document.
    let word_starts: Vec<usize> =
        prose.char_indices().filter(|&(i, c)| c != ' ' && (i == 0 || prose[..i].ends_with(' '))).map(|(i, _)| i).collect();
    let mut wanted = Vec::new();
    for n in 0..300 {
        let first = n * (word_starts.len() - 20) / 300;
        let (start, end) = (word_starts[first], word_starts[first + 2 + n % 8] - 1);
        wanted.push(start..end);
    }
    let set = placed(&prose, &wanted);
    let file = set.to_jsonl(&prose);

    // Shift everything: a paragraph added at the top.
    let shifted = format!("A new opening paragraph.\n\n{prose}");
    let (mut reread, _) = DocumentAnnotations::parse(&file);
    reread.attach(&shifted);
    for ((_, got), want) in reread.iter().zip(&wanted) {
        assert_eq!(got.cloned(), Some(want.start + 26..want.end + 26));
    }

    // Change one letter inside every quote: all found again by fuzzy match.
    let mut edited = prose.clone();
    for r in wanted.iter().rev() {
        let at = r.start + 1;
        let len = edited[at..].chars().next().unwrap().len_utf8();
        edited.replace_range(at..at + len, "#");
    }
    let (mut reread, _) = DocumentAnnotations::parse(&file);
    reread.attach(&edited);
    let mut shrink = 0;
    for ((_, got), want) in reread.iter().zip(&wanted) {
        let len = prose[want.start + 1..].chars().next().unwrap().len_utf8() - 1;
        let want = want.start - shrink..want.end - shrink - len;
        shrink += len;
        assert_eq!(got.cloned(), Some(want));
    }
}

#[test]
fn ignore_one_occurrence_through_edits_and_reopen() {
    use crate::language::{Diagnostic, DiagnosticKind};
    use crate::review::TextSlot;
    let text = "“bad bad”";
    let mut issue = Diagnostic {
        range: 7..10, rule: "Spell".into(), kind: DiagnosticKind::Spelling,
        message: String::new(), fixes: vec![],
    };
    let mut set = DocumentAnnotations::default();
    let slot = TextSlot::Notes;
    assert!(set.ignore(&slot, text, &issue, "bad"));
    assert!(!set.ignore(&slot, text, &issue, "bad"));
    assert!(!set.ignore(&slot, text, &issue, "old"));
    issue.rule = "Other".into();
    assert!(set.ignore(&slot, text, &issue, "bad"));
    assert_eq!(set.iter().count(), 0);
    assert_eq!(set.orphans().count(), 0);
    let mut reopened = DocumentAnnotations::parse(&set.to_jsonl(text)).0;
    reopened.attach(text);
    assert_eq!(reopened.ignored().len(), 2);
    reopened.apply_edit(0..0, 2);
    assert_eq!(reopened.ignored()[0].range(), 9..12);
    reopened.apply_edit(9..12, 0);
    reopened.apply_edit(9..9, 3);
    assert!(reopened.is_empty());
    for edge in [7, 10] {
        let mut changed = set.clone();
        changed.apply_edit(edge..edge, 1);
        changed.check_ignored(&slot, &text.replace("bad”", "bads”").replace(" bads", if edge == 7 {" sbad"} else {" bads"}));
        assert!(changed.is_empty());
    }
    set.apply_edit(8..9, 1);
    assert!(set.is_empty());
}

#[test]
fn repeated_paragraphs_require_context_after_external_edits() {
    use crate::language::{Diagnostic, DiagnosticKind};
    use crate::review::TextSlot;
    let paragraph = format!("{} bad {}\n", "a".repeat(40), "b".repeat(40));
    let text = paragraph.repeat(3);
    let start = paragraph.len() + 41;
    let issue = Diagnostic {
        range: start..start+3, rule: "Spell".into(), kind: DiagnosticKind::Spelling,
        message: String::new(), fixes: vec![],
    };
    let mut set = DocumentAnnotations::default();
    assert!(set.ignore(&TextSlot::Notes, &text, &issue, "bad"));
    let mut reopened = DocumentAnnotations::parse(&set.to_jsonl(&text)).0;
    reopened.attach(&text);
    assert_eq!(reopened.ignored().first().unwrap().range(), issue.range);
    reopened.attach(&paragraph.repeat(2));
    assert!(reopened.is_empty());
}

mod properties;
