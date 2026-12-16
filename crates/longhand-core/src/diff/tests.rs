//! Diffs of entity sheets, story records and plain text, as a review shows
//! them.

use super::*;
use super::words::tokens;

fn texts(diff: &Diff) -> Vec<(LineKind, String)> {
    diff.hunks.iter().flat_map(|h| &h.lines).map(|l| (l.kind, l.text())).collect()
}

fn changed(line: &Line) -> Vec<&str> {
    line.spans.iter().filter(|s| s.changed).map(|s| s.text.as_str()).collect()
}

fn field(key: &str, old: Option<&str>, new: Option<&str>) -> FieldChange {
    FieldChange { key: key.into(), old: old.map(Into::into), new: new.map(Into::into) }
}

#[test]
fn history_compares_scene_details_and_prose() {
    let old = "<html><head><template id='longhand'>title: Noon</template></head><body><p>At <em>noon</em>.</p></body></html>";
    let new = old.replace("Noon", "Dusk").replace("noon", "dusk");
    let diff = scene(old, &new);
    assert_eq!(diff.fields, [field("title", Some("Noon"), Some("Dusk"))]);
    let prose = |diff: &Diff| texts(diff).into_iter().map(|(_, t)| t).collect::<Vec<_>>();
    assert_eq!(prose(&diff), ["At *noon*.", "At *dusk*."]);
    assert_eq!(prose(&scene("", old)), ["At *noon*."]);
}

#[test]
fn identical_texts_have_no_diff() {
    let text = "---\nid: a\nname: A\n---\n\nProse.\n";
    assert!(entity(text, text).is_empty());
    assert!(lines("a\nb\n", "a\nb\n").is_empty());
    assert_eq!(lines("a\nb\n", "a\nb\n").skipped_after, 0);
}

#[test]
fn fields_changed_added_and_removed_one_per_row() {
    let old = "---\nid: mara\ntype: character\nname: Mara\nrole: protagonist\neyes: brown\naliases: [Mara]\n---\n\nProse.\n";
    let new = "---\nid: mara\ntype: character\nname: Mara Voss\neyes: grey\naliases:\n  - Mara\n  - Miss Voss\nborn: { at: \"1158\", calendar: calder }\n---\n\nProse.\n";
    let diff = entity(old, new);
    assert_eq!(
        diff.fields,
        vec![
            field("name", Some("Mara"), Some("Mara Voss")),
            field("eyes", Some("brown"), Some("grey")),
            field("aliases", Some("Mara"), Some("Mara, Miss Voss")),
            field("born", None, Some("{at: 1158, calendar: calder}")),
            field("role", Some("protagonist"), None),
        ],
        "new file's order, removed fields last"
    );
    assert!(diff.hunks.is_empty(), "the prose is the same");
}

#[test]
fn same_values_written_differently_are_unchanged() {
    let old = "---\nid: a\nname: A\naliases: [B, C]\nage: 30\n---\n";
    let new = "---\nid: a\nname: \"A\"\naliases:\n- B\n- C\nage: 30\n---\n";
    assert!(entity(old, new).is_empty());
}

#[test]
fn provenance_is_not_shown() {
    let old = "---\nid: a\nname: A\n---\n\nX\n";
    let new = "---\nid: a\nname: A\nprovenance: agent\n---\n\nX\n";
    assert!(entity(old, new).is_empty(), "accepting keeps the record's provenance");
}

#[test]
fn prose_line_by_line_with_changed_words() {
    let old = "---\nid: a\nname: A\n---\n\nShe has brown eyes and a quick temper.\n\nShe sails.\n";
    let new = "---\nid: a\nname: A\n---\n\nShe has grey eyes and a quick temper.\n\nShe sails.\n\nShe owes Tobin.\n";
    let diff = entity(old, new);
    assert!(diff.fields.is_empty());
    let all = texts(&diff);
    assert_eq!(
        all,
        vec![
            (LineKind::Removed, "She has brown eyes and a quick temper.".into()),
            (LineKind::Added, "She has grey eyes and a quick temper.".into()),
            (LineKind::Same, "".into()),
            (LineKind::Same, "She sails.".into()),
            (LineKind::Added, "".into()),
            (LineKind::Added, "She owes Tobin.".into()),
        ]
    );
    let lines: Vec<&Line> = diff.hunks.iter().flat_map(|h| &h.lines).collect();
    assert_eq!(changed(lines[0]), ["brown"]);
    assert_eq!(changed(lines[1]), ["grey"]);
    assert_eq!((lines[0].old_number, lines[0].new_number), (Some(1), None), "prose lines count from the prose");
    assert_eq!((lines[1].old_number, lines[1].new_number), (None, Some(1)));
    assert!(changed(lines[5]).is_empty(), "a new line is wholly new, not marked word by word");
}

