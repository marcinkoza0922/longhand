//! Local goals and manuscript scope for Progress.

use crate::choice_select::{ChoiceDelegate, ChoiceItem, ChoiceValue};
use gpui_kit::actions;
use jiff::tz::TimeZone;
use longhand_core::levels::Stage;
use longhand_core::stats::Session;
use longhand_core::stats::revision::{Counts, Report, Scope};
use longhand_core::{Project, Slug};
use serde::{Deserialize, Serialize};

actions!(
    workspace,
    [
        ToggleRevisionProgress,
        ChooseRevisionScope,
        SetRevisionGoal,
        FinishSceneReview,
        ReopenSceneReview,
        NextSceneReview,
        ToggleProgressStreak,
        ToggleFinishProjection,
    ]
);

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub revision: bool,
    pub book: Option<Slug>,
    pub metric: Metric,
    pub daily: Option<usize>,
    pub hide_streak: bool,
    pub hide_projection: bool,
}

impl Settings {
    pub fn scope<'a>(&self, project: &'a Project) -> Scope<'a> {
        let book = self.book.as_ref().filter(|id| project.manuscript(id).is_some());
        Scope::new(project, book)
    }

    pub fn scope_title<'a>(&self, project: &'a Project) -> &'a str {
        self.book.as_ref().and_then(|id| project.manuscript(id)).map_or("Whole project", |s| &s.title)
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Metric {
    #[default]
    Scenes,
    Findings,
}

impl Metric {
    pub fn label(self) -> &'static str {
        match self {
            Self::Scenes => "Scenes reviewed",
            Self::Findings => "Issues resolved",
        }
    }

    pub fn count(self, counts: Counts) -> usize {
        match self {
            Self::Scenes => counts.reviewed,
            Self::Findings => counts.resolved,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Revision {
    pub active_book: Option<Slug>,
    /// Manuscripts `(id, title)` in project order.
    pub books: Vec<(Slug, String)>,
    pub report: Report,
}

impl Revision {
    pub(super) fn build(
        project: &Project, sessions: &[Session], tz: &TimeZone, settings: &Settings,
    ) -> Self {
        let books: Vec<(Slug, String)> =
            project.manuscripts().map(|s| (s.id.clone(), s.title.clone())).collect();
        let active_book = settings.book.as_ref().filter(|id| project.manuscript(id).is_some()).cloned();
        Self {
            active_book,
            books,
            report: settings.scope(project).report(sessions, tz),
        }
    }
}

pub(super) fn stage_choices() -> ChoiceDelegate<Stage> {
    let items = Stage::ALL.into_iter().map(|stage| ChoiceItem::item(stage.label(), None, stage)).collect();
    ChoiceDelegate::new(items, None)
}

pub(super) fn scope_choices(revision: Option<&Revision>) -> (ChoiceDelegate<Slug>, ChoiceValue<Slug>) {
    let mut items = vec![ChoiceItem::none("Whole project", None)];
    let selected = if let Some(revision) = revision {
        for (id, title) in &revision.books {
            items.push(ChoiceItem::item(title.clone(), Some(id.to_string().into()), id.clone()));
        }
        match &revision.active_book {
            Some(id) => ChoiceValue::Item(id.clone()),
            None => ChoiceValue::None,
        }
    } else {
        ChoiceValue::None
    };
    (ChoiceDelegate::new(items, None), selected)
}
