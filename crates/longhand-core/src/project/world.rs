//! World data persistence on [`Project`]: `codex/units.toml`,
//! `codex/travel/frames.toml`, `codex/travel/modes.toml`, and
//! `codex/travel/routes/<id>.toml`.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::PathBuf;

use super::{ExternalChanges, Problem, files_with_extension, read_if_exists, remove_file_if_exists};
use crate::fsutil::{read_to_string, write_atomic};
use crate::world::{
    CoordinateFrame, FRAMES_FILE, FramesFile, MODES_FILE, ModeCatalog, ModesFile, ROUTES_DIR, Route, TravelMode,
    UNITS_FILE, UnitCatalog, UnitDef, UnitsFile,
};
use crate::{Error, Project, Result, Slug};

/// In-memory store for project units, coordinate frames, travel modes, and routes.
#[derive(Debug, Default)]
pub struct WorldStore {
    pub(crate) units: UnitCatalog,
    pub(crate) frames: Vec<CoordinateFrame>,
    pub(crate) modes: ModeCatalog,
    pub(crate) routes: BTreeMap<Slug, Route>,
}

impl Project {
    pub(super) fn load_world(&mut self, problems: &mut Vec<Problem>) {
        self.load_units(problems);
        self.load_frames(problems);
        self.load_travel_modes(problems);
        self.load_routes(problems);
    }

    fn load_units(&mut self, problems: &mut Vec<Problem>) {
        let path = self.root.join(UNITS_FILE);
        match read_if_exists(&path) {
            Ok(Some(text)) => match UnitsFile::from_toml(&text) {
                Ok(file) => {
                    self.world.units = UnitCatalog::with_custom(file.units);
                    for msg in self.world.units.problems() {
                        problems.push(Problem { path: path.clone(), message: msg.clone() });
                    }
                }
                Err(message) => {
                    self.world.units = UnitCatalog::builtin();
                    problems.push(Problem { path, message: format!("units: {message}") });
                }
            },
            Ok(None) => self.world.units = UnitCatalog::builtin(),
            Err(e) => {
                self.world.units = UnitCatalog::builtin();
                problems.push(Problem { path, message: e.to_string() });
            }
        }
    }

    fn load_frames(&mut self, problems: &mut Vec<Problem>) {
        let path = self.root.join(FRAMES_FILE);
        match read_if_exists(&path) {
            Ok(Some(text)) => match FramesFile::from_toml(&text) {
                Ok(file) => self.world.frames = file.frames,
                Err(message) => {
                    self.world.frames.clear();
                    problems.push(Problem { path, message: format!("frames: {message}") });
                }
            },
            Ok(None) => self.world.frames.clear(),
            Err(e) => {
                self.world.frames.clear();
                problems.push(Problem { path, message: e.to_string() });
            }
        }
    }

    fn load_travel_modes(&mut self, problems: &mut Vec<Problem>) {
        let path = self.root.join(MODES_FILE);
        match read_if_exists(&path) {
            Ok(Some(text)) => match ModesFile::from_toml(&text) {
                Ok(file) => self.world.modes = ModeCatalog::with_custom(file.modes),
                Err(message) => {
                    self.world.modes = ModeCatalog::builtin();
                    problems.push(Problem { path, message: format!("travel modes: {message}") });
                }
            },
            Ok(None) => self.world.modes = ModeCatalog::builtin(),
            Err(e) => {
                self.world.modes = ModeCatalog::builtin();
                problems.push(Problem { path, message: e.to_string() });
            }
        }
    }

    fn load_routes(&mut self, problems: &mut Vec<Problem>) {
        self.world.routes.clear();
        let dir = self.root.join(ROUTES_DIR);
        for (id, path) in files_with_extension(&dir, "toml", problems) {
            let parsed = read_to_string(&path).map_err(|e| e.to_string()).and_then(|text| parse_route(&text, &id));
            match parsed {
                Ok(route) => {
                    self.world.routes.insert(id, route);
                }
                Err(message) => problems.push(Problem { path, message }),
            }
        }
    }

    // ---- Readers --------------------------------------------------------

    pub fn units(&self) -> &UnitCatalog {
        &self.world.units
    }

    pub fn frames(&self) -> &[CoordinateFrame] {
        &self.world.frames
    }

    pub fn travel_modes(&self) -> &ModeCatalog {
        &self.world.modes
    }

    pub fn routes(&self) -> &BTreeMap<Slug, Route> {
        &self.world.routes
    }

