//! Spelling and grammar, from Harper (`harper-core`), for prose written in
//! Longhand's Markdown dialect (`docs/design/editor/language-tools.md`).
//!
//! A [`Checker`] is built once per project from its [`LanguageSettings`]
//! and the bible's names (which are always spelled right), and is cheap to
//! share across threads: the app checks on a background thread.
//!
//! [`Checker::check`] lints only the prose: Markdown syntax, footnote
//! definitions and entity names are skipped. Ranges are byte offsets into
//! the Markdown source, on char boundaries.
//!
//! Harper's own Markdown parser isn't used: it enables every pulldown-cmark
//! extension (math, wikilinks, …), lints footnote definitions and knows
//! nothing of Pandoc's fenced divs and bracketed spans. [`tokenize`] walks
//! the source with the same pulldown-cmark options as [`crate::markdown`]
//! and hands only the prose to Harper's plain-English tokenizer.
//!
//! Harper takes about 100 µs a word, so a checker remembers each
//! paragraph's lints: after an edit, only changed paragraphs are checked
//! again (a few milliseconds for a long scene).

use std::collections::{BTreeMap, HashMap, HashSet};
use std::ops::Range;
use std::sync::{Arc, Mutex};

use harper_core::linting::{Lint, LintGroup, LintKind, Suggestion};
use harper_core::parsers::{Parser, PlainEnglish};
use harper_core::spell::{Dictionary, FstDictionary, MergedDictionary, MutableDictionary};
use harper_core::{
    CharStringExt, Dialect, DialectFlags, DictWordMetadata, Document, Lrc, NounData, Span, Token, TokenKind,
};
use pulldown_cmark::{Event, Options, Tag, TagEnd};

use crate::manifest::LanguageSettings;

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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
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
/// when the settings or the bible's names change.
pub struct Checker {
    dictionary: Arc<MergedDictionary>,
    /// Harper's linters take `&mut self` (they cache), and so does our
    /// cache: checks with the same checker run one at a time.
    state: Mutex<State>,
    /// Capitalized words of entity names; a diagnostic that covers only
    /// these is dropped.
    name_words: HashSet<String>,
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
    text: Box<[char]>,
    tokens: Box<[(u32, u32, u8)]>,
}

struct CachedParagraph {
    /// Rule and lint, with spans relative to the paragraph.
    lints: Vec<(String, Lint)>,
    last_check: u64,
}

/// How many paragraphs the cache keeps: a long novel's worth.
const CACHED_PARAGRAPHS: usize = 20_000;

