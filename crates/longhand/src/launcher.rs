//! External agents. Only Longhand's user settings and these presets choose
//! programs. The project contributes a directory, never a command line.

use std::path::Path;
use std::process::{Child, Command, Stdio};

use longhand_core::generated::Client;
use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};
use serde::{Deserialize, Serialize};

mod programs;
pub(crate) use programs::Programs;
#[cfg(test)]
mod tests;

#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Preferences {
    pub default: Option<String>,
    pub hide_button: bool,
    pub terminal: Option<String>,
    pub paths: Vec<String>,
    pub opencode_v1: bool,
    pub program: String,
    pub arguments: Vec<String>,
    pub setup: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Route {
    Terminal,
    Desktop,
    Link(&'static str, &'static str),
    AddFolder,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Target {
    pub id: &'static str,
    pub label: &'static str,
    client: Client,
    route: Route,
}

const fn target(id: &'static str, label: &'static str, client: Client, route: Route) -> Target {
    Target {
        id,
        label,
        client,
        route,
    }
}

pub(crate) const TARGETS: &[Target] = &[
    target("codex", "Codex · Terminal", Client::Codex, Route::Terminal),
    target(
        "codex-desktop",
        "Codex · Desktop",
        Client::Codex,
        Route::Link("codex", "new?path="),
    ),
    target("claude", "Claude Code · Terminal", Client::Claude, Route::Terminal),
    target("claude-desktop", "Claude · Desktop", Client::Claude, Route::Desktop),
    target("agy", "Antigravity · Terminal", Client::Antigravity, Route::Terminal),
    target(
        "antigravity-ide",
        "Antigravity IDE",
        Client::Antigravity,
        Route::Desktop,
    ),
    target(
        "antigravity-app",
        "Antigravity App",
        Client::Antigravity,
        Route::AddFolder,
    ),
    target("hermes", "Hermes · Terminal", Client::Hermes, Route::Terminal),
    target("hermes-desktop", "Hermes · Desktop", Client::Hermes, Route::Desktop),
    target("pi", "Pi · Terminal", Client::Pi, Route::Terminal),
    target("pi-gpui", "Pi GPUI · Desktop", Client::Pi, Route::Desktop),
    target("opencode", "OpenCode · Terminal", Client::OpenCode, Route::Terminal),
    target(
        "opencode-desktop",
        "OpenCode · Desktop",
        Client::OpenCode,
        Route::Link("opencode", "open-project?directory="),
    ),
    target("custom", "Custom · Terminal", Client::Portable, Route::Terminal),
    target("custom-desktop", "Custom · Desktop", Client::Portable, Route::Desktop),
];

impl Target {
    pub fn find(id: &str) -> Option<Self> {
        TARGETS.iter().copied().find(|tool| tool.id == id)
    }

    pub fn launchable(self) -> bool {
        self.route != Route::AddFolder
    }

    pub fn client(self, prefs: &Preferences) -> Client {
        let client = if self.client == Client::Portable {
            prefs
                .setup
                .as_deref()
                .and_then(Self::find)
                .map_or(Client::Portable, |tool| tool.client)
        } else {
            self.client
        };
        if client == Client::OpenCode && prefs.opencode_v1 {
            Client::OpenCodeV1
        } else {
            client
        }
    }

    pub fn guidance(self, prefs: &Preferences) -> &'static str {
        if self.route == Route::AddFolder {
            return "In Antigravity App, choose New Project, then Add Folder and select this folder.";
        }
        match self.client(prefs) {
            Client::Hermes => {
                "Use Copy MCP settings. Merge the entry under mcp_servers in ~/.hermes/config.yaml. This affects other sessions too."
            }
            Client::Codex => "Codex loads project settings after you trust the folder.",
            Client::Claude => "Approve the longhand server in Claude when prompted. Use the local Code tab on desktop.",
            Client::Antigravity => "Review the folder in Antigravity before trusting its server.",
            Client::Pi => "Use a Pi version with MCP support. Pi GPUI is a third-party desktop app.",
            Client::OpenCode => "Uses OpenCode v2. For v1, change the version in Settings › Agents.",
            Client::OpenCodeV1 => "Uses OpenCode v1. For v2, change the version in Settings › Agents.",
            Client::Portable => "Copy the MCP settings into your tool if it supports them.",
        }
    }

    /// Construct literal arguments before writing any setup files.
    pub fn command(self, programs: &Programs, prefs: &Preferences, root: &Path) -> Result<Command, String> {
        let root = root
            .canonicalize()
            .map_err(|e| format!("Can’t open the project folder. {e}"))?;
        let mut command = match self.route {
            Route::AddFolder => return Err("Set up the files here, then add the folder in Antigravity App.".into()),
            Route::Link(scheme, action) => {
                if !programs.handles(scheme) {
                    return Err(format!(
                        "No desktop handler for {scheme} links. Choose a terminal or copy the project path."
                    ));
                }
                let folder = root
                    .to_str()
                    .ok_or("This folder name can’t be used in a desktop link.")?;
                let encoded = utf8_percent_encode(folder, NON_ALPHANUMERIC);
                let mut command = Command::new(programs.resolve("xdg-open")?);
                command.arg(format!("{scheme}://{action}{encoded}"));
                command
            }
            Route::Terminal | Route::Desktop => {
                let name = match self.client {
                    Client::Claude => "claude",
                    Client::Hermes => "hermes",
                    Client::Portable => &prefs.program,
                    Client::Antigravity | Client::Pi | Client::OpenCode | Client::OpenCodeV1 | Client::Codex => self.id,
                };
                let binary = programs.resolve(name)?;
                let mut command = if self.route == Route::Terminal {
                    let mut terminal = programs.terminal(prefs.terminal.as_deref(), &root)?;
                    terminal.arg(binary);
                    terminal
                } else {
                    Command::new(binary)
                };
                match self.client {
                    Client::Portable => {
                        for arg in &prefs.arguments {
                            if arg == "{project}" {
                                command.arg(&root);
                            } else if arg.contains("{project}") {
                                command.arg(
                                    arg.replace("{project}", root.to_str().ok_or("Use {project} on its own line.")?),
                                );
                            } else {
                                command.arg(arg);
                            }
                        }
                    }
                    Client::Hermes => {
                        if self.route == Route::Desktop {
                            command.args(["desktop", "--cwd"]);
                        } else {
                            command.arg("--in");
                        }
                        command.arg(&root);
                    }
                    Client::Claude if self.route == Route::Desktop => {
                        if !programs.claude_desktop {
                            return Err(
                                "Claude Desktop wasn’t found. Choose Claude Code or check Settings › Agents.".into(),
                            );
                        }
                        command.arg("--desktop");
                    }
                    Client::Pi | Client::Antigravity if self.route == Route::Desktop => {
                        command.arg(&root);
                    }
                    Client::Pi
                    | Client::Antigravity
                    | Client::Claude
                    | Client::Codex
                    | Client::OpenCode
                    | Client::OpenCodeV1 => {}
                }
                command
            }
        };
        command
            .current_dir(root)
            .env("PATH", programs.path())
            .stdin(Stdio::null());
        Ok(command)
    }
}

/// Keep interactive sessions independent of the writer closing the window.
/// Reap background children without tying up a GPUI executor for the session.
pub(crate) fn spawn(mut command: Command) -> Result<Child, String> {
    command
        .spawn()
        .map_err(|e| format!("Couldn’t start {}. {e}", command.get_program().to_string_lossy()))
}
