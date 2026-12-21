//! Merge just the Longhand server. Preserve existing entries and comments.

use jsonc_parser::ParseOptions;
use jsonc_parser::cst::{CstObject, CstRootNode};
use jsonc_parser::json;
use serde_json::json as snippet;

use super::Client;
use crate::generated::MCP_SERVER_NAME;
use crate::manifest;

impl Client {
    /// A standalone snippet for the clipboard. Only the manually copied
    /// version includes local paths. Hermes follows the session workspace.
    pub fn snippet(self, executable: &str, folder: &str) -> String {
        let args = ["mcp", "--project", folder];
        let value = match self {
            Self::Codex => {
                return format!(
                    "[mcp_servers.longhand]\ncommand = {}\nargs = {}\n",
                    toml::Value::from(executable),
                    toml::Value::from(args.to_vec())
                );
            }
            Self::Hermes => {
                return format!(
                    "mcp_servers:\n  longhand:\n    command: {}\n    args: [\"mcp\", \"--project\", \"${{workspaceFolder}}\"]\n",
                    snippet!(executable)
                );
            }
            Self::OpenCode | Self::OpenCodeV1 => {
                let entry = snippet!({"longhand":{"type":"local","command":[executable,"mcp","--project",folder]}});
                if self == Self::OpenCode {
                    snippet!({"mcp":{"servers":entry}})
                } else {
                    snippet!({"mcp":entry})
                }
            }
            Self::Claude | Self::Pi | Self::Antigravity | Self::Portable => {
                snippet!({"mcpServers":{"longhand":{"command":executable,"args":args}}})
            }
        };
        format!("{value:#}\n")
    }
}

pub(in crate::generated) fn merge(client: Client, text: Option<&str>) -> Result<Option<String>, String> {
    match client {
        Client::Codex => codex(text.unwrap_or_default()),
        Client::OpenCode | Client::OpenCodeV1 => opencode(text.unwrap_or("{}"), client == Client::OpenCodeV1),
        Client::Antigravity | Client::Pi | Client::Claude => {
            let text = text.filter(|text| !text.trim().is_empty()).unwrap_or("{}");
            // Reject non-JSON extensions and excessively nested inputs.
            serde_json::from_str::<serde_json::Value>(text).map_err(|e| format!("Invalid JSON. {e}"))?;
            let root = CstRootNode::parse(text, &ParseOptions::default()).map_err(|e| e.to_string())?;
            let config = root.object_value().ok_or("Expected a JSON object.")?;
            let servers = object(&config, "mcpServers")?;
            add_server(&root, &servers, json!({"command": "longhand", "args": ["mcp"]}))
        }
        Client::Hermes | Client::Portable => Ok(None),
    }
}

fn codex(text: &str) -> Result<Option<String>, String> {
    let config: toml::Table = toml::from_str(text).map_err(|e| e.to_string())?;
    if let Some(entry) = config
        .get("mcp_servers")
        .and_then(|servers| servers.get(MCP_SERVER_NAME))
    {
        return if entry.is_table() {
            Ok(None)
        } else {
            Err("mcp_servers.longhand must be a table.".into())
        };
    }
    let text = manifest::set_key(text, "mcp_servers.longhand.command", Some(&"longhand".into()))?;
    manifest::set_key(
        &text,
        "mcp_servers.longhand.args",
        Some(&toml::Value::from(vec!["mcp"])),
    )
    .map(Some)
}

fn opencode(text: &str, legacy: bool) -> Result<Option<String>, String> {
    let options = ParseOptions {
        allow_comments: true,
        allow_trailing_commas: true,
        allow_loose_object_property_names: false,
        allow_single_quoted_strings: false,
        allow_missing_commas: false,
        allow_hexadecimal_numbers: false,
        allow_unary_plus_numbers: false,
        allow_bare_decimal_point_numbers: false,
        allow_non_finite_numbers: false,
        allow_extended_string_escapes: false,
    };
    let root = CstRootNode::parse(text, &options).map_err(|e| e.to_string())?;
    let config = root.object_value().ok_or("Expected an OpenCode settings object.")?;
    let mcp = object(&config, "mcp")?;
    let names = mcp
        .properties()
        .iter()
        .filter_map(|p| p.decoded_name())
        .collect::<Vec<_>>();
    let v2 = names.iter().any(|key| matches!(key.as_str(), "servers" | "timeout"));
    if (legacy && v2) || (!legacy && names.iter().any(|key| !matches!(key.as_str(), "servers" | "timeout"))) {
        return Err("The MCP settings don’t match the selected OpenCode version. Check Settings › Agents.".into());
    }
    let servers = if legacy { mcp } else { object(&mcp, "servers")? };
    add_server(&root, &servers, json!({"type":"local", "command":["longhand", "mcp"]}))
}

fn add_server(
    root: &CstRootNode,
    servers: &CstObject,
    entry: jsonc_parser::cst::CstInputValue,
) -> Result<Option<String>, String> {
    if servers.get(MCP_SERVER_NAME).is_some() {
        object(servers, MCP_SERVER_NAME)?;
        return Ok(None);
    }
    servers.append(MCP_SERVER_NAME, entry);
    let mut result = root.to_string();
    if !result.ends_with('\n') {
        result.push('\n');
    }
    Ok(Some(result))
}

fn object(parent: &CstObject, key: &str) -> Result<CstObject, String> {
    if parent
        .properties()
        .iter()
        .filter(|prop| prop.decoded_name().as_deref() == Some(key))
        .count()
        > 1
    {
        return Err(format!("Found more than one “{key}” entry."));
    }
    parent
        .object_value_or_create(key)
        .ok_or_else(|| format!("Expected an object for “{key}”."))
}
