//! Spelling and grammar, from Harper (`harper-core`), for prose written in
//! Longhand's Markdown dialect (`docs/design/editor/language-tools.md`).
//!
//! A [`Checker`] is built once per project from its [`LanguageSettings`]
//! and the Codex's names (which are always spelled right), and is cheap to
//! share across threads: the app checks on a background thread.
//!
//! [`Checker::check`] lints only the prose: Markdown syntax, footnote
//! definitions and entity names are skipped. Ranges are byte offsets into
//! the Markdown source, on char boundaries.
//!
//! Harper's own Markdown parser isn't used: it enables every pulldown-cmark
//! extension (math, wikilinks, …), lints footnote definitions and knows
//! nothing of Pandoc's fenced divs and bracketed spans. `tokenize` walks
//! the source with the same pulldown-cmark options as [`crate::markdown`]
//! and hands only the prose to Harper's plain-English tokenizer.
//!
//! Harper takes about 100 µs a word, so a checker remembers each
//! paragraph's lints: after an edit, only changed paragraphs are checked
//! again (a few milliseconds for a long document).

use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::sync::{Arc, Mutex};

use harper_core::linting::{Lint, LintGroup};
use harper_core::spell::{Dictionary, FstDictionary, MergedDictionary, MutableDictionary};
use harper_core::{CharStringExt, Dialect, DictWordMetadata, Document, Lrc, Span, Token, TokenKind};

use crate::manifest::{LanguageSettings, NarrativeTense, QuoteStyle, StyleSettings, ThoughtStyle};

/// Harper rules off by default because they misfire on fiction: deliberate
/// fragments, dialogue, stylistic repetition. Names as Harper spells them.
///
/// Chosen by checking the test prose in `language/*.md` and four novels from
/// Project Gutenberg (`examples/check.rs --count`, then `--only RULE`).
pub const DEFAULT_DISABLED_RULES: &[&str] = &[
    // Characters swear; tone isn't the checker's business.
    "AvoidCurses",
    // Wants a comma after "Meanwhile", "Besides": a choice fiction often skips.
    "DiscourseMarkers",
    // Flags "re-entered", "over-wound", and prepositions: "under cover of".
    "DisjointPrefixes",
    // "--" stands for an em dash in manuscripts, not an en dash.
    "Dashes",
    // "...." (a period and an ellipsis) is standard.
    "EllipsisLength",
    // Wants "excellent" for "very good", in dialogue too.
    "Excellent",
    // Long sentences are a literary choice.
    "LongSentences",
    // Flags "a liking", "an affection", "a pinching, frosty morning".
    "MassNouns",
    // Flags "I am sure", "his sisters were fine women".
    "MissingPreposition",
    // Fires on vocatives ("Harry, run and catch him") and appositives
    // ("breathing, slow and even, at the tiller"); a style choice anyway.
    "OxfordComma",
    // Flags "you two gentlemen", "an eye upon you day and night".
    "PossessiveYour",
    // Flags dialect in dialogue ("We was") and long subjects ("my reasons
    // for believing it are").
    "PronounInflectionBe",
    // Flags irregular past tenses after a pronoun: "he swore", "she flung".
    "PronounVerbAgreement",
    // Flags "quite" everywhere: "quite early", "quite a while".
    "QuiteQuiet",
    // "He said that that was fine" is grammatical.
    "RedundantThat",
    // Speech running over several paragraphs leaves all but the last open.
    "UnclosedQuotes",
    // "..." or "…" is typography: the editor's autocorrect (`autocorrect`)
    // types "…" for "...", and a writer who turned it off chose "...".
    "UseEllipsisCharacter",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash,serde::Serialize,serde::Deserialize)]
pub enum DiagnosticKind {
    Spelling,
    Grammar,
    Punctuation,
    Style,
    /// Anything else Harper reports.
    Other,
}

