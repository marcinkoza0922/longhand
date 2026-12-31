//! The bundled theme set: the themes that Helix, kitty and Ghostty all ship,
//! each taken once, from the first of the three whose version may be
//! redistributed and can be converted.
//!
//! [`select`] picks them from an upstream checkout (`cargo xtask themes
//! update`, which then copies their files into `upstream/`, lists them in
//! `upstream/SOURCES.toml` and writes `upstream/EXCLUDED.md`). [`load`]
//! reads them back from that snapshot (the app's `build.rs`, which embeds
//! the result).

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::license::{self, License, Verdict};
use crate::{Collection, Theme, normalize_name};

mod candidates;
mod markdown;
pub mod shared;
#[cfg(test)]
mod tests;

use candidates::{ghostty_candidates, helix_candidates, kitty_candidates, read};
pub use markdown::{AboutRow, about_markdown, excluded_markdown};

/// Where a collection's files are.
#[derive(Debug, Clone)]
pub struct Sources {
    /// Helix's `runtime/themes`: `*.toml`, and `licenses/`.
    pub helix_themes: PathBuf,
    /// kitty-themes' `themes`: `*.conf`.
    pub kitty_themes: PathBuf,
    /// iTerm2-Color-Schemes' `ghostty`: one file per theme, no extension.
    pub ghostty_themes: PathBuf,
    /// iTerm2-Color-Schemes' `licenses.yml`.
    pub ghostty_licenses: PathBuf,
    /// iTerm2-Color-Schemes' `CREDITS.md`, for authors.
    pub ghostty_credits: PathBuf,
}

impl Sources {
    /// The layout of `crates/longhand-theme/upstream/`.
    pub fn snapshot(upstream: &Path) -> Self {
        Self {
            helix_themes: upstream.join("helix/themes"),
            kitty_themes: upstream.join("kitty/themes"),
            ghostty_themes: upstream.join("ghostty/themes"),
            ghostty_licenses: upstream.join("ghostty/licenses.yml"),
            ghostty_credits: upstream.join("ghostty/CREDITS.md"),
        }
    }
}

/// `upstream/SOURCES.toml`: where each snapshot was taken from.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SourcesFile {
    pub helix: Source,
    pub kitty: Source,
    pub ghostty: Source,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Source {
    pub repository: String,
    pub commit: String,
    /// The commit's date.
    pub date: String,
    /// The directory the themes are in.
    pub path: String,
    /// The collection's own license.
    pub license: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tag: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// The files of the themes bundled from here. The snapshot may hold
    /// others, which these inherit from.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bundled: Vec<String>,
}

impl SourcesFile {
    pub fn get(&self, collection: Collection) -> Option<&Source> {
        match collection {
            Collection::Helix => Some(&self.helix),
            Collection::Kitty => Some(&self.kitty),
            Collection::Ghostty => Some(&self.ghostty),
            Collection::Longhand | Collection::Zenbones | Collection::Oxocarbon => None,
        }
    }
}

/// A theme that is bundled.
#[derive(Debug, Clone)]
pub struct Entry {
    pub theme: Theme,
    pub collection: Collection,
    /// Its file name in the collection.
    pub file: String,
    /// The files it's made from: its own, then those it inherits from.
    pub files: Vec<PathBuf>,
    pub license: License,
}

/// A theme all three collections have that is left out, and why.
#[derive(Debug, Clone)]
pub struct Excluded {
    pub name: String,
    /// What's wrong with each collection's version.
    pub reasons: Vec<(Collection, String)>,
}

#[derive(Debug, Default)]
pub struct Selection {
    /// By name.
    pub bundled: Vec<Entry>,
    pub excluded: Vec<Excluded>,
    /// How many themes each collection has.
    pub found: Vec<(Collection, usize)>,
}

/// A theme found in a collection, before it's known to be bundled.
struct Candidate {
    collection: Collection,
    file: String,
    name: String,
    converted: Result<Theme, String>,
    license: License,
    files: Vec<PathBuf>,
    /// Helix: the themes it inherits from, nearest first.
    parents: Vec<String>,
}

impl Candidate {
    /// The file name without its extension. Ghostty's files have none.
    fn stem(&self) -> &str {
        let extension = match self.collection {
            Collection::Helix => ".toml",
            Collection::Kitty => ".conf",
            Collection::Ghostty | Collection::Longhand | Collection::Zenbones | Collection::Oxocarbon => "",
        };
        self.file.strip_suffix(extension).unwrap_or(&self.file)
    }

    /// The theme to bundle, or why it can't be.
    fn into_entry(self, rules: &Rules) -> Result<Entry, String> {
        rules.check(&self)?;
        let mut theme = self.converted?;
        theme.license = Some(self.license.spdx.clone());
        Ok(Entry { theme, collection: self.collection, file: self.file, files: self.files, license: self.license })
    }
}

