//! Resolve item kinds and manuscript boundaries across project formats.
//! Legacy roles and levels can supply a missing hint. Only a Manuscript
//! role establishes a separate work (docs/spec/project.md#project-017).

use super::{Levels, Mistake, Section, Structure};
use crate::levels::Level;
use crate::{Error, Result, Slug};
use serde::{Deserialize, Serialize};
use std::sync::LazyLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum SectionRole {
    #[serde(rename = "none")]
    Plain,
    Manuscript,
    Book,
    Part,
    Act,
    Chapter,
    Scene,
}

impl SectionRole {
    pub const ALL: [Self; 7] = [
        Self::Plain,
        Self::Manuscript,
        Self::Book,
        Self::Part,
        Self::Act,
        Self::Chapter,
        Self::Scene,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Plain => "None",
            Self::Manuscript => "Manuscript",
            Self::Book => "Book",
            Self::Part => "Part",
            Self::Act => "Act",
            Self::Chapter => "Chapter",
            Self::Scene => "Scene",
        }
    }

    pub fn field_id(self, file: bool) -> Slug {
        let name = match self {
            Self::Plain if file => "Document",
            Self::Plain => "Folder",
            Self::Manuscript | Self::Book | Self::Part | Self::Act | Self::Chapter | Self::Scene => self.name(),
        };
        Slug::from_title(name).expect("built-in role names are valid IDs")
    }

    /// Creation choices under the legacy role hierarchy.
    pub fn additions(self) -> impl Iterator<Item = (Self, bool, &'static str)> {
        [
            (Self::Scene, true, "Scene"),
            (Self::Plain, true, "Document"),
            (Self::Plain, false, "Folder"),
            (Self::Chapter, false, "Chapter"),
            (Self::Part, false, "Part"),
            (Self::Act, false, "Act"),
            (Self::Book, false, "Book"),
            (Self::Manuscript, false, "Manuscript"),
        ]
        .into_iter()
        .filter(move |(role, _, _)| self.allows(*role))
    }

    fn rank(self) -> Option<u8> {
        Some(match self {
            Self::Plain => return None,
            Self::Manuscript => 0,
            Self::Book => 1,
            Self::Part | Self::Act => 2,
            Self::Chapter => 3,
            Self::Scene => 4,
        })
    }

    pub fn allows(self, child: Self) -> bool {
        self.rank().zip(child.rank()).is_none_or(|(outer, inner)| outer < inner)
    }
}

impl Levels {
    /// Legacy types keep their field keys. Every role is available even
    /// when the starting preset omitted it.
    pub fn field_types(&self) -> impl Iterator<Item = &Level> {
        static TYPES: LazyLock<Vec<Level>> = LazyLock::new(|| {
            let mut types = vec![
                Level::new(SectionRole::Plain.field_id(false), "Folder"),
                Level::new(SectionRole::Plain.field_id(true), "Document"),
            ];
            for role in SectionRole::ALL.into_iter().skip(1) {
                types.push(Level::new(role.field_id(false), role.name()));
            }
            types
        });
        self.iter().chain(TYPES.iter().filter(|l| self.get(&l.id).is_none()))
    }

    /// Planning fields for prose live with the text. Structural fields
    /// live on the item so that converting a chapter keeps its answers.
    pub fn uses_document_fields(&self, id: &Slug) -> bool {
        matches!(id.as_str(), "document" | "scene") || self.is_leaf(id)
    }

    pub fn field_type(&self, id: &Slug) -> Option<&Level> {
        self.field_types().find(|l| &l.id == id)
    }

    /// Legacy roles are determined by the previous export rules. A name
    /// alone never establishes an independent manuscript.
    pub fn inherited_role(&self, level: &Slug) -> SectionRole {
        if self.is_manuscript(level) {
            SectionRole::Manuscript
        } else if self.is_chapter_level(level) {
            SectionRole::Chapter
        } else if self.is_leaf(level) {
            SectionRole::Scene
        } else if self.has_manuscript_descendant(level) {
            SectionRole::Plain
        } else {
            match level.as_str() {
                "book" => SectionRole::Book,
                "act" => SectionRole::Act,
                "part" => SectionRole::Part,
                _ => SectionRole::Plain,
            }
        }
    }
}

impl Section {
    pub fn role(&self, levels: &Levels) -> SectionRole {
        self.role.unwrap_or_else(|| levels.inherited_role(&self.level))
    }

    /// Ordinary items declare their kind directly. Older items can use
    /// the same role for a folder and a document, so check for prose.
    pub fn is_file(&self, levels: &Levels) -> bool {
        if self.level.as_str() == "document" {
            true
        } else if self.level.as_str() == "folder" {
            false
        } else if self.role.is_some() || self.hint.is_some() {
            !self.scenes.is_empty()
        } else {
            levels.is_leaf(&self.level)
        }
    }

