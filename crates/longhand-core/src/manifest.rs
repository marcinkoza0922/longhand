//! `longhand.toml`, the file that marks a folder as a Longhand project.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::levels::ManuscriptSettings;
use crate::num::LossyFrom;
use crate::research::ImageOverrides;

pub(crate) mod edit;
pub use edit::set_key;

pub const MANIFEST_FILE: &str = "longhand.toml";

/// Existing single novels retain format 4. Readers of 4 ignore a role
/// and would silently combine a series into one book.
pub const SINGLE_FORMAT: u32 = 4;
pub const SERIES_FORMAT: u32 = 5;
pub const DRAFT_FORMAT: u32 = 6;
pub const TEMPLATE_FORMAT: u32 = 7;
pub const FIELDS_FORMAT: u32 = 8;
/// Individual binder items carry their own role and can be nested freely.
pub const ITEM_FORMAT: u32 = 10;
/// Plain folders and documents with subtree exclusions and collation hints.
pub const COLLATION_FORMAT: u32 = 11;
pub const FORMAT_VERSION: u32 = COLLATION_FORMAT;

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
    #[serde(default, skip_serializing_if = "crate::draft::Styles::is_empty")]
    pub styles: crate::draft::Styles,
    #[serde(default, skip_serializing_if = "crate::templates::Templates::is_default")]
    pub templates: crate::templates::Templates,
    /// The levels above the scene (`[[manuscript.level]]`).
    #[serde(default, skip_serializing_if = "ManuscriptSettings::is_default")]
    pub manuscript: ManuscriptSettings,
    /// Version-control settings (`[versioning]`).
    #[serde(default, skip_serializing_if = "Versioning::is_default")]
    pub versioning: Versioning,
    /// Spelling and grammar settings (`[language]`).
    #[serde(default, skip_serializing_if = "LanguageSettings::is_default")]
    pub language: LanguageSettings,
    /// Timeline settings (`[timeline]`).
    #[serde(default, skip_serializing_if = "TimelineSettings::is_default")]
    pub timeline: TimelineSettings,
    /// Word goals (`[goals]`).
    #[serde(default, skip_serializing_if = "Goals::is_default")]
    pub goals: Goals,
    /// Revision passes (`[revision]`).
    #[serde(default, skip_serializing_if = "RevisionSettings::is_default")]
    pub revision: RevisionSettings,
    /// Export settings (`[export]`).
    #[serde(default, skip_serializing_if = "ExportSettings::is_default")]
    pub export: ExportSettings,
    /// The project's own answers for images added to `research/`
    /// (`[images]`), overriding the app's.
    #[serde(default, skip_serializing_if = "ImageOverrides::is_default")]
    pub images: ImageOverrides,
    /// What opens with the project (`[startup]`), overriding the writer's
    /// own `[startup]` in `config.toml`.
    #[serde(default, skip_serializing_if = "StartupSettings::is_default")]
    pub startup: StartupSettings,
    /// Keys this version doesn't know, kept so they survive a save.
    #[serde(flatten)]
    pub extra: toml::Table,
}

impl Manifest {
    pub fn check_format(&self) -> crate::Result<()> {
        self.templates.validate()?;
        if self.format < FIELDS_FORMAT && !self.manuscript.fields.is_empty() {
            return Err(crate::Error::Invalid("custom manuscript fields require format 8".into()));
        }
        if self.format < TEMPLATE_FORMAT && (!self.templates.is_default()
            || self.manuscript.books.values().any(|book| !book.templates.is_empty())) {
            return Err(crate::Error::Invalid("templates require format 7".into()));
        }
        if !crate::draft::validate(&self.styles) || (!self.styles.is_empty() && self.format < DRAFT_FORMAT) {
            return Err(crate::Error::Invalid("invalid draft styles or missing format 6".into()));
        }
        let series = self.manuscript.levels.has_manuscripts();
        let message = match self.format {
            SINGLE_FORMAT if !series => return Ok(()),
            DRAFT_FORMAT | TEMPLATE_FORMAT | FIELDS_FORMAT | 9 | ITEM_FORMAT | FORMAT_VERSION => return Ok(()),
            SERIES_FORMAT if series => return Ok(()),
            SINGLE_FORMAT => "a manuscript role requires project format 5".to_owned(),
            SERIES_FORMAT => "format 5 needs at least one manuscript level".to_owned(),
            n if n > FORMAT_VERSION => format!(
                "this project uses format {n}, but this version of Longhand only understands formats 4 through {FORMAT_VERSION}, please update Longhand"
            ),
            n => format!("this project was made by an older version of Longhand (format {n}). Longhand opens formats 4 through {FORMAT_VERSION}"),
        };
        Err(crate::Error::Invalid(message))
    }

    pub fn new(title: impl Into<String>) -> Self {
        Self {
            format: SINGLE_FORMAT,
            styles: Default::default(),
            templates: Default::default(),
            id: Uuid::new_v4(),
            title: title.into(),
            author: String::new(),
            manuscript: ManuscriptSettings::default(),
            versioning: Versioning::default(),
            language: LanguageSettings::default(),
            timeline: TimelineSettings::default(),
            goals: Goals::default(),
            revision: RevisionSettings::default(),
            export: ExportSettings::default(),
            images: ImageOverrides::default(),
            startup: StartupSettings::default(),
            extra: toml::Table::new(),
        }
    }
}

