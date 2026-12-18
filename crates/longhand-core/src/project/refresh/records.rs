//! Refreshing the story records: calendars, events, facts and threads.

use std::collections::{BTreeSet, HashSet};

use super::{ExternalChanges, Seen};
use crate::project::files_with_extension;
use crate::project::story::{Stored, parse_group, parse_record, same_value};
use crate::story::calendar::{CALENDARS_DIR, Calendar};
use crate::story::fact_groups::FACT_GROUPS_DIR;
use crate::story::predicates::{PredicateCatalog, PredicateFile};
use crate::{Project, Slug};

impl Project {
    /// Calendar files compare as text: they're kept as the writer typed
    /// them. A file that no longer parses is reported, and the calendar
    /// keeps its last good text.
    pub(super) fn refresh_calendars(&mut self, changes: &mut ExternalChanges) {
        let dir = self.root.join(CALENDARS_DIR);
        let mut listing = Vec::new();
        let listed = files_with_extension(&dir, "toml", &mut listing);
        self.report_listing(listing);

        let ids: HashSet<&Slug> = listed.iter().map(|(id, _)| id).collect();
        let removed: Vec<Slug> = self.story.calendar_texts.keys().filter(|id| !ids.contains(id)).cloned().collect();
        for id in removed {
            self.story.calendar_texts.remove(&id);
            changes.calendars.insert(id);
        }
        for (id, path) in listed {
            if self.disk.check(&path) != Seen::Changed {
                continue;
            }
            let Some(text) = self.read_or_report(&path) else { continue };
            if self.story.calendar_texts.get(&id) == Some(&text) {
                continue;
            }
            match Calendar::parse(&text) {
                Ok(_) => {
                    self.replace_problems(&path, []);
                    self.story.calendar_texts.insert(id.clone(), text);
                    changes.calendars.insert(id);
                }
                Err(e) => self.report(&path, format!("calendar {id}: {e}")),
            }
        }
        self.forget_problems_of_missing_files(&dir);
    }

    /// Events, facts or threads: returns the ids added, changed or
    /// removed. A file that no longer parses (or whose id no longer
    /// matches its name) is reported, and the record in memory stays.
    pub(super) fn refresh_records<R: Stored>(&mut self) -> BTreeSet<Slug> {
        let dir = self.root.join(R::KIND.dir());
        let mut listing = Vec::new();
        let listed = files_with_extension(&dir, "toml", &mut listing);
        self.report_listing(listing);
        let mut changed = BTreeSet::new();

        let ids: HashSet<&Slug> = listed.iter().map(|(id, _)| id).collect();
        let removed: Vec<Slug> = R::map(&self.story).keys().filter(|id| !ids.contains(id)).cloned().collect();
        for id in removed {
            R::map_mut(&mut self.story).remove(&id);
            changed.insert(id);
        }
        for (id, path) in listed {
            if self.disk.check(&path) != Seen::Changed {
                continue;
            }
            let Some(text) = self.read_or_report(&path) else { continue };
            match parse_record::<R>(&text, &id) {
                Ok(record) => {
                    self.replace_problems(&path, []);
                    if R::map(&self.story).get(&id).is_some_and(|old| same_value(old, &record)) {
                        continue;
                    }
                    R::map_mut(&mut self.story).insert(id.clone(), record);
                    changed.insert(id);
                }
                Err(message) => self.report(&path, message),
            }
        }
        self.forget_problems_of_missing_files(&dir);
        changed
    }

    pub(super) fn refresh_fact_groups(&mut self) -> BTreeSet<Slug> {
        let dir = self.root.join(FACT_GROUPS_DIR);
        let mut listing = Vec::new();
        let listed = files_with_extension(&dir, "toml", &mut listing);
        self.report_listing(listing);
        let mut changed = BTreeSet::new();

        let ids: HashSet<&Slug> = listed.iter().map(|(id, _)| id).collect();
        let removed: Vec<Slug> = self.story.fact_groups.keys().filter(|id| !ids.contains(id)).cloned().collect();
        for id in removed {
            self.story.fact_groups.remove(&id);
            changed.insert(id);
        }
        for (id, path) in listed {
            if self.disk.check(&path) != Seen::Changed {
                continue;
            }
            let Some(text) = self.read_or_report(&path) else { continue };
            match parse_group(&text, &id) {
                Ok(group) => {
                    self.replace_problems(&path, []);
                    if self.story.fact_groups.get(&id).is_some_and(|old| same_value(old, &group)) {
                        continue;
                    }
                    self.story.fact_groups.insert(id.clone(), group);
                    changed.insert(id);
                }
                Err(message) => self.report(&path, message),
            }
        }
        self.forget_problems_of_missing_files(&dir);
        changed
    }

    pub(super) fn refresh_predicates(&mut self) -> bool {
        let path = self.predicates_path();
        match self.disk.check(&path) {
            Seen::Same => false,
            Seen::Missing => {
                self.replace_problems(&path, []);
                let builtin = PredicateCatalog::builtin();
                if self.story.predicates == builtin {
                    return false;
                }
                self.story.predicates = builtin;
                true
            }
            Seen::Changed => {
                let Some(text) = self.read_or_report(&path) else { return false };
                match PredicateFile::from_toml(&text) {
                    Ok(file) => {
                        self.replace_problems(&path, []);
                        let catalog = PredicateCatalog::with_custom(file.predicates);
                        if self.story.predicates == catalog {
                            return false;
                        }
                        self.story.predicates = catalog;
                        true
                    }
                    Err(message) => {
                        self.report(&path, message);
                        false
                    }
                }
            }
        }
    }
}
