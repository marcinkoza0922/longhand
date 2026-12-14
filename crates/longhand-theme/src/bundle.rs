//! The bundled theme set: every Helix, kitty and Ghostty theme that may be
//! redistributed and can be converted, each listed once.
//!
//! [`collect`] runs on an upstream checkout (from `cargo xtask themes
//! update`, which then copies the bundled themes' files into `upstream/`
//! and writes `upstream/EXCLUDED.md`) and on that snapshot (from the app's
//! `build.rs`, which embeds the result).

use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::license::{self, License, Verdict};
use crate::{Collection, Theme, helix, normalize_name, terminal};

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
            _ => None,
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

fn read(path: &Path) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}

/// The files in `dir`, sorted by name; with `extension`, only those.
fn files(dir: &Path, extension: Option<&str>) -> Result<Vec<(String, PathBuf)>, String> {
    let mut files = Vec::new();
    for entry in std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))? {
        let entry = entry.map_err(|e| format!("{}: {e}", dir.display()))?;
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if !path.is_file() || name.starts_with('.') {
            continue;
        }
        if extension.is_none_or(|ext| path.extension().is_some_and(|e| e == ext)) {
            files.push((name, path));
        }
    }
    files.sort();
    Ok(files)
}

fn helix_candidates(dir: &Path) -> Result<Vec<Candidate>, String> {
    let themes: BTreeMap<String, (PathBuf, String)> = files(dir, Some("toml"))?
        .into_iter()
        .map(|(name, path)| Ok((name.trim_end_matches(".toml").to_owned(), (path.clone(), read(&path)?))))
        .collect::<Result<_, String>>()?;
    let licenses_dir = dir.join("licenses");
    let license_files: Vec<(String, String)> = if licenses_dir.is_dir() {
        files(&licenses_dir, None)?
            .into_iter()
            .map(|(name, path)| Ok((name, read(&path)?)))
            .collect::<Result<_, String>>()?
    } else {
        Vec::new()
    };
    let load = |name: &str| themes.get(name).map(|(_, text)| text.clone());
    let mut candidates = Vec::new();
    for (stem, (path, text)) in &themes {
        let parents = helix_parents(stem, &themes);
        let mut files = vec![path.clone()];
        files.extend(parents.iter().filter_map(|p| themes.get(p)).map(|(path, _)| path.clone()));
        let license = license::helix(stem, text, &license_files);
        let converted = helix::convert(stem, text, &load).map(|mut theme| {
            theme.upstream =
                Some(format!("https://github.com/helix-editor/helix/blob/master/runtime/themes/{stem}.toml"));
            theme
        });
        candidates.push(Candidate {
            collection: Collection::Helix,
            file: format!("{stem}.toml"),
            name: crate::name_from_file_stem(stem),
            converted,
            license,
            files,
            parents,
        });
    }
    Ok(candidates)
}

/// The themes a Helix theme inherits from, nearest first.
fn helix_parents(stem: &str, themes: &BTreeMap<String, (PathBuf, String)>) -> Vec<String> {
    let mut parents: Vec<String> = Vec::new();
    let mut current = stem.to_owned();
    while let Some((_, text)) = themes.get(&current) {
        let Ok(table) = toml::from_str::<toml::Table>(text) else { break };
        let Some(parent) = table.get("inherits").and_then(|v| v.as_str()) else { break };
        if parent == stem || parents.iter().any(|p| p == parent) {
            break;
        }
        parents.push(parent.to_owned());
        current = parent.to_owned();
    }
    parents
}

fn kitty_candidates(dir: &Path) -> Result<Vec<Candidate>, String> {
    let mut candidates = Vec::new();
    for (file, path) in files(dir, Some("conf"))? {
        let text = read(&path)?;
        let stem = file.trim_end_matches(".conf");
        let header = terminal::parse_kitty(&text).ok().map(|(_, meta)| meta);
        let name = header.as_ref().and_then(|m| m.name.clone()).unwrap_or_else(|| crate::name_from_file_stem(stem));
        let license = license::kitty(header.as_ref().and_then(|m| m.license.as_deref()));
        let converted = terminal::convert_kitty(stem, &text).map(|(mut theme, _)| {
            if theme.upstream.is_none() {
                theme.upstream = Some(format!("https://github.com/kovidgoyal/kitty-themes/blob/master/themes/{file}"));
            }
            theme
        });
        candidates.push(Candidate {
            collection: Collection::Kitty,
            file: file.clone(),
            name,
            converted,
            license,
            files: vec![path],
            parents: Vec::new(),
        });
    }
    Ok(candidates)
}

