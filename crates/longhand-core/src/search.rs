//! Find and replace across the novel (`docs/design/editor/find-replace.md`).
//!
//! - [`Query`]: the pattern and its [`Options`] (match case, whole word,
//!   regular expression, matching case in replacements).
//! - [`Corpus`]: the documents a [`Scope`] covers, in its order. The app
//!   puts open documents' unsaved text in before searching.
//! - [`search`]: the matches, grouped by document, each with the line
//!   around it ([`Snippet`]).
//! - [`plan`] and [`plan_doc`]: the [`Replacement`]s that replacing every
//!   match makes; [`Project::replace_text`](crate::Project::replace_text)
//!   applies them to a document that isn't open, moving its annotations as
//!   an edit in the app would.
//!
//! What is searched is the text the writer wrote, Markdown markers
//! included (`*very*` is found by `very` and by `*very*`), never a scene's
//! frontmatter or its annotations.

use std::ops::Range;

mod corpus;
mod query;
#[cfg(test)]
mod tests;

pub use corpus::{Corpus, Doc, DocRef, Field, Scope, SearchIn, WebField, WebPart};
pub use query::{Options, Query, QueryError, matching_case};

/// Most matches a search lists. Replacing all still replaces every match.
pub const MAX_HITS: usize = 5_000;

/// Characters of the line kept before a match in a [`Snippet`].
const BEFORE_CHARS: usize = 40;
/// Characters kept after it.
const AFTER_CHARS: usize = 100;

/// One match.
#[derive(Debug, Clone, PartialEq)]
pub struct Hit {
    pub field: Field,
    /// Bytes of the field's text.
    pub range: Range<usize>,
    pub snippet: Snippet,
}

/// The line a match is on, cut around it, on one line: `…` where cut.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Snippet {
    pub before: String,
    pub matched: String,
    pub after: String,
}

/// A document's matches.
#[derive(Debug, Clone, PartialEq)]
pub struct DocHits {
    /// One snapshot per listed bookmark, shared by all its matches.
    pub web_fields: Vec<(Field, String)>,
    pub doc: DocRef,
    pub title: String,
    pub group: String,
    pub hits: Vec<Hit>,
}

/// What a search found.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Results {
    /// Documents with matches, in the scope's order; at most [`MAX_HITS`]
    /// matches in all.
    pub docs: Vec<DocHits>,
    /// Every match, listed or not.
    pub total: usize,
    /// Documents with a match, listed or not.
    pub total_docs: usize,
}

impl Results {
    /// How many matches are listed.
    pub fn listed(&self) -> usize {
        self.docs.iter().map(|d| d.hits.len()).sum()
    }

    /// The listed match at a flat index (documents in order, then their
    /// matches), with its document.
    pub fn hit(&self, index: usize) -> Option<(&DocHits, &Hit)> {
        let mut rest = index;
        for doc in &self.docs {
            match doc.hits.get(rest) {
                Some(hit) => return Some((doc, hit)),
                None => rest -= doc.hits.len(),
            }
        }
        None
    }
}

/// Every match of `query` in `corpus`.
pub fn search(corpus: &Corpus, query: &Query) -> Results {
    let mut results = Results::default();
    let mut listed = 0;
    for doc in &corpus.docs {
        let mut hits = Vec::new();
        let mut found = 0;
        for (field, text) in &doc.fields {
            let ranges = field.matches(query, text);
            found += ranges.len();
            for range in ranges {
                if listed >= MAX_HITS {
                    break;
                }
                listed += 1;
                hits.push(Hit { field: field.clone(), snippet: snippet(text, &range), range });
            }
        }
        if found == 0 {
            continue;
        }
        results.total += found;
        results.total_docs += 1;
        if !hits.is_empty() {
            results.docs.push(DocHits {
                web_fields: doc.web_fields().cloned().collect(),
                doc: doc.target.clone(),
                title: doc.title.clone(),
                group: doc.group.clone(),
                hits,
            });
        }
    }
    results
}

/// A change replacing one match: `range` of `field`'s text, which must
/// still be `found`, becomes `with`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Replacement {
    pub field: Field,
    pub range: Range<usize>,
    pub found: String,
    pub with: String,
}

pub const PROTECTED: &str = "Replace skips source details and saved excerpts. Repair damaged web reference blocks by hand.";

impl Field {
    pub fn matches(&self, query: &Query, text: &str) -> Vec<Range<usize>> {
        if matches!(self, Self::Web(_)) {
            query.find_plain(text)
        } else {
            query.find(text)
        }
    }
}

impl Doc {
    pub fn protected(&self, field: &Field, range: &Range<usize>) -> bool {
        matches!(field, Field::Web(_)) || *field == Field::Prose && range.start < self.protected_end
    }

    pub fn replacement(&self, field: &Field, range: Range<usize>, query: &Query, with: &str) -> Option<Replacement> {
        let text = self.text(field)?;
        self.edit(field, text, range, query, with, &crate::draft::markers(text))
    }