    pub fn route(&self, id: &Slug) -> Option<&Route> {
        self.world.routes.get(id)
    }

    pub fn route_path(&self, id: &Slug) -> PathBuf {
        self.root.join(ROUTES_DIR).join(format!("{id}.toml"))
    }

    pub fn routes_for(&self, location: &Slug) -> Vec<&Route> {
        self.world.routes.values().filter(|r| r.involves(location)).collect()
    }

    /// Hours per day in the project's default calendar (default `24.0`).
    pub fn default_hours_per_day(&self) -> f64 {
        f64::from(self.calendars().default_calendar().hours_per_day)
    }

    // ---- Writers: units -------------------------------------------------

    pub fn save_custom_units(&mut self, custom: Vec<UnitDef>) -> Result<()> {
        let catalog = UnitCatalog::with_custom(custom.clone());
        if let Some(first) = catalog.problems().first() {
            return Err(Error::Invalid(first.clone()));
        }
        let path = self.root.join(UNITS_FILE);
        if custom.is_empty() {
            remove_file_if_exists(&path)?;
        } else {
            let text = UnitsFile { units: custom }.to_toml()?;
            write_atomic(&path, text.as_bytes())?;
        }
        self.world.units = catalog;
        Ok(())
    }

    pub fn upsert_unit(&mut self, def: UnitDef) -> Result<()> {
        let mut custom = self.world.units.custom().to_vec();
        if let Some(existing) = custom.iter_mut().find(|u| u.id.eq_ignore_ascii_case(&def.id)) {
            *existing = def;
        } else {
            custom.push(def);
        }
        self.save_custom_units(custom)
    }

    pub fn delete_unit(&mut self, id: &str) -> Result<bool> {
        let mut custom = self.world.units.custom().to_vec();
        let before = custom.len();
        custom.retain(|u| !u.id.eq_ignore_ascii_case(id));
        if custom.len() == before {
            return Ok(false);
        }
        self.save_custom_units(custom)?;
        Ok(true)
    }

    // ---- Writers: coordinate frames ------------------------------------

