//! Which themes are the same one across the three collections. Most go by
//! one name everywhere, give or take case and punctuation; [`RENAMED`] lists
//! the ones that don't.

use std::collections::BTreeMap;

use super::Candidate;
use crate::{Collection, normalize_name};

/// A theme's name in each collection: its file name, without the extension.
#[derive(Debug, Clone, Copy)]
pub struct Renamed {
    pub helix: &'static str,
    pub kitty: &'static str,
    pub ghostty: &'static str,
}

impl Renamed {
    fn name_in(&self, collection: Collection) -> Option<&'static str> {
        match collection {
            Collection::Helix => Some(self.helix),
            Collection::Kitty => Some(self.kitty),
            Collection::Ghostty => Some(self.ghostty),
            Collection::Longhand | Collection::Zenbones | Collection::Oxocarbon => None,
        }
    }
}

const fn renamed(helix: &'static str, kitty: &'static str, ghostty: &'static str) -> Renamed {
    Renamed { helix, kitty, ghostty }
}

/// Themes all three collections have, under different names.
pub const RENAMED: &[Renamed] = &[
    renamed("ayu_dark", "ayu", "Ayu"),
    renamed("everforest_dark", "everforest_dark_medium", "Everforest Dark Med"),
    renamed("everforest_light", "everforest_light_medium", "Everforest Light Med"),
    renamed("github_light", "GitHub_Light", "GitHub Light Default"),
    renamed("gruvbox", "gruvbox-dark", "Gruvbox Dark"),
    renamed("kanagawa", "kanagawa", "Kanagawa Wave"),
    renamed("onedark", "OneDark", "Atom One Dark"),
    renamed("onelight", "AtomOneLight", "Atom One Light"),
    renamed("solarized_dark", "Solarized_Dark", "iTerm2 Solarized Dark"),
    renamed("solarized_light", "Solarized_Light", "iTerm2 Solarized Light"),
    renamed("tokyonight", "tokyo_night_night", "TokyoNight Night"),
];

/// The Helix name of a theme known by `name` in kitty or Ghostty, when it's
/// another: `Gruvbox Dark` → `gruvbox`.
pub fn helix_name(name: &str) -> Option<&'static str> {
    let key = normalize_name(name);
    RENAMED.iter().find(|r| [r.kitty, r.ghostty].iter().any(|n| normalize_name(n) == key)).map(|r| r.helix)
}

/// One theme, as each collection has it.
pub(super) struct Shared {
    pub helix: Candidate,
    pub kitty: Candidate,
    pub ghostty: Candidate,
}

/// The themes in all three collections, by Helix name. An entry of
/// `renamed` that a collection no longer has is an error: it would drop a
/// theme silently.
pub(super) fn shared(
    helix: Vec<Candidate>,
    kitty: Vec<Candidate>,
    ghostty: Vec<Candidate>,
    renamed: &[Renamed],
) -> Result<Vec<Shared>, String> {
    let mut helix = by_key(helix, Collection::Helix, renamed)?;
    let mut kitty = by_key(kitty, Collection::Kitty, renamed)?;
    let mut ghostty = by_key(ghostty, Collection::Ghostty, renamed)?;
    let keys: Vec<String> =
        helix.keys().filter(|k| kitty.contains_key(*k) && ghostty.contains_key(*k)).cloned().collect();
    Ok(keys
        .iter()
        .filter_map(|k| Some(Shared { helix: helix.remove(k)?, kitty: kitty.remove(k)?, ghostty: ghostty.remove(k)? }))
        .collect())
}

/// A collection's themes by their normalized Helix name. Where two have the
/// same (`Dracula` and `Dracula+`), the first by file name is taken.
fn by_key(
    candidates: Vec<Candidate>,
    collection: Collection,
    renamed: &[Renamed],
) -> Result<BTreeMap<String, Candidate>, String> {
    let helix_names: BTreeMap<String, &str> =
        renamed.iter().filter_map(|r| Some((normalize_name(r.name_in(collection)?), r.helix))).collect();
    let mut keyed = BTreeMap::new();
    for c in candidates {
        let name = normalize_name(c.stem());
        let key = helix_names.get(&name).map_or(name, |helix| normalize_name(helix));
        keyed.entry(key).or_insert(c);
    }
    for r in renamed {
        if !keyed.contains_key(&normalize_name(r.helix)) {
            let name = r.name_in(collection).unwrap_or_default();
            return Err(format!("{} no longer has “{name}”: update RENAMED in bundle/shared.rs", collection.label()));
        }
    }
    Ok(keyed)
}
