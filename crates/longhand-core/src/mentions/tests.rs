//! Matching names and aliases in prose, link overrides, and the mention
//! index.

use super::*;

fn slug(s: &str) -> Slug {
    Slug::new(s).unwrap()
}

/// A linker from `(id, name, aliases)`.
fn linker(entities: &[(&str, &str, &[&str])]) -> Linker {
    let owned: Vec<(Slug, String, Vec<String>)> = entities
        .iter()
        .map(|(id, name, aliases)| (slug(id), name.to_string(), aliases.iter().map(|a| a.to_string()).collect()))
        .collect();
    Linker::new(owned.iter().map(|(id, name, aliases)| (id, name.as_str(), aliases.as_slice())))
}

/// `(matched text, entity)` for each mention.
fn found<'t>(linker: &Linker, text: &'t str) -> Vec<(&'t str, String)> {
    linker.find(text).into_iter().map(|m| (&text[m.range], m.entity.to_string())).collect()
}

#[test]
fn possessives_match() {
    let l = linker(&[("mara-voss", "Mara Voss", &["Mara", "Voss"])]);
    let text = "Mara's coat. Mara’s hat. The Voss’ house. Voss's.";
    let got: Vec<_> = found(&l, text).into_iter().map(|(t, _)| t).collect();
    assert_eq!(got, vec!["Mara", "Mara", "Voss", "Voss"]);
}

#[test]
fn no_match_inside_words() {
    let l = linker(&[("mara", "Mara", &[]), ("ash", "Ash", &[])]);
    assert!(l.find("Marabel and Ashford met InMara.").is_empty());
    assert!(l.find("Mara2 and _Mara").iter().all(|m| m.range.start > 0));
    assert_eq!(found(&l, "(Mara) Ash."), vec![("Mara", "mara".into()), ("Ash", "ash".into())]);
}

#[test]
fn longest_wins_at_the_same_place() {
    let l = linker(&[("mara-voss", "Mara Voss", &["Mara"]), ("voss-senior", "Voss", &[])]);
    assert_eq!(
        found(&l, "Mara Voss saw Mara and Voss."),
        vec![
            ("Mara Voss", "mara-voss".into()),
            ("Mara", "mara-voss".into()),
            ("Voss", "voss-senior".into()),
        ]
    );
}

#[test]
fn leftmost_wins_over_longer_later_match() {
    let l = linker(&[("a", "Port Calder", &[]), ("b", "Calder Bay", &[])]);
    assert_eq!(found(&l, "Port Calder Bay"), vec![("Port Calder", "a".into())]);
}

#[test]
fn longest_wins_even_if_shorter_ends_at_a_word_boundary_inside() {
    // "the Voss girl" and "the Voss" both start at the same place.
    let l = linker(&[("mara", "Mara", &["the Voss girl"]), ("house", "the Voss", &[])]);
    assert_eq!(found(&l, "I saw the Voss girl."), vec![("the Voss girl", "mara".into())]);
    assert_eq!(found(&l, "I saw the Voss house."), vec![("the Voss", "house".into())]);
}

#[test]
fn case_sensitive_except_capitalized_lowercase_names() {
    let l = linker(&[("mara", "Mara Voss", &["the Voss girl"])]);
    assert_eq!(
        found(&l, "The Voss girl left. Then the Voss girl came back."),
        vec![("The Voss girl", "mara".into()), ("the Voss girl", "mara".into())]
    );
    assert!(l.find("mara voss and THE VOSS GIRL").is_empty());
}

#[test]
fn ambiguous_names_are_not_linked() {
    let l = linker(&[
        ("reyes", "Captain Reyes", &["the captain"]),
        ("holt", "Captain Holt", &["the captain"]),
        ("ship", "Gull", &[]),
    ]);
    assert_eq!(
        l.ambiguous(),
        &[Ambiguous { name: "the captain".into(), entities: vec![slug("holt"), slug("reyes")] }]
    );
    let text = "The captain met the captain and Captain Reyes on the Gull.";
    assert_eq!(found(&l, text), vec![("Captain Reyes", "reyes".into()), ("Gull", "ship".into())]);
    let amb: Vec<_> = l.find_ambiguous(text).into_iter().map(|a| (&text[a.range], a.name)).collect();
    assert_eq!(amb, vec![("The captain", 0), ("the captain", 0)]);
}

