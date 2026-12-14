//! `longhand.toml`, the file that marks a folder as a Longhand project.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub const MANIFEST_FILE: &str = "longhand.toml";

/// Version of the on-disk format this build writes.
pub const FORMAT_VERSION: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Manifest {
    /// On-disk format version, for future migrations.
    pub format: u32,
    /// Stable identity of the project. Caches and UI state are keyed by it,
    /// so moving the folder loses nothing.
    pub id: Uuid,
    pub title: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub author: String,
    /// Version-control settings (`[versioning]`).
    #[serde(default, skip_serializing_if = "Versioning::is_default")]
    pub versioning: Versioning,
    /// Spelling and grammar settings (`[language]`).
    #[serde(default, skip_serializing_if = "LanguageSettings::is_default")]
    pub language: LanguageSettings,
    /// Timeline settings (`[timeline]`).
    #[serde(default, skip_serializing_if = "TimelineSettings::is_default")]
    pub timeline: TimelineSettings,
    /// Keys this version doesn't know, kept so they survive a save.
    #[serde(flatten)]
    pub extra: toml::Table,
}

impl Manifest {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            format: FORMAT_VERSION,
            id: Uuid::new_v4(),
            title: title.into(),
            author: String::new(),
            versioning: Versioning::default(),
            language: LanguageSettings::default(),
            timeline: TimelineSettings::default(),
            extra: toml::Table::new(),
        }
    }
}

/// `[timeline]` in `longhand.toml`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TimelineSettings {
    /// The default calendar's id; the built-in `gregorian` if absent.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub calendar: Option<crate::Slug>,
    /// Keys this version doesn't know.
    #[serde(flatten)]
    pub extra: toml::Table,
}

impl TimelineSettings {
    pub fn is_default(&self) -> bool {
        self == &Self::default()
    }
}

/// `[versioning]` in `longhand.toml`: limits that keep large files out of
/// automatic commits (see `docs/design.md` §7).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Versioning {
    /// Largest single file committed automatically, in MB.
    pub max_file_mb: f64,
    /// Largest total size of all binary files, in MB.
    pub max_binaries_mb: f64,
    /// Files the writer chose to commit even though they exceed a limit,
    /// relative to the project root with `/` separators.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub allow_large: Vec<String>,
}

impl Default for Versioning {
    fn default() -> Self {
        Self { max_file_mb: 10., max_binaries_mb: 200., allow_large: Vec::new() }
    }
}

impl Versioning {
    pub fn is_default(&self) -> bool {
        self == &Self::default()
    }

    pub fn max_file_bytes(&self) -> u64 {
        mb_to_bytes(self.max_file_mb)
    }

    pub fn max_binaries_bytes(&self) -> u64 {
        mb_to_bytes(self.max_binaries_mb)
    }
}

fn mb_to_bytes(mb: f64) -> u64 {
    (mb.max(0.) * 1024. * 1024.) as u64
}

/// `[language]` in `longhand.toml`: the project dictionary and Harper rules
/// turned off (see `docs/design.md` §5, Language tools).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct LanguageSettings {
    /// English spelling to check against: `american` (the default),
    /// `british`, `canadian`, `australian` or `indian`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dialect: Option<String>,
    /// Words accepted as spelled right, besides entity names and aliases.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub dictionary: Vec<String>,
    /// Harper rule names to turn off, in addition to
    /// `crate::language::DEFAULT_DISABLED_RULES`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub disabled_rules: Vec<String>,
    /// Rules to turn on: defaults turned off, or Harper rules that are off
    /// by default. `disabled_rules` wins over this.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub enabled_rules: Vec<String>,
}

impl LanguageSettings {
    pub fn is_default(&self) -> bool {
        self == &Self::default()
    }
}
