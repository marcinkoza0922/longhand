//! Refreshing the findings: files added, changed or removed, and passages
//! in scenes that were.

use std::collections::HashSet;

use super::{ExternalChanges, Seen};
use crate::issue::{ISSUES_DIR, Issue};
use crate::project::files_with_extension;
use crate::{Project, Slug};

impl Project {
    /// After [`Self::refresh_scenes`]: the scenes in `changes` have their
    /// passages placed again.
    pub(super) fn refresh_findings(&mut self, changes: &mut ExternalChanges) {
        for scene in &changes.scenes {
            changes.findings.extend(self.replace_scene_passages(scene));
        }

        let dir = self.root.join(ISSUES_DIR);
        let mut listing = Vec::new();
        let listed = files_with_extension(&dir, "toml", &mut listing);
        if !listing.is_empty() {
            self.report_listing(listing);
            return;
        }
        let ids: HashSet<&Slug> = listed.iter().map(|(id, _)| id).collect();
        for id in self.finding_ids().into_iter().filter(|id| !ids.contains(id)) {
            self.forget_finding(&id);
            changes.findings.insert(id);
        }
        for (id, path) in listed {
            if self.disk.check(&path) != Seen::Changed && !self.problems.iter().any(|p| p.path == path) {
                continue;
            }
            let Some(text) = self.read_or_report(&path) else { continue };
            match Issue::parse(&text, &id) {
                Ok(finding) => {
                    self.replace_problems(&path, []);
                    if !self.is_finding_as_filed(&finding) {
                        self.take_finding(finding);
                        changes.findings.insert(id);
                    }
                }
                Err(message) => {
                    self.report(&path, message);
                    changes.findings.insert(id);
                }
            }
        }
        self.forget_problems_of_missing_files(&dir);
    }
}