#[test]
fn ambiguous_matches_skip_linked_mentions() {
    let l = linker(&[("a", "Reyes", &[]), ("b", "Reyes", &[]), ("c", "Captain Reyes", &[])]);
    assert_eq!(l.ambiguous()[0].name, "Reyes");
    let text = "Captain Reyes and Reyes.";
    assert_eq!(found(&l, text), vec![("Captain Reyes", "c".into())]);
    let amb: Vec<_> = l.find_ambiguous(text).into_iter().map(|a| &text[a.range]).collect();
    assert_eq!(amb, vec!["Reyes"]);
}

#[test]
fn name_repeated_within_one_entity_is_not_ambiguous() {
    let l = linker(&[("mara", "Mara", &["Mara", " Mara ", "M"])]);
    assert!(l.ambiguous().is_empty());
    assert_eq!(found(&l, "M. Mara"), vec![("Mara", "mara".into())]);
}

#[test]
fn multibyte_text_around_matches() {
    let l = linker(&[("zoe", "Zoë", &["Ångström"]), ("mara", "Mara", &[])]);
    let text = "«Zoë» — Ångström’s; éMara Mara… 日本Mara 日本 Mara";
    let got: Vec<_> = found(&l, text).into_iter().map(|(t, _)| t).collect();
    // "éMara" and "日本Mara" are inside words (é and 日 are letters).
    assert_eq!(got, vec!["Zoë", "Ångström", "Mara", "Mara"]);
}

#[test]
fn empty_linker() {
    let l = Linker::new(std::iter::empty());
    assert!(l.is_empty());
    assert!(l.find("Anything at all").is_empty());
    assert!(l.find_ambiguous("Anything at all").is_empty());
    assert!(l.ambiguous().is_empty());
    assert!(Linker::default().find("x").is_empty());
    let short = linker(&[("x", "X", &[" ", "Y"])]);
    assert!(short.is_empty());
}

fn link(range: Range<usize>, target: &str) -> LinkOverride {
    LinkOverride::link(range, slug(target))
}

fn no_link(range: Range<usize>) -> LinkOverride {
    LinkOverride::no_link(range)
}

/// `(text, entity)` for each mention with overrides.
fn found_with<'t>(linker: &Linker, text: &'t str, overrides: &[LinkOverride]) -> Vec<(&'t str, String)> {
    linker.find_with(text, overrides).into_iter().map(|m| (&text[m.range], m.entity.to_string())).collect()
}

#[test]
fn no_link_removes_automatic_mentions_it_overlaps() {
    let l = linker(&[("mara", "Mara Voss", &["Mara"]), ("tobin", "Tobin", &[])]);
    let text = "Mara Voss and Tobin. Mara again.";
    assert_eq!(found_with(&l, text, &[no_link(0..9)]), vec![("Tobin", "tobin".into()), ("Mara", "mara".into())]);
    // Overlapping part of a name is enough.
    assert_eq!(found_with(&l, text, &[no_link(16..17)]), vec![("Mara Voss", "mara".into()), ("Mara", "mara".into())]);
    assert_eq!(found_with(&l, text, &[]), found(&l, text));
}

#[test]
fn automatic_matching_runs_around_overrides() {
    let l = linker(&[("mara", "Mara Voss", &["Mara"]), ("voss-senior", "Voss", &[])]);
    let text = "Mara Voss waited.";
    // "Mara Voss" can't match across the no-link, so "Voss" links alone.
    assert_eq!(found_with(&l, text, &[no_link(0..4)]), vec![("Voss", "voss-senior".into())]);
}