/// One way to fix a diagnostic: replace `range` with `text`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fix {
    /// Byte range in the Markdown source; often the diagnostic's own range.
    pub range: Range<usize>,
    pub text: String,
    /// How the fix reads in a menu: "Replace with “its”", "Remove".
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    /// Byte range in the Markdown source.
    pub range: Range<usize>,
    pub kind: DiagnosticKind,
    /// The Harper rule that reported it, for `disabled_rules`.
    pub rule: String,
    pub message: String,
    /// Best first; may be empty.
    pub fixes: Vec<Fix>,
}

/// Checks prose with Harper. Build one with [`Checker::new`]; rebuild it
/// when the settings, the Codex's names, or Language lexicons change.
pub struct Checker {
    dictionary: Arc<MergedDictionary>,
    /// Harper's linters take `&mut self` (they cache), and so does our
    /// cache: checks with the same checker run one at a time.
    state: Mutex<State>,
    /// Capitalized words of entity names; a diagnostic that covers only
    /// these is dropped.
    name_words: HashSet<String>,
    /// Lowercased non-curated words from Language lexicons; a diagnostic
    /// covering only these (possessives included) is dropped.
    lexicon_words: HashSet<String>,
    /// Specific `(rule, text)` diagnostics ignored by the writer.
    ignored: HashSet<(String, String)>,
    /// Optional narrative tense check config: `(target, quote_style, thoughts)`.
    tense: Option<(NarrativeTense, QuoteStyle, ThoughtStyle)>,
    /// Rule names and the dialect from the settings that Harper doesn't know.
    unknown_settings: Vec<String>,
}

struct State {
    linter: LintGroup,
    /// Lints of every paragraph checked lately, by its text and tokens.
    /// Harper's rules don't look past a paragraph, so after an edit only
    /// the paragraphs that changed are checked again.
    paragraphs: HashMap<ParagraphKey, CachedParagraph>,
    /// Checks so far, to drop the paragraphs least recently seen.
    checks: u64,
}

/// A paragraph's text and how [`tokenize`] split it (positions relative to
/// the paragraph, and which tokens aren't prose).
#[derive(Clone, PartialEq, Eq, Hash)]
struct ParagraphKey {
    text: Box<str>,
    tokens: Box<[u8]>,
}

struct CachedParagraph {
    /// Rule and lint, with spans relative to the paragraph.
    lints: Vec<(String, Lint)>,
    last_check: u64,
}

/// How many paragraphs the cache keeps: a long novel's worth.
const CACHED_PARAGRAPHS: usize = 20_000;

/// Dictionary inputs shared by all manuscript styles in a project.
#[derive(PartialEq, Eq)]
pub struct Profile {
    pub(crate) settings: LanguageSettings,
    pub(crate) names: Vec<String>,
    pub(crate) lexicon: Vec<String>,
}

impl Profile {
    pub fn builder(self, style: StyleSettings) -> impl FnOnce() -> Checker + Send + 'static {
        move || self.build(&style)
    }

    pub fn build(&self, style: &StyleSettings) -> Checker {
        Checker::new_with_style_and_lexicon(
            &self.settings, style,
            self.names.iter().map(String::as_str), self.lexicon.iter().map(String::as_str),
        )
    }
}

impl Checker {
    /// Prepare the shared dictionary on a worker during window creation.
    /// Subsequent checkers reuse the same process-wide dictionary.
    pub fn warm_dictionary() {
        drop(FstDictionary::curated());
    }

