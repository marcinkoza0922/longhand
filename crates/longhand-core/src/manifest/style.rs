//! Manuscript stylistic settings (`[manuscript.style]`) and agent
//! guidelines (`[manuscript.agent]`), shared by `longhand.toml`,
//! `AGENTS.md` generation, MCP guidance, and the local tense checker.

use serde::{Deserialize, Serialize};

/// Narration style / point of view (`[manuscript.style] narration`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum NarrationStyle {
    FirstPerson,
    SecondPerson,
    ThirdLimited,
    ThirdOmniscient,
    ThirdObjective,
    Mixed,
}

impl NarrationStyle {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::FirstPerson => "first-person",
            Self::SecondPerson => "second-person",
            Self::ThirdLimited => "third-limited",
            Self::ThirdOmniscient => "third-omniscient",
            Self::ThirdObjective => "third-objective",
            Self::Mixed => "mixed",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::FirstPerson => "First person",
            Self::SecondPerson => "Second person",
            Self::ThirdLimited => "Third person limited",
            Self::ThirdOmniscient => "Third person omniscient",
            Self::ThirdObjective => "Third person objective",
            Self::Mixed => "Mixed / epistolary",
        }
    }

    pub const fn instruction(self) -> &'static str {
        match self {
            Self::FirstPerson => {
                "Narration is first person. Flag unintended slips into another grammatical person \
                 or perceptions the narrator could not have."
            }
            Self::SecondPerson => {
                "Narration is second person. Flag unintended slips into first- or third-person narration."
            }
            Self::ThirdLimited => {
                "Narration is third person limited. Flag head-hopping and thoughts, perceptions, or \
                 knowledge unavailable to the scene’s POV character."
            }
            Self::ThirdOmniscient => {
                "Narration is third person omniscient. Flag awkward or confusing POV transitions \
                 rather than treating narrator knowledge as an error."
            }
            Self::ThirdObjective => {
                "Narration is third person objective. Flag direct access to internal thoughts or \
                 feelings not shown through action or dialogue."
            }
            Self::Mixed => {
                "Narration uses mixed or epistolary styles. Respect intentional shifts between \
                 formats or narrators; flag only jarring unintended slips."
            }
        }
    }
}

/// Primary narrative tense (`[manuscript.style] tense`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum NarrativeTense {
    Past,
    Present,
    Mixed,
}

impl NarrativeTense {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Past => "past",
            Self::Present => "present",
            Self::Mixed => "mixed",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Past => "Past",
            Self::Present => "Present",
            Self::Mixed => "Mixed / intentional shifts",
        }
    }

    pub const fn instruction(self) -> &'static str {
        match self {
            Self::Past => {
                "Narrative tense is past. Flag unintended present-tense slips in narration or \
                 dialogue tags, ignoring dialogue, direct thoughts, quoted documents, and \
                 deliberate flashbacks."
            }
            Self::Present => {
                "Narrative tense is present. Flag unintended past-tense slips in narration or \
                 dialogue tags, allowing intentional backstory and prior events."
            }
            Self::Mixed => {
                "Narrative tense intentionally shifts. Flag only unintended slips within a passage."
            }
        }
    }
}

/// Broad setting / world category (`[manuscript.style] world_type`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum WorldType {
    Contemporary,
    Historical,
    Fantasy,
    Scifi,
    Other,
}

impl WorldType {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Contemporary => "contemporary",
            Self::Historical => "historical",
            Self::Fantasy => "fantasy",
            Self::Scifi => "scifi",
            Self::Other => "other",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Contemporary => "Contemporary / real-world",
            Self::Historical => "Historical",
            Self::Fantasy => "Secondary-world fantasy",
            Self::Scifi => "Science fiction / speculative",
            Self::Other => "Other",
        }
    }
}

/// Dialogue quotation mark convention (`[manuscript.style] quotes`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum QuoteStyle {
    #[default]
    Double,
    Single,
}

impl QuoteStyle {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Double => "double",
            Self::Single => "single",
        }
    }
}

/// Internal thought formatting convention (`[manuscript.style] thoughts`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ThoughtStyle {
    #[default]
    Italics,
    Plain,
}

impl ThoughtStyle {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Italics => "italics",
            Self::Plain => "plain",
        }
    }
}

/// A toggleable prebaked agent review guideline.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PrebakedGuideline {
    pub id: &'static str,
    pub label: &'static str,
    pub description: &'static str,
    pub instruction: &'static str,
}

