//! A short tint on a changed metadata field in a connected view.

use std::time::Duration;

use gpui_kit::*;
use longhand_core::scene::DocumentMeta;
use longhand_core::Slug;

use crate::arrival::Arrival;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Field {
    Status,
    Pov,
    Threads,
    Location,
    Time,
    Goal,
}

impl Field {
    fn key(self) -> &'static str {
        match self {
            Self::Status => "status",
            Self::Pov => "pov",
            Self::Threads => "threads",
            Self::Location => "location",
            Self::Time => "time",
            Self::Goal => "goal",
        }
    }
}

#[derive(Clone, Default, PartialEq)]
pub(crate) struct Changes(Vec<(Slug, Field)>);

impl Changes {
    pub(crate) fn add(&mut self, old: &DocumentMeta, new: &DocumentMeta) {
        self.0.extend([
            (Field::Status, old.status != new.status),
            (Field::Pov, old.pov != new.pov),
            (Field::Threads, old.threads != new.threads),
            (Field::Location, old.location != new.location),
            (Field::Time, old.time != new.time),
            (Field::Goal, old.goal_words != new.goal_words),
        ].into_iter().filter(|(_, changed)| *changed).map(|(field, _)| (new.id.clone(), field)));
    }

    pub(crate) fn includes(&self, id: &Slug, field: Field) -> bool {
        self.0.iter().any(|(scene, changed)| scene == id && *changed == field)
    }

    pub(crate) fn restrict(&mut self, mut show: impl FnMut(&Slug, Field) -> bool) {
        self.0.retain(|(id, field)| show(id, *field));
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

pub(crate) type Cue = Arrival<Changes>;

impl Cue {
    pub(crate) fn reflect<T: 'static>(
        &mut self, changes: Changes, field: fn(&mut T) -> &mut Self, cx: &mut Context<T>,
    ) {
        if !changes.is_empty() {
            self.flash_for(Duration::from_millis(300), changes, field, cx);
        }
    }

    pub(crate) fn field(&self, view: &'static str, id: &Slug, field: Field, cx: &App) -> Option<Div> {
        let (changes, tint) = self.snapshot(cx)?;
        changes.includes(id, field).then(|| {
            let key = format!("metadata-change-{view}-{id}-{}", field.key());
            crate::arrival::paint(tint).debug_selector(move || key)
        })
    }
}
