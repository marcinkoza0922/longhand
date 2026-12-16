//! Progress preferences live on this device. The active revision pass is
//! shared with the editor so reviews, findings and marks use the same pass.

use gpui_kit::actions;
use jiff::tz::TimeZone;
use longhand_core::manifest::RevisionPass;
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
    pub fn scope<'a>(&self, project: &'a Project, pass: Option<&'a RevisionPass>) -> Scope<'a> {
        let book = self.book.as_ref().filter(|id| project.manuscript(id).is_some());
        Scope::new(project, pass.map(|p| &p.id), book)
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
            Self::Findings => "Findings resolved",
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
    pub pass: Option<String>,
    pub scope: String,
    pub report: Report,
}

impl Revision {
    pub(super) fn build(
        project: &Project, sessions: &[Session], tz: &TimeZone, settings: &Settings, pass: Option<&RevisionPass>,
    ) -> Self {
        Self {
            pass: pass.map(|p| p.name.clone()),
            scope: settings.scope_title(project).to_owned(),
            report: settings.scope(project, pass).report(sessions, tz),
        }
    }
}
