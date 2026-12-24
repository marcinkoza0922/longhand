//! Editing single checks and resolving a review to explicit questions and
//! scenes. The app and MCP use the same resolution and wording.

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::fs;

use serde::{Deserialize, Serialize};

use super::{CHECKS, Check, Guide, read_optional};
use crate::fsutil::write_checked;
use crate::{Error, Project, Result, Slug, frontmatter};

/// Retained even if the check is disabled, renamed or deleted.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Attribution {
    pub id: Slug,
    pub name: String,
    pub hash: String,
}

impl Attribution {
    pub fn changed(&self, project: &Project) -> bool {
        project.editorial_checks().get(&self.id).is_none_or(|c| c.hash() != self.hash)
    }
}

/// The optional editorial part of a finding. The project supplies the
/// actual check name and hash from the saved check.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Evidence {
    pub check: Option<Slug>,
    pub sources: Vec<String>,
    pub uncertain: bool,
}

impl Check {
    pub fn hash(&self) -> String {
        blake3::hash(self.text.as_bytes()).to_hex().to_string()
    }

    /// Preserve foreign header fields while editing or importing a check.
    pub fn compose(
        original: Option<&Self>, id: Slug, name: &str, enabled: bool, instructions: &str,
    ) -> Result<Self> {
        let check = Self {
            id,
            name: name.trim().to_owned(),
            enabled,
            extra: original.map(|c| c.extra.clone()).unwrap_or_default(),
            text: String::new(),
        };
        let yaml = serde_saphyr::to_string(&check).map_err(|e| Error::Invalid(e.to_string()))?;
        Self::parse(&frontmatter::join(&yaml, instructions))
    }
}

impl Project {
    pub fn fresh_check_id(&self, base: Slug) -> Slug {
        let findings = self.findings();
        Slug::unique(base, |id| {
            self.checks.contains_key(id) || self.root().join(CHECKS).join(format!("{id}.md")).exists()
                || findings.iter().any(|f| f.finding().check.as_ref().is_some_and(|check| check.id == *id))
        })
    }

    /// Check for external edits on both creation and update. A failed
    /// AGENTS.md refresh is reported separately, since the check is saved.
    pub fn save_check(&mut self, before: Option<&Check>, check: &Check) -> Result<()> {
        let id = &check.id;
        if before.is_some_and(|c| c.id != *id) || &Check::parse(&check.text)? != check {
            return Err(Error::Invalid("The check ID or header changed. Reopen the check.".into()));
        }
        let path = format!("{CHECKS}/{id}.md");
        let expected = before.map(|c| c.text.as_str());
        if read_optional(self.root(), &path)?.as_deref() != expected {
            return Err(Error::ChangedOnDisk(self.root().join(path)));
        }
        if expected != Some(&check.text) {
            write_checked(&self.root().join(path), expected, &check.text)?;
        }
        self.follow_checks();
        Ok(())
    }

    pub fn delete_check(&mut self, check: &Check) -> Result<()> {
        let relative = format!("{CHECKS}/{}.md", check.id);
        let path = self.root().join(&relative);
        if read_optional(self.root(), &relative)?.as_deref() != Some(check.text.as_str()) {
            return Err(Error::ChangedOnDisk(path));
        }
        fs::remove_file(&path).map_err(|e| Error::io(&path, e))?;
        self.follow_checks();
        Ok(())
    }

    pub fn enabled_check(&self, id: &Slug) -> Result<&Check> {
        let check = self.checks.get(id).ok_or_else(|| Error::Invalid(format!("Unknown editorial check {id}.")))?;
        if !check.enabled {
            return Err(Error::Invalid(format!("Editorial check {id} is disabled.")));
        }
        Ok(check)
    }

    pub(crate) fn attribution(&self, id: Option<&Slug>) -> Result<Option<Attribution>> {
        let Some(id) = id else { return Ok(None) };
        let check = self.enabled_check(id)?;
        Ok(Some(Attribution { id: id.clone(), name: check.name.clone(), hash: check.hash() }))
    }

