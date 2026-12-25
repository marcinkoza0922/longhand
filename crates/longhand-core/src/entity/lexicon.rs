//! Structured lexicon entries for Language Codex types.
//!
//! Each Language entry can store a `lexicon` (`FieldKind::Lexicon`) table of
//! words and multi-word idioms (`term`, `forms`, `kind`, `meaning`). Unknown
//! words in `term` and `forms` feed automatically into Harper's spell checker
//! without auto-linking in prose.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// Default field key for a language's vocabulary and phrases table.
pub const LEXICON_KEY: &str = "lexicon";

/// One entry in a language's lexicon (a single word or a multi-word idiom/phrase).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LexiconEntry {
    /// Canonical word or phrase (e.g. `"beltalowda"`, `"by the Ash"`, `"darin"`).
    pub term: String,
    /// Optional inflections, plurals, or alternate spellings (e.g. `["darini"]`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub forms: Vec<String>,
    /// Optional category tag (e.g. `"word"`, `"slang"`, `"idiom"`, `"curse"`,
    /// `"greeting"`, `"title"`). Free text so writers can extend it.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub kind: String,
    /// Translation, figurative meaning, or usage/register notes.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub meaning: String,
}

impl LexiconEntry {
    /// Construct a new lexicon entry.
    pub fn new(
        term: impl Into<String>,
        forms: Vec<String>,
        kind: impl Into<String>,
        meaning: impl Into<String>,
    ) -> Self {
        Self {
            term: term.into(),
            forms,
            kind: kind.into(),
            meaning: meaning.into(),
        }
    }

    /// Return a normalized copy with trimmed fields and blank/duplicate forms
    /// dropped (case-exact, including duplicates of `term`). Returns `None` if
    /// `term` is empty.
    pub fn cleaned(&self) -> Option<Self> {
        let term = self.term.trim();
        if term.is_empty() {
            return None;
        }
        let kind = self.kind.trim().to_owned();
        let meaning = self.meaning.trim().to_owned();
        let mut seen = HashSet::new();
        seen.insert(term.to_owned());
        let mut forms = Vec::new();
        for form in &self.forms {
            let trimmed = form.trim();
            if !trimmed.is_empty() && seen.insert(trimmed.to_owned()) {
                forms.push(trimmed.to_owned());
            }
        }
        Some(Self {
            term: term.to_owned(),
            forms,
            kind,
            meaning,
        })
    }
}

/// Parse a `FieldKind::Lexicon` JSON array into cleaned lexicon entries.
///
/// Accepts objects matching [`LexiconEntry`] or shorthand strings (converted
/// to `LexiconEntry { term, ..Default::default() }`). Drops blank terms and
/// deduplicates exact duplicate `term` strings (preserving order, first wins).
pub fn parse_lexicon(value: &Value) -> Result<Vec<LexiconEntry>, String> {
    let Value::Array(items) = value else {
        return Err("lexicon must be a list of entries".into());
    };
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for item in items {
        let entry = match item {
            Value::String(s) => LexiconEntry {
                term: s.clone(),
                ..Default::default()
            },
            Value::Object(obj) => {
                let term = match obj.get("term") {
                    Some(Value::String(s)) => s.clone(),
                    Some(_) => return Err("each lexicon entry `term` must be a string".into()),
                    None => String::new(),
                };
                let forms = match obj.get("forms") {
                    None | Some(Value::Null) => Vec::new(),
                    Some(Value::String(s)) => vec![s.clone()],
                    Some(Value::Array(arr)) => {
                        let mut list = Vec::with_capacity(arr.len());
                        for f in arr {
                            let Some(s) = f.as_str() else {
                                return Err("each lexicon entry form must be a string".into());
                            };
                            list.push(s.to_owned());
                        }
                        list
                    }
                    Some(_) => return Err("lexicon entry `forms` must be a list of strings".into()),
                };
                let kind = match obj.get("kind") {
                    None | Some(Value::Null) => String::new(),
                    Some(Value::String(s)) => s.clone(),
                    Some(_) => return Err("lexicon entry `kind` must be a string".into()),
                };
                let meaning = match obj.get("meaning") {
                    None | Some(Value::Null) => String::new(),
                    Some(Value::String(s)) => s.clone(),
                    Some(_) => return Err("lexicon entry `meaning` must be a string".into()),
                };
                LexiconEntry { term, forms, kind, meaning }
            }
            Value::Null | Value::Bool(_) | Value::Number(_) | Value::Array(_) => {
                return Err("each lexicon entry must be a string or { term, forms, kind, meaning } object".into());
            }
        };
        if let Some(clean) = entry.cleaned()
            && seen.insert(clean.term.clone())
        {
            out.push(clean);
        }
    }
    Ok(out)
}

