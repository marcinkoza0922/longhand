//! Tests for find and replace: the query and its options here, scopes and
//! replacing in a project in `tests/`.

use super::*;
use crate::Slug;

mod project;

fn opts(match_case: bool, whole_word: bool, regex: bool) -> Options {
    Options { match_case, whole_word, regex, preserve_case: true }
}

fn found<'a>(pattern: &str, options: Options, text: &'a str) -> Vec<&'a str> {
    let query = Query::new(pattern, options).unwrap();
    query.find(text).into_iter().map(|r| &text[r]).collect()
}

#[test]
fn case_is_ignored_unless_asked() {
    let text = "Calder, CALDER and calder. Ärger ärger.";
    assert_eq!(found("calder", Options::default(), text), ["Calder", "CALDER", "calder"]);
    assert_eq!(found("calder", opts(true, false, false), text), ["calder"]);
    assert_eq!(found("ärger", Options::default(), text).len(), 2, "Unicode case folding");
}

#[test]
fn whole_words_skip_longer_words_but_not_possessives() {
    let text = "Mara, Mara’s ship, Maradon and _Mara_ again; aMara.";
    assert_eq!(found("Mara", opts(false, true, false), text), ["Mara", "Mara", "Mara"]);
    assert_eq!(found("Mara", opts(false, false, false), text).len(), 5);
    // A whole match can start inside a rejected one.
    assert_eq!(found("aa", opts(false, true, false), "aaa aa"), ["aa"]);
    // Edges that aren't letters don't need a boundary.
    assert_eq!(found("Mr.", opts(false, true, false), "Mr.Smith and Mr. Jones"), ["Mr.", "Mr."]);
}

#[test]
fn literal_patterns_are_not_regular_expressions() {
    assert_eq!(found("*very*", Options::default(), "a *very* long day, very"), ["*very*"]);
    assert_eq!(found("very", Options::default(), "a *very* long day"), ["very"], "markers count as text");
    assert_eq!(found("(a)", Options::default(), "(a) a"), ["(a)"]);
}

#[test]
fn regular_expressions_and_their_errors() {
    assert_eq!(found(r"\bt\w+", opts(false, false, true), "The tide turned"), ["The", "tide", "turned"]);
    assert_eq!(found("^Next", opts(true, false, true), "One.\nNext.\n"), ["Next"], "^ matches at line starts");
    assert!(found("a*", opts(false, false, true), "bbb").is_empty(), "empty matches are skipped");
    assert_eq!(found("a*", opts(false, false, true), "baab"), ["aa"]);
    match Query::new("(unclosed", opts(false, false, true)) {
        Err(QueryError::Invalid(why)) => assert_eq!(why, "unclosed group"),
        other => panic!("{other:?}"),
    }
    assert_eq!(Query::new("", Options::default()).err(), Some(QueryError::Empty));
}

#[test]
fn replacements_expand_groups_and_keep_case() {
    let query = Query::new(r"(\w+) (?<last>Calder)", opts(true, false, true)).unwrap();
    let text = "Mara Calder";
    let range = query.find(text)[0].clone();
    assert_eq!(query.replacement(text, &range, "${last}, $1"), "Calder, Mara");
    assert_eq!(query.replacement(text, &range, "$$1"), "$1");

    let query = Query::new("harbour", Options::default()).unwrap();
    let text = "harbour Harbour HARBOUR hArbour";
    let got: Vec<String> = query.find(text).iter().map(|r| query.replacement(text, r, "port")).collect();
    assert_eq!(got, ["port", "Port", "PORT", "port"]);
    // Literal replacements don't expand `$`.
    assert_eq!(query.replacement(text, &(0..7), "$1"), "$1");
    // Off, or with Match case on, the replacement is as typed.
    let off = Query::new("harbour", Options { preserve_case: false, ..Options::default() }).unwrap();
    assert_eq!(off.replacement(text, &(8..15), "port"), "port");
    let exact = Query::new("Harbour", Options { match_case: true, ..Options::default() }).unwrap();
    assert_eq!(exact.replacement(text, &(8..15), "port"), "port");
}

#[test]
fn matching_case_rules() {
    assert_eq!(matching_case("Calder", "kader"), "Kader");
    assert_eq!(matching_case("CALDER", "Kader"), "KADER");
    assert_eq!(matching_case("calder", "Kader"), "Kader", "as typed");
    assert_eq!(matching_case("A", "an"), "An", "one capital letter is capitalised");
    assert_eq!(matching_case("“Calder", "“kader"), "“Kader", "the first letter, after punctuation");
    assert_eq!(matching_case("1999", "x"), "x");
    assert_eq!(matching_case("éclair", "Pie"), "Pie");
    assert_eq!(matching_case("Éclair", "écrou"), "Écrou");
}

#[test]
fn results_group_by_document_with_snippets() {
    let mut corpus = Corpus::default();
    let long = format!("{} the Gull sailed. {}", "word ".repeat(20), "more ".repeat(30));
    corpus.docs.push(Doc::document(Slug::new("a").unwrap(), "A", "One", "No match here."));
    corpus.docs.push(Doc::document(
        Slug::new("b").unwrap(),
        "B",
        "One",
        format!("First line.\n\nThe Gull, the gull.\n{long}"),
    ));
    let query = Query::new("gull", Options::default()).unwrap();
    let results = search(&corpus, &query);
    assert_eq!((results.total, results.total_docs, results.listed()), (3, 1, 3));
    let doc = &results.docs[0];
    assert_eq!(doc.doc, DocRef::Scene(Slug::new("b").unwrap()));
    assert_eq!(
        doc.hits[0].snippet,
        Snippet { before: "The ".into(), matched: "Gull".into(), after: ", the gull.".into() }
    );
    let cut = &doc.hits[2].snippet;
    assert!(cut.before.starts_with('…') && cut.after.ends_with('…'), "{cut:?}");
    assert_eq!(results.hit(2).map(|(_, h)| h.range.clone()), Some(doc.hits[2].range.clone()));
    assert!(results.hit(3).is_none());
}

#[test]
fn listing_stops_at_the_limit_but_counting_doesnt() {
    let mut corpus = Corpus::default();
    corpus.docs.push(Doc::document(Slug::new("a").unwrap(), "A", "One", "e ".repeat(MAX_HITS)));
    corpus.docs.push(Doc::document(Slug::new("b").unwrap(), "B", "One", "e e"));
    let results = search(&corpus, &Query::new("e", Options::default()).unwrap());
    assert_eq!(results.listed(), MAX_HITS);
    assert_eq!((results.total, results.total_docs), (MAX_HITS + 2, 2));
    let planned = plan(&corpus, &Query::new("e", Options::default()).unwrap(), "i");
    assert_eq!(planned.iter().map(|(_, e)| e.len()).sum::<usize>(), MAX_HITS + 2, "replace all isn't limited");
}

#[test]
fn applying_checks_the_text_is_still_there() {
    let query = Query::new("cat", Options::default()).unwrap();
    let doc = Doc::document(Slug::new("a").unwrap(), "A", "One", "Cat and cat.");
    let edits = plan_doc(&doc, &query, "dog");
    let mut text = "Cat and cat.".to_owned();
    let refs: Vec<&Replacement> = edits.iter().collect();
    let done = apply(&mut text, &refs).unwrap();
    assert_eq!(text, "Dog and dog.");
    assert_eq!(done, [(8..11, "dog".to_owned()), (0..3, "Dog".to_owned())], "last first");
    let mut changed = "Cow and cat.".to_owned();
    assert!(apply(&mut changed, &refs).unwrap_err().contains("changed"));
}