fn ghostty_candidates(sources: &Sources) -> Result<Vec<Candidate>, String> {
    let entries = license::parse_iterm_licenses(&read(&sources.ghostty_licenses)?)?;
    let authors = if sources.ghostty_credits.is_file() {
        license::parse_iterm_credits(&read(&sources.ghostty_credits)?)
    } else {
        BTreeMap::new()
    };
    let mut candidates = Vec::new();
    for (file, path) in files(&sources.ghostty_themes, None)? {
        let text = read(&path)?;
        let license = license::ghostty(&file, &entries);
        let converted = terminal::convert_ghostty(&file, &text).map(|mut theme| {
            theme.author = authors.get(&file).cloned();
            let source = entries.get(&file).map(|e| e.source.clone()).filter(|s| s.starts_with("http"));
            theme.upstream = Some(source.unwrap_or_else(|| "https://github.com/mbadolato/iTerm2-Color-Schemes".into()));
            theme
        });
        candidates.push(Candidate {
            collection: Collection::Ghostty,
            file: file.clone(),
            name: file.clone(),
            converted,
            license,
            files: vec![path],
            parents: Vec::new(),
        });
    }
    Ok(candidates)
}

/// A Markdown table cell: no pipes or line breaks.
fn cell(text: &str) -> String {
    text.replace('|', "\\|").replace(['\n', '\r'], " ")
}

const CATEGORIES: [(Category, &str, &str); 4] = [
    (
        Category::License,
        "License unknown or not redistributable",
        "No license could be established for these, or their collection's research says they may not be redistributed.",
    ),
    (
        Category::Copyleft,
        "Copyleft",
        "These are under GPL, LGPL or CC-BY-SA terms, or inherit from such a theme. Compiled into Longhand they \
         would put its binary under those terms, so they are not bundled. They can still be imported.",
    ),
    (Category::Conversion, "Can't be converted", "These don't have the colors a Longhand theme needs."),
    (
        Category::Duplicate,
        "Duplicates",
        "The same theme in more than one collection is bundled once: from Helix, else kitty, else Ghostty.",
    ),
];

/// `upstream/EXCLUDED.md`: every theme left out, by reason.
pub fn excluded_markdown(collected: &Collected, sources: &SourcesFile) -> String {
    let mut md = String::new();
    md.push_str("# Themes left out\n\n");
    md.push_str(
        "<!-- Written by `cargo xtask themes update`; don't edit. -->\n\n\
         These themes from the upstream collections are not bundled with Longhand. The snapshots in this \
         directory hold only the bundled ones.\n\n",
    );
    for collection in [Collection::Helix, Collection::Kitty, Collection::Ghostty] {
        let source = sources.get(collection).expect("a collection");
        let left_out = collected.excluded.iter().filter(|e| e.collection == collection).count();
        let _ = writeln!(
            md,
            "- {}: {} bundled, {left_out} left out ({} at `{}`).",
            collection.label(),
            collected.count(collection),
            source.repository,
            &source.commit[..source.commit.len().min(12)],
        );
    }
    md.push('\n');
    for (category, title, about) in CATEGORIES {
        let rows: Vec<&Excluded> = collected.excluded.iter().filter(|e| e.category == category).collect();
        if rows.is_empty() {
            continue;
        }
        let _ = writeln!(md, "## {title} ({})\n\n{about}\n", rows.len());
        md.push_str("| Theme | Collection | File | Why |\n|---|---|---|---|\n");
        for e in rows {
            let _ = writeln!(
                md,
                "| {} | {} | `{}` | {} |",
                cell(&e.name),
                e.collection.label(),
                cell(&e.file),
                cell(&e.reason)
            );
        }
        md.push('\n');
    }
    md
}

