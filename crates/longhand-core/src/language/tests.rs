//! Checking fiction: the sample prose stays clean, real errors are
//! caught, and Markdown, names and the cache behave.

use super::*;

fn checker(settings: LanguageSettings, names: &[&str]) -> Checker {
    Checker::new(&settings, names.iter().copied())
}

fn plain() -> Checker {
    checker(LanguageSettings::default(), &[])
}

/// Each diagnostic as (flagged text, rule).
fn flagged<'a>(checker: &Checker, text: &'a str) -> Vec<(&'a str, String)> {
    checker.check(text).into_iter().map(|d| (&text[d.range], d.rule)).collect()
}

fn rules(checker: &Checker, text: &str) -> Vec<String> {
    checker.check(text).into_iter().map(|d| d.rule).collect()
}

const FICTION: &str = include_str!("fiction.md");
const DIALOGUE: &str = include_str!("dialogue.md");

#[test]
fn dictionary_roots_stay_sorted_and_unique_after_merges_and_deserialization() {
    use harper_core::{DictWordMetadata, spell::CanonicalWordId};
    let a = CanonicalWordId::from_word_str("write");
    let b = CanonicalWordId::from_word_str("writer");
    let mut word = DictWordMetadata::default();
    word.derived_from.insert(a);
    assert!(word.derived_from.contains(a));
    word.derived_from.extend([b, a, b]);
    let mut roots = [a, b];
    roots.sort();
    assert!(word.derived_from.iter().eq(&roots));
    let mut json = serde_json::to_value(&word).unwrap();
    json["derived_from"]["inner"] = serde_json::json!([b, a, b]);
    let read: DictWordMetadata = serde_json::from_value(json).unwrap();
    assert_eq!(read, word);
    assert!(read.derived_from.into_iter().eq(roots));
}

/// The test prose has no mistakes besides British spellings and one
/// archaic word: the defaults keep fiction quiet.
#[test]
fn fiction_is_clean() {
    let names = ["Mara Voss", "Tobin", "Calder", "Wexmoor Point", "the Teeth", "Gull", "Priya", "Mr. Hale"];
    let settings = LanguageSettings {
        dialect: Some("british".into()),
        dictionary: vec!["readest".into()],
        ..Default::default()
    };
    let checker = checker(settings, &names);
    assert_eq!(flagged(&checker, FICTION), vec![]);
    assert_eq!(flagged(&checker, DIALOGUE), vec![]);
}

#[test]
fn american_by_default() {
    let checker = checker(LanguageSettings::default(), &["Mara Voss"]);
    assert_eq!(flagged(&checker, "The harbour was grey."), vec![
        ("harbour", "SpellCheck".to_owned()),
        ("grey", "SpellCheck".to_owned())
    ]);
    assert_eq!(flagged(&checker, "The harbor was gray."), vec![]);
}

#[test]
fn real_errors_are_caught() {
    let checker = plain();
    let text = "Its a long way. I saw an dog. The the boat sank. He recieved a letter. She could of gone.";
    assert_eq!(flagged(&checker, text), vec![
        ("Its", "ItsContraction".to_owned()),
        ("an", "AnA".to_owned()),
        ("The the", "RepeatedWords".to_owned()),
        ("recieved", "SpellCheck".to_owned()),
        ("could of", "ModalOf".to_owned()),
    ]);
}

#[test]
fn fiction_misfires_are_off() {
    let checker = plain();
    for text in [
        "She had had enough.",
        "He swore under his breath, but he brought her round.",
        "“Harry, run and catch him.”",
        "Wait -- what was that? Nothing. Just the wind... probably....",
        "He was quite excited. I am sure of it.",
        "“Damn you,” he said.",
        "Doctor T. J. Smith watched.",
        "She thought about the things he said earlier that day.",
    ] {
        assert_eq!(flagged(&checker, text), vec![], "{text}");
    }
}

#[test]
fn byte_ranges_with_multibyte_text() {
    let checker = checker(LanguageSettings::default(), &["Zoë Ångström"]);
    let text = "“Zoë—wait…” said Ångström, café in hand. He recieved it.\n\n“Naïve?” I saw an dog.";
    let diagnostics = checker.check(text);
    let got: Vec<_> = diagnostics.iter().map(|d| &text[d.range.clone()]).collect();
    assert_eq!(got, ["recieved", "an"]);
    let fix = &diagnostics[0].fixes[0];
    assert_eq!((&text[fix.range.clone()], fix.text.as_str()), ("recieved", "received"));
    assert_eq!(fix.label, "Replace with “received”");
    assert_eq!(diagnostics[0].kind, DiagnosticKind::Spelling);
}