#[test]
fn adjacent_changed_words_join_into_one_mark() {
    let (old, new) = words("She had brown eyes then.", "She had very grey eyes then.");
    assert_eq!(old.iter().filter(|s| s.changed).count(), 1);
    let marked: Vec<_> = new.iter().filter(|s| s.changed).map(|s| s.text.as_str()).collect();
    assert_eq!(marked, ["very grey"]);
    let joined: String = new.iter().map(|s| s.text.as_str()).collect();
    assert_eq!(joined, "She had very grey eyes then.", "spans make up the line");
}

#[test]
fn punctuation_is_not_part_of_a_word() {
    assert_eq!(tokens("Tobin, Hale's  boat."), ["Tobin", ",", " ", "Hale's", "  ", "boat", "."]);
    let (old, new) = words("Tobin, Hale", "Tobin, Hale, the clerk");
    assert!(old.iter().all(|s| !s.changed), "{old:?}");
    let marked: Vec<_> = new.iter().filter(|s| s.changed).map(|s| s.text.as_str()).collect();
    assert_eq!(marked, [", the clerk"]);
}

#[test]
fn rewritten_lines_are_not_marked_word_by_word() {
    let diff = lines("The tide was out.\n", "Nobody came to meet her at all.\n");
    let lines: Vec<&Line> = diff.hunks.iter().flat_map(|h| &h.lines).collect();
    assert_eq!(lines.len(), 2);
    assert!(lines.iter().all(|l| changed(l).is_empty()));
}

#[test]
fn far_unchanged_lines_are_skipped_and_counted() {
    let old: String = (1..=20).map(|i| format!("line {i}\n")).collect();
    let new = old.replace("line 10\n", "line ten\n");
    let diff = lines(&old, &new);
    assert_eq!(diff.hunks.len(), 1);
    let hunk = &diff.hunks[0];
    assert_eq!(hunk.skipped_before, 7, "lines 1-7");
    assert_eq!(hunk.lines.len(), 2 + 2 + 2, "two lines of context each side");
    assert_eq!(hunk.lines[0].text(), "line 8");
    assert_eq!(diff.skipped_after, 8, "lines 13-20");

    let new = old.replace("line 2\n", "line two\n").replace("line 18\n", "line eighteen\n");
    let diff = lines(&old, &new);
    assert_eq!(diff.hunks.len(), 2);
    assert_eq!(diff.hunks[0].skipped_before, 0);
    assert_eq!(diff.hunks[1].skipped_before, 11, "lines 5-15, between the two hunks");
    assert_eq!(diff.skipped_after, 0);
}

#[test]
fn toml_is_diffed_by_line() {
    let old = "name = \"Character\"\nplural = \"characters\"\n\n[[field]]\nkey = \"role\"\nkind = \"text\"\n";
    let new = "name = \"Character\"\nplural = \"characters\"\n\n[[field]]\nkey = \"role\"\nkind = \"enum\"\noptions = [\"protagonist\"]\n";
    let diff = lines(old, new);
    assert!(diff.fields.is_empty());
    let changed_lines: Vec<_> = texts(&diff).into_iter().filter(|(k, _)| *k != LineKind::Same).collect();
    assert_eq!(
        changed_lines,
        vec![
            (LineKind::Removed, "kind = \"text\"".into()),
            (LineKind::Added, "kind = \"enum\"".into()),
            (LineKind::Added, "options = [\"protagonist\"]".into()),
        ]
    );
}

#[test]
fn unparsable_frontmatter_falls_back_to_lines() {
    let old = "---\nid: a\nname: [unclosed\n---\n\nProse.\n";
    let new = "---\nid: a\nname: A\n---\n\nProse.\n";
    let diff = entity(old, new);
    assert!(diff.fields.is_empty());
    let all = texts(&diff);
    assert!(all.contains(&(LineKind::Removed, "name: [unclosed".into())), "{all:?}");
    assert!(all.contains(&(LineKind::Added, "name: A".into())));
}