    /// Missing or ambiguous targets, even in a mixed selection, fail the
    /// request. Use prefixes when a scene and section have the same ID.
    pub fn review_scope(&self, text: &str) -> Result<Vec<Slug>> {
        let text = text.trim();
        let all = text.eq_ignore_ascii_case("all");
        let mut wanted = BTreeSet::new();
        if !all {
            for part in words(text) {
                let (kind, name) = part.split_once(':').unwrap_or(("", part));
                let id = Slug::new(name)?;
                let scene = matches!(kind, "" | "scene") && self.scene(&id).is_some();
                let own_leaf = self
                    .structure
                    .section(&id)
                    .is_some_and(|s| s.is_file(self.levels()) && s.scenes.as_slice() == [id.clone()]);
                let section = matches!(kind, "" | "section") && self.structure.section(&id).is_some() && !(scene && own_leaf);
                match (scene, section) {
                    (true, true) => return Err(Error::Invalid(format!("Ambiguous scope {id}. Use scene:{id} or section:{id}."))),
                    (false, false) => return Err(Error::Invalid(format!("Unknown scope {part}. See list_structure."))),
                    (true, false) => { wanted.insert(id); }
                    (false, true) => {
                        let mut scenes = self.structure.scenes_in(&id).peekable();
                        if scenes.peek().is_none() {
                            return Err(Error::Invalid(format!("Section {id} contains no scenes.")));
                        }
                        wanted.extend(scenes.cloned());
                    }
                }
            }
        }
        let scenes: Vec<_> = self.structure.scenes().chain(self.unplaced_scenes())
            .filter(|s| all || wanted.contains(*s)).cloned().collect();
        if scenes.is_empty() {
            return Err(Error::Invalid("Select a nonempty scope, or explicitly request all.".into()));
        }
        if let Some(missing) = scenes.iter().find(|s| self.scene(s).is_none()) {
            return Err(Error::Invalid(format!("Scene {missing} is missing. Repair the scope before reviewing.")));
        }
        Ok(scenes)
    }

    /// Show the scope before copying, without opening guidance documents on every frame.
    pub fn review_summary(&self, scenes: &[Slug]) -> String {
        let books: BTreeSet<_> = scenes.iter().map(|id| {
            if self.structure.section_of(id).is_none() {
                "Unplaced scenes".to_owned()
            } else if let Some(book) = self.scene_manuscript(id) {
                format!("{} ({})", book.title, book.id)
            } else {
                self.title().to_owned()
            }
        }).collect();
        let count = scenes.len();
        format!("{} · {count} scene{}", books.into_iter().collect::<Vec<_>>().join(", "), if count == 1 { "" } else { "s" })
    }

    pub fn editorial_brief(&self, ids: &str, scope: &str) -> Result<Brief> {
        let selected: BTreeSet<_> = words(ids).map(Slug::new).collect::<Result<_>>()?;
        if selected.is_empty() {
            return Err(Error::Invalid("Choose at least one enabled check.".into()));
        }
        let checks = selected.iter().map(|id| self.enabled_check(id)).collect::<Result<Vec<_>>>()?;
        let scenes = self.review_scope(scope)?;
        let summary = self.review_summary(&scenes);
        let mut text = format!("# Editorial review · {summary}\n\nReview only the selected questions and scenes. \
            Quote the supporting words. Describe each concern without proposing fixes or rewriting the draft. \
            Consider fictional exceptions. Distinguish evidence from assumptions, cite only sources consulted and state what is uncertain. \
            Group results by check and report what you read and what you skipped.\n");
        // Include manuscript guidelines for the requested scope.
        let books: BTreeSet<_> = scenes
            .iter()
            .filter_map(|id| self.scene_manuscript(id).map(|b| b.id.clone()))
            .collect();
        let book = (books.len() == 1).then(|| books.first()).flatten();
        let guidelines = crate::manifest::render_guidelines(
            &self.effective_style(book),
            &self.effective_agent(book),
        );
        if !guidelines.is_empty() {
            // Writing to a String cannot fail.
            writeln!(text, "\n## Manuscript guidelines\n\n{guidelines}").ok();
        }
        if let Some(body) = Guide::Style.read(self.root())? {
            // Writing to a String cannot fail.
            writeln!(text, "\n## Style sheet\n\n{body}").ok();
        }
        for check in checks {
            writeln!(text, "\n## {} (`{}`)\n\n{}", check.name, check.id, check.instructions()).ok();
        }
        text.push_str("\n## Scenes in reading order\n\n");
        for id in scenes {
            if let Some(scene) = self.scene(&id) {
                writeln!(text, "- `{id}` — {}", scene.meta().title).ok();
            }
        }
        Ok(Brief { summary, text })
    }
}

fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| c == ',' || c.is_whitespace()).filter(|s| !s.is_empty())
}

pub struct Brief {
    pub summary: String,
    pub text: String,
}
