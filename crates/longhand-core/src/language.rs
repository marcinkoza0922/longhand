//! Spelling and grammar, from Harper (`harper-core`), for prose written in
//! Longhand's Markdown dialect (`docs/design.md` §5, Language tools).
//!
//! A [`Checker`] is built once per project from its [`LanguageSettings`]
//! and the bible's names (which are always spelled right), and is cheap to
//! share across threads: the app checks on a background thread.
//!
//! [`Checker::check`] lints only the prose: Markdown syntax, footnote
//! definitions and entity names are skipped. Ranges are byte offsets into
//! the Markdown source, on char boundaries.

use std::ops::Range;

use crate::manifest::LanguageSettings;

// Used by the implementation (milestone 4).
use harper_core as _;

/// Harper rules off by default because they misfire on fiction: deliberate
/// fragments, dialogue, stylistic repetition. Names as Harper spells them.
pub const DEFAULT_DISABLED_RULES: &[&str] = &[];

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
    _settings: LanguageSettings,
}

impl Checker {
    /// A checker that accepts `settings.dictionary` and every word of
    /// `names` (entity names and aliases) as correctly spelled.
    pub fn new<'a>(settings: &LanguageSettings, names: impl IntoIterator<Item = &'a str>) -> Self {
        let _ = names.into_iter().count();
        Self { _settings: settings.clone() }
    }

    /// Diagnostics for a scene's Markdown, sorted by start.
    pub fn check(&self, _markdown: &str) -> Vec<Diagnostic> {
        Vec::new()
    }

    /// Whether `word` is in Harper's dictionary or the project's.
    pub fn is_known_word(&self, _word: &str) -> bool {
        true
    }
}

// The app checks on a background thread.
const _: fn() = || {
    fn send_sync<T: Send + Sync>() {}
    send_sync::<Checker>();
};
