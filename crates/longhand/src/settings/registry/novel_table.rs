//! The manuscript's settings, `longhand.toml`, as Manuscript settings show them
//! (`docs/design/improvements/manuscript-settings.md`). A test checks that this
//! table and `longhand_core::manifest::Manifest` name the same keys.
//!
//! Pages are divided into **This manuscript** (here) and **All manuscripts**
//! (in [`shared`]).

mod shared;

use super::{Choice, Control, GIT_REMOTE, Lit, NumberRange, Scope, Setting};
use crate::progress::GoalField;
use shared::{IMAGES, SCHEMAS, TIMELINE, VERSION_CONTROL, WORLD};

const MANUSCRIPT: &str = "Manuscript";
const AGENT: &str = "Agent instructions";
const LANGUAGE: &str = "Language";
const GOALS: &str = "Goals";
const EXPORT: &str = "Export";
const TEMPLATES: &str = "Templates";

pub const THIS_MANUSCRIPT_SECTION: &str = "This manuscript";
pub const ALL_MANUSCRIPTS_SECTION: &str = "All manuscripts";

/// Which rail section a page belongs to.
pub(super) fn page_section(page: &'static str) -> Option<&'static str> {
    match page {
        MANUSCRIPT | AGENT | LANGUAGE | GOALS | EXPORT | TEMPLATES => Some(THIS_MANUSCRIPT_SECTION),
        SCHEMAS | WORLD | TIMELINE | VERSION_CONTROL | IMAGES => Some(ALL_MANUSCRIPTS_SECTION),
        _ => None,
    }
}

/// The page `workspace::VersionControlSettings` opens.
pub const VERSION_CONTROL_PAGE: &str = VERSION_CONTROL;

const WORDS: NumberRange = NumberRange { min: 1., max: 10_000_000., integer: true, unit: "words" };
const MEGABYTES: NumberRange = NumberRange { min: 0.1, max: 100_000., integer: false, unit: "MB" };

pub(super) fn settings() -> &'static [Setting] {
    static ALL: std::sync::OnceLock<Vec<Setting>> = std::sync::OnceLock::new();
    ALL.get_or_init(|| {
        let mut list = Vec::new();
        for s in THIS_MANUSCRIPT.iter().chain(shared::SETTINGS.iter()) {
            list.push(copy_setting(s));
        }
        list
    })
}

fn copy_setting(s: &Setting) -> Setting {
    Setting {
        scope: s.scope,
        key: s.key,
        page: s.page,
        group: s.group,
        name: s.name,
        description: s.description,
        keywords: s.keywords,
        control: match &s.control {
            Control::Switch => Control::Switch,
            Control::Choice(c) => Control::Choice(c),
            Control::Number(r) => Control::Number(NumberRange { min: r.min, max: r.max, integer: r.integer, unit: r.unit }),
            Control::Text { placeholder } => Control::Text { placeholder },
            Control::Line { placeholder } => Control::Line { placeholder },
            Control::Lines { placeholder } => Control::Lines { placeholder },
            Control::Multiline { placeholder } => Control::Multiline { placeholder },
            Control::Guidelines => Control::Guidelines,
            Control::Key => Control::Key,
            Control::Theme { absent, offer_absent } => Control::Theme { absent, offer_absent: *offer_absent },
            Control::Font { absent } => Control::Font { absent },
            Control::Date => Control::Date,
            Control::Options { absent } => Control::Options { absent },
            Control::Rules { enabled } => Control::Rules { enabled },
            Control::Levels => Control::Levels,
            Control::Templates => Control::Templates,
            Control::Fields => Control::Fields,
            Control::World => Control::World,
            Control::Cover => Control::Cover,
            Control::Folder => Control::Folder,
        },
        default: s.default,
        manual: s.manual,
    }
}

