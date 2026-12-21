//! Structural roles belong to items. An ordinary folder is transparent to
//! both the nearest enclosing boundary and the book's printed headings.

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

    /// Direct creation choices in the binder and planning views.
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
    pub fn uses_scene_fields(&self, id: &Slug) -> bool {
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

    pub fn is_file(&self, levels: &Levels) -> bool {
        if self.role.is_some() {
            !self.scenes.is_empty()
        } else {
            levels.is_leaf(&self.level)
        }
    }

    pub fn uses_scene_fields(&self, levels: &Levels) -> bool {
        self.is_file(levels) && levels.uses_scene_fields(&self.level)
    }

    pub fn is_chapter(&self, levels: &Levels) -> bool {
        self.role.map_or_else(
            || levels.is_chapter_level(&self.level) || (!levels.is_leaf(&self.level) && !self.scenes.is_empty()),
            |role| role == SectionRole::Chapter,
        )
    }

    pub fn prints_heading(&self, levels: &Levels) -> bool {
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

    pub fn check_parent(&self, parent: Option<&Slug>, role: SectionRole, levels: &Levels) -> Result<()> {
        if let Some(id) = parent {
            let section = self.section(id).ok_or_else(|| super::moves::no_section(id))?;
            if section.is_file(levels) {
                return Err(Error::Invalid(format!(
                    "“{}” is a document. Choose a folder.",
                    section.title
                )));
            }
        }
        let outer = self.enclosing_role(parent, levels);
        if !outer.allows(role) {
            return Err(Error::Invalid(format!(
                "{} cannot go inside {}.",
                role.name(),
                outer.name()
            )));
        }
        Ok(())
    }

    pub fn check_role(&self, id: &Slug, role: SectionRole, levels: &Levels) -> Result<()> {
        let section = self.section(id).ok_or_else(|| super::moves::no_section(id))?;
        self.check_parent(section.parent.as_ref(), role, levels)?;
        let range = self.subtree(id).ok_or_else(|| super::moves::no_section(id))?;
        self.check_contents(
            role,
            self.sections.get(range).unwrap_or_default().iter().skip(1),
            levels,
        )
    }

    fn check_contents<'a>(
        &self,
        outer: SectionRole,
        mut items: impl Iterator<Item = &'a Section>,
        levels: &Levels,
    ) -> Result<()> {
        if let Some(item) = items.find(|s| !outer.allows(s.role(levels))) {
            return Err(Error::Invalid(format!(
                "“{}” is a {} and cannot go inside {}.",
                item.title,
                item.role(levels).name().to_lowercase(),
                outer.name()
            )));
        }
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
        let Some(first) = items.first() else { return false };
        let target = parent.and_then(|id| self.section(id));
        if !self.has_roles() && !items.iter().any(|s| s.role.is_some()) {
            return levels.allows(target.map(|s| &s.level), &first.level);
        }
        if parent.is_some() && target.is_none_or(|s| s.is_file(levels)) {
            return false;
        }
        self.check_contents(self.enclosing_role(parent, levels), items.iter(), levels)
            .is_ok()
    }

    pub(super) fn role_mistakes(&self, levels: &Levels) -> Vec<Mistake> {
        let mut enclosing = Vec::with_capacity(self.sections.len());
        let mut problems = Vec::new();
        for (s, parent) in self.sections.iter().zip(self.parents()) {
            let outer = parent
                .and_then(|ix| enclosing.get(ix).copied())
                .unwrap_or(SectionRole::Plain);
            let role = s.role(levels);
            enclosing.push(if role == SectionRole::Plain { outer } else { role });
            let message = if s.parent.is_some() && parent.is_none() {
                "Choose an existing parent outside this item.".into()
            } else if parent
                .and_then(|ix| self.sections.get(ix))
                .is_some_and(|p| p.is_file(levels))
            {
                "Move this item out of the document.".into()
            } else if !outer.allows(role) {
                format!("{} cannot go inside {}.", role.name(), outer.name())
            } else if s.role.is_none() && levels.get(&s.level).is_none() {
                format!("Unknown level {}.", s.level)
            } else if s.role.is_some() && s.scenes.len() > 1 {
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
