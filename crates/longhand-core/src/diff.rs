//! Diffs of records for review (`docs/design/agents/proposals.md`): what a
//! proposal would change.
//!
//! An entity sheet is diffed as its frontmatter fields, one per row (old →
//! new; added or removed), and its prose line by line, with the words that
//! changed inside a changed line marked. Anything else (an entity type's
//! TOML, a sheet whose frontmatter doesn't parse) is diffed line by line.
//! Unchanged lines far from a change are left out of [`Diff::hunks`] and
//! counted instead.

use similar::{Algorithm, ChangeTag, DiffOp, TextDiff};

use crate::Project;
use crate::frontmatter;
use crate::proposal::{Proposal, Target};

/// Unchanged lines shown around a change.
const CONTEXT_LINES: usize = 2;

/// Below this similarity (0 to 1) a removed and an added line are shown as
/// wholly different, without marking words.
const MIN_WORD_RATIO: f32 = 0.3;

/// Keys left out of an entity's field rows: accepting keeps the record's
/// provenance, whatever the proposal says.
const IGNORED_KEYS: &[&str] = &["provenance"];

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Diff {
    /// Frontmatter fields that differ, in the order the file lists them.
    pub fields: Vec<FieldChange>,
    /// Changed lines with some context: the prose of an entity, or the
    /// whole file.
    pub hunks: Vec<Hunk>,
    /// Unchanged lines after the last hunk, not shown.
    pub skipped_after: usize,
}

impl Diff {
    /// Nothing differs (as far as the diff shows).
    pub fn is_empty(&self) -> bool {
        self.fields.is_empty() && self.hunks.is_empty()
    }
}

/// A frontmatter field whose value differs, written out on one line
/// (lists as `a, b`, maps as `{key: value}`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldChange {
    pub key: String,
    /// `None`: the field is added.
    pub old: Option<String>,
    /// `None`: the field is removed.
    pub new: Option<String>,
}

/// A run of lines: changed ones with unchanged ones around them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hunk {
    /// Unchanged lines before this hunk (since the previous one), not shown.
    pub skipped_before: usize,
    pub lines: Vec<Line>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineKind {
    /// Unchanged, shown for context.
    Same,
    Removed,
    Added,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    pub kind: LineKind,
    /// 1-based line numbers in the old and new text (`None` on the side
    /// the line isn't in).
    pub old_number: Option<usize>,
    pub new_number: Option<usize>,
    /// The line's text (without its line break), in pieces; pieces with
    /// `changed` set are the words that differ from the paired line.
    pub spans: Vec<Span>,
}