/// What opens with a project (`docs/design/ui/README.md#startup`):
/// `[startup] open` in the writer's `config.toml`, or in a project's
/// `longhand.toml` to override it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum StartupOpen {
    /// The item open last, with the cursor where it was.
    #[default]
    LastPosition,
    /// The Progress view: the manuscript against its goals.
    Progress,
    /// The timeline.
    Timeline,
    /// The findings: plot holes, loose ends and the like.
    Findings,
    /// The corkboard: a card per scene.
    Corkboard,
    /// The outline: a table of the scenes.
    Outline,
    /// Nothing: the editor area is empty.
    None,
}

/// `[startup]` in `longhand.toml`: the project's own choice of what opens
/// with it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct StartupSettings {
    /// `None`: the writer's own setting.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub open: Option<StartupOpen>,
    /// Keys this version doesn't know.
    #[serde(flatten)]
    pub extra: toml::Table,
}

impl StartupSettings {
    pub fn is_default(&self) -> bool {
        self == &Self::default()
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

/// `[goals]` in `longhand.toml`: word goals
/// (`docs/design/editor/writing-aids.md`). All optional; a scene's own goal
/// is its `goal_words`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Goals {
    /// The manuscript's target, in words.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub words: Option<u64>,
    /// The date the manuscript should be done, `YYYY-MM-DD`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deadline: Option<String>,
    /// Words a day.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub daily: Option<u64>,
    /// The goal a new writing session starts with.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub session: Option<u64>,
    /// Keys this version doesn't know.
    #[serde(flatten)]
    pub extra: toml::Table,
}

impl Goals {
    pub fn is_default(&self) -> bool {
        self == &Self::default()
    }
}

/// `[export]` in `longhand.toml` (`docs/design/import-export/export.md`). The
/// writer's own contact block for a standard manuscript is in the app's
/// config, not here.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ExportSettings {
    /// The name on the cover; empty means the manifest's `author`.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub byline: String,
    /// Between scenes, outside a standard manuscript; default `* * *`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scene_break: Option<String>,
    /// The lowest status exported; `None` exports every scene.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub include: Option<crate::scene::SceneStatus>,
    /// The EPUB's cover image, relative to the project.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cover: Option<String>,
    /// Keys this version doesn't know.
    #[serde(flatten)]
    pub extra: toml::Table,
}

impl ExportSettings {
    pub fn is_default(&self) -> bool {
        self == &Self::default()
    }
}

/// `[revision]` in `longhand.toml`: the project's revision passes
/// (`docs/design/revision-tools.md`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RevisionSettings {
    /// Deleted passes can still be named by sessions, reviews and findings.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub retired_ids: Vec<crate::Slug>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub passes: Vec<RevisionPass>,
    /// Keys this version doesn't know.
    #[serde(flatten)]
    pub extra: toml::Table,
}

impl RevisionSettings {
    pub fn is_default(&self) -> bool {
        self == &Self::default()
    }
}

/// A named revision pass: edits made while it is active are marked with
/// `revision` annotations that name its `id`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RevisionPass {
    pub id: crate::Slug,
    pub name: String,
    /// A semantic palette slot, `thread-1` … `thread-8`.
    pub color: String,
    /// Keys this version doesn't know.
    #[serde(flatten)]
    pub extra: toml::Table,
}

/// `[versioning]` in `longhand.toml`: limits that keep large files out of
/// automatic commits (see `docs/design/version-control/README.md`).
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
    /// Push to the remote after each of the app's commits.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub auto_push: bool,
}

impl Default for Versioning {
    fn default() -> Self {
        Self { max_file_mb: 10., max_binaries_mb: 200., allow_large: Vec::new(), auto_push: false }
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
    u64::lossy_from(mb.max(0.) * 1024. * 1024.)
}

/// A specific diagnostic silenced in this project: a Harper rule name and
/// the exact flagged text to ignore.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct IgnoredDiagnostic {
    pub rule: String,
    pub text: String,
}

/// `[language]` in `longhand.toml`: the project dictionary and Harper rules
/// turned off (see `docs/design/editor/language-tools.md`).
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
    /// Specific issues to ignore: a Harper rule and the exact flagged text.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub ignored: Vec<IgnoredDiagnostic>,
}

impl LanguageSettings {
    pub fn is_default(&self) -> bool {
        self == &Self::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn startup_is_read_and_left_out_when_unset() {
        let manifest = Manifest::new("Harbour");
        let text = toml::to_string(&manifest).unwrap();
        assert!(!text.contains("startup"), "{text}");
        let text = format!("{text}\n[startup]\nopen = \"progress\"\n");
        let manifest: Manifest = toml::from_str(&text).unwrap();
        assert_eq!(manifest.startup.open, Some(StartupOpen::Progress));
        assert!(manifest.extra.is_empty(), "not kept as an unknown key");
    }
}
