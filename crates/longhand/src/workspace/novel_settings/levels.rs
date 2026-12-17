//! Changing the manuscript's levels from Project settings
//! (`docs/design/sections/manuscript-levels.md`, "Changing the schema"). A
//! change that does nothing to the sections is made at once, as every novel
//! setting is. One that does asks first, saying what, and is a commit of its
//! own after one of the project as it was.

use gpui_kit::component::WindowExt as _;
use gpui_kit::*;
use longhand_core::levels::Levels;
use longhand_core::structure::schema::LevelChange;

use super::super::Workspace;

/// The setting's key, whose row says what went wrong.
const KEY: &str = "manuscript.level";

impl Workspace {
    /// Make `change`, or ask about it.
    pub(super) fn change_levels(
        &mut self,
        change: LevelChange,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        let planned = self.project.plan_levels(&change).map_err(|e| e.to_string())?;
        if planned.effects.is_empty() {
            let applied = self.project.change_levels(&change).map_err(|e| e.to_string())?;
            self.levels_changed(applied.replaced.as_ref(), cx);
            return Ok(());
        }
        let title = question(&change, self.project.levels());
        let description = format!(
            "{} The scenes stay in the same order. The project is committed first, so this can be undone from its history.",
            planned.effects.join(" ")
        );
        let this = cx.entity().downgrade();
        window.blur(cx);
        window.open_alert_dialog(cx, move |alert, _, _| {
            let (this, change, planned) = (this.clone(), change.clone(), planned.clone());
            alert.confirm().title(title.clone()).description(description.clone()).ok_text("Change").on_ok(
                move |_, _, cx| {
                    this.update(cx, |this, cx| {
                        if this.project.plan_levels(&change).ok().as_ref() == Some(&planned) {
                            this.change_levels_now(&change, cx);
                        } else {
                            this.report("The structure changed. Preview the change again.".into(), cx);
                        }
                    }).ok(); // gone with its window
                    true
                },
            )
        });
        Ok(())
    }

    /// Make a change the writer was asked about, as one commit.
    fn change_levels_now(&mut self, change: &LevelChange, cx: &mut Context<Self>) {
        let mut replaced = None;
        let error = if self.save_both(cx).is_err() {
            Some("Save both panes before changing the structure.".to_owned())
        } else if !self.commit_first("The levels weren't changed", cx) {
            Some("The levels weren't changed: the project as it is now couldn't be committed first.".to_owned())
        } else {
            match self.project.change_levels(change) {
                Ok(applied) => {
                    replaced = applied.replaced;
                    None
                }
                Err(e) => Some(e.to_string()),
            }
        };
        if error.is_none() {
            self.levels_changed(replaced.as_ref(), cx);
            let names: Vec<&str> = self.project.levels().iter().map(|level| level.name.as_str()).collect();
            let message = format!("Changed the manuscript's levels to {}", names.join(" › "));
            self.commit_blocking(Some(message), cx);
        }
        if let Some(view) = self.novel_settings_view() {
            let err = error.clone();
            cx.defer(move |cx| {
                view.update(cx, |view, cx| view.set_error(KEY, err, cx));
            });
        }
        if let Some(settings) = &self.novel_settings {
            let fields = settings.fields.clone();
            cx.defer(move |cx| {
                fields.update(cx, |page, cx| page.set_error(error, cx));
            });
        }
    }

    /// Follow new levels: the binder, the views and the counts name them.
    fn levels_changed(&mut self, replaced: Option<&(longhand_core::Slug, longhand_core::Slug)>, cx: &mut Context<Self>) {
        self.structure_changed(cx);
        self.story_changed(cx);
        self.refresh_planning(cx);
        self.search_changed(cx);
        self.refresh_sheet_targets(cx);
        if let Some(settings) = &self.novel_settings {
            let fields = settings.fields.clone();
            let replaced = replaced.cloned();
            cx.defer(move |cx| {
                fields.update(cx, |page, cx| page.on_levels_changed(replaced.as_ref(), cx));
            });
        }
        cx.notify();
    }
}

/// What a change does, as a question.
fn question(change: &LevelChange, levels: &Levels) -> String {
    let name = |id: &longhand_core::Slug| levels.get(id).map_or_else(|| id.to_string(), |level| level.name.clone());
    match change {
        LevelChange::Series { .. } => "Start a series?".into(),
        LevelChange::Manuscripts(true) => "Use the outer level for manuscripts?".into(),
        LevelChange::Manuscripts(false) => "Return to a single manuscript?".into(),
        LevelChange::Rename { level, name: new } => format!("Rename {} to {new}?", name(level)),
        LevelChange::Replace { level, name: new } => format!("Replace {} with {new}?", name(level)),
        LevelChange::Add { name, .. } => format!("Add the level {name}?"),
        LevelChange::Remove(level) => format!("Remove {}?", name(level)),
        LevelChange::Require { level, required: true } => format!("Require {}?", name(level)),
        LevelChange::Require { level, required: false } => format!("Make {} optional?", name(level)),
        LevelChange::InBook { level, in_book: true } => format!("Print {} in the book?", name(level)),
        LevelChange::InBook { level, in_book: false } => format!("Leave {} out of the book?", name(level)),
        LevelChange::Preset(names) => format!("Change the levels to {}?", names.join(" › ")),
    }
}
