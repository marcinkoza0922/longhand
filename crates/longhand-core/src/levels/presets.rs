//! Structure presets offered when creating a new project.

use super::Levels;

/// Structure presets offered when creating a new project.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectPreset {
    PartChapter,
    ChapterOnly,
    ActChapter,
    BookPartChapter,
    Series,
}

impl ProjectPreset {
    pub const ALL: [Self; 5] = [
        Self::PartChapter,
        Self::ChapterOnly,
        Self::ActChapter,
        Self::BookPartChapter,
        Self::Series,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::PartChapter => "Part › Chapter › Scene",
            Self::ChapterOnly => "Chapter › Scene",
            Self::ActChapter => "Act › Chapter › Scene",
            Self::BookPartChapter => "Book › Part › Chapter › Scene",
            Self::Series => "Series (Manuscript › Part › Chapter › Scene)",
        }
    }

    pub const fn description(self) -> &'static str {
        match self {
            Self::PartChapter => "Standard novel with optional parts, chapters and scenes",
            Self::ChapterOnly => "Chapters holding scenes",
            Self::ActChapter => "Acts, chapters and scenes",
            Self::BookPartChapter => "One work divided into books, parts, chapters and scenes",
            Self::Series => "Multiple manuscripts sharing a Codex",
        }
    }

    pub fn levels(self) -> Levels {
        match self {
            Self::PartChapter => Levels::default(),
            Self::ChapterOnly => Levels::from_chain_scene(&["Chapter", "Scene"], None),
            Self::ActChapter => Levels::from_chain_scene(&["Act", "Chapter", "Scene"], None),
            Self::BookPartChapter => Levels::from_chain_scene(&["Book", "Part", "Chapter", "Scene"], None),
            Self::Series => Levels::from_chain_scene(&["Manuscript", "Part", "Chapter", "Scene"], Some(0)),
        }
    }
}
