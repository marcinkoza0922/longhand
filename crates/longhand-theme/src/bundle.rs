//! The bundled theme set: every Helix, kitty and Ghostty theme that may be
//! redistributed and can be converted, each listed once.
//!
//! [`collect`] runs on an upstream checkout (from `cargo xtask themes
//! update`, which then copies the bundled themes' files into `upstream/`
//! and writes `upstream/EXCLUDED.md`) and on that snapshot (from the app's
//! `build.rs`, which embeds the result).

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::license::{self, License, Verdict};
use crate::{Collection, Theme, normalize_name};

mod candidates;
mod markdown;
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
}

impl SourcesFile {
    pub fn get(&self, collection: Collection) -> Option<&Source> {
        match collection {
            Collection::Helix => Some(&self.helix),
            Collection::Kitty => Some(&self.kitty),
            Collection::Ghostty => Some(&self.ghostty),
            Collection::Longhand | Collection::User => None,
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Category {
    /// Unknown, or not redistributable.
    License,
    Copyleft,
    Conversion,
    Duplicate,
}

/// A theme that is left out, and why.
#[derive(Debug, Clone)]
pub struct Excluded {
    pub collection: Collection,
    pub name: String,
    pub file: String,
    pub license: Option<String>,
    pub category: Category,
    pub reason: String,
}

#[derive(Debug, Default)]
pub struct Collected {
    pub bundled: Vec<Entry>,
    pub excluded: Vec<Excluded>,
}

impl Collected {
    pub fn count(&self, collection: Collection) -> usize {
        self.bundled.iter().filter(|e| e.collection == collection).count()
    }
}

/// A theme found in a collection, before licenses and duplicates are
/// settled.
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

/// Find, convert and license-check every theme in `sources`.
pub fn collect(sources: &Sources) -> Result<Collected, String> {
    let mut candidates = Vec::new();
    candidates.extend(helix_candidates(&sources.helix_themes)?);
    candidates.extend(kitty_candidates(&sources.kitty_themes)?);
    candidates.extend(ghostty_candidates(sources)?);
    let ghostty_entries = license::parse_iterm_licenses(&read(&sources.ghostty_licenses)?)?;
    Ok(settle(candidates, &ghostty_entries))
}

fn settle(candidates: Vec<Candidate>, iterm: &BTreeMap<String, license::ItermEntry>) -> Collected {
    let mut collected = Collected::default();
    // Themes that iTerm2-Color-Schemes' research found not redistributable
    // (Monokai Pro is commercial) are left out of every collection.
    let nonfree: HashMap<String, &str> = iterm
        .iter()
        .filter(|(_, e)| e.license == "nonfree")
        .map(|(name, _)| (normalize_name(name), name.as_str()))
        .collect();
    let helix_verdicts: HashMap<String, (Verdict, String)> = candidates
        .iter()
        .filter(|c| c.collection == Collection::Helix)
        .map(|c| {
            (c.file.trim_end_matches(".toml").to_owned(), (license::verdict(&c.license.spdx), c.license.spdx.clone()))
        })
        .collect();
    let mut kept: Vec<(Candidate, Theme)> = Vec::new();
    for mut c in candidates {
        let exclude = |category, reason: String| Excluded {
            collection: c.collection,
            name: c.name.clone(),
            file: c.file.clone(),
            license: Some(c.license.spdx.clone()),
            category,
            reason,
        };
        let excluded = match license::verdict(&c.license.spdx) {
            Verdict::Bundle => None,
            Verdict::Copyleft => Some(exclude(
                Category::Copyleft,
                format!(
                    "{} ({}): copyleft; bundled, it would put Longhand's binary under its terms",
                    c.license.spdx, c.license.basis
                ),
            )),
            Verdict::NotRedistributable => {
                Some(exclude(Category::License, format!("not redistributable ({})", c.license.basis)))
            }
            Verdict::Unknown if c.license.spdx == "unknown" => {
                Some(exclude(Category::License, format!("license unknown ({})", c.license.basis)))
            }
            Verdict::Unknown => Some(exclude(
                Category::License,
                format!("license “{}” ({}) not known to allow redistribution", c.license.spdx, c.license.basis),
            )),
        };
        let excluded = excluded.or_else(|| {
            let (parent, (_, spdx)) = c
                .parents
                .iter()
                .find_map(|p| helix_verdicts.get(p).filter(|(v, _)| *v != Verdict::Bundle).map(|v| (p, v)))?;
            Some(exclude(Category::Copyleft, format!("inherits from {parent}, which is left out ({spdx})")))
        });
        let excluded = excluded.or_else(|| {
            let upstream_name = nonfree.get(&normalize_name(&c.name))?;
            (c.collection != Collection::Ghostty).then(|| {
                exclude(
                    Category::License,
                    format!("not redistributable: iTerm2-Color-Schemes' licenses.yml marks “{upstream_name}” nonfree"),
                )
            })
        });
        if let Some(excluded) = excluded {
            collected.excluded.push(excluded);
            continue;
        }
        match std::mem::replace(&mut c.converted, Err(String::new())) {
            Ok(theme) => kept.push((c, theme)),
            Err(e) => collected.excluded.push(exclude(Category::Conversion, e)),
        }
    }

    // Duplicates: Helix, then kitty, then Ghostty; the first wins.
    kept.sort_by(|(a, _), (b, _)| (a.collection, &a.file).cmp(&(b.collection, &b.file)));
    let mut seen: HashMap<String, (Collection, String)> = HashMap::new();
    for (c, mut theme) in kept {
        let key = normalize_name(&c.name);
        if let Some((collection, name)) = seen.get(&key) {
            collected.excluded.push(Excluded {
                collection: c.collection,
                name: c.name.clone(),
                file: c.file.clone(),
                license: Some(c.license.spdx.clone()),
                category: Category::Duplicate,
                reason: format!("the same theme as “{name}” from {}, which is bundled", collection.label()),
            });
            continue;
        }
        seen.insert(key, (c.collection, c.name.clone()));
        theme.license = Some(c.license.spdx.clone());
        collected.bundled.push(Entry {
            theme,
            collection: c.collection,
            file: c.file,
            files: c.files,
            license: c.license,
        });
    }
    collected.bundled.sort_by_key(|e| e.theme.name.to_lowercase());
    collected.excluded.sort_by(|a, b| {
        (a.category, a.collection, a.name.to_lowercase()).cmp(&(b.category, b.collection, b.name.to_lowercase()))
    });
    collected
}
