//! Local editorial rules, including deliberate exceptions. Only explicit
//! saves touch the project. Results and counts belong to one scan.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;
use std::path::Path;

use serde::{Deserialize, Serialize};
use crate::annotation::Anchor;
use crate::fsutil::{checked_path, read_to_string, write_checked};
use crate::search::{Options, Query};
use crate::{Error, Project, Result, Slug};

mod scan;
pub use scan::{Report, Sentence, Totals, matches, scan};
#[cfg(test)]
mod tests;

pub const RULES_FILE: &str = "editorial/rules.toml";

pub fn read(root: &Path) -> Result<Option<String>> {
    match checked_path(root, RULES_FILE) {
        Ok(path) => read_to_string(&path).map(Some),
        Err(Error::Io { source, .. }) if source.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

pub fn save(root: &Path, before: Option<&str>, text: &str) -> Result<()> {
    let rules = Rules::parse(text)?;
    let problems = rules.problems();
    if !problems.is_empty() {
        return Err(Error::Invalid(problems.join("\n")));
    }
    if read(root)?.as_deref() != before {
        return Err(Error::ChangedOnDisk(root.join(RULES_FILE)));
    }
    if before != Some(text) {
        write_checked(&root.join(RULES_FILE), before, text)?;
    }
    Ok(())
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct Rules {
    #[serde(rename = "rule", default)]
    pub rules: Vec<Rule>,
    #[serde(rename = "ignore", default)]
    pub ignored: Vec<Exception>,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Literal,
    Spelling,
    Regex,
    Repetition,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Rule {
    pub id: Slug,
    pub name: String,
    pub kind: Kind,
    pub pattern: String,
    #[serde(default = "enabled")]
    pub enabled: bool,
    #[serde(default)]
    pub match_case: bool,
    #[serde(default)]
    pub whole_word: bool,
    #[serde(default)]
    pub message: String,
    pub preferred: Option<String>,
    pub window_words: Option<usize>,
    pub max_occurrences: Option<usize>,
}

fn enabled() -> bool { true }

impl Rule {
    /// A new rule is a draft until the writer saves it.
    pub fn literal(pattern: &str, rules: &Rules) -> Self {
        let base = Slug::from_title(pattern).unwrap_or_else(|| Slug::new("rule").expect("literal valid ID"));
        Self {
            id: Slug::unique(base, |id| rules.rules.iter().any(|r| &r.id == id)),
            name: pattern.into(), kind: Kind::Literal, pattern: pattern.into(), enabled: true,
            match_case: false, whole_word: true, message: String::new(),
            preferred: None, window_words: None, max_occurrences: None,
        }
    }

    fn compile(&self) -> std::result::Result<Query, String> {
        if self.name.trim().is_empty() || self.pattern.trim().is_empty() {
            return Err("Enter a name and pattern.".into());
        }
        if self.kind == Kind::Repetition
            && (self.window_words.unwrap_or(0) == 0 || self.max_occurrences.unwrap_or(0) == 0) {
            return Err("Use positive window_words and max_occurrences.".into());
        }
        if self.kind == Kind::Spelling && self.preferred.as_deref().is_none_or(|s| s.trim().is_empty()) {
            return Err("Choose a preferred form for this spelling.".into());
        }
        Query::new(&self.pattern, Options {
            match_case: self.match_case, regex: self.kind == Kind::Regex, whole_word: self.whole_word, preserve_case: false,
        }).map_err(|e| e.to_string())
    }
}

impl Rules {
    pub fn parse(text: &str) -> Result<Self> {
        toml::from_str(text).map_err(|e| Error::Invalid(format!("{RULES_FILE} — {e}")))
    }

    pub fn problems(&self) -> Vec<String> {
        let mut ids = BTreeSet::new();
        let mut problems = Vec::new();
        for rule in &self.rules {
            if !ids.insert(&rule.id) {
                problems.push(format!("Duplicate rule ID “{}”.", rule.id));
            }
            if let Err(message) = rule.compile() {
                problems.push(format!("{} — {message}", rule.id));
            }
        }
        problems
    }

    /// Preserve comments and unrecognized options in the original file.
    pub fn with_rule(text: &str, rule: &Rule) -> Result<String> {
        let entry = toml::to_string(rule).map_err(|e| Error::serialize("rule", e))?;
        let updated = format!("{text}\n[[rule]]\n{entry}");
        Self::parse(&updated)?;
        Ok(updated)
    }

    pub fn with_exception(text: &str, hit: &Hit, prose: &str) -> Result<String> {
        if !hit.location.current(prose) {
            return Err(Error::Invalid("The passage changed. Run the rules again.".into()));
        }
        let exception = Exception {
            rule: hit.rule.clone(), scene: hit.location.scene.clone(),
            anchor: Anchor::new(prose, hit.location.range.clone()),
        };
        let entry = toml::to_string(&exception).map_err(|e| Error::serialize("exception", e))?;
        let updated = format!("{text}\n[[ignore]]\n{entry}");
        Self::parse(&updated)?;
        Ok(updated)
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Exception {
    pub rule: Slug,
    pub scene: Slug,
    #[serde(flatten)]
    pub anchor: Anchor,
}

#[derive(Clone, Debug)]
pub struct Draft {
    pub scene: Slug,
    pub book: Option<Slug>,
    pub chapter: Option<Slug>,
    pub prose: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Scope {
    Project,
    Section(Slug),
    Scene(Slug),
}

impl Scope {
    /// Copy the selected prose once before moving work to the background.
    /// Book sections use exactly the same ancestry as any other section.
    pub fn drafts(&self, project: &Project) -> Result<Vec<Draft>> {
        let ids = match self {
            Self::Project => project.structure.scenes().cloned().collect(),
            Self::Section(id) => {
                if project.structure.section(id).is_none() {
                    return Err(Error::Invalid(format!("The section {id} no longer exists.")));
                }
                project.structure.scenes_in(id).cloned().collect()
            }
            Self::Scene(id) => vec![id.clone()],
        };
        ids.into_iter().map(|id| {
            let scene = project.scene(&id).ok_or_else(|| Error::Invalid(format!("Missing scene {id}.")))?;
            Ok(Draft {
                book: project.scene_manuscript(&id).map(|s| s.id.clone()),
                chapter: project.structure.section_of(&id).map(|s| s.id.clone()),
                scene: id, prose: scene.prose().into(),
            })
        }).collect()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Location {
    pub scene: Slug,
    pub range: Range<usize>,
    pub quote: String,
    pub(crate) revision: blake3::Hash,
}

impl Location {
    pub fn current(&self, prose: &str) -> bool {
        self.revision == blake3::hash(prose.as_bytes()) && prose.get(self.range.clone()) == Some(&self.quote)
    }
}

#[derive(Clone, Debug)]
pub struct Hit {
    pub rule: Slug,
    pub location: Location,
    pub matched: String,
    pub context: String,
    pub word_offset: usize,
    /// Present only if replacing this range leaves all formatting intact.
    pub replacement: Option<String>,
    pub related: Vec<Location>,
}

fn exceptions(rules: &Rules, draft: &Draft) -> BTreeMap<Slug, BTreeSet<(usize, usize)>> {
    let mut ignored = BTreeMap::<Slug, BTreeSet<_>>::new();
    for exception in rules.ignored.iter().filter(|e| e.scene == draft.scene) {
        let anchor = &exception.anchor;
        if let Some(range) = anchor.locate(&draft.prose)
            && draft.prose.get(range.clone()) == Some(&anchor.quote)
        {
            ignored.entry(exception.rule.clone()).or_default().insert((range.start, range.end));
        }
    }
    ignored
}
