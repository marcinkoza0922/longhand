//! Progress preferences live on this device. The active revision pass is
//! shared with the editor so reviews, findings and marks use the same pass.

use crate::choice_select::{ChoiceDelegate, ChoiceItem, ChoiceValue};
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
    pub active_pass_id: Option<String>,
    /// Revision passes `(id, name, detail)`, active first.
    pub passes: Vec<(String, String, String)>,
    pub active_book: Option<Slug>,
    /// Manuscripts `(id, title)` in project order.
    pub books: Vec<(Slug, String)>,
    pub report: Report,
}

impl Revision {
    pub(super) fn build(
        project: &Project, sessions: &[Session], tz: &TimeZone, settings: &Settings, pass: Option<&RevisionPass>,
    ) -> Self {
        let active_pass_id = pass.map(|p| p.id.to_string());
        let mark_counts = project.revision_mark_counts();
        let mut passes: Vec<(String, String, String)> = project
            .revision_passes()
            .iter()
            .map(|p| {
                let id = p.id.to_string();
                let marks = mark_counts.get(&id).copied().unwrap_or(0);
                let mut detail = match marks {
                    0 => "no marks".to_owned(),
                    1 => "1 mark".to_owned(),
                    n => format!("{n} marks"),
                };
                if active_pass_id.as_deref() == Some(id.as_str()) {
                    detail = format!("active · {detail}");
                }
                (id, p.name.clone(), detail)
            })
            .collect();
        passes.sort_by_key(|(id, _, _)| active_pass_id.as_deref() != Some(id.as_str()));
        let books: Vec<(Slug, String)> =
            project.manuscripts().map(|s| (s.id.clone(), s.title.clone())).collect();
        let active_book = settings.book.as_ref().filter(|id| project.manuscript(id).is_some()).cloned();
        Self {
            pass: pass.map(|p| p.name.clone()),
            active_pass_id,
            passes,
            active_book,
            books,
            report: settings.scope(project, pass).report(sessions, tz),
        }
    }
}

pub(super) fn pass_choices(revision: Option<&Revision>) -> (ChoiceDelegate<String>, Option<ChoiceValue<String>>) {
    let Some(revision) = revision else {
        return (ChoiceDelegate::new(Vec::new(), Some("New pass".into())), None);
    };
    let items: Vec<ChoiceItem<String>> = revision
        .passes
        .iter()
        .map(|(id, name, detail)| ChoiceItem::item(name.clone(), Some(detail.clone().into()), id.clone()))
        .collect();
    let selected = revision.active_pass_id.clone().map(ChoiceValue::Item);
    (ChoiceDelegate::new(items, Some("New pass".into())), selected)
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