/// The built-in prebaked guidelines offered in Manuscript settings.
pub const PREBAKED_GUIDELINES: &[PrebakedGuideline] = &[
    PrebakedGuideline {
        id: "anachronisms",
        label: "Historical anachronisms",
        description: "Flag objects, technology, customs, terminology or idioms out of place for the era or setting.",
        instruction: "Check for historical anachronisms (objects, technology, customs, terminology, or idioms out of place for the setting/era) and flag them on review.",
    },
    PrebakedGuideline {
        id: "factual-accuracy",
        label: "Factual accuracy",
        description: "Flag scientific, political, religious or geographical errors, distinguishing verified conflicts from uncertainties.",
        instruction: "Check for scientific, political, religious, and geographical errors and flag them on review. Distinguish verified conflicts from assumptions needing confirmation.",
    },
    PrebakedGuideline {
        id: "earth-references",
        label: "Earth and real-world references",
        description: "Flag idioms, eponyms or allusions tied to Earth history or geography in secondary worlds.",
        instruction: "Flag idioms, eponyms, or allusions tied to real-world Earth history or geography unless established in the Codex.",
    },
    PrebakedGuideline {
        id: "pov-continuity",
        label: "POV knowledge and continuity",
        description: "Flag characters acting on facts they have not learned yet, using the Codex and Knowledge Matrix.",
        instruction: "Flag characters acting on facts they have not learned yet, cross-referencing the Codex and Knowledge Matrix.",
    },
    PrebakedGuideline {
        id: "character-voice",
        label: "Character voice and dialogue",
        description: "Flag dialogue or internal thought that drifts from a character’s established voice or register.",
        instruction: "Flag dialogue or internal thought that drifts out of a character’s established voice, era, or Codex profile.",
    },
    PrebakedGuideline {
        id: "repetition-filters",
        label: "Repetition and filter words",
        description: "Flag unintentional repeated phrasing, crutch words or distancing filter words.",
        instruction: "Flag unintentional repeated phrasing, crutch words, or distancing filter words (e.g. “she saw that”, “he felt”).",
    },
];

/// Find a prebaked guideline by its stable id.
pub fn prebaked_guideline(id: &str) -> Option<&'static PrebakedGuideline> {
    PREBAKED_GUIDELINES.iter().find(|g| g.id == id)
}

/// `[manuscript.style]` (or `[manuscript.books.<id>.style]`).
/// Every field is optional so per-book overrides inherit independently.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct StyleSettings {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub narration: Option<NarrationStyle>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tense: Option<NarrativeTense>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub world_type: Option<WorldType>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub setting: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub quotes: Option<QuoteStyle>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub thoughts: Option<ThoughtStyle>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tone: Option<String>,
    /// Keys this version doesn't know.
    #[serde(flatten)]
    pub extra: toml::Table,
}

impl StyleSettings {
    pub fn is_default(&self) -> bool {
        self == &Self::default()
    }

    pub fn effective_quotes(&self) -> QuoteStyle {
        self.quotes.unwrap_or_default()
    }

    pub fn effective_thoughts(&self) -> ThoughtStyle {
        self.thoughts.unwrap_or_default()
    }

    /// Overlay per-book overrides on top of project defaults.
    pub fn overlay(&self, over: &Self) -> Self {
        Self {
            narration: over.narration.or(self.narration),
            tense: over.tense.or(self.tense),
            world_type: over.world_type.or(self.world_type),
            setting: over.setting.clone().or_else(|| self.setting.clone()),
            quotes: over.quotes.or(self.quotes),
            thoughts: over.thoughts.or(self.thoughts),
            tone: over.tone.clone().or_else(|| self.tone.clone()),
            extra: if over.extra.is_empty() { self.extra.clone() } else { over.extra.clone() },
        }
    }

    /// A terse one-line summary for `AGENTS.md` (empty when nothing is set).
    pub fn summary(&self) -> String {
        let mut parts = Vec::new();
        if let Some(n) = self.narration {
            parts.push(n.label().to_owned());
        }
        if let Some(t) = self.tense {
            parts.push(format!("{} tense", t.label().to_lowercase()));
        }
        if let Some(w) = self.world_type {
            parts.push(w.label().to_owned());
        }
        if let Some(s) = self.setting.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            parts.push(s.to_owned());
        }
        if let Some(t) = self.tone.as_deref().map(str::trim).filter(|t| !t.is_empty()) {
            parts.push(t.to_owned());
        }
        parts.join(" · ")
    }
}