    /// A checker that accepts `settings.dictionary` and every word of
    /// `names` (entity names and aliases) as correctly spelled.
    pub fn new<'a>(settings: &LanguageSettings, names: impl IntoIterator<Item = &'a str>) -> Self {
        Self::new_with_style(settings, &StyleSettings::default(), names)
    }

    /// Like [`Self::new`], but also configures narrative tense checking from
    /// the manuscript's effective [`StyleSettings`].
    pub fn new_with_style<'a>(
        settings: &LanguageSettings,
        style: &StyleSettings,
        names: impl IntoIterator<Item = &'a str>,
    ) -> Self {
        Self::new_with_style_and_lexicon(settings, style, names, std::iter::empty())
    }

    /// Like [`Self::new_with_style`], but also ingests unknown words from
    /// Language Codex `lexicon` fields without weakening Harper's curated
    /// English dictionary entries.
    pub fn new_with_style_and_lexicon<'a>(
        settings: &LanguageSettings,
        style: &StyleSettings,
        names: impl IntoIterator<Item = &'a str>,
        lexicon: impl IntoIterator<Item = &'a str>,
    ) -> Self {
        let mut unknown_settings = Vec::new();
        let dialect = match settings.dialect.as_deref().map(str::to_ascii_lowercase).as_deref() {
            None | Some("american") => Dialect::American,
            Some("british") => Dialect::British,
            Some("canadian") => Dialect::Canadian,
            Some("australian") => Dialect::Australian,
            Some("indian") => Dialect::Indian,
            Some(_) => {
                unknown_settings.push(format!("dialect = {:?}", settings.dialect.as_deref().unwrap_or_default()));
                Dialect::American
            }
        };

        let curated = FstDictionary::curated();
        let mut project = MutableDictionary::new();
        let mut name_words = HashSet::new();
        let mut lexicon_words = HashSet::new();
        for word in &settings.dictionary {
            let word = word.trim();
            if !word.is_empty() {
                add_word(&mut project, &*curated, word, DictWordMetadata::default());
            }
        }
        for name in names {
            for word in words(name) {
                let capitalized = word.chars().next().is_some_and(char::is_uppercase);
                let meta = if capitalized { proper_noun() } else { DictWordMetadata::default() };
                add_word(&mut project, &*curated, word, meta);
                if capitalized {
                    name_words.insert(word.replace('’', "'"));
                }
            }
        }
        for phrase in lexicon {
            for word in words(phrase) {
                if dictionary::is_curated_word(&*curated, word) {
                    continue;
                }
                let capitalized = word.chars().next().is_some_and(char::is_uppercase);
                let meta = if capitalized {
                    proper_noun()
                } else {
                    DictWordMetadata {
                        noun: Some(harper_core::NounData { is_proper: Some(false), ..Default::default() }),
                        ..Default::default()
                    }
                };
                add_word(&mut project, &*curated, word, meta);
                lexicon_words.insert(word.replace('’', "'").to_lowercase());
            }
        }
        let mut dictionary = MergedDictionary::new();
        dictionary.add_dictionary(curated);
        dictionary.add_dictionary(Arc::new(project));
        let dictionary = Arc::new(dictionary);

        let mut linter = LintGroup::new_curated(dictionary.clone(), dialect);
        let mut set = |rule: &str, on: bool, unknown: &mut Vec<String>| {
            if linter.contains_key(rule) {
                linter.config.set_rule_enabled(rule, on);
            } else {
                unknown.push(rule.to_owned());
            }
        };
        for rule in DEFAULT_DISABLED_RULES {
            set(rule, false, &mut Vec::new());
        }
        for rule in &settings.enabled_rules {
            set(rule, true, &mut unknown_settings);
        }
        // An explicit "off" wins over "on".
        for rule in &settings.disabled_rules {
            set(rule, false, &mut unknown_settings);
        }

        let ignored: HashSet<(String, String)> = settings
            .ignored
            .iter()
            .filter(|i| !i.rule.trim().is_empty() && !i.text.is_empty())
            .map(|i| (i.rule.trim().to_owned(), i.text.clone()))
            .collect();

        let tense = if settings.check_tense && !settings.disabled_rules.iter().any(|rule|rule==TENSE_RULE) {
            match style.tense {
                Some(t @ (NarrativeTense::Past | NarrativeTense::Present)) => {
                    Some((t, style.effective_quotes(), style.effective_thoughts()))
                }
                None | Some(NarrativeTense::Mixed) => None,
            }
        } else {
            None
        };

        let state = State { linter, paragraphs: HashMap::new(), checks: 0 };
        Self { dictionary, state: Mutex::new(state), name_words, lexicon_words, ignored, tense, unknown_settings }
    }

    /// Diagnostics for the document's prose, sorted by start.
    pub fn check(&self, source_markdown: &str) -> Vec<Diagnostic> {
        let projection = crate::draft::projection::Projection::new(source_markdown);
        let markdown = projection.text.as_ref();
        let chars: Vec<char> = markdown.chars().collect();
        let offsets = CharOffsets::new(markdown);
        let tokens = tokenize(markdown, &chars, &offsets);
        let excluded_tense = self.tense.map(|(_, quotes, thoughts)| {
            tokens::excluded_tense_ranges(markdown, &chars, &offsets, quotes, thoughts == ThoughtStyle::Italics)
        });

        // Paragraphs: char range, cache key and tokens.
        let paragraphs: Vec<(Range<usize>, ParagraphKey, &[Token])> = tokens
            .split(|t| t.kind.is_paragraph_break())
            .filter(|p| {
                p.iter().any(|t| !(t.kind.is_whitespace() || t.kind.is_unlintable() || t.kind.is_heading_start()))
            })
            .filter_map(|p| {
                let start = p.first()?.span.start;
                let end = p.iter().map(|t| t.span.end).max().unwrap_or(start);
                let text = markdown.get(offsets.byte(start)..offsets.byte(end))?;
                Some((start..end, ParagraphKey::new(text, p, start), p))
            })
            .collect();

        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let state = &mut *state;
        state.checks += 1;
        let mut seen = HashSet::new();
        let new: Vec<_> = paragraphs
            .iter()
            .filter(|(_, key, _)| !state.paragraphs.contains_key(key) && seen.insert(key))
            .collect();
        if !new.is_empty() {
            let mut lints: Vec<Vec<(String, Lint)>> =
                self.lint_paragraphs(&mut state.linter, &chars, &new, excluded_tense.as_deref());
            for (range, key, _) in new.into_iter().rev() {
                let mut lints = lints.pop().unwrap_or_default();
                for (_, lint) in &mut lints {
                    lint.span.pull_by(range.start);
                }
                state.paragraphs.insert(key.clone(), CachedParagraph { lints, last_check: 0 });
            }
        }

        let mut out = Vec::new();
        for (range, key, _) in &paragraphs {
            let Some(cached) = state.paragraphs.get_mut(key) else { continue };
            cached.last_check = state.checks;
            for (rule, lint) in &cached.lints {
                let span = lint.span.pushed_by(range.start);
                let text = span.get_content_string(&chars);
                if !self.is_name(&text) && !self.is_lexicon(&text) {
                    let mut d = diagnostic(rule.clone(), lint, span, &offsets);
                    d.range = projection.source(d.range);
                    let flagged = source_markdown.get(d.range.clone()).unwrap_or(&text);
                    if !self.is_ignored(&d.rule, flagged) {
                        out.push(d);
                    }
                }
            }
        }
        if state.paragraphs.len() > CACHED_PARAGRAPHS {
            let mut ages: Vec<u64> = state.paragraphs.values().map(|p| p.last_check).collect();
            let (_, &mut keep_from, _) = ages.select_nth_unstable(CACHED_PARAGRAPHS / 2);
            state.paragraphs.retain(|_, p| p.last_check > keep_from || p.last_check == state.checks);
        }
        out.sort_by(|a, b| (a.range.start, a.range.end, &a.rule).cmp(&(b.range.start, b.range.end, &b.rule)));
        out
    }

    /// Lint the selected paragraphs as one Harper document to avoid repeated
    /// setup. Keep character positions relative to the full `chars` slice.
    fn lint_paragraphs(
        &self,
        linter: &mut LintGroup,
        chars: &[char],
        paragraphs: &[&(Range<usize>, ParagraphKey, &[Token])],
        excluded_tense: Option<&[Range<usize>]>,
    ) -> Vec<Vec<(String, Lint)>> {
        let mut tokens = Vec::new();
        for (range, _, paragraph) in paragraphs {
            tokens.extend(paragraph.iter().cloned());
            tokens.push(Token::new(Span::empty(range.end), TokenKind::ParagraphBreak));
        }
        let document = Document::new_from_chars(Lrc::from(chars), &Tokens(tokens), &*self.dictionary);
        let mut lints = linter.organized_lints(&document);
        adjust(&mut lints, chars);
        harper_core::remove_overlaps_map(&mut lints);

        let mut out = vec![Vec::new(); paragraphs.len()];
        for (rule, lints) in lints {
            for lint in lints {
                // The paragraph it starts in.
                let i = paragraphs.partition_point(|(range, _, _)| range.end <= lint.span.start);
                if let Some(paragraph) = out.get_mut(i) {
                    paragraph.push((rule.clone(), lint));
                }
            }
        }
        if let (Some((target, _, _)), Some(excluded)) = (self.tense, excluded_tense) {
            for (rule, lint) in tense::check_tense(&document, chars, target, excluded) {
                let i = paragraphs.partition_point(|(range, _, _)| range.end <= lint.span.start);
                if let Some(paragraph) = out.get_mut(i) {
                    paragraph.push((rule, lint));
                }
            }
        }
        out
    }

    /// Whether `word` is in Harper's dictionary or the project's.
    pub fn is_known_word(&self, word: &str) -> bool {
        let chars: Vec<char> = word.trim().chars().collect();
        if chars.is_empty() {
            return false;
        }
        // As Harper's spell check: the exact word, or its normalized form
        // (curly apostrophes), or that in lower case (start of a sentence).
        let normalized = chars.normalized();
        self.dictionary.contains_exact_word(&chars)
            || self.dictionary.contains_exact_word(&normalized)
            || self.dictionary.contains_exact_word(&normalized.to_lower())
    }

    /// Rule names (and a dialect) in the settings that Harper doesn't know;
    /// they're ignored.
    pub fn unknown_settings(&self) -> &[String] {
        &self.unknown_settings
    }

    /// Whether `rule` on `text` has been ignored in this project.
    fn is_ignored(&self, rule: &str, text: &str) -> bool {
        !self.ignored.is_empty() && self.ignored.contains(&(rule.to_owned(), text.to_owned()))
    }

    /// Whether `text` is made only of words of entity names (possessives
    /// included).
    fn is_name(&self, text: &str) -> bool {
        let mut any = false;
        for word in words(text) {
            let word = word.replace('’', "'");
            if !self.name_words.contains(strip_possessive(&word)) {
                return false;
            }
            any = true;
        }
        any
    }

    /// Whether `text` is made only of non-curated words from Language lexicons
    /// (possessives included).
    fn is_lexicon(&self, text: &str) -> bool {
        if self.lexicon_words.is_empty() {
            return false;
        }
        let mut any = false;
        for word in words(text) {
            let word = word.replace('’', "'").to_lowercase();
            if !self.lexicon_words.contains(strip_possessive(&word)) {
                return false;
            }
            any = true;
        }
        any
    }
}

// The app checks on a background thread.
const _: fn() = || {
    fn send_sync<T: Send + Sync>() {}
    send_sync::<Checker>();
};

mod diagnostics;
mod dictionary;
mod rules;
mod tense;
mod tokens;
pub use rules::{Rule, rules, with_rule};
pub use tense::TENSE_RULE;

use diagnostics::{adjust, diagnostic};
use dictionary::{add_word, proper_noun, strip_possessive, words};
use tokens::{CharOffsets, Tokens, tokenize};

#[cfg(test)]
mod tests;