/// Serialize lexicon entries to frontmatter JSON, returning `None` when empty
/// so the key is omitted cleanly.
pub fn lexicon_to_json(entries: &[LexiconEntry]) -> Option<Value> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for entry in entries {
        let Some(clean) = entry.cleaned() else { continue };
        if !seen.insert(clean.term.clone()) {
            continue;
        }
        let mut obj = serde_json::Map::new();
        obj.insert("term".into(), json!(clean.term));
        if !clean.forms.is_empty() {
            obj.insert("forms".into(), json!(clean.forms));
        }
        if !clean.kind.is_empty() {
            obj.insert("kind".into(), json!(clean.kind));
        }
        if !clean.meaning.is_empty() {
            obj.insert("meaning".into(), json!(clean.meaning));
        }
        out.push(Value::Object(obj));
    }
    (!out.is_empty()).then_some(Value::Array(out))
}

/// Yield every canonical term and alternate form for spell-checker ingestion.
pub fn lexicon_spell_terms(entries: &[LexiconEntry]) -> impl Iterator<Item = &str> {
    entries
        .iter()
        .flat_map(|e| std::iter::once(e.term.as_str()).chain(e.forms.iter().map(String::as_str)))
}

/// Join non-empty `term`, `forms` and `meaning` text for search indexing.
pub fn lexicon_summary_text(entries: &[LexiconEntry]) -> String {
    let mut parts = Vec::new();
    for entry in entries {
        let term = entry.term.trim();
        if !term.is_empty() {
            parts.push(term);
        }
        for form in &entry.forms {
            let trimmed = form.trim();
            if !trimmed.is_empty() {
                parts.push(trimmed);
            }
        }
        let meaning = entry.meaning.trim();
        if !meaning.is_empty() {
            parts.push(meaning);
        }
    }
    parts.join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_and_serialize_lexicon_handles_shorthand_cleaning_and_dupes() {
        let raw = json!([
            "beltalowda",
            {
                "term": " darin ",
                "forms": ["darini", "", "darin", "darini", " darina "],
                "kind": " word ",
                "meaning": " hearth-guard; sworn watchman "
            },
            { "term": "   ", "meaning": "ignored" },
            { "term": "darin", "meaning": "duplicate term dropped" },
            { "term": "by the Ash", "kind": "curse", "meaning": "mild oath" }
        ]);
        let parsed = parse_lexicon(&raw).unwrap();
        assert_eq!(parsed.len(), 3);
        assert_eq!(parsed[0], LexiconEntry::new("beltalowda", Vec::new(), "", ""));
        assert_eq!(
            parsed[1],
            LexiconEntry::new(
                "darin",
                vec!["darini".into(), "darina".into()],
                "word",
                "hearth-guard; sworn watchman",
            )
        );
        assert_eq!(parsed[2], LexiconEntry::new("by the Ash", Vec::new(), "curse", "mild oath"));

        let spell: Vec<&str> = lexicon_spell_terms(&parsed).collect();
        assert_eq!(spell, vec!["beltalowda", "darin", "darini", "darina", "by the Ash"]);
        assert_eq!(
            lexicon_summary_text(&parsed),
            "beltalowda darin darini darina hearth-guard; sworn watchman by the Ash mild oath"
        );

        let serialized = lexicon_to_json(&parsed).expect("non-empty");
        assert_eq!(parse_lexicon(&serialized).unwrap(), parsed);
        assert!(lexicon_to_json(&[]).is_none());
        assert!(lexicon_to_json(&[LexiconEntry::new("  ", Vec::new(), "", "")]).is_none());
    }

    #[test]
    fn parse_lexicon_rejects_non_array_and_bad_entries() {
        assert!(parse_lexicon(&json!("darin")).is_err());
        assert!(parse_lexicon(&json!({})).is_err());
        assert!(parse_lexicon(&json!([42])).is_err());
        assert!(parse_lexicon(&json!([{ "term": 123 }])).is_err());
        assert!(parse_lexicon(&json!([{ "term": "darin", "forms": [123] }])).is_err());
        assert!(parse_lexicon(&json!([{ "term": "darin", "forms": 123 }])).is_err());
    }
}
