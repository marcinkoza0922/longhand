//! Optional non-enforcing collation hints and subtree exclusion for binder
//! folders and documents (`docs/design/sections/manuscript-levels.md`).
//!
//! Hints shape the default collation without enforcing any hierarchy rules in
//! the binder: any folder or document can sit inside any folder regardless of
//! hint. Exclusion is stored independently so moving a hinted chapter into an
//! excluded folder preserves its hint.

use serde::{Deserialize, Serialize};

use super::{Section, SectionRole, Structure};
use crate::Slug;
use crate::levels::Levels;

/// Visual grouping of [`CollationHint`] choices in pickers and menus.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HintCategory {
    Structure,
    FrontMatter,
    BodySpecial,
    BackMatter,
}

impl HintCategory {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Structure => "Structure",
            Self::FrontMatter => "Front matter",
            Self::BodySpecial => "Body",
            Self::BackMatter => "Closing & back matter",
        }
    }
}

/// Optional collation hint on a binder folder or document.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum CollationHint {
    Volume,
    Book,
    Part,
    Act,
    Chapter,
    Scene,
    Section,
    Group,
    Dedication,
    Foreword,
    Preface,
    Introduction,
    Prologue,
    Interlude,
    Plate,
    Denouement,
    Epilogue,
    Afterword,
    Acknowledgments,
    Appendix,
    Glossary,
}

impl CollationHint {
    pub const STRUCTURE: [Self; 8] = [
        Self::Volume,
        Self::Book,
        Self::Part,
        Self::Act,
        Self::Chapter,
        Self::Scene,
        Self::Section,
        Self::Group,
    ];

    pub const FRONT_MATTER: [Self; 5] = [
        Self::Dedication,
        Self::Foreword,
        Self::Preface,
        Self::Introduction,
        Self::Prologue,
    ];

    pub const BODY_SPECIAL: [Self; 2] = [Self::Interlude, Self::Plate];

    pub const BACK_MATTER: [Self; 6] = [
        Self::Denouement,
        Self::Epilogue,
        Self::Afterword,
        Self::Acknowledgments,
        Self::Appendix,
        Self::Glossary,
    ];

    pub const ALL: [Self; 21] = [
        Self::Volume,
        Self::Book,
        Self::Part,
        Self::Act,
        Self::Chapter,
        Self::Scene,
        Self::Section,
        Self::Group,
        Self::Dedication,
        Self::Foreword,
        Self::Preface,
        Self::Introduction,
        Self::Prologue,
        Self::Interlude,
        Self::Plate,
        Self::Denouement,
        Self::Epilogue,
        Self::Afterword,
        Self::Acknowledgments,
        Self::Appendix,
        Self::Glossary,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Volume => "Volume",
            Self::Book => "Book",
            Self::Part => "Part",
            Self::Act => "Act",
            Self::Chapter => "Chapter",
            Self::Scene => "Scene",
            Self::Section => "Section",
            Self::Group => "Group",
            Self::Dedication => "Dedication",
            Self::Foreword => "Foreword",
            Self::Preface => "Preface",
            Self::Introduction => "Introduction",
            Self::Prologue => "Prologue",
            Self::Interlude => "Interlude",
            Self::Plate => "Plate",
            Self::Denouement => "Denouement",
            Self::Epilogue => "Epilogue",
            Self::Afterword => "Afterword",
            Self::Acknowledgments => "Acknowledgments",
            Self::Appendix => "Appendix",
            Self::Glossary => "Glossary",
        }
    }

    pub const fn description(self) -> &'static str {
        match self {
            Self::Volume | Self::Book | Self::Part | Self::Act => "Major division heading or divider page",
            Self::Chapter => "Numbered chapter opening",
            Self::Scene => "Scene within the current chapter",
            Self::Section => "Divide within a scene without a heading or break",
            Self::Group => "Transparent folder — no heading printed",
            Self::Dedication | Self::Foreword | Self::Preface | Self::Introduction | Self::Prologue => {
                "Unnumbered opening section"
            }
            Self::Interlude => "Unnumbered special section within the body",
            Self::Plate => "Standalone image or spread without a printed heading",
            Self::Denouement
            | Self::Epilogue
            | Self::Afterword
            | Self::Acknowledgments
            | Self::Appendix
            | Self::Glossary => "Unnumbered closing or back-matter section",
        }
    }

    pub const fn category(self) -> HintCategory {
        match self {
            Self::Volume | Self::Book | Self::Part | Self::Act | Self::Chapter | Self::Scene | Self::Section | Self::Group => {
                HintCategory::Structure
            }
            Self::Dedication | Self::Foreword | Self::Preface | Self::Introduction | Self::Prologue => {
                HintCategory::FrontMatter
            }
            Self::Interlude | Self::Plate => HintCategory::BodySpecial,
            Self::Denouement
            | Self::Epilogue
            | Self::Afterword
            | Self::Acknowledgments
            | Self::Appendix
            | Self::Glossary => HintCategory::BackMatter,
        }
    }

    pub const fn is_division(self) -> bool {
        matches!(self, Self::Volume | Self::Book | Self::Part | Self::Act)
    }

    /// Unnumbered chapter-like section (front matter, interlude, closing/back matter).
    pub const fn is_special_section(self) -> bool {
        matches!(
            self,
            Self::Dedication
                | Self::Foreword
                | Self::Preface
                | Self::Introduction
                | Self::Prologue
                | Self::Interlude
                | Self::Plate
                | Self::Denouement
                | Self::Epilogue
                | Self::Afterword
                | Self::Acknowledgments
                | Self::Appendix
                | Self::Glossary
        )
    }

    pub const fn from_legacy_role(role: SectionRole) -> Option<Self> {
        match role {
            SectionRole::Plain => None,
            SectionRole::Manuscript => Some(Self::Book),
            SectionRole::Book => Some(Self::Book),
            SectionRole::Part => Some(Self::Part),
            SectionRole::Act => Some(Self::Act),
            SectionRole::Chapter => Some(Self::Chapter),
            SectionRole::Scene => Some(Self::Scene),
        }
    }

    pub fn from_slug(slug: &str) -> Option<Self> {
        match slug {
            "volume" => Some(Self::Volume),
            "book" => Some(Self::Book),
            "part" => Some(Self::Part),
            "act" => Some(Self::Act),
            "chapter" => Some(Self::Chapter),
            "scene" => Some(Self::Scene),
            "section" => Some(Self::Section),
            "group" => Some(Self::Group),
            "dedication" => Some(Self::Dedication),
            "foreword" => Some(Self::Foreword),
            "preface" => Some(Self::Preface),
            "introduction" | "intro" => Some(Self::Introduction),
            "prologue" => Some(Self::Prologue),
            "interlude" => Some(Self::Interlude),
            "plate" => Some(Self::Plate),
            "denouement" => Some(Self::Denouement),
            "epilogue" => Some(Self::Epilogue),
            "afterword" => Some(Self::Afterword),
            "acknowledgments" | "acknowledgements" => Some(Self::Acknowledgments),
            "appendix" => Some(Self::Appendix),
            "glossary" => Some(Self::Glossary),
            _ => None,
        }
    }

    /// Map a legacy `[[manuscript.level]]` id onto its default collation hint.
    pub fn from_legacy_level(level: &Slug, levels: &Levels) -> Option<Self> {
        // Older custom levels named "section" were never continuation hints.
        let named = Self::from_slug(level.as_str()).filter(|hint| *hint != Self::Section);
        if matches!(level.as_str(), "folder" | "document") {
            return None;
        }
        if let Some(def) = levels.get(level) {
            if levels.is_manuscript(level) {
                return Some(Self::Book);
            }
            if levels.is_chapter_level(level) {
                return Some(Self::Chapter);
            }
            if levels.is_leaf(level) {
                return Some(if def.in_book {
                    named.unwrap_or(Self::Chapter)
                } else {
                    Self::Scene
                });
            }
            if !def.in_book {
                return Some(Self::Group);
            }
            return Some(named.unwrap_or(Self::Part));
        }
        named
    }
}