#[test]
fn link_makes_a_mention_and_replaces_automatic_ones() {
    let l = linker(&[("mara", "Mara Voss", &["Mara"]), ("tobin", "Tobin", &[]), ("ship", "Gull", &[])]);
    let text = "Mara Voss saw the old man and Tobin.";
    // A phrase no name matches.
    assert_eq!(
        found_with(&l, text, &[link(14..25, "tobin")]),
        vec![("Mara Voss", "mara".into()), ("the old man", "tobin".into()), ("Tobin", "tobin".into())]
    );
    // Over an automatic mention: replaced, whatever the name says.
    assert_eq!(found_with(&l, text, &[link(0..4, "ship")]), vec![("Mara", "ship".into()), ("Tobin", "tobin".into())]);
    // Not limited to word boundaries or names.
    assert_eq!(found_with(&l, text, &[link(5..7, "mara")])[1], ("Vo", "mara".into()));
}

#[test]
fn overrides_settle_ambiguous_names() {
    let l = linker(&[("reyes", "Captain Reyes", &["the captain"]), ("holt", "Captain Holt", &["the captain"])]);
    let text = "The captain met the captain.";
    let ambiguous = |overrides: &[LinkOverride]| -> Vec<&str> {
        l.find_ambiguous_with(text, overrides).into_iter().map(|a| &text[a.range]).collect()
    };
    assert_eq!(ambiguous(&[]), vec!["The captain", "the captain"]);
    let links = [link(16..27, "holt")];
    assert_eq!(ambiguous(&links), vec!["The captain"]);
    assert_eq!(found_with(&l, text, &links), vec![("the captain", "holt".into())]);
    assert_eq!(ambiguous(&[no_link(0..3)]), vec!["the captain"]);
    assert_eq!(l.find_ambiguous(text).len(), 2);
}

#[test]
fn ambiguous_names_freed_by_a_no_link_stay_out_of_it() {
    let l = linker(&[("a", "Reyes", &[]), ("b", "Reyes", &[]), ("c", "Captain Reyes", &[])]);
    let text = "Captain Reyes and Reyes.";
    let ambiguous: Vec<_> = l.find_ambiguous_with(text, &[no_link(0..7)]).into_iter().map(|a| a.range).collect();
    // "Captain Reyes" can't link across the no-link, so its "Reyes" is ambiguous again.
    assert_eq!(ambiguous, vec![8..13, 18..23]);
    assert!(l.find_with(text, &[no_link(0..7)]).is_empty());
}

#[test]
fn links_to_missing_entities_are_not_mentions_but_still_override() {
    let l = linker(&[("mara", "Mara", &[]), ("nameless", "M", &[])]);
    assert!(l.has_entity(&slug("mara")) && l.has_entity(&slug("nameless")));
    assert!(!l.has_entity(&slug("gone")));
    let text = "Mara and Mara.";
    assert_eq!(found_with(&l, text, &[link(0..4, "gone")]), vec![("Mara", "mara".into())]);
    assert_eq!(found_with(&l, text, &[link(0..4, "nameless")])[0], ("Mara", "nameless".into()));
    let mut index = MentionIndex::default();
    index.update_document(&l, &slug("s"), text, &[link(0..4, "gone")]);
    assert_eq!(index.entities_in(&slug("s")), vec![(slug("mara"), 1)]);
}

#[test]
fn overlapping_and_empty_overrides() {
    let l = linker(&[("mara", "Mara", &[]), ("tobin", "Tobin", &[])]);
    let text = "Mara met Tobin.";
    // Leftmost, then longest; given in any order.
    let overrides = [link(9..14, "mara"), no_link(5..10), link(0..8, "tobin"), link(0..3, "mara")];
    assert_eq!(found_with(&l, text, &overrides), vec![("Mara met", "tobin".into()), ("Tobin", "mara".into())]);
    assert_eq!(found_with(&l, text, &[link(2..2, "tobin"), no_link(9..9)]), found(&l, text));
    // Mentions stay sorted and non-overlapping.
    let mentions = l.find_with(text, &overrides);
    assert!(mentions.windows(2).all(|w| w[0].range.end <= w[1].range.start));
}