/// `[manuscript.agent]` (or `[manuscript.books.<id>.agent]`).
/// Both fields are optional so per-book overrides inherit independently.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AgentSettings {
    /// Enabled prebaked guideline IDs from [`PREBAKED_GUIDELINES`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub guidelines: Option<Vec<String>>,
    /// Freeform writer instructions rendered into `AGENTS.md`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub instructions: Option<String>,
    /// Keys this version doesn't know.
    #[serde(flatten)]
    pub extra: toml::Table,
}

impl AgentSettings {
    pub fn is_default(&self) -> bool {
        self == &Self::default()
    }

    /// Overlay per-book overrides on top of project defaults.
    pub fn overlay(&self, over: &Self) -> Self {
        Self {
            guidelines: over.guidelines.clone().or_else(|| self.guidelines.clone()),
            instructions: over.instructions.clone().or_else(|| self.instructions.clone()),
            extra: if over.extra.is_empty() { self.extra.clone() } else { over.extra.clone() },
        }
    }

    pub fn guideline_list(&self) -> &[String] {
        self.guidelines.as_deref().unwrap_or(&[])
    }

    pub fn has_guideline(&self, id: &str) -> bool {
        self.guideline_list().iter().any(|g| g == id)
    }

    pub fn instructions_text(&self) -> &str {
        self.instructions.as_deref().unwrap_or("").trim()
    }
}

/// Render effective `style` and `agent` settings as compact Markdown bullets
/// and an optional instructions subsection. Returns an empty string when no
/// style or agent guidance is configured.
pub fn render_guidelines(style: &StyleSettings, agent: &AgentSettings) -> String {
    let mut out = String::new();
    let summary = style.summary();
    if !summary.is_empty() {
        out.push_str(&format!("Style: {summary}\n"));
    }
    let mut bullets = Vec::new();
    if let Some(n) = style.narration {
        bullets.push(n.instruction().to_owned());
    }
    if let Some(t) = style.tense {
        bullets.push(t.instruction().to_owned());
    }
    for id in agent.guideline_list() {
        if let Some(g) = prebaked_guideline(id) {
            bullets.push(g.instruction.to_owned());
        }
    }
    if !bullets.is_empty() {
        if !out.is_empty() {
            out.push('\n');
        }
        for bullet in bullets {
            out.push_str(&format!("- {bullet}\n"));
        }
    }
    let instructions = agent.instructions_text();
    if !instructions.is_empty() {
        if !out.is_empty() {
            out.push('\n');
        }
        out.push_str("### Manuscript-specific instructions\n\n");
        out.push_str(instructions);
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overlay_inherits_missing_fields() {
        let base = StyleSettings {
            narration: Some(NarrationStyle::ThirdLimited),
            tense: Some(NarrativeTense::Past),
            setting: Some("1920s London".into()),
            ..StyleSettings::default()
        };
        let over = StyleSettings {
            tense: Some(NarrativeTense::Present),
            ..StyleSettings::default()
        };
        let merged = base.overlay(&over);
        assert_eq!(merged.narration, Some(NarrationStyle::ThirdLimited));
        assert_eq!(merged.tense, Some(NarrativeTense::Present));
        assert_eq!(merged.setting.as_deref(), Some("1920s London"));
    }

    #[test]
    fn renders_compact_guidelines() {
        let style = StyleSettings {
            narration: Some(NarrationStyle::FirstPerson),
            tense: Some(NarrativeTense::Past),
            world_type: Some(WorldType::Historical),
            setting: Some("1890s Vienna".into()),
            ..StyleSettings::default()
        };
        let agent = AgentSettings {
            guidelines: Some(vec!["anachronisms".into()]),
            instructions: Some("Keep the narrator unreliable about dates.".into()),
            extra: toml::Table::new(),
        };
        let md = render_guidelines(&style, &agent);
        assert!(md.contains("Style: First person · past tense · Historical · 1890s Vienna"));
        assert!(md.contains("Narration is first person."));
        assert!(md.contains("Narrative tense is past."));
        assert!(md.contains("historical anachronisms"));
        assert!(md.contains("### Manuscript-specific instructions"));
        assert!(md.contains("Keep the narrator unreliable about dates."));
    }
}