    pub fn uses_document_fields(&self, levels: &Levels) -> bool {
        self.is_file(levels) && levels.uses_document_fields(&self.level)
    }

    pub fn is_chapter(&self, levels: &Levels) -> bool {
        if let Some(hint) = self.hint {
            return hint == super::CollationHint::Chapter || hint.is_special_section();
        }
        if let Some(role) = self.role {
            return role == SectionRole::Chapter;
        }
        if matches!(self.level.as_str(), "folder" | "document") {
            return false;
        }
        levels.is_chapter_level(&self.level) || (!levels.is_leaf(&self.level) && !self.scenes.is_empty())
    }

    pub fn prints_heading(&self, levels: &Levels) -> bool {
        if let Some(hint) = self.hint {
            return hint.is_division() || hint == super::CollationHint::Chapter || hint.is_special_section();
        }
        match self.role {
            None => levels.get(&self.level).is_some_and(|l| l.in_book || l.role.is_some()),
            Some(SectionRole::Plain | SectionRole::Scene | SectionRole::Manuscript) => false,
            Some(SectionRole::Book | SectionRole::Part | SectionRole::Act | SectionRole::Chapter) => true,
        }
    }

    pub fn is_manuscript(&self, levels: &Levels) -> bool {
        self.role.map_or_else(
            || levels.is_manuscript(&self.level),
            |role| role == SectionRole::Manuscript,
        )
    }
}

impl Structure {
    pub fn has_roles(&self) -> bool {
        self.sections.iter().any(|s| s.role.is_some())
    }

    /// The nearest role at or above a proposed parent, including through
    /// any number of plain folders.
    pub fn enclosing_role(&self, parent: Option<&Slug>, levels: &Levels) -> SectionRole {
        let Some(id) = parent else { return SectionRole::Plain };
        self.section(id)
            .into_iter()
            .chain(self.ancestors(id).into_iter().rev())
            .map(|s| s.role(levels))
            .find(|r| *r != SectionRole::Plain)
            .unwrap_or(SectionRole::Plain)
    }

    pub fn check_folder_parent(&self, parent: Option<&Slug>, levels: &Levels) -> Result<()> {
        if let Some(id) = parent {
            let section = self.section(id).ok_or_else(|| super::moves::no_section(id))?;
            if section.is_file(levels) {
                return Err(Error::Invalid(format!(
                    "“{}” is a document. Choose a folder.",
                    section.title
                )));
            }
        }
        Ok(())
    }

    pub fn check_parent(&self, parent: Option<&Slug>, _role: SectionRole, levels: &Levels) -> Result<()> {
        self.check_folder_parent(parent, levels)
    }

    pub fn check_role(&self, id: &Slug, _role: SectionRole, _levels: &Levels) -> Result<()> {
        let _ = self.section(id).ok_or_else(|| super::moves::no_section(id))?;
        Ok(())
    }

    pub fn can_move_into(&self, id: &Slug, parent: Option<&Slug>, levels: &Levels) -> bool {
        let Some(range) = self.subtree(id) else { return false };
        if parent
            .and_then(|p| self.section_index(p))
            .is_some_and(|ix| range.contains(&ix))
        {
            return false;
        }
        let Some(items) = self.sections.get(range) else {
            return false;
        };
        self.fits(items, parent, levels)
    }

    pub(super) fn fits(&self, items: &[Section], parent: Option<&Slug>, levels: &Levels) -> bool {
        if items.is_empty() {
            return false;
        }
        let target = parent.and_then(|id| self.section(id));
        parent.is_none() || target.is_some_and(|s| !s.is_file(levels))
    }

    /// Check tree integrity. Only legacy sections without an item role
    /// can hold multiple files (docs/spec/project.md#project-010).
    pub(super) fn tree_mistakes(&self, levels: &Levels) -> Vec<Mistake> {
        let mut problems = Vec::new();
        for (s, parent) in self.sections.iter().zip(self.parents()) {
            let modern_doc = s.level.as_str() == "document" || s.role.is_some();
            let message = if s.parent.is_some() && parent.is_none() {
                "Choose an existing parent outside this item.".into()
            } else if parent
                .and_then(|ix| self.sections.get(ix))
                .is_some_and(|p| p.is_file(levels))
            {
                "Move this item out of the document.".into()
            } else if modern_doc && s.scenes.len() > 1 {
                "A document can only hold one prose file.".into()
            } else {
                continue;
            };
            problems.push(Mistake {
                section: s.id.clone(),
                message,
            });
        }
        problems
    }
}
