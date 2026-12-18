//! Fact groups (`codex/facts/groups/<id>.toml`), group-level knowledge
//! rollups (Green / Yellow / Orange / Red), and non-blocking nudges for
//! compound fact statements.

use serde::{Deserialize, Serialize};

use super::records::KnowledgeState;
use crate::Slug;
use crate::entity::Provenance;

pub const FACT_GROUPS_DIR: &str = "codex/facts/groups";

/// `codex/facts/groups/<id>.toml`: a named collection of atomic facts
/// (e.g., "True nature of the villain"). Each [`super::Fact`] belongs to at
/// most one group via its `group` field.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FactGroup {
    pub id: Slug,
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    /// Optional primary Codex entry this group belongs to in the Facts binder.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subject: Option<Slug>,
    #[serde(default)]
    pub provenance: Provenance,
    /// Keys this version doesn't know, kept so they survive a save.
    #[serde(flatten)]
    pub extra: toml::Table,
}

impl FactGroup {
    pub fn new(id: Slug, name: impl Into<String>) -> Self {
        Self {
            id,
            name: name.into(),
            description: String::new(),
            subject: None,
            provenance: Provenance::Human,
            extra: toml::Table::new(),
        }
    }

    pub fn to_toml(&self) -> crate::Result<String> {
        toml::to_string(self).map_err(|e| crate::Error::serialize("fact group", e))
    }

    pub fn from_toml(text: &str) -> Result<Self, String> {
        toml::from_str(text).map_err(|e| e.to_string())
    }
}

/// Rolled-up completeness of a character's knowledge across all atomic facts
/// in a [`FactGroup`].
///
/// Color + icon + label (color is never the only signal):
/// - `Full`: Green (`●`) — knows every fact in the group
/// - `Incomplete`: Yellow (`◔`) — knows or suspects some facts, wrong about none
/// - `Mixed`: Orange (`◐`) — knows/suspects some facts and has wrong info on others
/// - `Wrong`: Red (`✗`) — wrong information on at least one fact, knows/suspects none
/// - `Forgot`: Muted accent (`◌`) — forgot at least one fact, knows/suspects/wrong on none
/// - `Unaware`: Muted (`○`) — unaware of all facts in the group (or empty group)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GroupKnowledgeStatus {
    Full,
    Incomplete,
    Mixed,
    Wrong,
    Forgot,
    Unaware,
}

impl GroupKnowledgeStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Full => "Full knowledge",
            Self::Incomplete => "Incomplete",
            Self::Mixed => "Mixed",
            Self::Wrong => "Wrong information",
            Self::Forgot => "Forgot",
            Self::Unaware => "Unaware",
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            Self::Full => "full",
            Self::Incomplete => "incomplete",
            Self::Mixed => "mixed",
            Self::Wrong => "wrong",
            Self::Forgot => "forgot",
            Self::Unaware => "unaware",
        }
    }

    pub fn icon(self) -> &'static str {
        match self {
            Self::Full => "●",
            Self::Incomplete => "◔",
            Self::Mixed => "◐",
            Self::Wrong => "✗",
            Self::Forgot => "◌",
            Self::Unaware => "○",
        }
    }
}

/// Counts and computed status for a character across the facts in a group.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GroupKnowledgeSummary {
    pub status: GroupKnowledgeStatus,
    pub total: usize,
    pub knows: usize,
    pub suspects: usize,
    pub wrong: usize,
    pub forgot: usize,
    pub unaware: usize,
}

impl GroupKnowledgeSummary {
    pub fn from_states(states: impl IntoIterator<Item = KnowledgeState>) -> Self {
        let (mut total, mut knows, mut suspects, mut wrong, mut forgot, mut unaware) = (0, 0, 0, 0, 0, 0);
        for state in states {
            total += 1;
            match state {
                KnowledgeState::Knows => knows += 1,
                KnowledgeState::Suspects => suspects += 1,
                KnowledgeState::BelievesFalse => wrong += 1,
                KnowledgeState::Forgot => forgot += 1,
                KnowledgeState::Unaware => unaware += 1,
            }
        }
        let status = if total == 0 {
            GroupKnowledgeStatus::Unaware
        } else if knows == total {
            GroupKnowledgeStatus::Full
        } else if wrong > 0 && (knows > 0 || suspects > 0) {
            GroupKnowledgeStatus::Mixed
        } else if wrong > 0 {
            GroupKnowledgeStatus::Wrong
        } else if knows > 0 || suspects > 0 {
            GroupKnowledgeStatus::Incomplete
        } else if forgot > 0 {
            GroupKnowledgeStatus::Forgot
        } else {
            GroupKnowledgeStatus::Unaware
        };
        Self { status, total, knows, suspects, wrong, forgot, unaware }
    }

