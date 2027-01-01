//! Diffs of records for review (`docs/design/agents/proposals.md`): what a
//! proposal would change.
//!
//! An entity sheet is diffed as its frontmatter fields, one per row (old →
//! new; added or removed), and its prose line by line, with the words that
//! changed inside a changed line marked. Anything else (an entity type's
//! TOML, a sheet whose frontmatter doesn't parse) is diffed line by line.
//! Unchanged lines far from a change are left out of [`Diff::hunks`] and
//! counted instead.

use similar::{Algorithm, DiffOp, TextDiff};

use crate::Project;
use crate::frontmatter;
use crate::record_suggestion::{RecordSuggestion, Target};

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
    /// For conflicting suggestions, show what changed between filing and review.
    pub since_filing: Option<Box<Diff>>,
}

impl Diff {
    /// Nothing differs (as far as the diff shows).
    pub fn is_empty(&self) -> bool {
        self.fields.is_empty() && self.hunks.is_empty() && self.since_filing.is_none()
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

/// Compare the scene details and the editor buffer. A newly created
/// or deleted scene has an empty side. Show malformed files as written.
pub fn scene(old: &str, new: &str) -> Diff {
    let parts = |text: &str| {
        if text.is_empty() {
            Some((None, String::new()))
        } else {
            crate::scene::DocumentFile::parts(text)
        }
    };
    let (Some((first, before)), Some((last, after))) = (parts(old), parts(new)) else {
        return lines(old, new);
    };
    let (Some(a), Some(b)) = (fields_of(first.as_deref()), fields_of(last.as_deref())) else {
        return lines(old, new);
    };
    let mut diff = lines(&before, &after);
    diff.fields = field_changes(&a, &b);
    diff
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
    // Split as `str::lines` does, so the line numbers are everyone else's:
    // `diff_lines` also ends a line at a lone carriage return.
    let split = |text| str::split_inclusive(text, '\n').collect::<Vec<_>>();
    let (old_lines, new_lines) = (split(old), split(new));
    let diff = TextDiff::configure().algorithm(Algorithm::Patience).diff_slices(&old_lines, &new_lines);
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
                out.push(whole(LineKind::Same, line(old, o), Some(o + 1), Some(n + 1)));
            }
        }
        DiffOp::Delete { .. } => {
            out.extend(old_range.map(|o| whole(LineKind::Removed, line(old, o), Some(o + 1), None)));
        }
        DiffOp::Insert { .. } => {
            out.extend(new_range.map(|n| whole(LineKind::Added, line(new, n), None, Some(n + 1))));
        }
        DiffOp::Replace { .. } => {
            let pairs = old_range.len().min(new_range.len());
            let mut removed = Vec::new();
            let mut added = Vec::new();
            for (i, (o, n)) in old_range.clone().zip(new_range.clone()).enumerate() {
                debug_assert!(i < pairs);
                let (old_spans, new_spans) = words(line(old, o), line(new, n));
                removed.push(Line { kind: LineKind::Removed, old_number: Some(o + 1), new_number: None, spans: old_spans });
                added.push(Line { kind: LineKind::Added, old_number: None, new_number: Some(n + 1), spans: new_spans });
            }
            removed.extend(old_range.skip(pairs).map(|o| whole(LineKind::Removed, line(old, o), Some(o + 1), None)));
            added.extend(new_range.skip(pairs).map(|n| whole(LineKind::Added, line(new, n), None, Some(n + 1))));
            out.extend(removed);
            out.extend(added);
        }
    }
}

/// Line `i` of `lines`: the diff's ranges are within them.
fn line<'a>(lines: &[&'a str], i: usize) -> &'a str {
    lines.get(i).copied().unwrap_or_default()
}

impl Project {
    /// What accepting a proposal would change: its target as it is now (or
    /// as it was, if it's gone) against the proposed text.
    pub fn proposal_diff(&self, proposal: &RecordSuggestion) -> Diff {
        let current = self.record_suggestion_current_text(proposal).unwrap_or_else(|| proposal.base.clone());
        if let Some(id) = proposal.entry_id()
            && let Ok(updated) = self.merge_entry_suggestion(proposal, id) {
            return entity(&current, &updated.to_text());
        }
        match proposal.target {
            Target::Entity(_) => {
                // Keep the proposal's original field set visible even if another
                // writer changed a value or edited an unrelated field.
                let mut changes = entity(&proposal.base, &proposal.proposed);
                let mut latest = entity(&proposal.base, &current);
                latest.fields.retain(|f| changes.fields.iter().any(|change| change.key == f.key));
                if changes.hunks.is_empty() {
                    latest.hunks.clear();
                }
                if !latest.is_empty() {
                    let mut proposed = entity(&current, &proposal.proposed);
                    proposed.fields.retain(|f| changes.fields.iter().any(|change| change.key == f.key));
                    changes.fields = proposed.fields;
                    changes.hunks = proposed.hunks;
                    changes.skipped_after = proposed.skipped_after;
                    changes.since_filing = Some(Box::new(latest));
                }
                changes
            },
            Target::DeleteTravel(_) | Target::EntityType(_) | Target::Field { .. } | Target::FieldValue { .. } | Target::View(_) => lines(&current, &proposal.proposed),
            Target::Event(_) => {
                if proposal.proposed.trim_start().starts_with("---") {
                    entity(&current, &proposal.proposed)
                } else {
                    record(&current, &proposal.proposed)
                }
            }
            Target::Fact(_) | Target::Thread(_) => record(&current, &proposal.proposed),
        }
    }
}

mod fields;
mod words;

use fields::{field_changes, fields_of, record_fields};

pub use fields::value_text;
pub use words::words;

#[cfg(test)]
mod tests;
