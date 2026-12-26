//! Refresh entry feedback after its source and schema.

use super::{ExternalChanges, Seen};
use crate::Project;
use crate::project::files_with_extension;
use crate::review::ENTRY_ANNOTATIONS_DIR;

impl Project {
    pub(super) fn refresh_entry_feedback(&mut self, changes: &mut ExternalChanges) {
        let dir = self.root.join(ENTRY_ANNOTATIONS_DIR);
        let mut errors = Vec::new();
        let files = files_with_extension(&dir, "jsonl", &mut errors);
        if !errors.is_empty() {
            self.report_listing(errors);
            return;
        }
        let present: std::collections::BTreeSet<_> = files.iter().map(|(id, _)| id.clone()).collect();
        self.entry_feedback.retain(|id, _| {
            if !present.contains(id) {
                changes.entry_feedback.insert(id.clone());
                return false;
            }
            true
        });
        for (id, path) in files {
            let moved = changes.entities.contains(&id) || !changes.entity_types.is_empty();
            if self.disk.check(&path) == Seen::Same && !moved && !self.problems.iter().any(|p| p.path == path) {
                continue;
            }
            let mut problems = Vec::new();
            match self.read_sidecar(&id, &mut problems) {
                Ok(file) if problems.is_empty() || !self.entry_feedback.contains_key(&id) => {
                    if self.entry_feedback.get(&id) != Some(&file) || self.problems.iter().any(|p| p.path == path) {
                        self.entry_feedback.insert(id.clone(), file);
                        changes.entry_feedback.insert(id);
                    }
                }
                Ok(_) => {
                    changes.entry_feedback.insert(id);
                }
                Err(e) => {
                    self.report(&path, e.to_string());
                    changes.entry_feedback.insert(id);
                    continue;
                }
            }
            self.replace_problems(&path, problems);
        }
        self.forget_problems_of_missing_files(&dir);
    }
}
