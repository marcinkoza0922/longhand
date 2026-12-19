//! Built-in and project-defined predicates for structured facts
//! (`codex/predicates.toml`).
//!
//! Each predicate defines how a structured Subject–Predicate–Object fact
//! projects from the subject's viewpoint, the object's viewpoint (inverse or
//! symmetric), and a third-party viewpoint (canonical statement), as well as
//! whether participants are assumed to know the fact by default.

use serde::{Deserialize, Serialize};

use crate::Slug;
use crate::entity::humanize;

/// Optional project file holding custom or overridden predicates.
pub const PREDICATES_FILE: &str = "codex/predicates.toml";

/// Built-in structured-fact category keys.
pub const CAT_RELATIONSHIPS: &str = "relationships";
pub const CAT_PREFERENCES: &str = "preferences";
pub const CAT_PLACES: &str = "places";
pub const CAT_AFFILIATIONS: &str = "affiliations";
pub const CAT_GEOGRAPHY: &str = "geography";
pub const CAT_POLITICS: &str = "politics";
pub const CAT_POSSESSIONS: &str = "possessions";

/// Ordered built-in categories as `(key, label)`.
pub const BUILTIN_CATEGORIES: [(&str, &str); 7] = [
    (CAT_RELATIONSHIPS, "Relationships"),
    (CAT_PREFERENCES, "Likes & dislikes"),
    (CAT_PLACES, "Places"),
    (CAT_AFFILIATIONS, "Affiliations"),
    (CAT_GEOGRAPHY, "Geography & borders"),
    (CAT_POLITICS, "Polity & rule"),
    (CAT_POSSESSIONS, "Inventory & possessions"),
];

/// Display label for a structured-fact category key.
pub fn category_label(category: &str) -> String {
    for (key, label) in BUILTIN_CATEGORIES {
        if key == category {
            return label.to_owned();
        }
    }
    humanize(category)
}

/// Which participants are assumed to know a structured fact by default (so it
/// stays out of their Knowledge list unless an explicit `[[state]]` exists).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SelfAwareness {
    /// Both subject and entity object know (e.g. mutual friendship, marriage).
    Both,
    /// Only the subject knows by default (e.g. likes, admires, secret parent).
    #[default]
    SubjectOnly,
    /// Neither side is assumed to know automatically.
    Neither,
}

/// What kind of target a predicate accepts.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TargetMode {
    /// Target must be a Codex entry (e.g. `friends_with`, `parent_of`).
    EntityOnly,
    /// Target can be either a Codex entry or free text (e.g. `likes`, `works_at`).
    #[default]
    EntityOrText,
    /// Target is always free text.
    TextOnly,
}

/// Definition of one structured-fact predicate.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PredicateDef {
    pub id: Slug,
    pub category: String,
    /// Label from the subject's viewpoint (e.g. `"Friends with"`, `"Parent of"`, `"Likes"`).
    pub label: String,
    /// Label from the object's viewpoint when directional (e.g. `"Child of"`, `"Resident"`).
    /// Ignored when `symmetric = true` (which reuses `label`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inverse_label: Option<String>,
    /// Whether `A rel B` means `B rel A`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub symmetric: bool,
    /// Default participant awareness for filtering Knowledge views.
    #[serde(default)]
    pub self_awareness: SelfAwareness,
    /// Whether the object is an entity, free text, or either.
    #[serde(default)]
    pub target_mode: TargetMode,
    /// Optional suggested Codex type IDs for the target picker.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub target_types: Vec<Slug>,
    /// Third-person template using `{subject}` and `{object}`, without trailing period
    /// (e.g. `"{subject} and {object} are friends"`).
    pub third_person: String,
}

impl PredicateDef {
    /// Label shown from the object's viewpoint.
    pub fn object_label(&self) -> &str {
        if self.symmetric {
            &self.label
        } else {
            self.inverse_label.as_deref().unwrap_or(&self.label)
        }
    }
}

/// Wrapper for `codex/facts/predicates.toml`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PredicateFile {
    #[serde(default, rename = "predicate", skip_serializing_if = "Vec::is_empty")]
    pub predicates: Vec<PredicateDef>,
}

impl PredicateFile {
    pub fn from_toml(text: &str) -> Result<Self, String> {
        toml::from_str(text).map_err(|e| e.to_string())
    }

    pub fn to_toml(&self) -> crate::Result<String> {
        toml::to_string_pretty(self).map_err(|e| crate::Error::serialize("predicates", e))
    }
}

/// Merged catalog of built-in predicates and project-specific custom predicates.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PredicateCatalog {
    all: Vec<PredicateDef>,
    custom: Vec<PredicateDef>,
}

impl Default for PredicateCatalog {
    fn default() -> Self {
        Self::builtin()
    }
}

impl PredicateCatalog {
    pub fn builtin() -> Self {
        Self { all: builtin_predicates(), custom: Vec::new() }
    }

