//! Local rule windows, source ranges and writer-owned exceptions.

use super::*;

const PAUSE: &str = r#"
[[rule]]
id = "pause"
name = "Pause"
kind = "repetition"
pattern = "for a moment"
window_words = 8
max_occurrences = 2
"#;

fn slug(s: &str) -> Slug {
    Slug::new(s).unwrap()
}

fn draft(id: &str, text: &str) -> Draft {
    Draft {
        scene: slug(id), book: Some(slug("first")), chapter: Some(slug("chapter")), prose: text.into(),
    }
}

#[test]
fn the_third_occurrence_crosses_chapters_but_never_books_or_the_far_edge() {
    let rules = Rules::parse(PAUSE).unwrap();
    let first = draft("one", "For a moment. For a *moment*.");
    let mut second = draft("two", "Then for a moment.");
    second.chapter = Some(slug("other"));
    let report = scan(&rules, &[first.clone(), second.clone()]);
    assert_eq!(report.hits.len(), 1);
    let hit = &report.hits[0];
    assert_eq!(hit.word_offset, 7);
    assert_eq!(hit.related.len(), 2);
    assert_eq!(hit.related[1].quote, "For a *moment");
    assert_eq!(hit.location.scene, second.scene);
    assert_eq!(report.chapters[&slug("other")].hits, 1);
    second.prose = "And then for a moment.".into();
    assert!(scan(&rules, &[first.clone(), second.clone()]).hits.is_empty());
    second.book = Some(slug("another"));
    second.prose = "For a moment.".into();
    assert!(scan(&rules, &[first, second]).hits.is_empty());
}

#[test]
fn visible_words_only_and_safe_suggestions() {
    let text = r#"
[[rule]]
id = "port"
kind = "literal"
name = "Compound noun"
pattern = "harbour master"
preferred = "harbourmaster"
whole_word = true

[[rule]]
id = "wrong"
kind = "regex"
pattern = "("
name = "Invalid"

[[rule]]
id = "empty"
kind = "regex"
pattern = "^"
name = "Empty"
"#;
    let prose = "Harbour *master*, harbour master.[^n]\n\n[^n]: harbour master.\n";
    let report = scan(&Rules::parse(text).unwrap(), &[draft("one", prose)]);
    assert_eq!(report.problems.len(), 1);
    assert!(report.problems[0].contains("wrong"));
    assert_eq!(report.hits.len(), 2);
    assert!(report.hits[0].replacement.is_none());
    assert_eq!(report.hits[1].replacement.as_deref(), Some("harbourmaster"));
    assert!(report.hits[1].location.current(prose));
    assert!(!report.hits[1].location.current(&prose.replace("Harbour", "Harbor")));
}

#[test]
fn ignored_wording_follows_its_scene_and_a_later_edit_is_checked_again() {
    let root = tempfile::tempdir().unwrap();
    let mut rule = Rule::literal("pause", &Rules::default());
    rule.kind = Kind::Spelling;
    rule.preferred = Some("Pause".into());
    let text = Rules::with_rule("# Keep this comment", &rule).unwrap();
    let scene = draft("scene", "They pause here.");
    let hit = scan(&Rules::parse(&text).unwrap(), std::slice::from_ref(&scene)).hits.pop().unwrap();
    let updated = Rules::with_exception(&text, &hit, &scene.prose).unwrap();
    save(root.path(), None, &updated).unwrap();
    assert!(save(root.path(), None, &text).is_err());
    assert!(save(root.path(), Some(&updated), "[[").is_err());
    assert_eq!(read(root.path()).unwrap(), Some(updated.clone()));
    let rules = Rules::parse(&updated).unwrap();
    assert!(scan(&rules, &[draft("scene", "Later. They pause here.")]).hits.is_empty());
    assert_eq!(scan(&rules, &[draft("scene", "Later. They PAUSE here.")]).hits.len(), 1);
}

#[test]
fn counts_use_unicode_words_and_overlapping_phrases() {
    let text = PAUSE.replace("for a moment", "very very").replace("max_occurrences = 2", "max_occurrences = 1");
    let report = scan(&Rules::parse(&text).unwrap(), &[draft("one", "She’s very very very late. He’s here.")]);
    assert_eq!(report.hits.len(), 1);
    assert_eq!(report.hits[0].word_offset, 2);
    assert_eq!(report.scenes[&slug("one")].words, 7);
    assert_eq!(report.sentences.len(), 2);
    assert_eq!(report.frequency["very very"], vec![0, 0]);
    assert_eq!(report.neighbours["very"], vec![0, 0]);
    assert_eq!(report.sentences[0].words, 5);
}