#[test]
fn markdown_syntax_is_skipped() {
    let checker = plain();
    let text = "\
## Teh Harbour Lights

A *wrod* and a **bodl** one.[^nte]

> Dear Mara, I recieved your letter.

***

::: centeredd
Teh End
:::

[The End]{.smallcapz}

Some `codde` here.

#

[^nte]: Thsi note is wrnog.
";
    assert_eq!(flagged(&checker, text), vec![
        ("Teh", "The".to_owned()),
        ("Harbour", "SpellCheck".to_owned()),
        ("wrod", "SpellCheck".to_owned()),
        ("bodl", "SpellCheck".to_owned()),
        ("recieved", "SpellCheck".to_owned()),
        ("Teh", "The".to_owned()),
    ]);
}

#[test]
fn names_are_never_flagged() {
    let names = ["Mara Voss", "Miss Voss", "the Voss girl", "Tobin O’Hare"];
    let checker = checker(LanguageSettings::default(), &names);
    let text = "Mara’s boat. Voss's coat. The Voss girl laughed. O’Hare and O'Hare’s dog. Maraa left.";
    assert_eq!(flagged(&checker, text), vec![("Maraa", "SpellCheck".to_owned())]);
    for word in ["Mara", "Mara's", "Mara’s", "Voss", "O’Hare", "O'Hare"] {
        assert!(checker.is_known_word(word), "{word}");
    }
    assert!(!checker.is_known_word("Maraa"));
    assert!(!plain().is_known_word("Voss"));
}

#[test]
fn project_dictionary() {
    let dictionary = vec!["harbourmaster".into(), "Wexmoor".into()];
    let settings = LanguageSettings { dictionary, ..Default::default() };
    let checker = checker(settings, &[]);
    assert_eq!(flagged(&checker, "Harbourmaster Halvorsk sailed to Wexmoor with the harbourmaster."), vec![(
        "Halvorsk",
        "SpellCheck".to_owned()
    )]);
    assert!(checker.is_known_word("harbourmaster"));
    assert!(checker.is_known_word("Harbourmaster"));
    assert!(checker.is_known_word("Wexmoor"));
    assert!(!checker.is_known_word("wexmoor"));
    assert!(checker.is_known_word("harbor"));
    assert!(!checker.is_known_word("harbourmasterr"));
    assert!(!checker.is_known_word(""));
}

#[test]
fn disabled_and_enabled_rules() {
    let text = "I saw an dog. The flag was red, white and blue.";
    assert_eq!(rules(&plain(), text), ["AnA"]);

    let disabled = LanguageSettings { disabled_rules: vec!["AnA".into()], ..Default::default() };
    assert_eq!(rules(&checker(disabled, &[]), text), Vec::<String>::new());

    let enabled = LanguageSettings { enabled_rules: vec!["OxfordComma".into()], ..Default::default() };
    let checker_on = checker(enabled, &[]);
    let diagnostics = checker_on.check(text);
    assert_eq!(diagnostics.iter().map(|d| d.rule.as_str()).collect::<Vec<_>>(), ["AnA", "OxfordComma"]);
    let comma = &diagnostics[1].fixes[0];
    assert_eq!((comma.text.as_str(), comma.label.as_str()), (",", "Insert “,”"));
    assert_eq!(comma.range.start, comma.range.end);
    assert_eq!(&text[..comma.range.start], "I saw an dog. The flag was red, white");

    let both = LanguageSettings {
        enabled_rules: vec!["OxfordComma".into()],
        disabled_rules: vec!["OxfordComma".into()],
        ..Default::default()
    };
    assert_eq!(rules(&checker(both, &[]), text), ["AnA"]);
}

