//! Reviewable travel deletions. Derive the file and the exact removal from
//! the typed target on both submission and acceptance (docs/spec/agents.md#agent-014).

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use super::{Agent, Draft};
use crate::fsutil::{checked_path, read_to_string, write_checked};
use crate::record_suggestion::{RecordSuggestion, Target};
use crate::world::{
    FRAMES_FILE, FramesFile, MODES_FILE, ModesFile, ROUTES_DIR, Route, UNITS_FILE, UnitCatalog,
    UnitsFile,
};
use crate::{Error, Project, Result, Slug};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TravelDeletion {
    Route(Slug),
    Unit(String),
    Mode(Slug),
    Frame(Slug),
}

impl TravelDeletion {
    pub fn label(&self) -> String {
        match self {
            Self::Route(id) => format!("route “{id}”"),
            Self::Unit(id) => format!("custom unit “{id}”"),
            Self::Mode(id) => format!("travel mode “{id}”"),
            Self::Frame(id) => format!("coordinate frame “{id}”"),
        }
    }

    pub(crate) fn path(&self) -> String {
        match self {
            Self::Route(id) => format!("{ROUTES_DIR}/{id}.toml"),
            Self::Unit(_) => UNITS_FILE.into(),
            Self::Mode(_) => MODES_FILE.into(),
            Self::Frame(_) => FRAMES_FILE.into(),
        }
    }

    /// Keep comments and unrelated definitions in a shared catalogue.
    pub(crate) fn without_target(&self, before: &str) -> Result<String> {
        let missing = || Error::Invalid(format!("Missing or ambiguous {}.", self.label()));
        let (key, id) = match self {
            Self::Route(id) => {
                let route = Route::from_toml(before).map_err(Error::Invalid)?;
                if &route.id != id {
                    return Err(missing());
                }
                return Ok(String::new());
            }
            Self::Unit(id) => ("unit", id.as_str()),
            Self::Mode(id) => ("mode", id.as_str()),
            Self::Frame(id) => ("frame", id.as_str()),
        };
        let mut doc = before
            .parse::<toml_edit::DocumentMut>()
            .map_err(|e| Error::parse(self.path(), e))?;
        let items = doc.get_mut(key).ok_or_else(missing)?;
        let matches = |name: &str| {
            if key == "unit" {
                id.eq_ignore_ascii_case(name)
            } else {
                id == name
            }
        };
        // Both [[unit]] and unit = [{ … }] are legal TOML. Require a
        // single match, even in a file edited outside Longhand.
        let find = |ids: &mut dyn Iterator<Item = Option<&str>>| {
            let mut hits = ids
                .enumerate()
                .filter(|(_, value)| value.is_some_and(matches));
            let (index, _) = hits.next().ok_or_else(missing)?;
            if hits.next().is_some() {
                return Err(missing());
            }
            Ok(index)
        };
        let empty = if let Some(list) = items.as_array_of_tables_mut() {
            let index = find(
                &mut list
                    .iter()
                    .map(|t| t.get("id").and_then(toml_edit::Item::as_str)),
            )?;
            list.remove(index);
            list.is_empty()
        } else if let Some(list) = items.as_array_mut() {
            let index = find(
                &mut list
                    .iter()
                    .map(|v| v.as_inline_table()?.get("id")?.as_str()),
            )?;
            list.remove(index);
            list.is_empty()
        } else {
            return Err(missing());
        };
        if empty {
            doc.remove(key);
        }
        let after = doc.to_string();
        match self {
            Self::Unit(_) => {
                let units = UnitsFile::from_toml(&after).map_err(Error::Invalid)?;
                if let Some(problem) = UnitCatalog::with_custom(units.units).problems().first() {
                    return Err(Error::Invalid(problem.clone()));
                }
            }
            Self::Mode(_) => {
                ModesFile::from_toml(&after).map_err(Error::Invalid)?;
            }
            Self::Frame(_) => {
                FramesFile::from_toml(&after).map_err(Error::Invalid)?;
            }
            Self::Route(_) => return Err(missing()),
        }
        Ok(after)
    }
}

impl Project {
    pub fn suggest_travel_deletion(
        &mut self,
        agent: &Agent,
        item: TravelDeletion,
    ) -> Result<(String, PathBuf)> {
        let path = item.path();
        let base = read_to_string(&checked_path(self.root(), &path)?)?;
        let proposed = item.without_target(&base)?;
        let note = format!("Delete {}.", item.label());
        let draft = Draft {
            target: Target::DeleteTravel(item),
            path,
            base,
            proposed,
            note: &note,
        };
        self.write_record_suggestion(agent, draft, &[])
    }

    pub(crate) fn accept_travel_deletion(
        &mut self,
        item: &TravelDeletion,
        suggestion: &RecordSuggestion,
    ) -> Result<()> {
        let path = checked_path(self.root(), &item.path())?;
        let before = read_to_string(&path)?;
        if before != suggestion.base || item.without_target(&before)? != suggestion.proposed {
            return Err(Error::ChangedOnDisk(path));
        }
        if suggestion.proposed.is_empty() {
            std::fs::remove_file(&path).map_err(|e| Error::io(path, e))?;
        } else {
            write_checked(&path, Some(&before), &suggestion.proposed)?;
        }
        self.refresh_world(&mut crate::ExternalChanges::default());
        Ok(())
    }
}