impl Line {
    /// The whole line's text.
    pub fn text(&self) -> String {
        self.spans.iter().map(|s| s.text.as_str()).collect()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Span {
    pub text: String,
    pub changed: bool,
}

/// Diff two versions of an entity sheet: fields, then prose. If either
/// side's frontmatter doesn't parse, the whole files are diffed by line.
pub fn entity(old: &str, new: &str) -> Diff {
    let (old_split, new_split) = (frontmatter::split(old), frontmatter::split(new));
    let fields = match (fields_of(old_split.yaml), fields_of(new_split.yaml)) {
        (Some(old_fields), Some(new_fields)) => field_changes(&old_fields, &new_fields),
        _ => return lines(old, new),
    };
    let prose = |body: &str| body.trim_start_matches(['\n', '\r']).to_owned();
    let mut diff = lines(&prose(old_split.body), &prose(new_split.body));
    diff.fields = fields;
    diff
}

/// A story record's diff (events, facts, threads): top-level keys one per
/// row as for entities, long text by line, a fact's states one row per
/// character; `provenance` and `source_hashes` left out.
///
/// The long text is `summary`, diffed as [`Diff::hunks`]. A state's row is
/// keyed by its `who` and reads like "unaware from the start; knows at
/// scene the-letter (source: her mother's letter)". If either side doesn't
/// parse, the whole files are diffed by line.
pub fn record(old: &str, new: &str) -> Diff {
    let (Some((old_fields, old_text)), Some((new_fields, new_text))) = (record_fields(old), record_fields(new)) else {
        return lines(old, new);
    };
    let mut diff = lines(&old_text, &new_text);
    diff.fields = field_changes(&old_fields, &new_fields);
    diff
}

/// Diff two texts line by line, marking the changed words in lines that
/// were edited rather than replaced.
pub fn lines(old: &str, new: &str) -> Diff {
    let diff = TextDiff::configure().algorithm(Algorithm::Patience).diff_lines(old, new);
    let old_lines: Vec<&str> = diff.iter_old_slices().map(trim_newline).collect();
    let new_lines: Vec<&str> = diff.iter_new_slices().map(trim_newline).collect();
    let mut out = Diff::default();
    // The old line after the last one shown, to count what's skipped.
    let mut shown_to = 0;
    for group in diff.grouped_ops(CONTEXT_LINES) {
        let Some(first) = group.first() else { continue };
        let mut hunk = Hunk { skipped_before: first.old_range().start - shown_to, lines: Vec::new() };
        for op in &group {
            push_op(op, &old_lines, &new_lines, &mut hunk.lines);
            shown_to = op.old_range().end;
        }
        out.hunks.push(hunk);
    }
    if !out.hunks.is_empty() {
        out.skipped_after = old_lines.len() - shown_to;
    }
    out
}

fn trim_newline(line: &str) -> &str {
    line.strip_suffix('\n').map_or(line, |l| l.strip_suffix('\r').unwrap_or(l))
}

/// The lines of one diff operation. A replacement pairs removed and added
/// lines in order and marks the words that differ in each pair.
fn push_op(op: &DiffOp, old: &[&str], new: &[&str], out: &mut Vec<Line>) {
    let (old_range, new_range) = (op.old_range(), op.new_range());
    let whole = |kind: LineKind, text: &str, old_number: Option<usize>, new_number: Option<usize>| Line {
        kind,
        old_number,
        new_number,
        spans: vec![Span { text: text.to_owned(), changed: false }],
    };
    match op {
        DiffOp::Equal { .. } => {
            for (o, n) in old_range.zip(new_range) {
                out.push(whole(LineKind::Same, old[o], Some(o + 1), Some(n + 1)));
            }
        }
        DiffOp::Delete { .. } => {
            out.extend(old_range.map(|o| whole(LineKind::Removed, old[o], Some(o + 1), None)));
        }
        DiffOp::Insert { .. } => {
            out.extend(new_range.map(|n| whole(LineKind::Added, new[n], None, Some(n + 1))));
        }
        DiffOp::Replace { .. } => {
            let pairs = old_range.len().min(new_range.len());
            let mut removed = Vec::new();
            let mut added = Vec::new();
            for (i, (o, n)) in old_range.clone().zip(new_range.clone()).enumerate() {
                debug_assert!(i < pairs);
                let (old_spans, new_spans) = words(old[o], new[n]);
                removed.push(Line { kind: LineKind::Removed, old_number: Some(o + 1), new_number: None, spans: old_spans });
                added.push(Line { kind: LineKind::Added, old_number: None, new_number: Some(n + 1), spans: new_spans });
            }
            removed.extend(old_range.skip(pairs).map(|o| whole(LineKind::Removed, old[o], Some(o + 1), None)));
            added.extend(new_range.skip(pairs).map(|n| whole(LineKind::Added, new[n], None, Some(n + 1))));
            out.extend(removed);
            out.extend(added);
        }
    }
}

/// Split an edited line (or value) and its new version into spans, marking
/// the words that differ. Lines with little in common are left unmarked:
/// the whole line changed.
pub fn words(old: &str, new: &str) -> (Vec<Span>, Vec<Span>) {
    let (old_tokens, new_tokens) = (tokens(old), tokens(new));
    let diff = TextDiff::configure().algorithm(Algorithm::Patience).diff_slices(&old_tokens, &new_tokens);
    // Similarity by words, not counting the spaces between them.
    let count = |text: &str| text.split_whitespace().count();
    let same = diff.iter_all_changes().filter(|c| c.tag() == ChangeTag::Equal && !c.value().trim().is_empty()).count();
    let total = count(old) + count(new);
    if total == 0 || (2 * same) as f32 / (total as f32) < MIN_WORD_RATIO {
        let whole = |text: &str| vec![Span { text: text.to_owned(), changed: false }];
        return (whole(old), whole(new));
    }
    let (mut old_spans, mut new_spans) = (Vec::new(), Vec::new());
    for change in diff.iter_all_changes() {
        let text = change.value();
        match change.tag() {
            ChangeTag::Equal => {
                push_span(&mut old_spans, text, false);
                push_span(&mut new_spans, text, false);
            }
            ChangeTag::Delete => push_span(&mut old_spans, text, !text.trim().is_empty()),
            ChangeTag::Insert => push_span(&mut new_spans, text, !text.trim().is_empty()),
        }
    }
    (absorb_spaces(old_spans), absorb_spaces(new_spans))
}

/// Words (letters and digits, with apostrophes inside), runs of spaces,
/// and single other characters: "Hale," is "Hale" and ",", so adding to a
/// list doesn't mark the item before the new one.
fn tokens(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0;
    let kind = |c: char| match c {
        c if c.is_alphanumeric() => 0,
        c if c.is_whitespace() => 1,
        _ => 2,
    };
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    for (i, &(at, c)) in chars.iter().enumerate() {
        if at == start {
            continue;
        }
        let prev = chars[i - 1].1;
        let next = chars.get(i + 1).map(|&(_, n)| n);
        // An apostrophe between letters stays in the word (didn't, Mara's).
        let apostrophe = |c: char| c == '\'' || c == '’';
        let in_word = |c: char, before: char, after: Option<char>| {
            kind(c) == 0 || (apostrophe(c) && before.is_alphanumeric() && after.is_some_and(char::is_alphanumeric))
        };
        let same = match kind(prev) {
            0 => in_word(c, prev, next),
            1 => kind(c) == 1,
            _ => apostrophe(prev) && kind(c) == 0 && i >= 2 && chars[i - 2].1.is_alphanumeric(),
        };
        if !same {
            out.push(&text[start..at]);
            start = at;
        }
    }
    if start < text.len() {
        out.push(&text[start..]);
    }
    out
}

/// Add text to the last span if it is marked the same way, else start one.
fn push_span(spans: &mut Vec<Span>, text: &str, changed: bool) {
    match spans.last_mut() {
        Some(last) if last.changed == changed => last.text.push_str(text),
        _ => spans.push(Span { text: text.to_owned(), changed }),
    }
}

/// A run of spaces alone between two changed spans joins them, so "the
/// grey eyes" reads as one change, not two with a gap.
fn absorb_spaces(spans: Vec<Span>) -> Vec<Span> {
    let mut out: Vec<Span> = Vec::with_capacity(spans.len());
    let mut iter = spans.into_iter().peekable();
    while let Some(span) = iter.next() {
        let between_changes = !span.changed
            && span.text.trim().is_empty()
            && out.last().is_some_and(|s| s.changed)
            && iter.peek().is_some_and(|s| s.changed);
        if between_changes {
            out.last_mut().expect("checked").text.push_str(&span.text);
            let next = iter.next().expect("checked");
            out.last_mut().expect("checked").text.push_str(&next.text);
            continue;
        }
        match out.last_mut() {
            Some(last) if last.changed == span.changed => last.text.push_str(&span.text),
            _ => out.push(span),
        }
    }
    out
}

impl Project {
    /// What accepting a proposal would change: its target as it is now (or
    /// as it was, if it's gone) against the proposed text.
    pub fn proposal_diff(&self, proposal: &Proposal) -> Diff {
        let current = self.proposal_current_text(proposal).unwrap_or_else(|| proposal.base.clone());
        match proposal.target {
            Target::Entity(_) => entity(&current, &proposal.proposed),
            Target::EntityType(_) => lines(&current, &proposal.proposed),
            Target::Event(_) | Target::Fact(_) | Target::Thread(_) => record(&current, &proposal.proposed),
        }
    }
}

// ---- Fields ---------------------------------------------------------------

/// Frontmatter as `(key, value)` in the file's order; `None` if it doesn't
/// parse. No frontmatter is no fields.
fn fields_of(yaml: Option<&str>) -> Option<Vec<(String, serde_json::Value)>> {
    let Some(yaml) = yaml else { return Some(Vec::new()) };
    if yaml.trim().is_empty() {
        return Some(Vec::new());
    }
    let map: serde_json::Map<String, serde_json::Value> = serde_saphyr::from_str(yaml).ok()?;
    let mut order = top_level_keys(yaml);
    order.retain(|k| map.contains_key(k));
    // Keys the scan missed (unusual quoting), sorted, at the end.
    for key in map.keys() {
        if !order.contains(key) {
            order.push(key.clone());
        }
    }
    Some(order.into_iter().map(|k| (k.clone(), map[&k].clone())).collect())
}

/// The top-level keys of a YAML mapping, in the order the text has them.
fn top_level_keys(yaml: &str) -> Vec<String> {
    let mut keys = Vec::new();
    for line in yaml.lines() {
        if line.starts_with([' ', '\t', '-', '#']) || line.trim().is_empty() {
            continue;
        }
        let Some((key, _)) = line.split_once(':') else { continue };
        let key = key.trim().trim_matches(['"', '\'']).to_owned();
        if !key.is_empty() && !keys.contains(&key) {
            keys.push(key);
        }
    }
    keys
}

/// The long text of a story record, diffed by line rather than as a row.
const RECORD_LONG_TEXT: &str = "summary";

/// Keys of a story record left out of its diff.
const RECORD_IGNORED_KEYS: &[&str] = &["provenance", "source_hashes"];

/// A record file's rows in the file's order (each `[[state]]` a row keyed
/// by its `who`), and its long text with a final line break; `None` if it
/// doesn't parse.
fn record_fields(text: &str) -> Option<(Vec<(String, serde_json::Value)>, String)> {
    let doc: toml_edit::DocumentMut = text.parse().ok()?;
    let table: toml::Table = toml::from_str(text).ok()?;
    let mut rows = Vec::new();
    let mut long_text = String::new();
    for (key, _) in doc.iter() {
        let Some(value) = table.get(key) else { continue };
        match (key, value) {
            (k, _) if RECORD_IGNORED_KEYS.contains(&k) => {}
            (RECORD_LONG_TEXT, toml::Value::String(s)) => {
                long_text = s.clone();
                if !long_text.is_empty() && !long_text.ends_with('\n') {
                    long_text.push('\n');
                }
            }
            ("state", toml::Value::Array(states)) if states.iter().all(|s| s.get("who").is_some_and(|w| w.is_str())) => {
                for state in states {
                    let who = state["who"].as_str().expect("checked").to_owned();
                    let changes = state.get("changes").and_then(toml::Value::as_array).map(Vec::as_slice);
                    rows.push((who, serde_json::Value::String(changes_text(changes.unwrap_or_default()))));
                }
            }
            (key, value) => rows.push((key.to_owned(), serde_json::to_value(value).ok()?)),
        }
    }
    Some((rows, long_text))
}

/// A character's changes on one line: "unaware from the start; suspects at
/// scene the-audience (belief: …)".
fn changes_text(changes: &[toml::Value]) -> String {
    let text = |v: &toml::Value| v.as_str().map_or_else(|| v.to_string(), str::to_owned);
    let one = |change: &toml::Value| {
        let Some(change) = change.as_table() else { return text(change) };
        let mut out = change.get("state").map(text).unwrap_or_else(|| "?".into()).replace('_', " ");
        let mut notes = Vec::new();
        for (key, value) in change {
            match key.as_str() {
                "state" => {}
                "from" if value.as_str() == Some("start") => out.push_str(" from the start"),
                "at_scene" => out.push_str(&format!(" at scene {}", text(value))),
                "at_event" => out.push_str(&format!(" at event {}", text(value))),
                other => notes.push(format!("{other}: {}", text(value))),
            }
        }
        if !notes.is_empty() {
            out.push_str(&format!(" ({})", notes.join(", ")));
        }
        out
    };
    changes.iter().map(one).collect::<Vec<_>>().join("; ")
}

/// The fields that differ: in the new file's order, then removed ones in
/// the old file's.
fn field_changes(old: &[(String, serde_json::Value)], new: &[(String, serde_json::Value)]) -> Vec<FieldChange> {
    let value = |fields: &[(String, serde_json::Value)], key: &str| {
        fields.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone()).filter(|v| !v.is_null())
    };
    let keys = new.iter().chain(old).map(|(k, _)| k.as_str());
    let mut seen = Vec::new();
    let mut out = Vec::new();
    for key in keys {
        if seen.contains(&key) || IGNORED_KEYS.contains(&key) {
            continue;
        }
        seen.push(key);
        let (before, after) = (value(old, key), value(new, key));
        if before != after {
            out.push(FieldChange {
                key: key.to_owned(),
                old: before.as_ref().map(value_text),
                new: after.as_ref().map(value_text),
            });
        }
    }
    out
}

/// A field's value on one line, close to how a writer would type it.
pub fn value_text(value: &serde_json::Value) -> String {
    match value {
        serde_json::Value::Null => String::new(),
        serde_json::Value::String(s) => s.clone(),
        serde_json::Value::Bool(b) => b.to_string(),
        serde_json::Value::Number(n) => n.to_string(),
        serde_json::Value::Array(items) => items.iter().map(nested_text).collect::<Vec<_>>().join(", "),
        serde_json::Value::Object(_) => nested_text(value),
    }
}

/// A value inside a list or map: lists in brackets, maps in braces.
fn nested_text(value: &serde_json::Value) -> String {
    match value {
        serde_json::Value::Array(items) => {
            format!("[{}]", items.iter().map(nested_text).collect::<Vec<_>>().join(", "))
        }
        serde_json::Value::Object(map) => {
            let entries: Vec<String> = map.iter().map(|(k, v)| format!("{k}: {}", nested_text(v))).collect();
            format!("{{{}}}", entries.join(", "))
        }
        other => value_text(other),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