    /// Short breakdown for tooltips and pills, e.g. `"2/4 known"` or `"1 known, 1 wrong"`.
    pub fn detail(self) -> String {
        if self.total == 0 {
            return "No facts".into();
        }
        match self.status {
            GroupKnowledgeStatus::Full => format!("{}/{} known", self.knows, self.total),
            GroupKnowledgeStatus::Mixed => {
                format!("{} known, {} wrong of {}", self.knows + self.suspects, self.wrong, self.total)
            }
            GroupKnowledgeStatus::Wrong => format!("{}/{} wrong", self.wrong, self.total),
            GroupKnowledgeStatus::Incomplete => {
                if self.knows > 0 && self.suspects > 0 {
                    format!("{} known, {} suspected of {}", self.knows, self.suspects, self.total)
                } else if self.knows > 0 {
                    format!("{}/{} known", self.knows, self.total)
                } else {
                    format!("{}/{} suspected", self.suspects, self.total)
                }
            }
            GroupKnowledgeStatus::Forgot => format!("{}/{} forgotten", self.forgot, self.total),
            GroupKnowledgeStatus::Unaware => format!("0/{} known", self.total),
        }
    }
}

/// Abbreviations whose trailing period should not trigger the multi-sentence hint.
const ABBREVIATIONS: &[&str] = &[
    "mr.", "mrs.", "ms.", "dr.", "st.", "jr.", "sr.", "prof.", "capt.", "lt.", "gen.", "col.", "vs.", "etc.", "e.g.",
    "i.e.",
];

/// Conjunctions that often signal a compound fact that would work better split
/// into atomic facts (or rephrased without a conjunction, e.g. "Mara is Tobin's sister").
const CONJUNCTIONS: &[&str] = &["and", "but", "or", "while", "whereas", "although", "however", "because", "yet"];

/// Non-blocking hint when a fact statement looks compound (multiple sentences,
/// semicolons, or conjunctions). Never enforced; meant as a quiet nudge toward
/// atomic facts and Fact Groups.
pub fn compound_fact_hint(statement: &str) -> Option<&'static str> {
    let trimmed = statement.trim();
    if trimmed.is_empty() {
        return None;
    }
    if trimmed.contains(';') || has_multiple_sentences(trimmed) {
        return Some(
            "This looks like multiple facts. Consider splitting it into a Fact Group of smaller atomic facts.",
        );
    }
    if has_conjunction(trimmed) {
        return Some(
            "Consider avoiding conjunctions (e.g. “Mara is Tobin’s sister”) or splitting this into a Fact Group.",
        );
    }
    None
}

fn has_multiple_sentences(text: &str) -> bool {
    let tokens: Vec<&str> = text.split_whitespace().collect();
    if tokens.len() < 2 {
        return false;
    }
    for token in tokens.iter().take(tokens.len().saturating_sub(1)) {
        let stripped = token.trim_end_matches(['"', '\'', '”', '’', ')']);
        let lower = stripped.to_lowercase();
        if ABBREVIATIONS.contains(&lower.as_str()) {
            continue;
        }
        if stripped.ends_with('.') || stripped.ends_with('!') || stripped.ends_with('?') {
            return true;
        }
    }
    false
}

fn has_conjunction(text: &str) -> bool {
    text.split_whitespace().any(|raw| {
        let word = raw.trim_matches(|c: char| !c.is_alphabetic()).to_lowercase();
        CONJUNCTIONS.contains(&word.as_str())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn group_rollup_covers_all_statuses() {
        use GroupKnowledgeStatus as S;
        use KnowledgeState as K;
        assert_eq!(GroupKnowledgeSummary::from_states([]).status, S::Unaware);
        assert_eq!(GroupKnowledgeSummary::from_states([K::Unaware, K::Unaware]).status, S::Unaware);
        assert_eq!(GroupKnowledgeSummary::from_states([K::Knows, K::Knows]).status, S::Full);
        assert_eq!(GroupKnowledgeSummary::from_states([K::Knows, K::Unaware]).status, S::Incomplete);
        assert_eq!(GroupKnowledgeSummary::from_states([K::Suspects, K::Unaware]).status, S::Incomplete);
        assert_eq!(GroupKnowledgeSummary::from_states([K::Knows, K::BelievesFalse]).status, S::Mixed);
        assert_eq!(GroupKnowledgeSummary::from_states([K::Suspects, K::BelievesFalse]).status, S::Mixed);
        assert_eq!(GroupKnowledgeSummary::from_states([K::BelievesFalse, K::Unaware]).status, S::Wrong);
        assert_eq!(GroupKnowledgeSummary::from_states([K::Forgot, K::Unaware]).status, S::Forgot);
    }

    #[test]
    fn compound_hint_nudges_without_false_positives_on_abbreviations() {
        assert!(compound_fact_hint("Admiral Hale is Mara's father.").is_none());
        assert!(compound_fact_hint("Dr. Voss built the harbour.").is_none());
        assert!(compound_fact_hint("Mara is Tobin's sister.").is_none());
        assert!(compound_fact_hint("Hale is Mara's father. He forged the ledger.").is_some());
        assert!(compound_fact_hint("Hale is Mara's father; Tobin knows.").is_some());
        assert!(compound_fact_hint("Mara and Tobin are siblings.").is_some());
        assert!(compound_fact_hint("He stole the key but lost the map.").is_some());
    }
}