/// A bundled theme, as the "About themes" page lists it.
#[derive(Debug, Clone, Copy)]
pub struct AboutRow<'a> {
    pub name: &'a str,
    pub mode: crate::Mode,
    pub collection: Collection,
    pub author: Option<&'a str>,
    pub license: &'a str,
    pub upstream: Option<&'a str>,
}

impl<'a> From<&'a Entry> for AboutRow<'a> {
    fn from(e: &'a Entry) -> Self {
        let t = &e.theme;
        Self {
            name: &t.name,
            mode: t.mode(),
            collection: e.collection,
            author: t.author.as_deref(),
            license: &e.license.spdx,
            upstream: t.upstream.as_deref(),
        }
    }
}

/// The manual's "About themes" page: every bundled theme with its
/// collection, author, license and upstream, then `EXCLUDED.md`.
pub fn about_markdown(bundled: &[AboutRow], sources: &SourcesFile, excluded_md: &str) -> String {
    let count = |c: Collection| bundled.iter().filter(|b| b.collection == c).count();
    let mut md = String::new();
    md.push_str("# About themes\n\n");
    let _ = writeln!(
        md,
        "Longhand comes with {} color themes: Longhand Light and Longhand Dark, and {} from Helix, {} from kitty \
         and {} from Ghostty, converted to Longhand themes when Longhand was built. Each keeps its upstream name, \
         author and license. Choose one with {{picker::Themes}}.\n",
        bundled.len(),
        count(Collection::Helix),
        count(Collection::Kitty),
        count(Collection::Ghostty),
    );
    md.push_str(
        "Themes whose license couldn't be established as allowing redistribution, copyleft themes, and \
         duplicates are left out; they are listed at the end of this page. Any of them can still be imported \
         with {workspace::ImportTheme}.\n\n## Collections\n\n",
    );
    for (collection, what) in [
        (Collection::Helix, "the themes in Helix's `runtime/themes`"),
        (Collection::Kitty, "kitty-themes, the themes kitty's theme kitten offers"),
        (Collection::Ghostty, "the themes Ghostty ships, from iTerm2-Color-Schemes"),
    ] {
        let s = sources.get(collection).expect("a collection");
        let at = s
            .tag
            .as_deref()
            .map_or_else(|| format!("commit `{}`", &s.commit[..s.commit.len().min(12)]), |t| format!("`{t}`"));
        let _ = writeln!(
            md,
            "- **{}**: {what}, {} at {at} ({}); the collection is under {}.",
            collection.label(),
            s.repository,
            s.date.split('T').next().unwrap_or(&s.date),
            s.license
        );
    }
    md.push_str("\n## Bundled themes\n\n| Theme | Mode | Collection | Author | License |\n|---|---|---|---|---|\n");
    for row in bundled {
        let name = match row.upstream {
            Some(url) => format!("[{}]({url})", cell(row.name)),
            None => cell(row.name),
        };
        let (mode, collection, author) = (row.mode.label(), row.collection.label(), cell(row.author.unwrap_or("")));
        let _ = writeln!(md, "| {name} | {mode} | {collection} | {author} | {} |", cell(row.license));
    }
    md.push('\n');
    // EXCLUDED.md, one heading level down, without its own title and note.
    let body = excluded_md.split_once('\n').map_or("", |(_, rest)| rest);
    let body: Vec<&str> = body.lines().filter(|l| !l.starts_with("<!--")).collect();
    md.push_str("## Themes left out\n");
    for line in body {
        if line.starts_with('#') {
            md.push('#');
        }
        md.push_str(line);
        md.push('\n');
    }
    md
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(dir: &Path, path: &str, text: &str) {
        let path = dir.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    const HELIX_DRACULA: &str = "# Author : Someone <s@x>\n\"ui.background\" = { bg = \"bg\" }\n\"ui.text\" = \"fg\"\n[palette]\nbg = \"#282a36\"\nfg = \"#f8f8f2\"\n";

    fn fixture() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        write(d, "helix/themes/dracula.toml", HELIX_DRACULA);
        write(
            d,
            "helix/themes/dracula_light.toml",
            "inherits = \"dracula\"\n[palette]\nbg = \"#f8f8f2\"\nfg = \"#282a36\"\n",
        );
        write(d, "helix/themes/modus_vivendi.toml", HELIX_DRACULA);
        write(d, "helix/themes/modus_vivendi_tinted.toml", "inherits = \"modus_vivendi\"\n");
        write(d, "helix/themes/term16.toml", "\"ui.background\" = { }\n\"ui.text\" = \"white\"\n");
        write(d, "helix/themes/monokai_pro.toml", HELIX_DRACULA);
        write(d, "helix/themes/licenses/README", "not a license");
        write(
            d,
            "kitty/themes/Dracula.conf",
            "## name: Dracula\n## license: MIT\nbackground #282a36\nforeground #f8f8f2\n",
        );
        write(d, "kitty/themes/Nord.conf", "## name: Nord\n## license: MIT\nbackground #2e3440\nforeground #d8dee9\n");
        write(d, "kitty/themes/1984_dark.conf", "background #0d0f31\nforeground #ffffff\n");
        write(d, "ghostty/themes/Nord", "background = #2e3440\nforeground = #d8dee9\n");
        write(d, "ghostty/themes/Zenwritten Dark", "background = #191919\nforeground = #bbbbbb\n");
        write(d, "ghostty/themes/Espresso", "background = #323232\nforeground = #ffffff\n");
        write(d, "ghostty/themes/Mystery", "background = #000000\nforeground = #ffffff\n");
        write(
            d,
            "ghostty/licenses.yml",
            "Nord:\n  license: MIT\n  source: https://nordtheme.com\nZenwritten Dark:\n  license: MIT\n  source: ''\n\
             Espresso:\n  license: nonfree\n  source: ''\n  note: Comes from the built-in Mac Terminal\n\
             Mystery:\n  license: unknown\n  source: ''\nMonokai Pro:\n  license: nonfree\n  source: https://monokai.pro/license\n",
        );
        write(d, "ghostty/CREDITS.md", "# Credits\n\nThe Zenwritten Dark theme was created by [mcchrish](https://x)\n");
        dir
    }

    #[test]
    fn collects_licenses_conversions_and_duplicates() {
        let dir = fixture();
        let collected = collect(&Sources::snapshot(dir.path())).unwrap();
        let bundled: Vec<_> = collected.bundled.iter().map(|e| (e.theme.name.as_str(), e.collection)).collect();
        assert_eq!(
            bundled,
            [
                ("Dracula", Collection::Helix),
                ("Dracula Light", Collection::Helix),
                ("Nord", Collection::Kitty),
                ("Zenwritten Dark", Collection::Ghostty),
            ]
        );
        let why = |name: &str, collection: Collection| {
            let e = collected.excluded.iter().find(|e| e.name == name && e.collection == collection).unwrap();
            (e.category, e.reason.clone())
        };
        assert_eq!(why("Dracula", Collection::Kitty).0, Category::Duplicate);
        assert!(why("Nord", Collection::Ghostty).1.contains("kitty"));
        assert_eq!(why("Modus Vivendi", Collection::Helix).0, Category::Copyleft);
        let (category, reason) = why("Modus Vivendi Tinted", Collection::Helix);
        assert_eq!(category, Category::Copyleft);
        assert!(reason.contains("GPL"), "{reason}");
        assert_eq!(why("Term16", Collection::Helix).0, Category::Conversion);
        assert!(why("Monokai Pro", Collection::Helix).1.contains("nonfree"));
        assert_eq!(why("1984 Dark", Collection::Kitty).0, Category::Copyleft, "kitty-themes' GPL-3.0");
        assert!(why("Espresso", Collection::Ghostty).1.contains("Mac Terminal"));
        assert!(why("Mystery", Collection::Ghostty).1.contains("unknown"));

        let dracula_light = &collected.bundled[1];
        assert_eq!(dracula_light.files.len(), 2, "it inherits dracula.toml");
        assert_eq!(dracula_light.theme.license.as_deref(), Some("MPL-2.0"));
        let zen = &collected.bundled[3];
        assert_eq!(zen.theme.author.as_deref(), Some("mcchrish"));
        assert_eq!(zen.theme.license.as_deref(), Some("MIT"));
    }

    /// The committed snapshot: what `cargo xtask themes update` wrote.
    fn snapshot() -> (Collected, SourcesFile, String) {
        let upstream = Path::new(env!("CARGO_MANIFEST_DIR")).join("upstream");
        let collected = collect(&Sources::snapshot(&upstream)).unwrap();
        let sources: SourcesFile =
            toml::from_str(&std::fs::read_to_string(upstream.join("SOURCES.toml")).unwrap()).unwrap();
        let excluded = std::fs::read_to_string(upstream.join("EXCLUDED.md")).unwrap();
        (collected, sources, excluded)
    }

    #[test]
    fn the_snapshot_holds_only_bundled_themes() {
        let (collected, _, excluded_md) = snapshot();
        let stray: Vec<_> = collected.excluded.iter().map(|e| format!("{}: {}", e.file, e.reason)).collect();
        assert_eq!(stray, Vec::<String>::new(), "run `cargo xtask themes update`");
        for collection in [Collection::Helix, Collection::Kitty, Collection::Ghostty] {
            let line = format!("- {}: {} bundled,", collection.label(), collected.count(collection));
            assert!(excluded_md.contains(&line), "EXCLUDED.md says otherwise: {line}");
            assert!(collected.count(collection) > 100, "{collection:?}");
        }
    }

    #[test]
    fn every_bundled_theme_is_legible() {
        use crate::derive::{MIN_COLOR_CONTRAST, MIN_MUTED_CONTRAST, MIN_SELECTION_CONTRAST, Resolved};
        let mut adjusted_text = Vec::new();
        let (collected, _, _) = snapshot();
        for entry in &collected.bundled {
            let theme = &entry.theme;
            assert_eq!(Theme::parse(&theme.to_toml()).as_ref(), Ok(theme), "{} round-trips", theme.name);
            assert!(crate::license::verdict(theme.license.as_deref().unwrap()) == Verdict::Bundle, "{}", theme.name);
            let r = Resolved::new(theme);
            let bg = r.background;
            if r.foreground != theme.colors.foreground {
                adjusted_text.push(theme.name.as_str());
            }
            assert!(r.foreground.contrast(bg) >= crate::derive::MIN_TEXT_CONTRAST - 0.05, "{}", theme.name);
            assert!(r.muted.contrast(bg) >= MIN_MUTED_CONTRAST - 0.05, "{}: muted", theme.name);
            assert!(r.accent.contrast(bg) >= MIN_COLOR_CONTRAST - 0.05, "{}: accent", theme.name);
            assert!(r.foreground.contrast(r.selection) >= MIN_SELECTION_CONTRAST - 0.05, "{}: selection", theme.name);
            for c in crate::semantic::palette(theme) {
                assert!(c.contrast(bg) >= MIN_COLOR_CONTRAST - 0.05, "{}: semantic {c:?}", theme.name);
            }
        }
        // Most themes' text is legible as it is.
        assert!(
            adjusted_text.len() < collected.bundled.len() / 10,
            "{} adjusted: {adjusted_text:?}",
            adjusted_text.len()
        );
    }

    #[test]
    fn markdown_reports() {
        let dir = fixture();
        let collected = collect(&Sources::snapshot(dir.path())).unwrap();
        let source = |repo: &str| Source {
            repository: repo.into(),
            commit: "0123456789abcdef".into(),
            date: "2026-12-01T00:00:00Z".into(),
            path: "themes".into(),
            license: "MIT".into(),
            tag: None,
            note: None,
        };
        let sources = SourcesFile { helix: source("h"), kitty: source("k"), ghostty: source("g") };
        let excluded = excluded_markdown(&collected, &sources);
        assert!(excluded.starts_with("# Themes left out\n"));
        assert!(excluded.contains("## Copyleft (3)"), "{excluded}");
        assert!(excluded.contains("| Modus Vivendi | Helix | `modus_vivendi.toml` |"), "{excluded}");
        let bundled: Vec<AboutRow> = collected.bundled.iter().map(AboutRow::from).collect();
        let about = about_markdown(&bundled, &sources, &excluded);
        assert!(about.starts_with("# About themes\n"));
        assert!(about.contains("| [Zenwritten Dark](https://github.com/mbadolato/iTerm2-Color-Schemes) | Dark | Ghostty | mcchrish | MIT |"), "{about}");
        assert!(about.contains("\n### Copyleft (3)"), "headings one level down: {about}");
        assert!(!about.contains("<!--"));
    }
}