    fn edit(&self, field: &Field, text: &str, range: Range<usize>, query: &Query, with: &str, markers: &[Range<usize>]) -> Option<Replacement> {
        if self.protected(field, &range) {
            return None;
        }
        let with = query.replacement(text, &range, with);
        let (range, with) = if markers.iter().any(|m| m.start >= range.start && m.end <= range.end) {
            let edit = crate::format::prose::replace(text, range, &with, None);
            (edit.range, edit.text)
        } else {
            (range, with)
        };
        if self.protected(field, &range) {
            return None;
        }
        Some(Replacement { field: field.clone(), found: text.get(range.clone())?.to_owned(), range, with })
    }

    /// Check the whole batch before saving, renaming or touching an editor.
    pub fn check_page_edits(&self, edits: &[Replacement]) -> Result<(), String> {
        for edit in edits {
            if self.protected(&edit.field, &edit.range) {
                return Err(PROTECTED.into());
            }
            if self.text(&edit.field).is_none() {
                return Err("This page has no such field.".into());
            }
        }
        for (field, text) in &self.fields {
            let changes: Vec<_> = edits.iter().filter(|edit| edit.field == *field).collect();
            if !changes.is_empty() {
                apply(&mut text.clone(), &changes)?;
            }
        }
        Ok(())
    }
}

/// The replacements that replace every match in `doc` with `with`.
pub fn plan_doc(doc: &Doc, query: &Query, with: &str) -> Vec<Replacement> {
    plan_matches(doc, query, with).0
}

/// Include the number of protected matches even when none can be edited.
pub fn plan_matches(doc: &Doc, query: &Query, with: &str) -> (Vec<Replacement>, usize) {
    let mut out = Vec::new();
    let mut protected = 0;
    for (field, text) in &doc.fields {
        if matches!(doc.target, DocRef::Scene(_)) && !matches!(field, Field::Prose | Field::Title) {
            continue;
        }
        if matches!(doc.target, DocRef::Section(_)) && field != &Field::Title {
            continue;
        }
        let ranges = field.matches(query, text);
        if matches!(field, Field::Web(_)) {
            protected += ranges.len();
            continue;
        }
        let markers = crate::draft::markers(text);
        for range in ranges {
            if let Some(edit) = doc.edit(field, text, range, query, with, &markers) {
                out.push(edit);
            } else {
                protected += 1;
            }
        }
    }
    (out, protected)
}

/// The replacements that replace every match in `corpus` with `with`, by
/// document (those with matches only), not limited to [`MAX_HITS`].
pub fn plan(corpus: &Corpus, query: &Query, with: &str) -> Vec<(DocRef, Vec<Replacement>)> {
    corpus
        .docs
        .iter()
        .map(|doc| (doc.target.clone(), plan_doc(doc, query, with)))
        .filter(|(_, edits)| !edits.is_empty())
        .collect()
}

/// Apply replacements to one text: every `found` must still be there, and
/// they mustn't overlap. Returns the edits made, last first, as `(range of
/// the text before that edit, new text)`, so a caller can move what's
/// anchored to the text (annotations) one edit at a time.
pub fn apply(text: &mut String, edits: &[&Replacement]) -> Result<Vec<(Range<usize>, String)>, String> {
    let mut ordered: Vec<&&Replacement> = edits.iter().collect();
    ordered.sort_by_key(|e| std::cmp::Reverse(e.range.start));
    // Check them all against the text as it is before changing anything.
    for edit in &ordered {
        if text.get(edit.range.clone()) != Some(edit.found.as_str()) {
            return Err(format!("the text changed since the search (“{}” is no longer there)", edit.found));
        }
    }
    if ordered.windows(2).any(|pair| matches!(pair, [later, earlier] if earlier.range.end > later.range.start)) {
        return Err("two replacements overlap".into());
    }
    let mut done = Vec::with_capacity(ordered.len());
    for edit in ordered {
        text.replace_range(edit.range.clone(), &edit.with);
        done.push((edit.range.clone(), edit.with.clone()));
    }
    Ok(done)
}

/// The line around `range` of `text`, cut to [`BEFORE_CHARS`] before the
/// match and [`AFTER_CHARS`] after, whitespace runs made single spaces.
pub(crate) fn snippet(text: &str, range: &Range<usize>) -> Snippet {
    let (Some(before), Some(matched), Some(after)) =
        (text.get(..range.start), text.get(range.clone()), text.get(range.end..))
    else {
        return Snippet::default();
    };
    let line_start = before.rfind('\n').map_or(0, |i| i + 1);
    let before = before.get(line_start..).unwrap_or_default().trim_start();
    let after = after.split('\n').next().unwrap_or_default();
    let cut_before = before.chars().count() > BEFORE_CHARS;
    let kept: String = before.chars().rev().take(BEFORE_CHARS).collect::<Vec<_>>().into_iter().rev().collect();
    let cut_after = after.chars().count() > AFTER_CHARS;
    let kept_after: String = after.chars().take(AFTER_CHARS).collect();
    Snippet {
        before: format!("{}{}", if cut_before { "…" } else { "" }, one_line(&kept)),
        matched: one_line(matched),
        after: format!("{}{}", one_line(kept_after.trim_end()), if cut_after { "…" } else { "" }),
    }
}

/// Whitespace runs (line breaks included) as single spaces, keeping the
/// ends' spaces as one.
fn one_line(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut space = false;
    for c in text.chars() {
        if c.is_whitespace() {
            if !space {
                out.push(' ');
            }
            space = true;
        } else {
            out.push(c);
            space = false;
        }
    }
    out
}