    pub fn save_frames(&mut self, frames: Vec<CoordinateFrame>) -> Result<()> {
        let path = self.root.join(FRAMES_FILE);
        if frames.is_empty() {
            remove_file_if_exists(&path)?;
        } else {
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent).map_err(|e| Error::io(parent, e))?;
            }
            let text = FramesFile { frames: frames.clone() }.to_toml()?;
            write_atomic(&path, text.as_bytes())?;
        }
        self.world.frames = frames;
        Ok(())
    }

    pub fn upsert_frame(&mut self, frame: CoordinateFrame) -> Result<()> {
        let mut frames = self.world.frames.clone();
        if let Some(existing) = frames.iter_mut().find(|f| f.id == frame.id) {
            *existing = frame;
        } else {
            frames.push(frame);
        }
        self.save_frames(frames)
    }

    pub fn delete_frame(&mut self, id: &Slug) -> Result<bool> {
        let mut frames = self.world.frames.clone();
        let before = frames.len();
        frames.retain(|f| &f.id != id);
        if frames.len() == before {
            return Ok(false);
        }
        self.save_frames(frames)?;
        Ok(true)
    }

    // ---- Writers: travel modes -----------------------------------------

    pub fn save_custom_travel_modes(&mut self, custom: Vec<TravelMode>) -> Result<()> {
        let path = self.root.join(MODES_FILE);
        if custom.is_empty() {
            remove_file_if_exists(&path)?;
        } else {
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent).map_err(|e| Error::io(parent, e))?;
            }
            let text = ModesFile { modes: custom.clone() }.to_toml()?;
            write_atomic(&path, text.as_bytes())?;
        }
        self.world.modes = ModeCatalog::with_custom(custom);
        Ok(())
    }

    pub fn upsert_travel_mode(&mut self, mode: TravelMode) -> Result<()> {
        let mut custom = self.world.modes.custom().to_vec();
        if let Some(existing) = custom.iter_mut().find(|m| m.id == mode.id) {
            *existing = mode;
        } else {
            custom.push(mode);
        }
        self.save_custom_travel_modes(custom)
    }

    pub fn delete_travel_mode(&mut self, id: &Slug) -> Result<bool> {
        let mut custom = self.world.modes.custom().to_vec();
        let before = custom.len();
        custom.retain(|m| &m.id != id);
        if custom.len() == before {
            return Ok(false);
        }
        self.save_custom_travel_modes(custom)?;
        Ok(true)
    }

    // ---- Writers: routes (one TOML file per route) ---------------------

    pub fn create_route(&mut self, mut route: Route) -> Result<Slug> {
        let hint = if !route.name.trim().is_empty() {
            route.name.clone()
        } else {
            format!("{}-to-{}", route.from, route.to)
        };
        let base = Slug::from_title(&hint).unwrap_or_else(|| Slug::new("route").expect("route slug is valid"));
        let id = Slug::unique(base, |s| self.world.routes.contains_key(s));
        route.id = id.clone();
        self.save_route(route)?;
        Ok(id)
    }

    pub fn save_route(&mut self, route: Route) -> Result<()> {
        if route.from == route.to {
            return Err(Error::Invalid("Route endpoints `from` and `to` must differ".into()));
        }
        if route.length.is_none() && route.min_time.is_none() {
            return Err(Error::Invalid("Give the route a `length` or a direct `min_time`".into()));
        }
        let dir = self.root.join(ROUTES_DIR);
        fs::create_dir_all(&dir).map_err(|e| Error::io(&dir, e))?;
        let path = self.route_path(&route.id);
        let text = route.to_toml()?;
        write_atomic(&path, text.as_bytes())?;
        self.world.routes.insert(route.id.clone(), route);
        Ok(())
    }

    pub fn delete_route(&mut self, id: &Slug) -> Result<()> {
        if !self.world.routes.contains_key(id) {
            return Err(Error::Invalid(format!("no route {id}")));
        }
        remove_file_if_exists(&self.route_path(id))?;
        self.world.routes.remove(id);
        Ok(())
    }

    // ---- ID cascades ---------------------------------------------------

    pub(crate) fn rename_entity_in_routes(&mut self, old: &Slug, new: &Slug) -> Result<usize> {
        let ids: Vec<Slug> = self.world.routes.keys().cloned().collect();
        let mut changed = 0;
        for id in ids {
            let Some(mut route) = self.world.routes.get(&id).cloned() else { continue };
            let mut touched = false;
            if &route.from == old {
                route.from = new.clone();
                touched = true;
            }
            if &route.to == old {
                route.to = new.clone();
                touched = true;
            }
            for mode in &mut route.allowed_modes {
                if mode == old {
                    *mode = new.clone();
                    touched = true;
                }
            }
            for mode in &mut route.blocked_modes {
                if mode == old {
                    *mode = new.clone();
                    touched = true;
                }
            }
            if touched {
                self.save_route(route)?;
                changed += 1;
            }
        }
        Ok(changed)
    }

    // ---- External refresh ----------------------------------------------

    pub(super) fn refresh_world(&mut self, changes: &mut ExternalChanges) {
        let before_units = self.world.units.custom().to_vec();
        let before_frames = self.world.frames.clone();
        let before_modes = self.world.modes.custom().to_vec();
        let before_routes = self.world.routes.clone();

        let mut probs = Vec::new();
        self.load_units(&mut probs);
        self.replace_problems(&self.root.join(UNITS_FILE), probs);

        let mut probs = Vec::new();
        self.load_frames(&mut probs);
        self.replace_problems(&self.root.join(FRAMES_FILE), probs);

        let mut probs = Vec::new();
        self.load_travel_modes(&mut probs);
        self.replace_problems(&self.root.join(MODES_FILE), probs);

        let mut probs = Vec::new();
        self.load_routes(&mut probs);
        // Clear stale route problems for removed files and report current ones.
        let routes_dir = self.root.join(ROUTES_DIR);
        self.problems.retain(|p| !p.path.starts_with(&routes_dir));
        self.problems.extend(probs);

        if self.world.units.custom() != before_units.as_slice()
            || self.world.frames != before_frames
            || self.world.modes.custom() != before_modes.as_slice()
        {
            changes.world = true;
        }
        let all_ids: BTreeSet<Slug> =
            before_routes.keys().chain(self.world.routes.keys()).cloned().collect();
        for id in all_ids {
            if before_routes.get(&id) != self.world.routes.get(&id) {
                changes.routes.insert(id);
            }
        }
    }
}

fn parse_route(text: &str, id: &Slug) -> std::result::Result<Route, String> {
    let route = Route::from_toml(text)?;
    if &route.id != id {
        return Err(format!("id {} doesn't match the file name; file skipped until they match", route.id));
    }
    Ok(route)
}
