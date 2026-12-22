//! Read tools. Their text is written for a model: Markdown, with TOML for
//! records.
//!
//! Each group of tools has a submodule (overview, manuscript, codex,
//! annotations); this file holds the helpers they share with the other tools.

use std::ops::Range;

use longhand_core::annotation::{Annotation, Kind, Status};
use longhand_core::entity::{EntityFile, Provenance};
use longhand_core::scene::SceneFile;
use longhand_core::{Project, Slug};
use serde::Serialize;

mod annotations;
pub(crate) mod codex;
mod manuscript;
mod overview;

pub use annotations::{list_annotations, list_proposals};
pub use codex::{list_entities, list_entity_types, list_mentions, read_entity};
pub use manuscript::{list_structure, read_scene};
#[cfg(test)]
pub use overview::progress_lines;
pub use overview::project_info;

// ---- Helpers -------------------------------------------------------------

/// Placed scenes in reading order, then unplaced ones.
pub fn reading_order(project: &Project) -> Vec<Slug> {
    let mut out: Vec<Slug> = project.structure.scenes().filter(|s| project.scene(s).is_some()).cloned().collect();
    out.extend(project.unplaced_scenes().into_iter().cloned());
    out
}

pub fn find_scene<'a>(project: &'a Project, id: &Slug) -> Result<&'a SceneFile, String> {
    project.scene(id).ok_or_else(|| {
        let ids: Vec<Slug> = project.scenes().map(|(id, _)| id.clone()).collect();
        format!("there's no scene `{id}`.{} list_structure lists them all.", did_you_mean(id, &ids))
    })
}

pub fn find_entity<'a>(project: &'a Project, id: &Slug) -> Result<&'a EntityFile, String> {
    project.entity(id).ok_or_else(|| {
        let ids: Vec<Slug> = project.entities().map(|(id, _)| id.clone()).collect();
        format!("there's no entity `{id}`.{} list_entities or search can find it.", did_you_mean(id, &ids))
    })
}

pub(crate) fn did_you_mean(id: &Slug, ids: &[Slug]) -> String {
    let near: Vec<String> = ids
        .iter()
        .filter(|other| {
            other.as_str().contains(id.as_str())
                || id.as_str().contains(other.as_str())
                || crate::search::edit_distance(other.as_str(), id.as_str()) <= 2
        })
        .take(5)
        .map(|s| format!("`{s}`"))
        .collect();
    if near.is_empty() { String::new() } else { format!(" Did you mean {}?", near.join(", ")) }
}

pub fn type_ids(project: &Project) -> String {
    let ids: Vec<String> = project.entity_types().map(|(id, _)| format!("`{id}`")).collect();
    if ids.is_empty() { "(none)".into() } else { ids.join(", ") }
}

/// A record as a fenced TOML block; JSON if it can't be TOML (a null
/// somewhere).
pub fn toml_block<T: Serialize>(value: &T) -> String {
    match toml::to_string_pretty(value) {
        Ok(text) => format!("```toml\n{}\n```", text.trim_end()),
        Err(_) => format!("```json\n{}\n```", serde_json::to_string_pretty(value).unwrap_or_default()),
    }
}

pub fn provenance_key(p: Provenance) -> &'static str {
    match p {
        Provenance::Agent => "agent",
        Provenance::Human => "human",
        Provenance::Confirmed => "confirmed",
    }
}

pub fn provenance_rule(p: Provenance) -> &'static str {
    match p {
        Provenance::Agent => "written by an agent, not reviewed; you may change it",
        Provenance::Human => "written or edited by the writer; your changes become proposals",
        Provenance::Confirmed => "reviewed by the writer; your changes become proposals",
    }
}

/// The 1-based paragraph a range starts in.
pub fn paragraph_of(paras: &[Range<usize>], range: &Range<usize>) -> usize {
    paras.iter().position(|p| range.start <= p.end).map_or(paras.len().max(1), |i| i + 1)
}

pub fn relative(project: &Project, path: &std::path::Path) -> String {
    path.strip_prefix(project.root()).unwrap_or(path).to_string_lossy().replace('\\', "/")
}

pub fn kind_name(kind: &Kind) -> &str {
    match kind {
        Kind::Comment => "comment",
        Kind::Suggestion => "suggestion",
        Kind::Link => "link",
        Kind::NoLink => "no-link",
        Kind::Revision => "revision mark",
        Kind::NextTime => "reminder",
        Kind::Cut => "cut",
        Kind::SceneVersion => "scene version",
        Kind::Bookmark => "bookmark",
        Kind::ReaderHighlight => "reader highlight",
        Kind::Todo => "TODO",
        Kind::Provisional => "provisional",
        Kind::Other(other) => other,
    }
}

fn status_name(status: Status) -> &'static str {
    match status {
        Status::Open => "open",
        Status::Resolved => "resolved",
        Status::Applied => "applied",
        Status::Rejected => "rejected",
    }
}

fn who(a: &Annotation, me: &str) -> String {
    who_is(&a.author, me)
}

/// An author for a model: which is it, and which the writer.
pub fn who_is(author: &str, me: &str) -> String {
    match author {
        "" => "unknown".into(),
        author if author == me => format!("{author} (you)"),
        "human" => "human (the writer)".into(),
        author => author.into(),
    }
}

fn article(word: &str) -> String {
    let vowel = word.starts_with(|c: char| "aeiou".contains(c));
    format!("{} {word}", if vowel { "an" } else { "a" })
}

pub fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn indent(text: &str, prefix: &str) -> String {
    text.lines().collect::<Vec<_>>().join(&format!("\n{prefix}"))
}

pub fn truncate(text: &str, max_chars: usize) -> String {
    match text.char_indices().nth(max_chars) {
        Some((ix, _)) => format!("{}…", text.get(..ix).unwrap_or(text)),
        None => text.to_owned(),
    }
}
