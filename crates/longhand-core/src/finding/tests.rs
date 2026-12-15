//! The finding record: its file, its status, and its passages' places.

use super::*;

const PROSE: &str = "The letter was dated the fifteenth of Thaw, in the Admiral's hand.\n\nShe read it twice on the quay.";

fn slug(s: &str) -> Slug {
    Slug::new(s).unwrap()
}

fn at(quote: &str) -> Range<usize> {
    let start = PROSE.find(quote).unwrap();
    start..start + quote.len()
}

fn finding() -> Finding {
    let passages = vec![
        Passage::new(slug("the-letter"), PROSE, at("dated the fifteenth of Thaw"), "The letter's date."),
        Passage::new(slug("the-letter"), PROSE, at("She read it twice"), ""),
    ];
    Finding::new(slug("the-letters-date"), FindingKind::Contradiction, " Dated a day late. ", "agent:claude", passages)
}

fn placed() -> PlacedFinding {
    let mut placed = PlacedFinding::new(finding());
    placed.place(&slug("the-letter"), Some(PROSE));
    placed
}

#[test]
fn a_finding_reads_back_as_written_and_keeps_unknown_keys() {
    let mut finding = finding();
    finding.records = vec!["event:mara-arrives".into()];
    finding.extra.insert("mood".into(), "grim".into());
    finding.extra.insert("meta".into(), toml::Table::from_iter([("a".to_owned(), 1.into())]).into());
    finding.passages[0].extra.insert("color".into(), "red".into());
    let text = finding.to_toml().unwrap();
    assert!(text.contains("kind = \"contradiction\"") && text.contains("status = \"open\""), "{text}");
    assert!(text.contains("summary = \"Dated a day late.\""), "{text}");
    assert_eq!(Finding::parse(&text, &finding.id).unwrap(), finding);
}

#[test]
fn a_file_that_isnt_a_whole_finding_is_refused() {
    let text = finding().to_toml().unwrap();
    assert!(Finding::parse(&text, &slug("another")).unwrap_err().contains("doesn't match the file name"));
    assert!(Finding::parse(&text.replace("contradiction", "typo"), &slug("the-letters-date")).is_err());
    let bare = "id = \"a\"\nkind = \"other\"\nsummary = \"S\"\n";
    assert!(Finding::parse(bare, &slug("a")).unwrap_err().contains("at least one passage"));
}

#[test]
fn keys_and_names_cover_every_kind_and_status() {
    for kind in FindingKind::ALL {
        assert_eq!(FindingKind::from_key(kind.key()), Some(kind));
        assert_eq!(toml::Value::try_from(kind).unwrap().as_str(), Some(kind.key()));
    }
    for status in FindingStatus::ALL {
        assert_eq!(FindingStatus::from_key(status.key()), Some(status));
        assert_eq!(toml::Value::try_from(status).unwrap().as_str(), Some(status.key()));
    }
}

#[test]
fn dismissing_keeps_the_reason_and_what_the_passages_said() {
    let mut finding = finding();
    finding.passages[1].quote = "She read it once".into();
    finding.set_status(FindingStatus::Dismissed, Some("  It's the point. "));
    assert_eq!(finding.reason.as_deref(), Some("It's the point."));
    assert!(finding.status_changed.is_some());
    assert_eq!(finding.passages[0].dismissed_as, None, "it is what was found");
    assert_eq!(finding.passages[1].dismissed_as.as_deref(), Some("She read it once"));
    finding.set_status(FindingStatus::Open, Some("ignored"));
    assert_eq!((finding.reason, finding.passages[1].dismissed_as.clone()), (None, None));
}

#[test]
fn a_changed_or_orphaned_passage_counts_as_changed() {
    let mut placed = placed();
    assert!(!placed.changed());
    let scene = slug("the-letter");
    placed.place(&scene, Some(&PROSE.replace("fifteenth of Thaw", "fourteenth of Thaw")));
    assert!(placed.passage_changed(0) && !placed.passage_changed(1));
    assert_eq!(placed.finding().passages[0].found, "dated the fifteenth of Thaw", "never rewritten");
    assert!(placed.finding().passages[0].quote.contains("fourteenth"));
    let quote = placed.finding().passages[0].quote.clone();
    placed.place(&scene, None);
    assert!(placed.range(0).is_none() && placed.passage_changed(1));
    assert_eq!(placed.finding().passages[0].quote, quote, "an orphan keeps its quote");
}

#[test]
fn a_dismissed_passage_is_the_same_until_its_text_changes() {
    let mut placed = placed();
    let scene = slug("the-letter");
    let edited = PROSE.replace("fifteenth of Thaw", "fourteenth of Thaw");
    placed.place(&scene, Some(&edited));
    placed.edit(|f| f.set_status(FindingStatus::Dismissed, None));
    assert!(placed.same_as_dismissed(0), "dismissed as it is now, not as it was found");
    placed.place(&scene, Some(PROSE));
    assert!(!placed.same_as_dismissed(0));
    assert!(placed.same_as_dismissed(1));
}

#[test]
fn an_editors_passage_follows_edits() {
    let placed = placed();
    let mut passages: Vec<_> = placed.in_scene(&slug("the-letter")).collect();
    assert_eq!(passages.len(), 2);
    for p in &mut passages {
        p.apply_edit(&(0..3), 5);
    }
    let first = at("dated the fifteenth of Thaw");
    assert_eq!(passages[0].range, Some(first.start + 2..first.end + 2));
    passages[0].apply_edit(&(0..PROSE.len()), 0);
    assert_eq!(passages[0].range, None);
    assert_eq!(placed.in_scene(&slug("elsewhere")).count(), 0);
}

#[test]
fn an_id_comes_from_the_first_words() {
    assert_eq!(id_base("The letter is dated the day after Mara reads it.").as_str(), "the-letter-is-dated-the-day-after");
    assert_eq!(id_base("…").as_str(), "finding");
}

#[test]
fn records_are_named_by_binder_ids() {
    let event = RecordRef::parse_key("event:mara-arrives").unwrap();
    assert_eq!(event, RecordRef::Event(slug("mara-arrives")));
    assert_eq!(event.key(), "event:mara-arrives");
    for wrong in ["mara-arrives", "scene:arrival", "event:", "event:Not A Slug"] {
        assert_eq!(RecordRef::parse_key(wrong), None, "{wrong}");
    }
}
