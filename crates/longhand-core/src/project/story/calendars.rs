//! Calendars: their files, kept as the writer typed them, creating,
//! renaming and deleting them, the default calendar, and the calendars
//! built from their texts.

use std::collections::BTreeMap;
use std::path::PathBuf;

use super::{MANIFEST_FILE, Problem, StoryTarget, no_calendar, read_if_exists, remove_file_if_exists};
use crate::fsutil::write_atomic;
use crate::story::calendar::{CALENDARS_DIR, Calendar, CalendarSystem, Calendars};
use crate::{Error, Project, Result, Slug};

impl Project {
    /// Every calendar (the built-in `gregorian` among them unless the
    /// project replaces it), placed on the tick line.
    pub fn calendars(&self) -> &Calendars {
        &self.story.calendars
    }

    /// A project calendar's file text, as last read or saved. `None` for
    /// the built-in Gregorian (unless the project has its own file).
    pub fn calendar_text(&self, id: &Slug) -> Option<&str> {
        self.story.calendar_texts.get(id).map(String::as_str)
    }

    pub fn calendar_path(&self, id: &Slug) -> PathBuf {
        self.root.join(CALENDARS_DIR).join(format!("{id}.toml"))
    }

    /// Save a calendar's text as typed, if it is a valid calendar (the
    /// error says what's wrong, and nothing is written). Creates the
    /// calendar if it doesn't exist.
    pub fn save_calendar_text(&mut self, id: &Slug, text: &str) -> Result<()> {
        Calendar::parse(text).map_err(|e| Error::Invalid(format!("calendar {id}: {e}")))?;
        if self.calendar_text(id) == Some(text) {
            return Ok(());
        }
        let path = self.calendar_path(id);
        write_atomic(&path, text.as_bytes())?;
        self.story.calendar_texts.insert(id.clone(), text.to_owned());
        self.problems.retain(|p| p.path != path);
        self.rebuild_calendars();
        Ok(())
    }

    /// A new fictional calendar named `name`, made from a short template (twelve
    /// months of 30 days); returns its id.
    pub fn create_calendar(&mut self, name: &str) -> Result<Slug> {
        self.create_calendar_with_system(name, CalendarSystem::Custom)
    }

    /// Create a new calendar using `system` (a real-world/historical preset or
    /// `CalendarSystem::Custom` for a fictional calendar); returns its id.
    /// When adding `Gregorian` and no `gregorian.toml` file exists yet, it uses
    /// the id `"gregorian"` so it replaces the read-only built-in calendar cleanly.
    pub fn create_calendar_with_system(&mut self, name: &str, system: CalendarSystem) -> Result<Slug> {
        let name = name.trim();
        if name.is_empty() {
            return Err(Error::Invalid("a calendar needs a name".into()));
        }
        let base = if system != CalendarSystem::Custom {
            Slug::new(system.slug()).unwrap_or_else(|_| Slug::new("calendar").expect("valid"))
        } else {
            Slug::from_title(name).unwrap_or_else(|| Slug::new("calendar").expect("valid"))
        };
        let id = if system == CalendarSystem::Gregorian && !self.story.calendar_texts.contains_key(&base) && !self.calendar_path(&base).exists() {
            base
        } else {
            Slug::unique(base, |s| self.calendar_id_taken(s))
        };
        let text = system.toml_template(name);
        self.save_calendar_text(&id, &text)?;
        Ok(id)
    }

    pub fn delete_calendar(&mut self, id: &Slug) -> Result<()> {
        if !self.story.calendar_texts.contains_key(id) {
            return Err(no_calendar(id));
        }
        let path = self.calendar_path(id);
        remove_file_if_exists(&path)?;
        self.story.calendar_texts.remove(id);
        self.problems.retain(|p| p.path != path);
        self.rebuild_calendars();
        Ok(())
    }

    /// Rename a calendar's id, updating every `calendar` key and the
    /// manifest. Returns how many records changed (files: documents, sheets,
    /// events, other calendars and the manifest).
    pub fn change_calendar_id(&mut self, id: &Slug, new_id: &Slug) -> Result<usize> {
        let text = self.story.calendar_texts.get(id).cloned().ok_or_else(|| no_calendar(id))?;
        if id == new_id {
            return Ok(0);
        }
        if self.calendar_id_taken(new_id) {
            return Err(Error::Invalid(format!("a calendar with the id {new_id} already exists")));
        }
        let target = StoryTarget::Calendar(id.clone());
        let mut plan = self.plan_retarget(&target, new_id);
        self.check_calendar_on_disk(id)?;
        self.check_retarget(&plan)?;

        // The calendar may refer to itself (a cycle, but kept as written).
        let own = plan.calendars.iter().position(|(c, _)| c == id).map(|i| plan.calendars.remove(i).1);
        let text = own.unwrap_or(text);
        let (old_path, new_path) = (self.calendar_path(id), self.calendar_path(new_id));
        write_atomic(&new_path, text.as_bytes())?;
        self.story.calendar_texts.remove(id);
        self.story.calendar_texts.insert(new_id.clone(), text);
        remove_file_if_exists(&old_path)?;
        self.problems.retain(|p| p.path != old_path);
        let changed = self.apply_retarget(plan);
        self.rebuild_calendars();
        changed
    }

    /// Set `[timeline] calendar` in `longhand.toml` (`None`: Gregorian).
    pub fn set_default_calendar(&mut self, id: Option<&Slug>) -> Result<()> {
        if let Some(id) = id
            && self.calendars().get(id).is_none()
        {
            return Err(no_calendar(id));
        }
        let mut timeline = self.manifest.timeline.clone();
        timeline.calendar = id.cloned();
        self.change_section("timeline", |m| &m.timeline, &timeline)
    }

    /// Whether a calendar (a project one or the built-in), or a calendar
    /// file, has this id.
    fn calendar_id_taken(&self, id: &Slug) -> bool {
        self.calendars().get(id).is_some()
            || self.story.calendar_texts.contains_key(id)
            || self.calendar_path(id).exists()
    }

    /// Fail if a calendar's file no longer holds what was last read or
    /// saved. A missing file is not a conflict.
    pub(super) fn check_calendar_on_disk(&self, id: &Slug) -> Result<()> {
        let path = self.calendar_path(id);
        match read_if_exists(&path)? {
            Some(text) if Some(text.as_str()) != self.calendar_text(id) => Err(Error::ChangedOnDisk(path)),
            _ => Ok(()),
        }
    }

    /// Place the calendars in [`super::StoryStore::calendar_texts`] on the tick
    /// line again, with the manifest's default, and replace the problems
    /// found doing so.
    pub(in crate::project) fn rebuild_calendars(&mut self) {
        let parsed: BTreeMap<Slug, Calendar> = (self.story.calendar_texts.iter())
            .filter_map(|(id, text)| Some((id.clone(), Calendar::parse(text).ok()?)))
            .collect();
        let (calendars, found) = Calendars::new(self.manifest.timeline.calendar.as_ref(), parsed);
        self.story.calendars = calendars;
        let problems: Vec<Problem> = found
            .into_iter()
            .map(|(id, message)| {
                // A calendar that isn't a file (a missing default) is the
                // manifest's problem.
                let path = match self.story.calendar_texts.contains_key(&id) {
                    true => self.calendar_path(&id),
                    false => self.root.join(MANIFEST_FILE),
                };
                Problem { path, message }
            })
            .collect();
        let old = std::mem::replace(&mut self.story.calendar_problems, problems.clone());
        self.problems.retain(|p| !old.contains(p));
        self.problems.extend(problems);
    }
}