impl Section {
    /// Effective collation hint for this item: explicit `hint`, else mapped
    /// from legacy Format 10 `role`, else mapped from legacy `level` when the
    /// project uses older `[[manuscript.level]]` definitions.
    pub fn effective_hint(&self, levels: &Levels) -> Option<CollationHint> {
        if let Some(hint) = self.hint {
            return Some(hint);
        }
        if let Some(role) = self.role {
            return CollationHint::from_legacy_role(role);
        }
        CollationHint::from_legacy_level(&self.level, levels)
    }
}

impl Structure {
    pub fn has_format_17(&self) -> bool {
        self.sections.iter().any(|s| s.hint == Some(CollationHint::Section))
    }

    /// Whether any section uses Format 11 features (`excluded` or `hint`).
    pub fn has_format_11(&self) -> bool {
        self.sections.iter().any(|s| s.excluded || s.hint.is_some())
    }

    /// Whether any section uses Format 12 features (`CollationHint::Plate`).
    pub fn has_format_12(&self) -> bool {
        self.sections.iter().any(|s| s.hint == Some(CollationHint::Plate))
    }

    /// For each section index in preorder, whether it or any ancestor is
    /// marked `excluded = true`.
    pub fn excluded_mask(&self) -> Vec<bool> {
        let parents = self.parents();
        let mut mask = Vec::with_capacity(self.sections.len());
        for (section, parent) in self.sections.iter().zip(parents) {
            let inherited = parent.and_then(|ix| mask.get(ix).copied()).unwrap_or(false);
            mask.push(section.excluded || inherited);
        }
        mask
    }

    /// Whether `id` or any of its ancestors is marked `excluded = true`.
    pub fn is_excluded(&self, id: &Slug) -> bool {
        let Some(ix) = self.section_index(id) else {
            return false;
        };
        self.excluded_mask().get(ix).copied().unwrap_or(false)
    }

    /// Prose file IDs in the active draft, in reading order. Excluding a
    /// folder leaves its descendants' own flags intact (docs/spec/project.md#project-013).
    pub fn included_documents(&self) -> Vec<&Slug> {
        let mask = self.excluded_mask();
        self.sections
            .iter()
            .zip(mask)
            .filter(|(_, excluded)| !*excluded)
            .flat_map(|(section, _)| section.scenes.iter())
            .collect()
    }

    /// A section's share of the active draft, including inherited exclusions.
    pub fn included_documents_in(&self, id: &Slug) -> impl Iterator<Item = &Slug> {
        let mask = self.excluded_mask();
        self.subtree(id).unwrap_or_default()
            .filter(move |&ix| mask.get(ix) == Some(&false))
            .filter_map(|ix| self.sections.get(ix))
            .flat_map(|section| &section.scenes)
    }
}