/// What a theme's license is judged by, besides itself.
#[derive(Default)]
struct Rules {
    /// Themes that iTerm2-Color-Schemes' research found not redistributable
    /// (Monokai Pro is commercial), by normalized name: they are left out
    /// whichever collection they're in.
    nonfree: HashMap<String, String>,
    /// The Helix themes that may not be bundled, by file stem, with their
    /// license: a theme that inherits from one may not be either.
    helix_unbundled: HashMap<String, String>,
}

impl Rules {
    fn new(helix: &[Candidate]) -> Self {
        let helix_unbundled = helix
            .iter()
            .filter(|c| license::verdict(&c.license.spdx) != Verdict::Bundle)
            .map(|c| (c.stem().to_owned(), c.license.spdx.clone()))
            .collect();
        Self { nonfree: HashMap::new(), helix_unbundled }
    }

    fn check(&self, c: &Candidate) -> Result<(), String> {
        let License { spdx, basis } = &c.license;
        match license::verdict(spdx) {
            Verdict::Bundle => {}
            Verdict::Copyleft => return Err(format!("copyleft: {spdx} ({basis})")),
            Verdict::NotRedistributable => return Err(format!("not redistributable ({basis})")),
            Verdict::Unknown if spdx == "unknown" => return Err(format!("license unknown ({basis})")),
            Verdict::Unknown => return Err(format!("license “{spdx}” ({basis}) not known to allow redistribution")),
        }
        if let Some((parent, spdx)) = c.parents.iter().find_map(|p| Some((p, self.helix_unbundled.get(p)?))) {
            return Err(format!("inherits from {parent}, which can't be bundled ({spdx})"));
        }
        if let Some(name) = self.nonfree.get(&normalize_name(&c.name)) {
            return Err(format!("not redistributable: iTerm2-Color-Schemes' licenses.yml marks “{name}” nonfree"));
        }
        Ok(())
    }
}

/// Pick the themes to bundle from a checkout of the collections.
pub fn select(checkout: &Sources) -> Result<Selection, String> {
    select_with(checkout, shared::RENAMED)
}

fn select_with(checkout: &Sources, renamed: &[shared::Renamed]) -> Result<Selection, String> {
    let helix = helix_candidates(&checkout.helix_themes)?;
    let kitty = kitty_candidates(&checkout.kitty_themes)?;
    let ghostty = ghostty_candidates(checkout)?;
    let nonfree = license::parse_iterm_licenses(&read(&checkout.ghostty_licenses)?)?
        .into_iter()
        .filter(|(_, e)| e.license == "nonfree")
        .map(|(name, _)| (normalize_name(&name), name))
        .collect();
    let rules = Rules { nonfree, ..Rules::new(&helix) };

    let mut selection = Selection {
        found: vec![
            (Collection::Helix, helix.len()),
            (Collection::Kitty, kitty.len()),
            (Collection::Ghostty, ghostty.len()),
        ],
        ..Selection::default()
    };
    for theme in shared::shared(helix, kitty, ghostty, renamed)? {
        let name = theme.helix.name.clone();
        let mut reasons = Vec::new();
        // Helix first: its themes say the most about a user interface.
        for candidate in [theme.helix, theme.kitty, theme.ghostty] {
            let collection = candidate.collection;
            match candidate.into_entry(&rules) {
                Ok(entry) => {
                    selection.bundled.push(entry);
                    reasons.clear();
                    break;
                }
                Err(reason) => reasons.push((collection, reason)),
            }
        }
        if !reasons.is_empty() {
            selection.excluded.push(Excluded { name, reasons });
        }
    }
    selection.bundled.sort_by_key(|e| e.theme.name.to_lowercase());
    selection.excluded.sort_by_key(|e| e.name.to_lowercase());
    Ok(selection)
}

/// The bundled themes, by name, from the snapshot that `sources` describes.
pub fn load(snapshot: &Sources, sources: &SourcesFile) -> Result<Vec<Entry>, String> {
    // A collection that nothing is bundled from isn't in the snapshot.
    let helix = if sources.helix.bundled.is_empty() { Vec::new() } else { helix_candidates(&snapshot.helix_themes)? };
    let kitty = if sources.kitty.bundled.is_empty() { Vec::new() } else { kitty_candidates(&snapshot.kitty_themes)? };
    let ghostty = if sources.ghostty.bundled.is_empty() { Vec::new() } else { ghostty_candidates(snapshot)? };
    let rules = Rules::new(&helix);
    let mut bundled = Vec::new();
    for (source, mut candidates) in [(&sources.helix, helix), (&sources.kitty, kitty), (&sources.ghostty, ghostty)] {
        for file in &source.bundled {
            let at = candidates.iter().position(|c| c.file == *file);
            let candidate = at.map(|i| candidates.swap_remove(i)).ok_or_else(|| format!("{file} is missing"))?;
            bundled.push(candidate.into_entry(&rules).map_err(|e| format!("{file}: {e}"))?);
        }
    }
    bundled.sort_by_key(|e| e.theme.name.to_lowercase());
    Ok(bundled)
}
