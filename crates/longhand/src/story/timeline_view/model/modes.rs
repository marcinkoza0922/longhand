//! The timeline's modes: the order rows are in, and what the lane columns
//! stand for, with their keys in UI state and their labels.

/// How rows are ordered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Order {
    /// By story time.
    #[default]
    Story,
    /// As the manuscript is read.
    Reading,
    /// Scenes in story order beside the same scenes in reading order.
    Both,
}

impl Order {
    pub const ALL: [Order; 3] = [Self::Story, Self::Reading, Self::Both];

    pub fn key(self) -> &'static str {
        match self {
            Self::Story => "story",
            Self::Reading => "reading",
            Self::Both => "both",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|o| o.key() == key)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Story => "Story",
            Self::Reading => "Reading",
            Self::Both => "Both",
        }
    }

    /// What the order shows, for its control's tooltip.
    pub fn tooltip(self) -> &'static str {
        match self {
            Self::Story => "In the order things happen",
            Self::Reading => "In the order of the manuscript",
            Self::Both => "The scenes in story order beside reading order",
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::Story => Self::Reading,
            Self::Reading => Self::Both,
            Self::Both => Self::Story,
        }
    }
}

/// What the lane columns stand for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Lanes {
    #[default]
    None,
    /// A column per POV character.
    Pov,
    /// A column per thread.
    Thread,
}

impl Lanes {
    pub const ALL: [Lanes; 3] = [Self::None, Self::Pov, Self::Thread];

    pub fn key(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Pov => "pov",
            Self::Thread => "thread",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|l| l.key() == key)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::None => "None",
            Self::Pov => "POV",
            Self::Thread => "Threads",
        }
    }

    /// What the lanes show, for their control's tooltip.
    pub fn tooltip(self) -> &'static str {
        match self {
            Self::None => "One column",
            Self::Pov => "A column per point-of-view character",
            Self::Thread => "A column per thread",
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::None => Self::Pov,
            Self::Pov => Self::Thread,
            Self::Thread => Self::None,
        }
    }
}
