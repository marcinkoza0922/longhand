//! The checker's dictionary: the Codex's names as proper nouns, and the
//! project's own words, added beside Harper's curated dictionary.

use harper_core::spell::{Dictionary, MutableDictionary};
use harper_core::{DialectFlags, DictWordMetadata, NounData};

/// The words of a name or phrase: runs of letters, digits and apostrophes.
pub(super) fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !(c.is_alphanumeric() || c == '\'' || c == '’')).filter(|w| !w.is_empty())
}

pub(super) fn strip_possessive(word: &str) -> &str {
    word.strip_suffix("'s").unwrap_or(word)
}

pub(super) fn proper_noun() -> DictWordMetadata {
    DictWordMetadata {
        noun: Some(NounData { is_proper: Some(true), is_singular: Some(true), ..Default::default() }),
        ..Default::default()
    }
}

/// Whether Harper's curated dictionary already recognizes `word` (exact or
/// lowercased, after curly-apostrophe normalization) across every dialect.
pub(super) fn is_curated_word(curated: &impl Dictionary, word: &str) -> bool {
    let word = word.replace('’', "'");
    let chars: Vec<char> = word.chars().collect();
    if curated.get_word_metadata_exact(&chars).is_some_and(|m| m.dialects.is_empty()) {
        return true;
    }
    let lower: Vec<char> = word.to_lowercase().chars().collect();
    curated.get_word_metadata_exact(&lower).is_some_and(|m| m.dialects.is_empty())
}

/// Add `word` and its possessive to `dict`, in every dialect, unless
/// Harper's dictionary already has that exact spelling in every dialect
/// (adding it would only blur the word's metadata). Harper takes the union
/// of the dialects in both, so a word it knows as British only ("colour")
/// becomes right in American too.
pub(super) fn add_word(dict: &mut MutableDictionary, curated: &impl Dictionary, word: &str, mut meta: DictWordMetadata) {
    let known = |word: &str| {
        let chars: Vec<char> = word.chars().collect();
        curated.get_word_metadata_exact(&chars).is_some_and(|m| m.dialects.is_empty())
    };
    meta.dialects = DialectFlags::all();
    let word = word.replace('’', "'");
    if !known(&word) {
        dict.append_word_str(&word, meta.clone());
    }
    if !word.ends_with("'s") {
        let possessive = format!("{word}'s");
        if !known(&possessive) {
            if let Some(noun) = &mut meta.noun {
                noun.is_possessive = Some(true);
            }
            dict.append_word_str(&possessive, meta);
        }
    }
}