#[test]
fn ignored_diagnostics_suppress_only_matching_rule_and_text() {
    let text = "I saw a elephant and a apple.";
    let before = plain().check(text);
    assert_eq!(before.iter().map(|d| d.rule.as_str()).collect::<Vec<_>>(), ["AnA", "AnA"]);
    let flagged = text.get(before[0].range.clone()).unwrap().to_owned();
    assert_eq!(flagged, "a");

    // Ignoring a specific (rule, text) leaves other rules untouched.
    let settings = LanguageSettings {
        ignored: vec![crate::manifest::IgnoredDiagnostic { rule: "AnA".into(), text: "a".into() }],
        ..Default::default()
    };
    assert!(checker(settings.clone(), &[]).check(text).is_empty());

    let mixed = "I saw a elephant. Its a long way.";
    let remaining = checker(settings, &[]).check(mixed);
    assert_eq!(remaining.iter().map(|d| d.rule.as_str()).collect::<Vec<_>>(), ["ItsContraction"]);
}

#[test]
fn unknown_settings_are_reported() {
    let settings = LanguageSettings {
        dialect: Some("martian".into()),
        disabled_rules: vec!["NoSuchRule".into(), "AnA".into()],
        enabled_rules: vec!["NorThisOne".into()],
        ..Default::default()
    };
    assert_eq!(checker(settings, &[]).unknown_settings(), ["dialect = \"martian\"", "NorThisOne", "NoSuchRule"]);
    // Every default exists in Harper.
    let defaults = LanguageSettings {
        enabled_rules: DEFAULT_DISABLED_RULES.iter().map(|r| r.to_string()).collect(),
        ..Default::default()
    };
    assert_eq!(checker(defaults, &[]).unknown_settings(), Vec::<String>::new());
}

#[test]
fn fix_labels() {
    let checker = plain();
    let d = &checker.check("Its a long way.")[0];
    assert_eq!(d.fixes[0].label, "Replace with “It's”");
    assert_eq!(d.kind, DiagnosticKind::Punctuation);
    let d = &checker.check("He left.  Then he came back.")[0];
    assert_eq!(d.rule, "NoFrenchSpaces");
    assert_eq!((d.fixes[0].label.as_str(), d.fixes[0].text.as_str()), ("Replace with a space", " "));
    let d = &checker.check("“I thought . . . I thought you were gone.”")[0];
    assert_eq!(d.rule, "Spaces");
    assert_eq!((d.fixes[0].label.as_str(), d.fixes[0].text.as_str()), ("Remove", ""));
}

/// Unknown words get SpellCheck's diagnostic (so "Add to dictionary"
/// applies), with SplitWords' suggestions after its own.
#[test]
fn split_words_merge_into_spelling() {
    let d = &plain().check("He held a handspike.")[0];
    assert_eq!((d.rule.as_str(), d.kind), ("SpellCheck", DiagnosticKind::Spelling));
    assert!(d.fixes.iter().any(|f| f.text == "hand spike"), "{:?}", d.fixes);
}

#[test]
fn spelling_matches_keep_metadata_when_the_dictionary_is_out_of_order() {
    let mut dict = MutableDictionary::new();
    for word in ["zoo", "cat", "at", "bat"] {
        let metadata = DictWordMetadata { preposition: word == "at", ..Default::default() };
        dict.append_word_str(word, metadata);
    }
    let dict = FstDictionary::from_mutable(Arc::new(dict));
    let hits = dict.fuzzy_match_str("mat", 1, 10);
    let matches: Vec<_> = hits.iter().map(|h| (h.word.iter().collect::<String>(), h.metadata.preposition)).collect();
    assert_eq!(matches, [("at".into(), true), ("bat".into(), false), ("cat".into(), false)]);
}

#[test]
fn paragraph_keys_distinguish_gaps_markers_and_long_tokens() {
    let text = "a".repeat(300);
    let key = |start, len, gap, kind| {
        let tokens = [
            Token::new(Span::new_with_len(start, len), kind),
            Token::new(Span::new(start + len + gap, start + 300), TokenKind::Word(None)),
        ];
        ParagraphKey::new(&text, &tokens, start)
    };
    let word = || TokenKind::Word(None);
    assert!(key(0, 3, 0, word()) == key(8, 3, 0, word()));
    assert!(key(0, 3, 0, word()) != key(0, 3, 1, word()));
    assert!(key(0, 256, 0, word()) != key(0, 0, 0, word()));
    assert!(key(0, 3, 0, word()) != key(0, 3, 0, TokenKind::Unlintable));
    assert!(key(0, 44, 0, word()) != key(0, 45, 0, word()));
}

