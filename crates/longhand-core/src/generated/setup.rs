//! Opt-in files for the agent the writer chose. Preview is read-only.
//! A plan belongs to one project and retains the exact inputs it saw.

use std::path::{Path, PathBuf};

use crate::editorial::{self, read_optional};
use crate::fsutil::{checked_path, write_checked};
use crate::manifest::{MANIFEST_FILE, Manifest};
use crate::{Error, Result};

use super::{AGENTS_FILE, AGENTS_SECTION, CLAUDE_FILE, MCP_FILE, update_section, updated_claude_md};

pub(super) mod servers;
#[cfg(test)]
mod tests;

/// Project conventions shared by terminal and graphical launchers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Client {
    Codex,
    Claude,
    Antigravity,
    Hermes,
    Pi,
    OpenCode,
    OpenCodeV1,
    Portable,
}

const SKILLS: &[(&str, &str)] = &[
    ("longhand-codex", include_str!("../defaults/longhand-codex.md")),
    (
        "longhand-continuity",
        include_str!("../defaults/longhand-continuity.md"),
    ),
    ("longhand-editorial", include_str!("../defaults/longhand-editorial.md")),
];

#[derive(Debug, PartialEq, Eq)]
struct Change {
    name: String,
    before: Option<String>,
    after: String,
}

#[derive(Debug, PartialEq, Eq)]
pub struct AgentSetup {
    root: PathBuf,
    project: uuid::Uuid,
    client: Client,
    changes: Vec<Change>,
    kept: Vec<String>,
}

impl AgentSetup {
    /// Validate all affected files before creating even the first directory.
    pub fn preview(root: &Path, client: Client) -> Result<Self> {
        let root = &root.canonicalize().map_err(|e| Error::io(root, e))?;
        let text = crate::fsutil::read_to_string(&checked_path(root, MANIFEST_FILE)?)?;
        let manifest: Manifest = toml::from_str(&text).map_err(|e| Error::parse(MANIFEST_FILE, e))?;
        manifest.check_format()?;
        let mut setup = Self {
            root: root.to_owned(),
            project: manifest.id,
            client,
            changes: Vec::new(),
            kept: Vec::new(),
        };
        let mut problems = Vec::new();
        let checks = editorial::checks(root, &mut problems);
        let block = AGENTS_SECTION.replace("## Layout", &format!("{}## Layout", editorial::index(&checks)));
        setup.plan(AGENTS_FILE, |text| update_section(text, &block))?;
        if client == Client::Claude {
            setup.plan(CLAUDE_FILE, updated_claude_md)?;
        }
        let folder = if client == Client::Claude { ".claude" } else { ".agents" };
        for (skill, text) in SKILLS {
            let name = format!("{folder}/skills/{skill}/SKILL.md");
            // This is the first shipped revision. Only add exact previous
            // revisions to this match when upgrading a bundled skill.
            match read_optional(root, &name)? {
                Some(existing) if existing != *text => setup.kept.push(name),
                Some(_) => {}
                None => setup.changes.push(Change {
                    name,
                    before: None,
                    after: (*text).into(),
                }),
            }
        }
        let name = match client {
            Client::Claude => MCP_FILE,
            Client::Codex => ".codex/config.toml",
            Client::Antigravity => ".agents/mcp_config.json",
            Client::Pi => ".pi/mcp.json",
            Client::OpenCode | Client::OpenCodeV1 => opencode_path(root)?,
            Client::Hermes | Client::Portable => return Ok(setup),
        };
        setup.plan(name, |text| servers::merge(client, text))?;
        Ok(setup)
    }

    fn plan(&mut self, name: &str, update: impl FnOnce(Option<&str>) -> Result<Option<String>, String>) -> Result<()> {
        let before = read_optional(&self.root, name)?;
        if let Some(after) = update(before.as_deref()).map_err(|e| Error::parse(name, e))? {
            if before.is_some() {
                let path = checked_path(&self.root, name)?;
                if path
                    .metadata()
                    .map_err(|e| Error::io(&path, e))?
                    .permissions()
                    .readonly()
                {
                    return Err(Error::Invalid(format!(
                        "{name} is read-only. Change its permissions and try again."
                    )));
                }
            }
            self.changes.push(Change {
                name: name.to_owned(),
                before,
                after,
            });
        }
        Ok(())
    }

    /// Project-relative paths that will be created or updated.
    pub fn changes(&self) -> impl Iterator<Item = &str> {
        self.changes.iter().map(|change| change.name.as_str())
    }

    pub fn customized_skills(&self) -> &[String] {
        &self.kept
    }

    /// Recheck after the preview, including directory links and other files
    /// that could affect the selected configuration.
    pub fn apply(&self) -> Result<()> {
        if *self != Self::preview(&self.root, self.client)? {
            return Err(Error::Invalid(
                "The agent files changed. Review the setup and try again.".into(),
            ));
        }
        for change in &self.changes {
            let path = self.root.join(&change.name);
            if read_optional(&self.root, &change.name)? != change.before {
                return Err(Error::ChangedOnDisk(path));
            }
            write_checked(&path, change.before.as_deref(), &change.after)?;
        }
        Ok(())
    }

    pub fn matches_project(&self, project: &crate::Project) -> bool {
        project.manifest.id == self.project && project.root().canonicalize().is_ok_and(|root| root == self.root)
    }
}

fn opencode_path(root: &Path) -> Result<&'static str> {
    let mut file = None;
    for name in [
        "opencode.json",
        "opencode.jsonc",
        ".opencode/opencode.json",
        ".opencode/opencode.jsonc",
    ] {
        if read_optional(root, name)?.is_some()
            && let Some(other) = file.replace(name)
        {
            return Err(Error::Invalid(format!(
                "Found both {other} and {name}. Choose one OpenCode configuration before setup."
            )));
        }
    }
    Ok(file.unwrap_or("opencode.json"))
}