#[test]
fn files_without_frontmatter_diff_their_prose() {
    let diff = entity("Old.\n", "New.\n");
    assert!(diff.fields.is_empty());
    assert_eq!(texts(&diff), vec![(LineKind::Removed, "Old.".into()), (LineKind::Added, "New.".into())]);
}

#[test]
fn records_diff_by_key_with_the_summary_by_line() {
    let old = "id = \"arrival\"\ntitle = \"Arrival\"\nsummary = \"\"\"\nShe comes in.\nNobody waits.\"\"\"\nparticipants = [\"mara\"]\nlocation = \"harbour\"\nprovenance = \"human\"\nsource_hashes = { dockside = \"b3:0\" }\n";
    let new = "id = \"arrival\"\ntitle = \"Arrival at dusk\"\nsummary = \"\"\"\nShe comes in.\nTobin waits.\"\"\"\nparticipants = [\"mara\", \"tobin\"]\ntime = { at = \"1182\" }\nprovenance = \"agent\"\nsource_hashes = { dockside = \"b3:1\" }\n";
    let diff = record(old, new);
    assert_eq!(
        diff.fields,
        vec![
            field("title", Some("Arrival"), Some("Arrival at dusk")),
            field("participants", Some("mara"), Some("mara, tobin")),
            field("time", None, Some("{at: 1182}")),
            field("location", Some("harbour"), None),
        ],
        "provenance and source_hashes left out"
    );
    let changed: Vec<_> = texts(&diff).into_iter().filter(|(k, _)| *k != LineKind::Same).collect();
    assert_eq!(
        changed,
        vec![(LineKind::Removed, "Nobody waits.".into()), (LineKind::Added, "Tobin waits.".into())]
    );
    assert!(record(old, old).is_empty());
    let reformatted = "title = 'Arrival'\nid = 'arrival'\nlocation = 'harbour'\nparticipants = [ 'mara' ]\nsummary = \"She comes in.\\nNobody waits.\"\n";
    assert!(record(old, reformatted).is_empty(), "the same values written differently");
}

#[test]
fn a_facts_states_are_one_row_per_character() {
    let old = "id = \"f\"\nstatement = \"S\"\n\n[[state]]\nwho = \"mara\"\nchanges = [ { state = \"unaware\", from = \"start\" } ]\n\n[[state]]\nwho = \"tobin\"\nchanges = [ { state = \"knows\", from = \"start\" } ]\n";
    let new = "id = \"f\"\nstatement = \"S\"\ntruth = false\n\n[[state]]\nwho = \"mara\"\nchanges = [\n  { state = \"unaware\", from = \"start\" },\n  { state = \"believes_false\", at_scene = \"the-letter\", belief = \"He died.\", source = \"lira\" },\n]\n\n[[state]]\nwho = \"@reader\"\nchanges = [ { state = \"knows\", at_event = \"the-wedding\" } ]\n";
    assert_eq!(
        record(old, new).fields,
        vec![
            field("truth", None, Some("false")),
            field(
                "mara",
                Some("unaware from the start"),
                Some("unaware from the start; believes false at scene the-letter (belief: He died., source: lira)")
            ),
            field("@reader", None, Some("knows at event the-wedding")),
            field("tobin", Some("knows from the start"), None),
        ]
    );
}

#[test]
fn unparsable_records_fall_back_to_lines() {
    let diff = record("id = \"a\"\ntitle = [\n", "id = \"a\"\ntitle = \"A\"\n");
    assert!(diff.fields.is_empty());
    assert!(texts(&diff).contains(&(LineKind::Added, "title = \"A\"".into())));
}

#[test]
fn values_read_as_typed() {
    let v: serde_json::Value = serde_json::json!({"at": "1158-11-02", "tags": ["a", "b"]});
    assert_eq!(value_text(&v), "{at: 1158-11-02, tags: [a, b]}");
    assert_eq!(value_text(&serde_json::json!(["x", 2, true])), "x, 2, true");
}

#[test]
fn a_lone_carriage_return_is_not_a_line_break() {
    let diff = lines("one\rtwo\nthree\n", "one\rtwo\nfour\n");
    let numbers: Vec<_> = diff.hunks[0].lines.iter().map(|l| (l.text(), l.old_number, l.new_number)).collect();
    assert_eq!(
        numbers,
        [
            ("one\rtwo".to_owned(), Some(1), Some(1)),
            ("three".to_owned(), Some(2), None),
            ("four".to_owned(), None, Some(2)),
        ]
    );
}