    pub fn with_custom(custom: Vec<PredicateDef>) -> Self {
        let mut all = builtin_predicates();
        for def in &custom {
            if let Some(existing) = all.iter_mut().find(|p| p.id == def.id) {
                *existing = def.clone();
            } else {
                all.push(def.clone());
            }
        }
        Self { all, custom }
    }

    pub fn get(&self, id: &Slug) -> Option<&PredicateDef> {
        self.all.iter().find(|p| &p.id == id)
    }

    pub fn all(&self) -> &[PredicateDef] {
        &self.all
    }

    pub fn custom(&self) -> &[PredicateDef] {
        &self.custom
    }

    pub fn in_category(&self, category: &str) -> Vec<&PredicateDef> {
        self.all.iter().filter(|p| p.category == category).collect()
    }

    /// All categories in canonical order: built-in categories first, then any
    /// custom categories introduced by project predicates.
    pub fn categories(&self) -> Vec<(String, String)> {
        let mut out: Vec<(String, String)> =
            BUILTIN_CATEGORIES.iter().map(|(k, l)| ((*k).to_owned(), (*l).to_owned())).collect();
        for pred in &self.all {
            if !out.iter().any(|(k, _)| k == &pred.category) {
                out.push((pred.category.clone(), category_label(&pred.category)));
            }
        }
        out
    }
}

fn slug(s: &str) -> Slug {
    Slug::new(s).expect("built-in predicate slug is valid")
}

#[expect(clippy::too_many_arguments, reason = "compact constructor for the static built-in predicate table")]
fn pred(
    id: &str,
    category: &str,
    label: &str,
    inverse_label: Option<&str>,
    symmetric: bool,
    self_awareness: SelfAwareness,
    target_mode: TargetMode,
    target_types: &[&str],
    third_person: &str,
) -> PredicateDef {
    PredicateDef {
        id: slug(id),
        category: category.to_owned(),
        label: label.to_owned(),
        inverse_label: inverse_label.map(ToOwned::to_owned),
        symmetric,
        self_awareness,
        target_mode,
        target_types: target_types.iter().map(|t| slug(t)).collect(),
        third_person: third_person.to_owned(),
    }
}

