//! Which upstream themes may be bundled (`docs/design/ui/themes.md`, and
//! `docs/design/risks.md`, risk 6).
//!
//! Each theme's license is established per theme where its collection
//! records one, and from the collection's license otherwise:
//!
//! - **Helix** (MPL-2.0): a `# License:` line in the theme's header, or a
//!   license file for it in `runtime/themes/licenses/`; a few themes are
//!   adapted from copyleft originals, listed in [`HELIX_UPSTREAMS`]; the rest
//!   are under Helix's MPL-2.0.
//! - **kitty** (kitty-themes, GPL-3.0): the theme file's `## license:`
//!   header; files without one are under the repository's GPL-3.0.
//! - **Ghostty** (iTerm2-Color-Schemes, MIT for the collection, "the
//!   copyright/license for each individual theme belongs to the author of
//!   that theme"): the theme's entry in the repository's `licenses.yml`.
//!
//! A theme is bundled only if its license is permissive (or MPL-2.0, whose
//! file-level terms are met by shipping the snapshot's source). Copyleft
//! themes are left out while [`BUNDLE_COPYLEFT`] is false: compiled into the
//! binary they would put Longhand (Apache-2.0) under their terms. Themes
//! whose license is unknown, or doesn't allow redistribution, are left out.
//! The writer can still import any of them.

use std::collections::BTreeMap;

use serde::Deserialize;

/// Whether GPL, LGPL and CC-BY-SA themes are bundled. See the module docs.
pub const BUNDLE_COPYLEFT: bool = false;

pub const HELIX_LICENSE: &str = "MPL-2.0";
pub const KITTY_LICENSE: &str = "GPL-3.0-only";

/// Helix themes adapted from copyleft originals, found by reading their
/// headers and checking the originals' licenses (December 2026): theme file
/// name or prefix, license, and what it's adapted from.
pub const HELIX_UPSTREAMS: &[(&str, &str, &str)] = &[
    ("modus_", "GPL-3.0-or-later", "adapted from Protesilaos Stavrou's Modus themes (GPL-3.0-or-later)"),
    ("kaolin-", "GPL-3.0-only", "adapted from ogdenwebb/emacs-kaolin-themes (GPL-3.0)"),
    ("naysayer", "GPL-3.0-or-later", "a port of nickav/naysayer-theme.el (GPL-3.0-or-later)"),
    ("emacs", "GPL-3.0-or-later", "a port of GNU Emacs's default colors (GPL-3.0-or-later)"),
];

/// Licenses whose terms bundling meets: permissive ones, and MPL-2.0.
const PERMISSIVE: &[&str] = &[
    "MIT",
    "MIT-0",
    "X11",
    "Apache-2.0",
    "ISC",
    "BSD-2-Clause",
    "BSD-3-Clause",
    "0BSD",
    "Zlib",
    "Unlicense",
    "CC0-1.0",
    "CC-BY-3.0",
    "CC-BY-4.0",
    "WTFPL",
    "UPL-1.0",
    "Vim",
    "BlueOak-1.0.0",
    "MPL-2.0",
];