impl Checker {
    /// A checker that accepts `settings.dictionary` and every word of
    /// `names` (entity names and aliases) as correctly spelled.
    pub fn new<'a>(settings: &LanguageSettings, names: impl IntoIterator<Item = &'a str>) -> Self {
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

        let state = State { linter, paragraphs: HashMap::new(), checks: 0 };
        Self { dictionary, state: Mutex::new(state), name_words, unknown_settings }
    }

    /// Diagnostics for a scene's Markdown, sorted by start.
    pub fn check(&self, markdown: &str) -> Vec<Diagnostic> {
        let chars: Vec<char> = markdown.chars().collect();
        let offsets = CharOffsets::new(markdown);
        let tokens = tokenize(markdown, &chars, &offsets);

        // Paragraphs: char range, cache key and tokens.
        let paragraphs: Vec<(Range<usize>, ParagraphKey, &[Token])> = tokens
            .split(|t| t.kind.is_paragraph_break())
            .filter(|p| {
                p.iter().any(|t| !(t.kind.is_whitespace() || t.kind.is_unlintable() || t.kind.is_heading_start()))
            })
            .map(|p| {
                let start = p[0].span.start;
                let end = p.iter().map(|t| t.span.end).max().unwrap_or(start);
                (start..end, ParagraphKey::new(&chars[start..end], p, start), p)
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
            let mut lints: Vec<Vec<(String, Lint)>> = self.lint_paragraphs(&mut state.linter, &chars, &new);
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
                if !self.is_name(&span.get_content_string(&chars)) {
                    out.push(diagnostic(rule.clone(), lint, span, &offsets));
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

    /// Lint `paragraphs` of a scene (`chars`) as one Harper document, which
    /// is quicker than one each. Their lints, in scene positions, in order.
    fn lint_paragraphs(
        &self,
        linter: &mut LintGroup,
        chars: &[char],
        paragraphs: &[&(Range<usize>, ParagraphKey, &[Token])],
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
}

// The app checks on a background thread.
const _: fn() = || {
    fn send_sync<T: Send + Sync>() {}
    send_sync::<Checker>();
};

// ---- Dictionary ---------------------------------------------------------

/// The words of a name or phrase: runs of letters, digits and apostrophes.
fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !(c.is_alphanumeric() || c == '\'' || c == '’')).filter(|w| !w.is_empty())
}

fn strip_possessive(word: &str) -> &str {
    word.strip_suffix("'s").unwrap_or(word)
}

fn proper_noun() -> DictWordMetadata {
    DictWordMetadata {
        noun: Some(NounData { is_proper: Some(true), is_singular: Some(true), ..Default::default() }),
        ..Default::default()
    }
}

/// Add `word` and its possessive to `dict`, in every dialect, unless
/// Harper's dictionary already has that exact spelling in every dialect
/// (adding it would only blur the word's metadata). Harper takes the union
/// of the dialects in both, so a word it knows as British only ("colour")
/// becomes right in American too.
fn add_word(dict: &mut MutableDictionary, curated: &impl Dictionary, word: &str, mut meta: DictWordMetadata) {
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

// ---- Parsing ------------------------------------------------------------

/// Byte offset of every char of a text, and of its end.
struct CharOffsets(Vec<usize>);

impl CharOffsets {
    fn new(text: &str) -> Self {
        Self(text.char_indices().map(|(i, _)| i).chain(std::iter::once(text.len())).collect())
    }

    fn byte(&self, char_index: usize) -> usize {
        self.0[char_index.min(self.0.len() - 1)]
    }

    /// The char at `byte` (a char boundary).
    fn char(&self, byte: usize) -> usize {
        self.0.partition_point(|&b| b < byte)
    }
}

/// Harper tokens for the prose of a scene in Longhand's Markdown dialect
/// (see the module docs), with paragraph breaks between blocks.
fn tokenize(text: &str, source: &[char], offsets: &CharOffsets) -> Vec<Token> {
    let skips = dialect_syntax(text);
    let mut tokens: Vec<Token> = Vec::new();
    // Whether the innermost open element's text is prose.
    let mut stack: Vec<bool> = Vec::new();
    let mut footnotes = 0usize;
    let char_span = |range: &Range<usize>| Span::new(offsets.char(range.start), offsets.char(range.end));
    // Tokenize the prose in a byte range with Harper's plain-English parser.
    let prose = |bytes: Range<usize>, tokens: &mut Vec<Token>| {
        if bytes.start < bytes.end {
            let span = char_span(&bytes);
            tokens.extend(PlainEnglish.parse(&source[span.start..span.end]).into_iter().map(|mut token| {
                token.span.push_by(span.start);
                token
            }));
        }
    };
    let paragraph_break = |tokens: &mut Vec<Token>| {
        if let Some(last) = tokens.last()
            && !last.kind.is_paragraph_break()
        {
            tokens.push(Token::new(Span::empty(last.span.end), TokenKind::ParagraphBreak));
        }
    };

    for (event, range) in pulldown_cmark::Parser::new_ext(text, Options::ENABLE_FOOTNOTES).into_offset_iter() {
        match event {
            Event::Start(tag) => {
                match tag {
                    Tag::FootnoteDefinition(_) => footnotes += 1,
                    Tag::Heading { .. } if footnotes == 0 => {
                        paragraph_break(&mut tokens);
                        tokens.push(Token::new(Span::empty(offsets.char(range.start)), TokenKind::HeadingStart));
                    }
                    Tag::List(_) if footnotes == 0 => paragraph_break(&mut tokens),
                    _ => {}
                }
                stack.push(matches!(
                    tag,
                    Tag::Paragraph
                        | Tag::Heading { .. }
                        | Tag::Item
                        | Tag::Emphasis
                        | Tag::Strong
                        | Tag::Strikethrough
                        | Tag::Link { .. }
                ));
            }
            Event::End(end) => {
                stack.pop();
                match end {
                    TagEnd::FootnoteDefinition => footnotes -= 1,
                    TagEnd::Paragraph | TagEnd::Heading(_) | TagEnd::Item | TagEnd::CodeBlock if footnotes == 0 => {
                        paragraph_break(&mut tokens)
                    }
                    _ => {}
                }
            }
            _ if footnotes > 0 => {}
            Event::Text(_) if stack.last() == Some(&true) => {
                // The prose, minus Pandoc syntax inside it.
                let mut start = range.start;
                for skip in skips.iter().filter(|s| s.start < range.end && s.end > range.start) {
                    prose(start..skip.start.max(start), &mut tokens);
                    let syntax = skip.start.max(range.start)..skip.end.min(range.end);
                    tokens.push(Token::new(char_span(&syntax), TokenKind::Unlintable));
                    start = syntax.end;
                }
                prose(start..range.end, &mut tokens);
            }
            Event::SoftBreak => {
                tokens.push(Token::new(Span::new_with_len(offsets.char(range.start), 1), TokenKind::Newline(1)))
            }
            Event::HardBreak => {
                tokens.push(Token::new(Span::new_with_len(offsets.char(range.start), 1), TokenKind::Newline(2)))
            }
            Event::Code(_) | Event::Html(_) | Event::InlineHtml(_) | Event::Text(_) => {
                tokens.push(Token::new(char_span(&range), TokenKind::Unlintable))
            }
            // Footnote references, scene breaks: not prose.
            _ => {}
        }
    }
    tokens
}

/// A Harper parser that returns tokens made earlier.
struct Tokens(Vec<Token>);

impl Parser for Tokens {
    fn parse(&self, _source: &[char]) -> Vec<Token> {
        self.0.clone()
    }
}

impl ParagraphKey {
    fn new(text: &[char], tokens: &[Token], start: usize) -> Self {
        let tokens = tokens
            .iter()
            .map(|t| {
                let kind = match t.kind {
                    TokenKind::Unlintable => 1,
                    TokenKind::HeadingStart => 2,
                    TokenKind::Newline(n) => 2 + n.min(250) as u8,
                    _ => 0,
                };
                ((t.span.start - start) as u32, (t.span.end - start) as u32, kind)
            })
            .collect();
        Self { text: text.into(), tokens }
    }
}

/// Byte ranges of Pandoc syntax that pulldown-cmark reads as text: fenced
/// div lines (`::: centered`, `:::`) and the attributes of bracketed spans
/// (`{.smallcaps}` in `[The End]{.smallcaps}`). Sorted.
fn dialect_syntax(text: &str) -> Vec<Range<usize>> {
    let mut out = Vec::new();
    let mut offset = 0;
    for line in text.split_inclusive('\n') {
        let content = line.trim_end_matches(['\n', '\r']);
        let indent = content.len() - content.trim_start().len();
        if content[indent..].starts_with(":::") {
            out.push(offset + indent..offset + content.len());
        } else {
            let mut from = 0;
            while let Some(i) = content[from..].find("]{") {
                let open = from + i + 1;
                match content[open..].find('}') {
                    Some(close) => {
                        out.push(offset + open..offset + open + close + 1);
                        from = open + close + 1;
                    }
                    None => break,
                }
            }
        }
        offset += line.len();
    }
    out
}

// ---- Diagnostics --------------------------------------------------------

/// Corrections to Harper's lints, by rule.
fn adjust(lints: &mut BTreeMap<String, Vec<Lint>>, chars: &[char]) {
    // "had had" is grammatical.
    if let Some(repeated) = lints.get_mut("RepeatedWords") {
        repeated.retain(|lint| !lint.span.get_content_string(chars).eq_ignore_ascii_case("had had"));
    }
    // Harper flags the second of two initials: "J." in "T. J. Eckleburg".
    if let Some(spelling) = lints.get_mut("SpellCheck") {
        spelling.retain(|lint| !matches!(lint.span.get_content(chars), [c, '.'] if c.is_uppercase()));
    }
    // SplitWords fires on words not in the dictionary ("comin" → "co min"),
    // as does SpellCheck, which it would hide. Keep the spelling diagnostic,
    // so "Add to dictionary" applies, with both rules' suggestions.
    let split = lints.remove("SplitWords").unwrap_or_default();
    let spelling = lints.entry("SpellCheck".to_owned()).or_default();
    let mut rest = Vec::new();
    for lint in split {
        match spelling.iter_mut().find(|s| s.span == lint.span) {
            Some(s) => {
                for suggestion in lint.suggestions {
                    if !s.suggestions.contains(&suggestion) {
                        s.suggestions.push(suggestion);
                    }
                }
            }
            None => rest.push(lint),
        }
    }
    if !rest.is_empty() {
        lints.insert("SplitWords".to_owned(), rest);
    }
}

/// A diagnostic for `lint`, which is at `span` (chars) in the scene.
fn diagnostic(rule: String, lint: &Lint, span: Span<char>, offsets: &CharOffsets) -> Diagnostic {
    let range = offsets.byte(span.start)..offsets.byte(span.end);
    let fixes = lint
        .suggestions
        .iter()
        .map(|suggestion| match suggestion {
            Suggestion::ReplaceWith(chars) => {
                let text: String = chars.iter().collect();
                let label = match text.as_str() {
                    "" => "Remove".to_owned(),
                    " " => "Replace with a space".to_owned(),
                    t => format!("Replace with “{t}”"),
                };
                Fix { range: range.clone(), text, label }
            }
            Suggestion::InsertAfter(chars) => {
                let text: String = chars.iter().collect();
                let label = match text.as_str() {
                    " " => "Insert a space".to_owned(),
                    t => format!("Insert “{t}”"),
                };
                Fix { range: range.end..range.end, text, label }
            }
            Suggestion::Remove => Fix { range: range.clone(), text: String::new(), label: "Remove".to_owned() },
        })
        .collect();
    Diagnostic { range, kind: kind(lint.lint_kind), rule, message: lint.message.clone(), fixes }
}

fn kind(kind: LintKind) -> DiagnosticKind {
    use LintKind::*;
    match kind {
        Spelling => DiagnosticKind::Spelling,
        Typo | Grammar | Agreement | BoundaryError | Capitalization | Eggcorn | Malapropism | Nonstandard
        | Repetition | Usage | WordChoice | WordOrder => DiagnosticKind::Grammar,
        Punctuation | Formatting => DiagnosticKind::Punctuation,
        Style | Enhancement | Readability | Redundancy | Regionalism => DiagnosticKind::Style,
        Miscellaneous => DiagnosticKind::Other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn checker(settings: LanguageSettings, names: &[&str]) -> Checker {
        Checker::new(&settings, names.iter().copied())
    }

    fn plain() -> Checker {
        checker(LanguageSettings::default(), &[])
    }

    /// Each diagnostic as (flagged text, rule).
    fn flagged<'a>(checker: &Checker, text: &'a str) -> Vec<(&'a str, String)> {
        checker.check(text).into_iter().map(|d| (&text[d.range], d.rule)).collect()
    }

    fn rules(checker: &Checker, text: &str) -> Vec<String> {
        checker.check(text).into_iter().map(|d| d.rule).collect()
    }

    const FICTION: &str = include_str!("language/fiction.md");
    const DIALOGUE: &str = include_str!("language/dialogue.md");

    /// The test prose has no mistakes besides British spellings and one
    /// archaic word: the defaults keep fiction quiet.
    #[test]
    fn fiction_is_clean() {
        let names = ["Mara Voss", "Tobin", "Calder", "Wexmoor Point", "the Teeth", "Gull", "Priya", "Mr. Hale"];
        let settings = LanguageSettings {
            dialect: Some("british".into()),
            dictionary: vec!["readest".into()],
            ..Default::default()
        };
        let checker = checker(settings, &names);
        assert_eq!(flagged(&checker, FICTION), vec![]);
        assert_eq!(flagged(&checker, DIALOGUE), vec![]);
    }

    #[test]
    fn american_by_default() {
        let checker = checker(LanguageSettings::default(), &["Mara Voss"]);
        assert_eq!(flagged(&checker, "The harbour was grey."), vec![
            ("harbour", "SpellCheck".to_owned()),
            ("grey", "SpellCheck".to_owned())
        ]);
        assert_eq!(flagged(&checker, "The harbor was gray."), vec![]);
    }

    #[test]
    fn real_errors_are_caught() {
        let checker = plain();
        let text = "Its a long way. I saw an dog. The the boat sank. He recieved a letter. She could of gone.";
        assert_eq!(flagged(&checker, text), vec![
            ("Its", "ItsContraction".to_owned()),
            ("an", "AnA".to_owned()),
            ("The the", "RepeatedWords".to_owned()),
            ("recieved", "SpellCheck".to_owned()),
            ("could of", "ModalOf".to_owned()),
        ]);
    }

    #[test]
    fn fiction_misfires_are_off() {
        let checker = plain();
        for text in [
            "She had had enough.",
            "He swore under his breath, but he brought her round.",
            "“Harry, run and catch him.”",
            "Wait -- what was that? Nothing. Just the wind... probably....",
            "He was quite excited. I am sure of it.",
            "“Damn you,” he said.",
            "Doctor T. J. Smith watched.",
        ] {
            assert_eq!(flagged(&checker, text), vec![], "{text}");
        }
    }

    #[test]
    fn byte_ranges_with_multibyte_text() {
        let checker = checker(LanguageSettings::default(), &["Zoë Ångström"]);
        let text = "“Zoë—wait…” said Ångström, café in hand. He recieved it.\n\n“Naïve?” I saw an dog.";
        let diagnostics = checker.check(text);
        let got: Vec<_> = diagnostics.iter().map(|d| &text[d.range.clone()]).collect();
        assert_eq!(got, ["recieved", "an"]);
        let fix = &diagnostics[0].fixes[0];
        assert_eq!((&text[fix.range.clone()], fix.text.as_str()), ("recieved", "received"));
        assert_eq!(fix.label, "Replace with “received”");
        assert_eq!(diagnostics[0].kind, DiagnosticKind::Spelling);
    }

    #[test]
    fn markdown_syntax_is_skipped() {
        let checker = plain();
        let text = "\
## Teh Harbour Lights

A *wrod* and a **bodl** one.[^nte]

> Dear Mara, I recieved your letter.

***

::: centeredd
Teh End
:::

[The End]{.smallcapz}

Some `codde` here.

#

[^nte]: Thsi note is wrnog.
";
        assert_eq!(flagged(&checker, text), vec![
            ("Teh", "The".to_owned()),
            ("Harbour", "SpellCheck".to_owned()),
            ("wrod", "SpellCheck".to_owned()),
            ("bodl", "SpellCheck".to_owned()),
            ("recieved", "SpellCheck".to_owned()),
            ("Teh", "The".to_owned()),
        ]);
    }

    #[test]
    fn names_are_never_flagged() {
        let names = ["Mara Voss", "Miss Voss", "the Voss girl", "Tobin O’Hare"];
        let checker = checker(LanguageSettings::default(), &names);
        let text = "Mara’s boat. Voss's coat. The Voss girl laughed. O’Hare and O'Hare’s dog. Maraa left.";
        assert_eq!(flagged(&checker, text), vec![("Maraa", "SpellCheck".to_owned())]);
        for word in ["Mara", "Mara's", "Mara’s", "Voss", "O’Hare", "O'Hare"] {
            assert!(checker.is_known_word(word), "{word}");
        }
        assert!(!checker.is_known_word("Maraa"));
        assert!(!plain().is_known_word("Voss"));
    }

    #[test]
    fn project_dictionary() {
        let dictionary = vec!["harbourmaster".into(), "Wexmoor".into()];
        let settings = LanguageSettings { dictionary, ..Default::default() };
        let checker = checker(settings, &[]);
        assert_eq!(flagged(&checker, "Harbourmaster Halvorsk sailed to Wexmoor with the harbourmaster."), vec![(
            "Halvorsk",
            "SpellCheck".to_owned()
        )]);
        assert!(checker.is_known_word("harbourmaster"));
        assert!(checker.is_known_word("Harbourmaster"));
        assert!(checker.is_known_word("Wexmoor"));
        assert!(!checker.is_known_word("wexmoor"));
        assert!(checker.is_known_word("harbor"));
        assert!(!checker.is_known_word("harbourmasterr"));
        assert!(!checker.is_known_word(""));
    }

    #[test]
    fn disabled_and_enabled_rules() {
        let text = "I saw an dog. The flag was red, white and blue.";
        assert_eq!(rules(&plain(), text), ["AnA"]);

        let disabled = LanguageSettings { disabled_rules: vec!["AnA".into()], ..Default::default() };
        assert_eq!(rules(&checker(disabled, &[]), text), Vec::<String>::new());

        let enabled = LanguageSettings { enabled_rules: vec!["OxfordComma".into()], ..Default::default() };
        let checker_on = checker(enabled, &[]);
        let diagnostics = checker_on.check(text);
        assert_eq!(diagnostics.iter().map(|d| d.rule.as_str()).collect::<Vec<_>>(), ["AnA", "OxfordComma"]);
        let comma = &diagnostics[1].fixes[0];
        assert_eq!((comma.text.as_str(), comma.label.as_str()), (",", "Insert “,”"));
        assert_eq!(comma.range.start, comma.range.end);
        assert_eq!(&text[..comma.range.start], "I saw an dog. The flag was red, white");

        let both = LanguageSettings {
            enabled_rules: vec!["OxfordComma".into()],
            disabled_rules: vec!["OxfordComma".into()],
            ..Default::default()
        };
        assert_eq!(rules(&checker(both, &[]), text), ["AnA"]);
    }

    #[test]
    fn unknown_settings_are_reported() {
        let settings = LanguageSettings {
            dialect: Some("martian".into()),
            disabled_rules: vec!["NoSuchRule".into(), "AnA".into()],
            enabled_rules: vec!["NorThisOne".into()],
            ..Default::default()
        };
        assert_eq!(checker(settings, &[]).unknown_settings(), ["dialect = \"martian\"", "NorThisOne", "NoSuchRule"]);
        // Every default exists in Harper.
        let defaults = LanguageSettings {
            enabled_rules: DEFAULT_DISABLED_RULES.iter().map(|r| r.to_string()).collect(),
            ..Default::default()
        };
        assert_eq!(checker(defaults, &[]).unknown_settings(), Vec::<String>::new());
    }

    #[test]
    fn fix_labels() {
        let checker = plain();
        let d = &checker.check("Its a long way.")[0];
        assert_eq!(d.fixes[0].label, "Replace with “It's”");
        assert_eq!(d.kind, DiagnosticKind::Punctuation);
        let d = &checker.check("He left.  Then he came back.")[0];
        assert_eq!(d.rule, "NoFrenchSpaces");
        assert_eq!((d.fixes[0].label.as_str(), d.fixes[0].text.as_str()), ("Replace with a space", " "));
        let d = &checker.check("“I thought . . . I thought you were gone.”")[0];
        assert_eq!(d.rule, "Spaces");
        assert_eq!((d.fixes[0].label.as_str(), d.fixes[0].text.as_str()), ("Remove", ""));
    }

    /// Unknown words get SpellCheck's diagnostic (so "Add to dictionary"
    /// applies), with SplitWords' suggestions after its own.
    #[test]
    fn split_words_merge_into_spelling() {
        let d = &plain().check("He held a handspike.")[0];
        assert_eq!((d.rule.as_str(), d.kind), ("SpellCheck", DiagnosticKind::Spelling));
        assert!(d.fixes.iter().any(|f| f.text == "hand spike"), "{:?}", d.fixes);
    }

    /// Cached paragraphs give the same diagnostics as a fresh check, at
    /// their new positions.
    #[test]
    fn cache_follows_edits() {
        let checker = plain();
        let text = "He recieved a letter.\n\nIts a long way.\n\nI saw an dog.\n";
        let first = checker.check(text);
        assert_eq!(first.len(), 3);
        let edited = format!("A new paragraph with a mistaek.\n\n{}", text.replace("long", "longer"));
        assert_eq!(checker.check(&edited), plain().check(&edited));
        assert_eq!(checker.check(text), first);
        // The same paragraph twice.
        let twice = "I saw an dog.\n\nI saw an dog.\n";
        let got: Vec<_> = checker.check(twice).into_iter().map(|d| d.range).collect();
        assert_eq!(got, [6..8, 21..23]);
    }

    #[test]
    fn diagnostics_are_sorted() {
        let checker = plain();
        let scene = generated_scene(1500) + "Its a mistaek. I saw an dog.\n";
        let diagnostics = checker.check(&scene);
        assert!(diagnostics.len() >= 3);
        assert!(diagnostics.windows(2).all(|w| w[0].range.start <= w[1].range.start));
    }

    /// About `words` words of generated fiction in paragraphs, with
    /// dialogue: varied enough that Harper's per-sentence caches don't hit.
    pub(super) fn generated_scene(words: usize) -> String {
        const SUBJECTS: &[&str] = &[
            "Mara", "Tobin", "the old man", "she", "he", "the harbourmaster", "the girl", "her father", "the captain",
        ];
        const VERBS: &[&str] = &[
            "walked", "looked", "waited", "turned", "listened", "stood", "laughed", "watched", "climbed", "hesitated",
        ];
        const PLACES: &[&str] = &[
            "along the quay", "toward the lighthouse", "at the end of the pier", "by the window", "in the rain",
            "under the lamps", "past the warehouses", "across the square", "beside the boats", "on the stairs",
        ];
        const TAILS: &[&str] = &[
            "for a long time", "without a word", "as the tide came in", "until the bells rang", "while the gulls cried",
            "before anyone noticed", "after the storm had passed", "when the fog lifted", "though nobody asked",
            "because there was nothing else to do",
        ];
        const SAYINGS: &[&str] = &[
            "You’re late", "Don’t tell me you’re sorry", "Where were you last night", "It doesn’t matter now",
            "We should go back", "I saw a light out there", "Nobody comes here after dark", "Leave it alone",
            "Tell me what you saw", "That’s not what I meant",
        ];
        let mut seed = 0x2545_f491_4f6c_dd1du64;
        let mut pick = |n: usize| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed % n as u64) as usize
        };
        let mut out = String::new();
        let mut count = 0;
        while count < words {
            let sentences = 2 + pick(4);
            for i in 0..sentences {
                let sentence = if pick(3) == 0 {
                    let tag = ["she said", "he said", "Tobin asked", "Mara whispered"][pick(4)];
                    format!("“{},” {tag}.", SAYINGS[pick(SAYINGS.len())])
                } else {
                    let subject = SUBJECTS[pick(SUBJECTS.len())];
                    let mut s = format!(
                        "{} {} {} {}.",
                        subject,
                        VERBS[pick(VERBS.len())],
                        PLACES[pick(PLACES.len())],
                        TAILS[pick(TAILS.len())]
                    );
                    s[..1].make_ascii_uppercase();
                    s
                };
                count += sentence.split_whitespace().count();
                if i > 0 {
                    out.push(' ');
                }
                out.push_str(&sentence);
            }
            out.push_str("\n\n");
        }
        out
    }

    #[test]
    #[ignore = "timing; run with --run-ignored"]
    fn timing() {
        use std::time::Instant;
        let scene = generated_scene(8000);
        let t = Instant::now();
        let checker = Checker::new(&LanguageSettings::default(), ["Mara Voss", "Tobin"]);
        eprintln!("new: {:?}", t.elapsed());
        let t = Instant::now();
        let checker2 = Checker::new(&LanguageSettings::default(), ["Mara Voss", "Tobin"]);
        eprintln!("new again: {:?}", t.elapsed());
        drop(checker2);
        let t = Instant::now();
        let n = checker.check(&scene).len();
        eprintln!("check {} words: {:?} ({n} diagnostics)", scene.split_whitespace().count(), t.elapsed());
        let t = Instant::now();
        checker.check(&scene);
        eprintln!("check again: {:?}", t.elapsed());
        let edited = scene.replacen("walked", "strolled", 1);
        let t = Instant::now();
        checker.check(&edited);
        eprintln!("check after an edit: {:?}", t.elapsed());
        let other = scene.replace(" the ", " a ");
        let t = Instant::now();
        checker.check(&other);
        eprintln!("check another scene: {:?}", t.elapsed());

    }
}