/// Cached paragraphs give the same diagnostics as a fresh check, at
/// their new positions.
#[test]
fn cache_follows_edits() {
    let checker = plain();
    let text = "He recieved a letter.\n\nIts a long way.\n\nI saw an dog.\n";
    let first = checker.check(text);
    assert_eq!(first.len(), 3);
    let edited = format!("A new paragraph with a mistaek.\n\n{}", text.replace("long", "longer"));
    assert_eq!(checker.check(&edited), plain().check(&edited));
    assert_eq!(checker.check(text), first);
    // The same paragraph twice.
    let twice = "I saw an dog.\n\nI saw an dog.\n";
    let got: Vec<_> = checker.check(twice).into_iter().map(|d| d.range).collect();
    assert_eq!(got, [6..8, 21..23]);
}

#[test]
fn cached_sentences_keep_their_ranges_inside_changed_paragraphs() {
    let checker = plain();
    let original = "A quiet morning. I saw an dog. He recieved a letter.";
    let edited = "Élodie nodded. I saw an dog. He recieved a letter. I saw an dog.";
    let before = checker.check(original);
    assert!(!before.is_empty());
    let after = checker.check(edited);
    assert_eq!(after, plain().check(edited));
    assert_eq!(after.iter().filter(|d| &edited[d.range.clone()] == "an").count(), 2);
    assert_eq!(checker.check(original), before);
}

#[test]
fn diagnostics_are_sorted() {
    let checker = plain();
    let scene = generated_scene(1500) + "Its a mistaek. I saw an dog.\n";
    let diagnostics = checker.check(&scene);
    assert!(diagnostics.len() >= 3);
    assert!(diagnostics.windows(2).all(|w| w[0].range.start <= w[1].range.start));
}

/// About `words` words of generated fiction in paragraphs, with
/// dialogue: varied enough that Harper's per-sentence caches don't hit.
pub(super) fn generated_scene(words: usize) -> String {
    const SUBJECTS: &[&str] = &[
        "Mara", "Tobin", "the old man", "she", "he", "the harbourmaster", "the girl", "her father", "the captain",
    ];
    const VERBS: &[&str] = &[
        "walked", "looked", "waited", "turned", "listened", "stood", "laughed", "watched", "climbed", "hesitated",
    ];
    const PLACES: &[&str] = &[
        "along the quay", "toward the lighthouse", "at the end of the pier", "by the window", "in the rain",
        "under the lamps", "past the warehouses", "across the square", "beside the boats", "on the stairs",
    ];
    const TAILS: &[&str] = &[
        "for a long time", "without a word", "as the tide came in", "until the bells rang", "while the gulls cried",
        "before anyone noticed", "after the storm had passed", "when the fog lifted", "though nobody asked",
        "because there was nothing else to do",
    ];
    const SAYINGS: &[&str] = &[
        "You’re late", "Don’t tell me you’re sorry", "Where were you last night", "It doesn’t matter now",
        "We should go back", "I saw a light out there", "Nobody comes here after dark", "Leave it alone",
        "Tell me what you saw", "That’s not what I meant",
    ];
    let mut seed = 0x2545_f491_4f6c_dd1du64;
    let mut pick = |n: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed % n as u64) as usize
    };
    let mut out = String::new();
    let mut count = 0;
    while count < words {
        let sentences = 2 + pick(4);
        for i in 0..sentences {
            let sentence = if pick(3) == 0 {
                let tag = ["she said", "he said", "Tobin asked", "Mara whispered"][pick(4)];
                format!("“{},” {tag}.", SAYINGS[pick(SAYINGS.len())])
            } else {
                let subject = SUBJECTS[pick(SUBJECTS.len())];
                let mut s = format!(
                    "{} {} {} {}.",
                    subject,
                    VERBS[pick(VERBS.len())],
                    PLACES[pick(PLACES.len())],
                    TAILS[pick(TAILS.len())]
                );
                s[..1].make_ascii_uppercase();
                s
            };
            count += sentence.split_whitespace().count();
            if i > 0 {
                out.push(' ');
            }
            out.push_str(&sentence);
        }
        out.push_str("\n\n");
    }
    out
}