const COPYLEFT_PREFIXES: &[&str] = &["GPL-", "LGPL-", "AGPL-", "CC-BY-SA-", "EUPL-", "OSL-"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Verdict {
    Bundle,
    Copyleft,
    /// The collection's research says it can't be redistributed.
    NotRedistributable,
    /// No license found.
    Unknown,
}

/// Whether a theme under this SPDX expression may be bundled. `A OR B`:
/// the better of the two; `A AND B`: the worse.
pub fn verdict(expression: &str) -> Verdict {
    let verdict_of = |id: &str| {
        let id = id.trim().trim_matches(|c| c == '(' || c == ')');
        if PERMISSIVE.contains(&id) {
            Verdict::Bundle
        } else if COPYLEFT_PREFIXES.iter().any(|p| id.starts_with(p)) {
            if BUNDLE_COPYLEFT { Verdict::Bundle } else { Verdict::Copyleft }
        } else if id == "nonfree" {
            Verdict::NotRedistributable
        } else {
            Verdict::Unknown
        }
    };
    expression
        .split(" OR ")
        .map(|alt| alt.split(" AND ").map(verdict_of).max().unwrap_or(Verdict::Unknown))
        .min()
        .unwrap_or(Verdict::Unknown)
}

/// A license as written in a theme's header, as an SPDX identifier:
/// `MIT License` → `MIT`, `GPLv3+` → `GPL-3.0-or-later`.
pub fn normalize(raw: &str) -> String {
    let raw = raw.trim();
    let lower = raw.to_lowercase();
    let spdx = if lower.starts_with("mit") || lower.starts_with("the mit") {
        "MIT"
    } else if lower.contains("bsd 3-clause") || lower.contains("bsd-3-clause") {
        "BSD-3-Clause"
    } else if lower.starts_with("cc0") {
        "CC0-1.0"
    } else if lower.starts_with("vim") {
        "Vim"
    } else if lower.starts_with("apache") {
        "Apache-2.0"
    } else if lower.starts_with("unlicense") || lower.contains("public domain") {
        "Unlicense"
    } else if lower == "gplv3+" || lower == "gpl-3.0+" || lower == "gpl-3.0-or-later" {
        "GPL-3.0-or-later"
    } else if lower == "gplv3" || lower == "gpl-3.0" || lower == "gpl-3" || lower.starts_with("gnu gpl") {
        "GPL-3.0-only"
    } else if lower == "gplv2" || lower == "gpl-2.0" {
        "GPL-2.0-only"
    } else if lower == "lgpl-3.0" {
        "LGPL-3.0-only"
    } else {
        return raw.to_owned();
    };
    spdx.to_owned()
}

/// The license of a license file, from its opening lines.
pub fn identify_license_text(text: &str) -> Option<&'static str> {
    let start: String = text.split_whitespace().take(40).collect::<Vec<_>>().join(" ").to_lowercase();
    if start.contains("mit license") || start.contains("permission is hereby granted, free of charge") {
        Some("MIT")
    } else if start.contains("gnu general public license version 3") {
        Some("GPL-3.0-only")
    } else if start.contains("gnu general public license version 2") {
        Some("GPL-2.0-only")
    } else if start.contains("free and unencumbered software released into the public domain") {
        Some("Unlicense")
    } else if start.contains("apache license") {
        Some("Apache-2.0")
    } else {
        None
    }
}

/// A theme's license and how it was established.
#[derive(Debug, Clone, PartialEq)]
pub struct License {
    pub spdx: String,
    pub basis: String,
}

/// A Helix theme's license. `license_files` are the files in
/// `runtime/themes/licenses/`, by file name, with their text.
pub fn helix(stem: &str, text: &str, license_files: &[(String, String)]) -> License {
    if let Some((_, spdx, why)) = HELIX_UPSTREAMS
        .iter()
        .find(|(prefix, _, _)| stem == *prefix || (prefix.ends_with(['_', '-']) && stem.starts_with(prefix)))
    {
        return License { spdx: (*spdx).into(), basis: (*why).into() };
    }
    for line in crate::helix::header(text) {
        if let Some((key, value)) = line.split_once(':')
            && key.trim().eq_ignore_ascii_case("license")
        {
            return License { spdx: normalize(value), basis: "the theme's header".into() };
        }
    }
    // The license file named most specifically for the theme.
    let mut best: Option<(usize, &str, &str)> = None;
    for (file, contents) in license_files {
        let file_stem = file.rsplit_once('.').map_or(file.as_str(), |(s, _)| s);
        let matches =
            stem == file_stem || (stem.starts_with(file_stem) && stem[file_stem.len()..].starts_with(['_', '-']));
        if matches
            && let Some(spdx) = identify_license_text(contents)
            && best.is_none_or(|(len, _, _)| file_stem.len() > len)
        {
            best = Some((file_stem.len(), file.as_str(), spdx));
        }
    }
    match best {
        Some((_, file, spdx)) => License { spdx: spdx.into(), basis: format!("runtime/themes/licenses/{file}") },
        None => License { spdx: HELIX_LICENSE.into(), basis: "Helix's license".into() },
    }
}

/// A kitty theme's license: its `## license:` header, else kitty-themes'
/// GPL-3.0.
pub fn kitty(header: Option<&str>) -> License {
    match header {
        Some(raw) => License { spdx: normalize(raw), basis: "the theme's header".into() },
        None => License { spdx: KITTY_LICENSE.into(), basis: "kitty-themes' license (no license in the file)".into() },
    }
}

