//! High-precision narrative tense consistency checks, run on Harper's parsed
//! `Document` reusing its Brill POS tagger, chunker and dictionary verb forms.
//!
//! Excluded ranges (dialogue quotes, italics when thoughts use italics,
//! blockquotes, headings, footnotes, code and Pandoc fenced divs) are computed
//! by `tokens::excluded_tense_ranges` so dialogue tags outside quotes stay
//! checked while quoted speech and internal thoughts are skipped.

use std::ops::Range;

use harper_core::linting::{Lint, LintKind};
use harper_core::{DictWordMetadata, Document, Span, Token, TokenKind};

use crate::manifest::NarrativeTense;

/// Rule name reported in `Diagnostic::rule` and used by per-occurrence ignore.
pub const TENSE_RULE: &str = "TenseConsistency";

/// Verbs whose simple past and lemma forms are identical (never flag as
/// present tense in `I/we/they/you + verb`).
const INVARIANT_VERBS: &[&str] = &[
    "bet", "bid", "burst", "cast", "cost", "cut", "fit", "hit", "hurt", "let", "put", "quit",
    "read", "rid", "set", "shed", "shut", "slit", "split", "spread", "thrust", "upset", "wed",
    "wet",
];

/// Auxiliaries/modals/negations after which a following base verb (`have`,
/// `do`, `go`, ...) is non-finite and therefore valid in past-tense narration.
const AUX_OR_MODAL: &[&str] = &[
    "can", "cannot", "can't", "could", "couldn't", "will", "won't", "would", "wouldn't", "shall",
    "shan't", "should", "shouldn't", "may", "might", "must", "mustn't", "did", "didn't", "do",
    "don't", "does", "doesn't", "had", "hadn't", "was", "wasn't", "were", "weren't", "ought",
    "need", "needn't", "dare", "daren't",
];

/// Unambiguous finite present auxiliaries and copulas (never valid as finite
/// narrative verbs in past-tense prose).
const PRESENT_AUX: &[&str] = &[
    "is", "am", "are", "has", "have", "does", "do", "isn't", "aren't", "hasn't", "haven't",
    "doesn't", "don't", "i'm", "you're", "we're", "they're", "i've", "you've", "we've", "they've",
    "he's", "she's", "it's",
];

/// Verbs that can take a bare infinitive after an object ("watched him run").
const PERCEPTION_OR_CAUSATIVE: &[&str] = &[
    "watch", "watched", "see", "saw", "seen", "hear", "heard", "feel", "felt", "make", "made",
    "let", "help", "helped", "notice", "noticed", "listen", "listened",
];

/// Unambiguous past-tense dialogue tag verbs checked in present-tense novels.
const PAST_DIALOGUE_TAGS: &[&str] = &[
    "said", "asked", "replied", "answered", "whispered", "muttered", "murmured", "shouted",
    "yelled", "called", "cried", "sighed", "laughed", "snapped", "growled", "hissed", "added",
    "continued", "interrupted", "warned", "promised", "admitted", "agreed", "nodded", "shook",
    "shrugged", "retorted", "exclaimed", "demanded", "insisted", "explained", "groaned",
];

/// Run the tense consistency pass over `document`, returning `(rule, lint)`
/// pairs whose spans are absolute char offsets into `chars`.
pub(super) fn check_tense(
    document: &Document,
    chars: &[char],
    target: NarrativeTense,
    excluded: &[Range<usize>],
) -> Vec<(String, Lint)> {
    match target {
        NarrativeTense::Past => check_past(document, chars, excluded),
        NarrativeTense::Present => check_present_tags(document, chars, excluded),
        NarrativeTense::Mixed => Vec::new(),
    }
}

fn is_excluded(span: Span<char>, excluded: &[Range<usize>]) -> bool {
    let idx = excluded.partition_point(|r| r.end <= span.start);
    excluded.get(idx).is_some_and(|r| r.start < span.end && r.end > span.start)
}

fn lower_word(token: &Token, chars: &[char]) -> String {
    token.span.get_content_string(chars).replace('’', "'").to_ascii_lowercase()
}

fn is_sentence_end(token: &Token, chars: &[char]) -> bool {
    matches!(token.kind, TokenKind::ParagraphBreak | TokenKind::HeadingStart)
        || (matches!(token.kind, TokenKind::Punctuation(_))
            && matches!(token.span.get_content_string(chars).as_str(), "." | "!" | "?" | "…"))
}

fn is_pos_verb(meta: &DictWordMetadata) -> bool {
    meta.pos_tag.is_some_and(|p| format!("{p:?}") == "VERB")
}

