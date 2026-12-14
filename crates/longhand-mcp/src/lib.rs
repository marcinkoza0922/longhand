//! `longhand mcp`: an MCP server over stdio that gives agents access to a
//! project, with the rules of `docs/design.md` §4. No GUI dependencies; the
//! `longhand` binary hands over to [`main`] before starting the GUI.

use std::path::PathBuf;

/// Run the server for the project at `project` (or the current directory,
/// or the nearest folder above it holding a `longhand.toml`), reading
/// requests from stdin and writing responses to stdout until stdin closes.
pub fn main(project: Option<PathBuf>) -> anyhow::Result<()> {
    let _ = project;
    todo!("milestone 5: MCP server")
}