const THIS_MANUSCRIPT: &[Setting] = &[
    // ---- This manuscript: Manuscript ----------------------------------------
    Setting {
        scope: Scope::Novel,
        key: "title",
        page: MANUSCRIPT,
        group: "The book",
        name: "Title",
        description: "Appears in the title bar and binder.",
        keywords: &["name", "book title", "rename", "project settings", "novel settings"],
        control: Control::Text { placeholder: "The title" },
        default: Lit::Required,
        manual: "settings.md#manuscript-settings",
    },
    Setting {
        scope: Scope::Novel,
        key: "author",
        page: MANUSCRIPT,
        group: "The book",
        name: "Author",
        description: "Used for commits when Git has no author name configured.",
        keywords: &["writer", "name", "pen name"],
        control: Control::Text { placeholder: "Your name" },
        default: Lit::Str(""),
        manual: "settings.md#manuscript-settings",
    },
    Setting {
        scope: Scope::Novel,
        key: "manuscript.stage",
        page: MANUSCRIPT,
        group: "The book",
        name: "Stage",
        description: "Changes what Progress and Issues emphasize.",
        keywords: &["plan", "draft", "revision", "editing", "proofreading", "complete"],
        control: Control::Choice(&[
            Choice { label: "Plan", value: Lit::Str("plan") },
            Choice { label: "Draft", value: Lit::Str("draft") },
            Choice { label: "Revision", value: Lit::Str("revision") },
            Choice { label: "Editing", value: Lit::Str("editing") },
            Choice { label: "Proofreading", value: Lit::Str("proofreading") },
            Choice { label: "Complete", value: Lit::Str("complete") },
        ]),
        default: Lit::Absent,
        manual: "settings.md#manuscript-settings",
    },
    Setting {
        scope: Scope::Novel,
        key: "manuscript.numbering_scope",
        page: MANUSCRIPT,
        group: "The book",
        name: "Numbering scope",
        description: "Number repeated collation hints in the binder. Direct parent restarts the count in each folder.",
        keywords: &["chapter", "act", "binder", "collation"],
        control: Control::Choice(&[
            Choice { label: "Whole manuscript", value: Lit::Str("whole_manuscript") },
            Choice { label: "Direct parent", value: Lit::Str("direct_parent") },
        ]),
        default: Lit::Str("whole_manuscript"),
        manual: "settings.md#manuscript-settings",
    },
    Setting {
        scope: Scope::Novel,
        key: "manuscript.style.narration",
        page: MANUSCRIPT,
        group: "Style and voice",
        name: "Narration style",
        description: "Guides agents on POV discipline and head-hopping.",
        keywords: &["pov", "point of view", "first person", "third person", "omniscient", "limited", "narrator"],
        control: Control::Choice(&[
            Choice { label: "Unspecified", value: Lit::Absent },
            Choice { label: "First person", value: Lit::Str("first-person") },
            Choice { label: "Second person", value: Lit::Str("second-person") },
            Choice { label: "Third person limited", value: Lit::Str("third-limited") },
            Choice { label: "Third person omniscient", value: Lit::Str("third-omniscient") },
            Choice { label: "Third person objective", value: Lit::Str("third-objective") },
            Choice { label: "Mixed / epistolary", value: Lit::Str("mixed") },
        ]),
        default: Lit::Absent,
        manual: "agents.md#your-own-instructions",
    },
    Setting {
        scope: Scope::Novel,
        key: "manuscript.style.tense",
        page: MANUSCRIPT,
        group: "Style and voice",
        name: "Narrative tense",
        description: "Guides agents on tense consistency and drives local tense checking.",
        keywords: &["past", "present", "tense", "grammar", "verb"],
        control: Control::Choice(&[
            Choice { label: "Unspecified", value: Lit::Absent },
            Choice { label: "Past", value: Lit::Str("past") },
            Choice { label: "Present", value: Lit::Str("present") },
            Choice { label: "Mixed / intentional shifts", value: Lit::Str("mixed") },
        ]),
        default: Lit::Absent,
        manual: "annotations.md#spelling-and-grammar",
    },
    Setting {
        scope: Scope::Novel,
        key: "manuscript.style.world_type",
        page: MANUSCRIPT,
        group: "Style and voice",
        name: "World type",
        description: "Grounds anachronism and factual-accuracy reviews.",
        keywords: &["genre", "historical", "fantasy", "scifi", "contemporary", "setting"],
        control: Control::Choice(&[
            Choice { label: "Unspecified", value: Lit::Absent },
            Choice { label: "Contemporary / real-world", value: Lit::Str("contemporary") },
            Choice { label: "Historical", value: Lit::Str("historical") },
            Choice { label: "Secondary-world fantasy", value: Lit::Str("fantasy") },
            Choice { label: "Science fiction / speculative", value: Lit::Str("scifi") },
            Choice { label: "Other", value: Lit::Str("other") },
        ]),
        default: Lit::Absent,
        manual: "agents.md#your-own-instructions",
    },
    Setting {
        scope: Scope::Novel,
        key: "manuscript.style.setting",
        page: MANUSCRIPT,
        group: "Style and voice",
        name: "Era and setting",
        description: "Optional time period, place or world premise.",
        keywords: &["era", "period", "place", "world", "anachronism"],
        control: Control::Text { placeholder: "e.g. 1920s London, or pre-industrial secondary world" },
        default: Lit::Absent,
        manual: "agents.md#your-own-instructions",
    },
    Setting {
        scope: Scope::Novel,
        key: "manuscript.style.quotes",
        page: MANUSCRIPT,
        group: "Style and voice",
        name: "Dialogue quotes",
        description: "Quotation mark style used to exclude dialogue during tense checking.",
        keywords: &["dialogue", "quotation", "single", "double", "uk", "us"],
        control: Control::Choice(&[
            Choice { label: "Double quotes (“…”)", value: Lit::Absent },
            Choice { label: "Single quotes (‘…’)", value: Lit::Str("single") },
        ]),
        default: Lit::Absent,
        manual: "annotations.md#spelling-and-grammar",
    },
    Setting {
        scope: Scope::Novel,
        key: "manuscript.style.thoughts",
        page: MANUSCRIPT,
        group: "Style and voice",
        name: "Internal thoughts",
        description: "Whether italics mark internal thoughts skipped by the tense checker.",
        keywords: &["italics", "thoughts", "interiority", "tense"],
        control: Control::Choice(&[
            Choice { label: "Italics", value: Lit::Absent },
            Choice { label: "Plain text", value: Lit::Str("plain") },
        ]),
        default: Lit::Absent,
        manual: "annotations.md#spelling-and-grammar",
    },
    Setting {
        scope: Scope::Novel,
        key: "manuscript.style.tone",
        page: MANUSCRIPT,
        group: "Style and voice",
        name: "Genre and tone",
        description: "Optional audience, genre and register note for agents.",
        keywords: &["voice", "register", "tone", "audience", "genre"],
        control: Control::Text { placeholder: "e.g. Adult literary fiction; dry, restrained prose" },
        default: Lit::Absent,
        manual: "agents.md#your-own-instructions",
    },
    // ---- This manuscript: Agent instructions --------------------------------
    Setting {
        scope: Scope::Novel,
        key: "manuscript.agent.guidelines",
        page: AGENT,
        group: "Prebaked guidelines",
        name: "Review guidelines",
        description: "Added automatically to AGENTS.md. Narration style and tense rules are included whenever set on the Manuscript page.",
        keywords: &["agents", "AGENTS.md", "anachronism", "factual", "earth", "pov", "voice", "repetition", "instructions", "standing"],
        control: Control::Guidelines,
        default: Lit::Absent,
        manual: "agents.md#your-own-instructions",
    },
    Setting {
        scope: Scope::Novel,
        key: "manuscript.agent.instructions",
        page: AGENT,
        group: "Custom instructions",
        name: "Manuscript instructions",
        description: "Written into AGENTS.md for agents reviewing this manuscript.",
        keywords: &["agents", "AGENTS.md", "prompt", "standing instructions", "editorial", "notes"],
        control: Control::Multiline { placeholder: "e.g. The narrator is unreliable about dates in 1157 — do not flag contradictions in her memory." },
        default: Lit::Absent,
        manual: "agents.md#your-own-instructions",
    },
    // ---- This manuscript: Language ------------------------------------------
    Setting {
        scope: Scope::Novel,
        key: "language.dialect",
        page: LANGUAGE,
        group: "Spelling",
        name: "Dialect",
        description: "The English spelling to check against.",
        keywords: &["locale", "british", "american", "spelling", "colour", "language"],
        control: Control::Choice(&[
            Choice { label: "American", value: Lit::Absent },
            Choice { label: "British", value: Lit::Str("british") },
            Choice { label: "Canadian", value: Lit::Str("canadian") },
            Choice { label: "Australian", value: Lit::Str("australian") },
            Choice { label: "Indian", value: Lit::Str("indian") },
        ]),
        default: Lit::Absent,
        manual: "annotations.md#spelling-and-grammar",
    },
    Setting {
        scope: Scope::Novel,
        key: "language.dictionary",
        page: LANGUAGE,
        group: "Spelling",
        name: "Dictionary",
        description: "Add custom spellings, one per line. Longhand recognizes Codex names automatically.",
        keywords: &["spell check", "spellcheck", "words", "add word", "custom dictionary"],
        control: Control::Lines { placeholder: "One word per line" },
        default: Lit::List(&[]),
        manual: "annotations.md#the-dictionary",
    },
    Setting {
        scope: Scope::Novel,
        key: "language.check_tense",
        page: LANGUAGE,
        group: "Grammar",
        name: "Check narrative tense",
        description: "Flag likely tense slips in narration against the manuscript’s narrative tense, skipping dialogue, italics and blockquotes.",
        keywords: &["tense", "past", "present", "verb", "consistency", "grammar", "harper"],
        control: Control::Switch,
        default: Lit::Bool(true),
        manual: "annotations.md#spelling-and-grammar",
    },
    Setting {
        scope: Scope::Novel,
        key: "language.disabled_rules",
        page: LANGUAGE,
        group: "Grammar",
        name: "Grammar rules",
        description: "Some rules are off by default because they often flag intentional phrasing in fiction.",
        keywords: &["harper", "lint", "checker", "style", "proofread", "turn off", "disable"],
        control: Control::Rules { enabled: "language.enabled_rules" },
        default: Lit::List(&[]),
        manual: "annotations.md#spelling-and-grammar",
    },
    // ---- This manuscript: Goals ---------------------------------------------
    Setting {
        scope: Scope::Novel,
        key: "goals.words",
        page: GOALS,
        group: "The manuscript",
        name: GoalField::Words.label(),
        description: GoalField::Words.hint(),
        keywords: &["word count", "target", "length", "progress", "manuscript words"],
        control: Control::Number(WORDS),
        default: Lit::Absent,
        manual: "goals.md#project-goals",
    },
    Setting {
        scope: Scope::Novel,
        key: "goals.deadline",
        page: GOALS,
        group: "The manuscript",
        name: GoalField::Deadline.label(),
        description: GoalField::Deadline.hint(),
        keywords: &["due date", "finish", "date", "schedule"],
        control: Control::Date,
        default: Lit::Absent,
        manual: "goals.md#project-goals",
    },
    Setting {
        scope: Scope::Novel,
        key: "goals.daily",
        page: GOALS,
        group: "Writing",
        name: GoalField::Daily.label(),
        description: GoalField::Daily.hint(),
        keywords: &["words a day", "streak", "habit", "target"],
        control: Control::Number(WORDS),
        default: Lit::Absent,
        manual: "goals.md#project-goals",
    },
    Setting {
        scope: Scope::Novel,
        key: "goals.session",
        page: GOALS,
        group: "Writing",
        name: GoalField::Session.label(),
        description: GoalField::Session.hint(),
        keywords: &["writing sprint", "session words", "target"],
        control: Control::Number(WORDS),
        default: Lit::Absent,
        manual: "goals.md#project-goals",
    },
    // ---- This manuscript: Export --------------------------------------------
    Setting {
        scope: Scope::Novel,
        key: "export.byline",
        page: EXPORT,
        group: "The book",
        name: "Byline",
        description: "Name on the cover. Leave blank to use the project default or author name.",
        keywords: &["pen name", "author name", "title page", "cover"],
        control: Control::Text { placeholder: "The Author" },
        default: Lit::Str(""),
        manual: "export.md#export-settings",
    },
    Setting {
        scope: Scope::Novel,
        key: "export.scene_break",
        page: EXPORT,
        group: "The book",
        name: "Scene break",
        description: "What separates scenes in an EPUB, a book PDF and Markdown. A standard manuscript always uses #.",
        keywords: &["separator", "asterisks", "dinkus", "section break"],
        control: Control::Text { placeholder: "* * *" },
        default: Lit::Absent,
        manual: "export.md#export-settings",
    },
    Setting {
        scope: Scope::Novel,
        key: "export.include",
        page: EXPORT,
        group: "What is exported",
        name: "Minimum scene status",
        description: "Export scenes at or above this status. You can change it for each export.",
        keywords: &["status", "draft", "filter", "skip scenes", "include scenes from status"],
        control: Control::Choice(&[
            Choice { label: "Every scene", value: Lit::Absent },
            Choice { label: "Idea and up", value: Lit::Str("idea") },
            Choice { label: "Outline and up", value: Lit::Str("outline") },
            Choice { label: "Draft and up", value: Lit::Str("draft") },
            Choice { label: "Revised and up", value: Lit::Str("revised") },
            Choice { label: "Final only", value: Lit::Str("final") },
        ]),
        default: Lit::Absent,
        manual: "export.md#export-settings",
    },
    Setting {
        scope: Scope::Novel,
        key: "export.cover",
        page: EXPORT,
        group: "The book",
        name: "Cover",
        description: "EPUB image. Pictures outside the novel are copied to research/.",
        keywords: &["cover image", "picture", "epub", "artwork"],
        control: Control::Cover,
        default: Lit::Absent,
        manual: "export.md#export-settings",
    },
    // ---- This manuscript: Templates -----------------------------------------
    Setting {
        scope: Scope::Novel,
        key: "templates",
        page: TEMPLATES,
        group: "Manuscript",
        name: "Chapter and scene templates",
        description: "Edit shared templates and choose which ones to offer here. Saving uses format 7, which older versions cannot open.",
        keywords: &["heading", "separator", "marker", "ornament", "pov", "number", "Roman numerals", "decimal", "scene break", "style"],
        control: Control::Templates,
        default: Lit::Absent,
        manual: "structure.md#templates",
    },
];