/// An entry of iTerm2-Color-Schemes' `licenses.yml`.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct ItermEntry {
    pub license: String,
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub note: Option<String>,
}

/// Parse iTerm2-Color-Schemes' `licenses.yml`: scheme name → entry.
pub fn parse_iterm_licenses(yaml: &str) -> Result<BTreeMap<String, ItermEntry>, String> {
    serde_saphyr::from_str(yaml).map_err(|e| format!("licenses.yml: {e}"))
}

/// A Ghostty theme's license, from `licenses.yml`.
pub fn ghostty(name: &str, entries: &BTreeMap<String, ItermEntry>) -> License {
    match entries.get(name) {
        Some(entry) => {
            let spdx = match entry.license.as_str() {
                "unknown" | "" => "unknown".to_owned(),
                other => other.to_owned(),
            };
            let mut basis = "iTerm2-Color-Schemes' licenses.yml".to_owned();
            if let Some(note) = entry.note.as_deref().filter(|n| !n.is_empty()) {
                basis = format!("{basis} (“{note}”)");
            }
            License { spdx, basis }
        }
        None => License { spdx: "unknown".into(), basis: "no entry in iTerm2-Color-Schemes' licenses.yml".into() },
    }
}

/// Authors named in iTerm2-Color-Schemes' `CREDITS.md`: “The X and Y themes
/// were created by [Someone](…)”. Best effort; scheme name → author.
pub fn parse_iterm_credits(markdown: &str) -> BTreeMap<String, String> {
    let mut authors = BTreeMap::new();
    for paragraph in markdown.split("\n\n") {
        let text = paragraph.split_whitespace().collect::<Vec<_>>().join(" ");
        let text = text.strip_prefix("The ").unwrap_or(&text);
        let Some(by) = text.find(" by ") else { continue };
        let subject = &text[..by];
        let Some(end) = [" themes were ", " theme was ", " themes are ", " theme is ", " were ", " was "]
            .iter()
            .filter_map(|m| subject.find(m))
            .min()
        else {
            continue;
        };
        let names = &subject[..end];
        let rest = &text[by + 4..];
        let author = if let Some(link) = rest.strip_prefix('[') {
            link.split(']').next().unwrap_or("")
        } else {
            rest.split(['(', '.', ',', '[']).next().unwrap_or("")
        };
        let author = author.trim();
        if author.is_empty() {
            continue;
        }
        for name in names.split(", ").flat_map(|n| n.split(" and ")) {
            let name = name.trim().trim_start_matches("and ").trim();
            if !name.is_empty() {
                authors.entry(name.to_owned()).or_insert_with(|| author.to_owned());
            }
        }
    }
    authors
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verdicts() {
        assert_eq!(verdict("MIT"), Verdict::Bundle);
        assert_eq!(verdict("MPL-2.0"), Verdict::Bundle);
        assert_eq!(verdict("CC-BY-4.0"), Verdict::Bundle);
        assert_eq!(verdict("GPL-3.0-only"), Verdict::Copyleft);
        assert_eq!(verdict("CC-BY-SA-4.0"), Verdict::Copyleft);
        assert_eq!(verdict("nonfree"), Verdict::NotRedistributable);
        assert_eq!(verdict("unknown"), Verdict::Unknown);
        assert_eq!(verdict("Some License"), Verdict::Unknown);
        assert_eq!(verdict("MIT OR Apache-2.0"), Verdict::Bundle);
        assert_eq!(verdict("GPL-2.0-only OR MIT"), Verdict::Bundle);
        assert_eq!(verdict("MIT AND GPL-3.0-only"), Verdict::Copyleft);
    }

    #[test]
    fn normalizes_what_headers_say() {
        for (raw, spdx) in [
            ("MIT", "MIT"),
            ("MIT License", "MIT"),
            ("MIT/X11", "MIT"),
            ("MIT, I prefer credit (and money) to none, but I won't sue", "MIT"),
            ("MIT (originally by NTBBloodbath)", "MIT"),
            ("CC0 1.0", "CC0-1.0"),
            ("The BSD 3-Clause License", "BSD-3-Clause"),
            ("GPLv3", "GPL-3.0-only"),
            ("GPLv3+", "GPL-3.0-or-later"),
            ("GPLv2", "GPL-2.0-only"),
            ("LGPL-3.0", "LGPL-3.0-only"),
            ("GNU GPL <http://www.gnu.org/licenses/gpl.html>", "GPL-3.0-only"),
            ("Vim License", "Vim"),
            ("CC-BY-4.0", "CC-BY-4.0"),
            ("UPL-1.0", "UPL-1.0"),
        ] {
            assert_eq!(normalize(raw), spdx, "{raw}");
        }
    }

    #[test]
    fn helix_licenses() {
        let files = vec![
            (
                "akari.license".to_owned(),
                "MIT License\n\nCopyright (c) 2025 Someone\n\nPermission is hereby granted".to_owned(),
            ),
            (
                "starlight.LICENSE".to_owned(),
                "This is free and unencumbered software released into the public domain.".to_owned(),
            ),
            ("modus_vivendi.LICENSE".to_owned(), "GNU GENERAL PUBLIC LICENSE\n Version 3, 29 June 2007".to_owned()),
        ];
        let header = |l: &str| format!("# Author: X\n# License: {l}\n\"ui.text\" = \"#fff\"\n");
        assert_eq!(helix("yo", &header("MIT"), &files).spdx, "MIT");
        assert_eq!(helix("akari-dawn", "# Author: X\n", &files).spdx, "MIT", "license file by prefix");
        assert_eq!(helix("akari-dawn", "", &files).basis, "runtime/themes/licenses/akari.license");
        assert_eq!(helix("starlight", "", &files).spdx, "Unlicense");
        assert_eq!(helix("starlightx", "", &files).spdx, "MPL-2.0", "a prefix must end at a separator");
        assert_eq!(helix("gruvbox", "# Author : Someone\n", &files).spdx, "MPL-2.0");
        assert_eq!(helix("modus_operandi", "", &files).spdx, "GPL-3.0-or-later", "adapted from a GPL original");
        assert_eq!(helix("emacs", "", &files).spdx, "GPL-3.0-or-later");
        assert_eq!(helix("emacsish", "", &files).spdx, "MPL-2.0");
        assert_eq!(
            helix("zenburn", &header("GNU GPL <http://www.gnu.org/licenses/gpl.html>"), &files).spdx,
            "GPL-3.0-only"
        );
    }

    #[test]
    fn kitty_licenses() {
        assert_eq!(kitty(Some("MIT")).spdx, "MIT");
        assert_eq!(kitty(None).spdx, KITTY_LICENSE);
    }

    #[test]
    fn iterm_licenses_and_credits() {
        let yaml = "'0x96f':\n  license: MIT\n  source: https://example.com\nEspresso:\n  license: nonfree\n  source: ''\n  note: Comes from the built-in Mac Terminal\n13th Floor:\n  license: unknown\n  source: ''\n";
        let entries = parse_iterm_licenses(yaml).unwrap();
        assert_eq!(ghostty("0x96f", &entries).spdx, "MIT");
        let espresso = ghostty("Espresso", &entries);
        assert_eq!(verdict(&espresso.spdx), Verdict::NotRedistributable);
        assert!(espresso.basis.contains("Mac Terminal"));
        assert_eq!(ghostty("13th Floor", &entries).spdx, "unknown");
        assert_eq!(ghostty("Missing", &entries).basis, "no entry in iTerm2-Color-Schemes' licenses.yml");

        let credits = "# Credits\n\nThe 0x96f theme is created by [Filip](https://github.com/filipjanevski)\n\n\
            The Aardvark Blue and Aardvark Ink themes were created by\n[joshka](https://github.com/joshka)\n\n\
            The Arthur, N0tch2k, Pnevma, Square, and Wryan themes were created by [baskerville](https://x)\n\n\
            Nord theme was created by [Arctic Ice Studio](https://www.nordtheme.com/) and added by [T](https://x)\n";
        let authors = parse_iterm_credits(credits);
        assert_eq!(authors["0x96f"], "Filip");
        assert_eq!(authors["Aardvark Ink"], "joshka");
        assert_eq!(authors["Wryan"], "baskerville");
        assert_eq!(authors["N0tch2k"], "baskerville");
        assert_eq!(authors["Nord"], "Arctic Ice Studio");
    }
}
