//! What changed between two snapshots, and the commit message that says
//! so in the writer's terms: scenes, the manuscript's structure, and
//! everything else.

use std::collections::{BTreeMap, BTreeSet};

use gix::ObjectId;
use gix::objs::tree::EntryKind;

use crate::scene::SCENES_DIR;
use crate::structure::STRUCTURE_FILE;

/// What changed between two snapshots, grouped the way a writer thinks
/// about it: scenes, the manuscript's structure, and everything else.
#[derive(Debug, Default)]
pub(super) struct Changes {
    scenes_added: Vec<String>,
    scenes_edited: Vec<String>,
    scenes_deleted: Vec<String>,
    structure: bool,
    /// `stats/sessions.jsonl`: a writing session was recorded.
    sessions: bool,
    other: Vec<String>,
}

impl Changes {
    pub(super) fn between(old: &BTreeMap<String, (EntryKind, ObjectId)>, new: &BTreeMap<String, (EntryKind, ObjectId)>) -> Self {
        let mut changes = Self::default();
        let paths: BTreeSet<&String> = old.keys().chain(new.keys()).collect();
        for path in paths {
            let (before, after) = (old.get(path), new.get(path));
            if before == after {
                continue;
            }
            if path == STRUCTURE_FILE {
                changes.structure = true;
                continue;
            }
            if path == crate::stats::SESSIONS_FILE {
                changes.sessions = true;
                continue;
            }
            let scene = path
                .strip_prefix(SCENES_DIR)
                .and_then(|p| p.strip_prefix('/'))
                .and_then(|p| p.strip_suffix(".html"))
                .filter(|p| !p.contains('/'));
            match (scene, before, after) {
                (Some(id), None, Some(_)) => changes.scenes_added.push(id.to_owned()),
                (Some(id), Some(_), None) => changes.scenes_deleted.push(id.to_owned()),
                (Some(id), Some(_), Some(_)) => changes.scenes_edited.push(id.to_owned()),
                _ => changes.other.push(path.clone()),
            }
        }
        changes
    }

    pub(super) fn is_empty(&self) -> bool {
        self.scenes_added.is_empty()
            && self.scenes_edited.is_empty()
            && self.scenes_deleted.is_empty()
            && !self.structure
            && !self.sessions
            && self.other.is_empty()
    }

    /// One line, such as "Edited 3 scenes: dockside, customs-house, first-night".
    pub(super) fn summary(&self) -> String {
        let mut parts = Vec::new();
        let scenes = |verb: &str, ids: &[String]| -> Option<String> {
            match ids {
                [] => None,
                [one] => Some(format!("{verb} scene {one}")),
                many => {
                    const SHOWN: usize = 3;
                    let mut names = many.iter().take(SHOWN).cloned().collect::<Vec<_>>().join(", ");
                    if many.len() > SHOWN {
                        names.push_str(&format!(" and {} more", many.len() - SHOWN));
                    }
                    Some(format!("{verb} {} scenes: {names}", many.len()))
                }
            }
        };
        parts.extend(scenes("Edited", &self.scenes_edited));
        parts.extend(scenes("Added", &self.scenes_added));
        parts.extend(scenes("Deleted", &self.scenes_deleted));
        if self.structure {
            parts.push("Reorganized the manuscript".into());
        }
        if self.sessions {
            parts.push("Recorded writing sessions".into());
        }
        if !self.other.is_empty() {
            let n = self.other.len();
            parts.push(format!("Updated {n} other file{}", if n == 1 { "" } else { "s" }));
        }
        if parts.is_empty() {
            return "Created project".into();
        }
        // Later parts read better in lower case: "Edited scene a; added scene b".
        let mut out = parts.remove(0);
        for part in parts {
            out.push_str("; ");
            let mut chars = part.chars();
            if let Some(first) = chars.next() {
                out.extend(first.to_lowercase());
                out.push_str(chars.as_str());
            }
        }
        out
    }

    /// Every changed file, one per line.
    pub(super) fn details(&self) -> String {
        let scene = |id: &String| format!("{SCENES_DIR}/{id}.html");
        let mut lines = Vec::new();
        lines.extend(self.scenes_edited.iter().map(|id| format!("M {}", scene(id))));
        lines.extend(self.scenes_added.iter().map(|id| format!("A {}", scene(id))));
        lines.extend(self.scenes_deleted.iter().map(|id| format!("D {}", scene(id))));
        if self.structure {
            lines.push(format!("M {STRUCTURE_FILE}"));
        }
        if self.sessions {
            lines.push(format!("  {}", crate::stats::SESSIONS_FILE));
        }
        lines.extend(self.other.iter().map(|p| format!("  {p}")));
        lines.join("\n")
    }
}
