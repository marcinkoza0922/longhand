//! Refresh issues when their files or the documents they cite change.

use std::collections::HashSet;

use super::{ExternalChanges, Seen};
use crate::issue::{ISSUES_DIR, Issue};
use crate::project::files_with_extension;
use crate::{Project, Slug};

impl Project {
    /// After [`Self::refresh_documents`], place passages in each changed document again.
    pub(super) fn refresh_issues(&mut self, changes: &mut ExternalChanges) {
        for document in &changes.documents {
            changes.issues.extend(self.replace_document_passages(document));
        }

        let dir = self.root.join(ISSUES_DIR);
        let mut listing = Vec::new();
        let listed = files_with_extension(&dir, "toml", &mut listing);
        if !listing.is_empty() {
            self.report_listing(listing);
            return;
        }
        let ids: HashSet<&Slug> = listed.iter().map(|(id, _)| id).collect();
        for id in self.issue_ids().into_iter().filter(|id| !ids.contains(id)) {
            self.forget_issue(&id);
            changes.issues.insert(id);
        }
        for (id, path) in listed {
            if self.disk.check(&path) != Seen::Changed && !self.problems.iter().any(|p| p.path == path) {
                continue;
            }
            let Some(text) = self.read_or_report(&path) else { continue };
            match Issue::parse(&text, &id) {
                Ok(issue) => {
                    self.replace_problems(&path, []);
                    if !self.is_issue_as_filed(&issue) {
                        self.take_issue(issue);
                        changes.issues.insert(id);
                    }
                }
                Err(message) => {
                    self.report(&path, message);
                    changes.issues.insert(id);
                }
            }
        }
        self.forget_problems_of_missing_files(&dir);
    }
}
