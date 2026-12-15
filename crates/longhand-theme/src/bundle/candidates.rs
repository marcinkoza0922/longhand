//! Finding a collection's themes: reading Helix, kitty and Ghostty theme
//! files into candidates, before licenses are checked and the shared ones picked.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use super::{Candidate, Sources};
use crate::license;
use crate::{Collection, helix, terminal};

pub(super) fn read(path: &Path) -> Result<String, String> {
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

pub(super) fn helix_candidates(dir: &Path) -> Result<Vec<Candidate>, String> {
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

pub(super) fn kitty_candidates(dir: &Path) -> Result<Vec<Candidate>, String> {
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

pub(super) fn ghostty_candidates(sources: &Sources) -> Result<Vec<Candidate>, String> {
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