/// Starter predicates shipped with Longhand.
pub fn builtin_predicates() -> Vec<PredicateDef> {
    use SelfAwareness::{Both, Neither, SubjectOnly};
    use TargetMode::{EntityOnly, EntityOrText};
    vec![
        // ---- Relationships -------------------------------------------------
        pred("friends-with", CAT_RELATIONSHIPS, "Friends with", None, true, Both, EntityOnly, &["character"], "{subject} and {object} are friends"),
        pred("sibling-of", CAT_RELATIONSHIPS, "Sibling of", None, true, Both, EntityOnly, &["character"], "{subject} and {object} are siblings"),
        pred("parent-of", CAT_RELATIONSHIPS, "Parent of", Some("Child of"), false, SubjectOnly, EntityOnly, &["character"], "{subject} is {object}'s parent"),
        pred("partner-of", CAT_RELATIONSHIPS, "Partner of", None, true, Both, EntityOnly, &["character"], "{subject} and {object} are partners"),
        pred("married-to", CAT_RELATIONSHIPS, "Married to", None, true, Both, EntityOnly, &["character"], "{subject} and {object} are married"),
        pred("enemies-with", CAT_RELATIONSHIPS, "Enemies with", None, true, Both, EntityOnly, &["character", "faction", "institution", "polity"], "{subject} and {object} are enemies"),
        pred("rival-of", CAT_RELATIONSHIPS, "Rival of", None, true, Both, EntityOnly, &["character", "faction", "institution", "polity"], "{subject} and {object} are rivals"),
        pred("ally-of", CAT_RELATIONSHIPS, "Ally of", None, true, Both, EntityOnly, &["character", "faction", "institution", "polity"], "{subject} and {object} are allies"),
        pred("at-war-with", CAT_RELATIONSHIPS, "At war with", None, true, Both, EntityOnly, &["polity", "faction"], "{subject} and {object} are at war"),
        pred("colleague-of", CAT_RELATIONSHIPS, "Colleague of", None, true, Both, EntityOnly, &["character"], "{subject} and {object} are colleagues"),
        pred("mentor-of", CAT_RELATIONSHIPS, "Mentor of", Some("Student of"), false, Both, EntityOnly, &["character"], "{subject} mentors {object}"),
        pred("admires", CAT_RELATIONSHIPS, "Admires", Some("Admired by"), false, SubjectOnly, EntityOnly, &["character"], "{subject} admires {object}"),
        pred("resents", CAT_RELATIONSHIPS, "Resents", Some("Resented by"), false, SubjectOnly, EntityOnly, &["character"], "{subject} resents {object}"),
        // ---- Likes & dislikes ----------------------------------------------
        pred("likes", CAT_PREFERENCES, "Likes", Some("Liked by"), false, SubjectOnly, EntityOrText, &[], "{subject} likes {object}"),
        pred("dislikes", CAT_PREFERENCES, "Dislikes", Some("Disliked by"), false, SubjectOnly, EntityOrText, &[], "{subject} dislikes {object}"),
        pred("fears", CAT_PREFERENCES, "Fears", Some("Feared by"), false, SubjectOnly, EntityOrText, &[], "{subject} fears {object}"),
        pred("wants", CAT_PREFERENCES, "Wants", Some("Wanted by"), false, SubjectOnly, EntityOrText, &[], "{subject} wants {object}"),
        pred("skilled-at", CAT_PREFERENCES, "Skilled at", None, false, SubjectOnly, EntityOrText, &[], "{subject} is skilled at {object}"),
        // ---- Places --------------------------------------------------------
        pred("lives-in", CAT_PLACES, "Lives in", Some("Resident"), false, SubjectOnly, EntityOrText, &["location"], "{subject} lives in {object}"),
        pred("lives-with", CAT_PLACES, "Lives with", None, true, Both, EntityOnly, &["character"], "{subject} lives with {object}"),
        pred("visiting", CAT_PLACES, "Visiting", Some("Visitor"), false, SubjectOnly, EntityOrText, &["location", "vehicle"], "{subject} is visiting {object}"),
        pred("imprisoned-in", CAT_PLACES, "Imprisoned in", Some("Prisoner"), false, SubjectOnly, EntityOrText, &["location", "institution", "vehicle"], "{subject} is imprisoned in {object}"),
        pred("travelling-through", CAT_PLACES, "Travelling through", Some("Traveller passing through"), false, SubjectOnly, EntityOrText, &["location"], "{subject} is travelling through {object}"),
        pred("travelling-to", CAT_PLACES, "Travelling to", Some("Destination of"), false, SubjectOnly, EntityOrText, &["location"], "{subject} is travelling to {object}"),
        // ---- Affiliations --------------------------------------------------
        pred("works-at", CAT_AFFILIATIONS, "Works at", Some("Works here"), false, SubjectOnly, EntityOrText, &["institution", "faction", "location", "vehicle"], "{subject} works at {object}"),
        pred("attends", CAT_AFFILIATIONS, "Attends", Some("Attends"), false, SubjectOnly, EntityOrText, &["institution"], "{subject} attends {object}"),
        pred("member-of", CAT_AFFILIATIONS, "Member of", Some("Member"), false, SubjectOnly, EntityOrText, &["faction", "institution"], "{subject} is a member of {object}"),
        pred("leads", CAT_AFFILIATIONS, "Leads", Some("Leader"), false, SubjectOnly, EntityOrText, &["faction", "institution", "polity", "vehicle"], "{subject} leads {object}"),
        pred("owns", CAT_AFFILIATIONS, "Owns", Some("Owner"), false, SubjectOnly, EntityOrText, &["item", "location", "vehicle"], "{subject} owns {object}"),
        // ---- Geography & borders -------------------------------------------
        pred("located-in", CAT_GEOGRAPHY, "Located in", Some("Contains"), false, Both, EntityOnly, &["location"], "{subject} is located in {object}"),
        pred("borders", CAT_GEOGRAPHY, "Borders", None, true, Both, EntityOnly, &["location", "polity"], "{subject} borders {object}"),
        // ---- Polity & rule -------------------------------------------------
        pred("part-of-polity", CAT_POLITICS, "Part of", Some("Governs"), false, Both, EntityOnly, &["polity"], "{subject} is part of {object}"),
        pred("ruled-by", CAT_POLITICS, "Ruled by", Some("Rules"), false, Both, EntityOnly, &["character", "faction", "institution", "polity"], "{subject} is ruled by {object}"),
        pred("capital-of", CAT_POLITICS, "Capital of", Some("Capital"), false, Both, EntityOnly, &["polity"], "{subject} is the capital of {object}"),
        pred("citizen-of", CAT_POLITICS, "Citizen of", Some("Citizen"), false, Both, EntityOnly, &["polity"], "{subject} is a citizen of {object}"),
        pred("operates-in", CAT_POLITICS, "Operates in", Some("Hosts"), false, Both, EntityOnly, &["polity", "location"], "{subject} operates in {object}"),
        pred("vassal-of", CAT_POLITICS, "Vassal of", Some("Overlord of"), false, Both, EntityOnly, &["polity"], "{subject} is a vassal of {object}"),
        // ---- Inventory & possessions ---------------------------------------
        pred("carries", CAT_POSSESSIONS, "Carries", Some("Carried by"), false, SubjectOnly, EntityOrText, &["item"], "{subject} carries {object}"),
        pred("stored-in", CAT_POSSESSIONS, "Stored in", Some("Stores"), false, Neither, EntityOnly, &["location", "vehicle", "item"], "{subject} is stored in {object}"),
    ]
}