#[test]
fn mention_index_counts_overrides() {
    let l = linker(&[("mara", "Mara", &[]), ("tobin", "Tobin", &[])]);
    let s = slug("s");
    let mut index = MentionIndex::default();
    index.update_document(&l, &s, "Mara met the boy. Mara left.", &[link(9..16, "tobin"), no_link(18..22)]);
    assert_eq!(index.entities_in(&s), vec![(slug("mara"), 1), (slug("tobin"), 1)]);
}

#[test]
fn mention_index_counts() {
    let l = linker(&[("mara", "Mara", &[]), ("tobin", "Tobin", &[])]);
    let (a, b) = (slug("a"), slug("b"));
    let mut index = MentionIndex::default();
    index.update_document(&l, &a, "Mara and Tobin. Mara again.", &[]);
    index.update_document(&l, &b, "Tobin alone.", &[]);
    assert_eq!(index.entities_in(&a), vec![(slug("mara"), 2), (slug("tobin"), 1)]);
    assert_eq!(index.documents_mentioning(&slug("tobin")), vec![(a.clone(), 1), (b.clone(), 1)]);

    index.update_document(&l, &b, "Nobody here.", &[]);
    assert!(index.entities_in(&b).is_empty());
    assert!(!index.by_scene.contains_key(&b), "scenes without mentions are dropped");
    index.remove_document(&a);
    assert!(index.documents_mentioning(&slug("mara")).is_empty());
}

#[test]
fn composed_name_disambiguates_and_decomposes_into_first_and_last_fields() {
    let m1 = slug("michael-reinford");
    let m2 = slug("michael-vance");
    let first1 = vec!["Michael".to_owned()];
    let last1 = vec!["Reinford".to_owned()];
    let aliases1 = vec!["Mike".to_owned()];
    let first2 = vec!["Michael".to_owned()];
    let last2 = vec!["Vance".to_owned()];
    let l = Linker::from_entities([
        LinkEntity {
            id: &m1,
            name: "Michael Reinford",
            first_names: &first1,
            last_names: &last1,
            aliases: &aliases1,
            extra_names: &[],
        },
        LinkEntity {
            id: &m2,
            name: "Michael Vance",
            first_names: &first2,
            last_names: &last2,
            aliases: &[],
            extra_names: &[],
        },
    ]);
    let text = "Michael Reinford met Mike and Michael.";
    let (mentions, ambig) = l.find_all_with(text, &[]);
    let got: Vec<(&str, &str, Option<&str>)> = mentions
        .iter()
        .map(|m| (&text[m.range.clone()], m.entity.as_str(), m.field.as_deref()))
        .collect();
    assert_eq!(
        got,
        vec![
            ("Michael", "michael-reinford", Some("first_name")),
            ("Reinford", "michael-reinford", Some("last_name")),
            ("Mike", "michael-reinford", Some("aliases")),
        ]
    );
    // Standalone "Michael" is ambiguous, while "Michael Reinford" resolved cleanly.
    assert_eq!(ambig.len(), 1);
    assert_eq!(&text[ambig[0].range.clone()], "Michael");

    // Adjacent same-entity mentions consolidate to one group and count as 1 mention.
    assert_eq!(consolidate_adjacent_range(&mentions, text, 0), 0..2);
    assert_eq!(consolidate_adjacent_range(&mentions, text, 1), 0..2);
    assert_eq!(consolidate_adjacent_range(&mentions, text, 2), 2..3);
    let mut index = MentionIndex::default();
    index.update_document(&l, &slug("s"), text, &[]);
    assert_eq!(index.entities_in(&slug("s")), vec![(m1, 2)]);
}