#[test]
fn lexicon_terms_and_forms_are_accepted_without_weakening_english_grammar() {
    let checker = Checker::new_with_style_and_lexicon(
        &LanguageSettings::default(),
        &StyleSettings::default(),
        ["Aelish"],
        ["qareth", "qarethi", "by the Ash", "valar morghulis"],
    );
    // Invented words, inflections, sentence-start capitalization, and possessives pass.
    let clean = checker.check(
        "The qareth waited. Qarethi marched beside him. The qareth's cloak billowed. Valar morghulis, she murmured.",
    );
    assert!(clean.is_empty(), "expected no diagnostics, got {clean:?}");

    // Curated English words inside idioms keep their normal grammar rules.
    let bad = checker.check("I saw an dog by the Ash.");
    assert!(
        bad.iter().any(|d| d.range == (6..8)),
        "expected English grammar diagnostic for 'an dog', got {bad:?}"
    );
    assert!(checker.is_known_word("qareth"));
    assert!(checker.is_known_word("Qareth"));
    assert!(checker.is_known_word("qarethi"));
}

#[test]
fn project_lexicon_feeds_checker_and_search_without_auto_linking() {
    let dir = tempfile::tempdir().unwrap();
    let mut project = crate::Project::create(dir.path().join("novel"), "Novel").unwrap();
    let lang_type = crate::Slug::new("language").unwrap();
    assert!(project.entity_type(&lang_type).is_some());
    assert!(!project.entity_type(&lang_type).unwrap().is_shown_when_empty(&lang_type));

    let aelish = project.create_entity(&lang_type, "Aelish").unwrap();
    let mut meta = project.entity(&aelish).unwrap().meta().clone();
    meta.extra.insert(
        crate::entity::LEXICON_KEY.into(),
        serde_json::json!([
            {
                "term": "qareth",
                "forms": ["qarethi"],
                "kind": "word",
                "meaning": "winter lantern"
            }
        ]),
    );
    project.save_entity(meta, "Spoken in the northern reach.").unwrap();

    let chapter = project.structure.sections.first().expect("default chapter").id.clone();
    let scene = project.append_document(&chapter, "One").unwrap();
    project.save_document_prose(&scene, "She spoke Aelish and held a qareth beside two qarethi.").unwrap();

    // Checker accepts lexicon words and forms.
    let checker = project.language_checker();
    assert!(checker.check("She spoke Aelish and held a qareth beside two qarethi.").is_empty());

    // Auto-linking matches the Language entry's name ("Aelish"), not lexicon terms ("qareth").
    let mentions = project.mentions().entities_in(&scene);
    assert_eq!(mentions, vec![(aelish.clone(), 1)]);

    // Codex search indexes term, forms, and meaning.
    let codex = crate::search::Corpus::build(&project, crate::search::Scope::Codex);
    for needle in ["qareth", "qarethi", "winter lantern"] {
        let query = crate::search::Query::new(needle, crate::search::Options::default()).unwrap();
        let hits = crate::search::search(&codex, &query);
        assert!(!hits.docs.is_empty(), "expected codex search hit for {needle:?}");
    }
}

#[test]
#[ignore = "timing; run with --run-ignored"]
fn timing() {
    use std::time::Instant;
    let scene = generated_scene(8000);
    let t = Instant::now();
    let checker = Checker::new(&LanguageSettings::default(), ["Mara Voss", "Tobin"]);
    eprintln!("new: {:?}", t.elapsed());
    let t = Instant::now();
    let checker2 = Checker::new(&LanguageSettings::default(), ["Mara Voss", "Tobin"]);
    eprintln!("new again: {:?}", t.elapsed());
    drop(checker2);
    let t = Instant::now();
    let n = checker.check(&scene).len();
    eprintln!("check {} words: {:?} ({n} diagnostics)", scene.split_whitespace().count(), t.elapsed());
    let t = Instant::now();
    checker.check(&scene);
    eprintln!("check again: {:?}", t.elapsed());
    let edited = scene.replacen("walked", "strolled", 1);
    let t = Instant::now();
    checker.check(&edited);
    eprintln!("check after an edit: {:?}", t.elapsed());
    let other = scene.replace(" the ", " a ");
    let t = Instant::now();
    checker.check(&other);
    eprintln!("check another scene: {:?}", t.elapsed());

}