fn check_past(document: &Document, chars: &[char], excluded: &[Range<usize>]) -> Vec<(String, Lint)> {
    let mut out = Vec::new();
    let mut prev_word = String::new();
    let mut after_to = false;
    let mut after_aux = false;
    let mut perception_countdown = 0usize;

    for token in document.tokens() {
        if is_sentence_end(token, chars) {
            prev_word.clear();
            after_to = false;
            after_aux = false;
            perception_countdown = 0;
            continue;
        }
        if matches!(token.kind, TokenKind::Space(_) | TokenKind::Newline(_)) {
            continue;
        }
        if is_excluded(token.span, excluded) {
            prev_word.clear();
            after_to = false;
            after_aux = false;
            perception_countdown = 0;
            continue;
        }
        let TokenKind::Word(Some(meta)) = &token.kind else {
            continue;
        };
        let word = lower_word(token, chars);

        // 1. Unambiguous finite present auxiliaries and copulas.
        if PRESENT_AUX.contains(&word.as_str()) {
            let non_finite = matches!(word.as_str(), "have" | "do") && (after_to || after_aux);
            if !non_finite {
                out.push(make_lint(
                    token.span,
                    format!("Present tense in past-tense narration (“{}”).", token.span.get_content_string(chars)),
                ));
            }
        }
        // 2. Unambiguous 3rd-person singular present verbs, or
        // 3. High-confidence I/we/they/you + finite lemma verb.
        else if (meta.is_verb_third_person_singular_present_form()
            && is_pos_verb(meta)
            && !meta.np_member.unwrap_or(false)
            && !after_to
            && !after_aux)
            || (matches!(prev_word.as_str(), "i" | "we" | "they" | "you")
                && meta.is_verb_lemma()
                && is_pos_verb(meta)
                && !meta.is_verb_past_form()
                && !meta.is_verb_simple_past_form()
                && !meta.is_verb_past_participle_form()
                && !INVARIANT_VERBS.contains(&word.as_str())
                && !after_to
                && !after_aux
                && perception_countdown == 0)
        {
            out.push(make_lint(
                token.span,
                format!("Present tense in past-tense narration (“{}”).", token.span.get_content_string(chars)),
            ));
        }

        // Update context for the next word.
        after_to = word == "to";
        after_aux = AUX_OR_MODAL.contains(&word.as_str());
        if PERCEPTION_OR_CAUSATIVE.contains(&word.as_str()) {
            perception_countdown = 4;
        } else {
            perception_countdown = perception_countdown.saturating_sub(1);
        }
        prev_word = word;
    }

    out
}

/// Conservative check for present-tense narration: flag unambiguous
/// past-tense dialogue tags immediately after a closing quote.
fn check_present_tags(document: &Document, chars: &[char], excluded: &[Range<usize>]) -> Vec<(String, Lint)> {
    let mut out = Vec::new();
    let mut after_quote_countdown = 0usize;
    let mut was_excluded = false;

    for token in document.tokens() {
        if is_sentence_end(token, chars) {
            after_quote_countdown = 0;
            was_excluded = false;
            continue;
        }
        if matches!(token.kind, TokenKind::Space(_) | TokenKind::Newline(_)) {
            continue;
        }
        if is_excluded(token.span, excluded) {
            was_excluded = true;
            after_quote_countdown = 0;
            continue;
        }
        if was_excluded {
            was_excluded = false;
            after_quote_countdown = 4;
        }
        if after_quote_countdown > 0 {
            if let TokenKind::Word(_) = &token.kind {
                let word = lower_word(token, chars);
                if PAST_DIALOGUE_TAGS.contains(&word.as_str()) {
                    out.push(make_lint(
                        token.span,
                        format!(
                            "Past-tense dialogue tag in present-tense narration (“{}”).",
                            token.span.get_content_string(chars)
                        ),
                    ));
                    after_quote_countdown = 0;
                    continue;
                }
            }
            after_quote_countdown = after_quote_countdown.saturating_sub(1);
        }
    }

    out
}

fn make_lint(span: Span<char>, message: String) -> (String, Lint) {
    (
        TENSE_RULE.to_owned(),
        Lint {
            span,
            lint_kind: LintKind::Style,
            suggestions: Vec::new(),
            message,
            priority: 64,
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::language::Checker;
    use crate::manifest::{LanguageSettings, QuoteStyle, StyleSettings, ThoughtStyle};

    fn tense_hits(text: &str, tense: NarrativeTense, quotes: QuoteStyle, thoughts: ThoughtStyle) -> Vec<String> {
        let style = StyleSettings {
            tense: Some(tense),
            quotes: Some(quotes),
            thoughts: Some(thoughts),
            ..StyleSettings::default()
        };
        let checker = Checker::new_with_style(&LanguageSettings::default(), &style, std::iter::empty());
        checker
            .check(text)
            .into_iter()
            .filter(|d| d.rule == TENSE_RULE)
            .map(|d| text.get(d.range).unwrap_or("").to_owned())
            .collect()
    }

    #[test]
    fn past_narration_flags_present_and_skips_quotes_italics_blockquotes() {
        let text = "She walked home. She says nothing.\n\n\
                    “I am ready and I know it,” she says.\n\n\
                    *I am sure this is wrong.* She was cold.\n\n\
                    > The river runs south and is wide.\n\n\
                    She could have gone, and wanted to leave. They put the boxes down.";
        let hits = tense_hits(text, NarrativeTense::Past, QuoteStyle::Double, ThoughtStyle::Italics);
        assert_eq!(hits, vec!["says", "says"], "got {hits:?}");
    }

    #[test]
    fn past_narration_respects_single_quotes_and_plain_thoughts() {
        let text = "‘I am fine, don’t worry,’ she says. *She is afraid.*";
        let hits = tense_hits(text, NarrativeTense::Past, QuoteStyle::Single, ThoughtStyle::Plain);
        assert_eq!(hits, vec!["says", "is"], "got {hits:?}");
    }

    #[test]
    fn present_narration_flags_past_dialogue_tags_only() {
        let text = "She enters the room where her brother died.\n\n\
                    “Wait for me,” she said.";
        let hits = tense_hits(text, NarrativeTense::Present, QuoteStyle::Double, ThoughtStyle::Italics);
        assert_eq!(hits, vec!["said"], "got {hits:?}");
    }
}
