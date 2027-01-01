//! `search`: Find and Replace in Project, and entity mentions.

use longhand_core::Slug;
use longhand_core::mentions::Linker;
use longhand_core::search::{self, Corpus, Doc, Options, Query};

use crate::check;
use crate::input::{Input, SEPARATOR};

/// Input: the four options, then the pattern, the replacement and the text,
/// separated.
pub fn run(data: &[u8]) {
    let mut input = Input::new(data);
    let options = Options {
        match_case: input.flag(),
        whole_word: input.flag(),
        regex: input.flag(),
        preserve_case: input.flag(),
    };
    let Some(rest) = input.text() else { return };
    let Some((pattern, rest)) = rest.split_once(SEPARATOR) else { return };
    let Some((with, text)) = rest.split_once(SEPARATOR) else { return };
    mentions(pattern, with, text);

    let Ok(query) = Query::new(pattern, options) else { return };
    let mut end = 0;
    let found = query.find(text);
    for range in &found {
        check::in_text(text, range, "Query::find");
        assert!(end <= range.start && !range.is_empty(), "matches are in order and not empty: {found:?}");
        end = range.end;
    }
    let doc = Doc::document(Slug::new("scene").expect("a slug"), "Scene", "Chapter", text);
    let plan = search::plan_doc(&doc, &query, with);
    let edits: Vec<_> = plan.iter().filter(|r| doc.text(&r.field) == Some(text)).collect();
    let mut replaced = text.to_owned();
    let done = search::apply(&mut replaced, &edits).expect("a plan for this very text applies");
    // The edits, made one by one as a caller does, give the same text.
    let replayed = done.iter().fold(text.to_owned(), |t, (range, with)| check::spliced(&t, range, with));
    assert_eq!(replayed, replaced);

    let results = search::search(&Corpus { docs: vec![doc] }, &query);
    assert!(results.listed() <= results.total);
}

fn mentions(name: &str, alias: &str, text: &str) {
    let ids = ["one", "two"].map(|id| Slug::new(id).expect("a slug"));
    let [one, two] = &ids;
    let aliases: Vec<String> = alias.lines().map(str::to_owned).collect();
    let linker = Linker::new([(one, name, aliases.as_slice()), (two, alias, &[])]);
    let mut end = 0;
    for m in linker.find(text) {
        check::in_text(text, &m.range, "Linker::find");
        assert!(end <= m.range.start, "mentions don't overlap");
        end = m.range.end;
    }
    for m in linker.find_ambiguous(text) {
        check::in_text(text, &m.range, "Linker::find_ambiguous");
        assert!(linker.ambiguous().get(m.name).is_some(), "an ambiguous mention names its entry");
    }
}
