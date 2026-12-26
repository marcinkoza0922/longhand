//! The tools: their definitions (what the model reads to learn the rules)
//! and dispatch. Read tools live in `read.rs` and `search.rs`, write tools
//! and tasks in `write.rs`, findings in `findings.rs`; their definitions are grouped in `tools/…`.

use std::panic::AssertUnwindSafe;

use longhand_core::Slug;
use longhand_core::num::LossyFrom;
use serde_json::{Map, Value, json};

use crate::log;
use crate::server::Server;

mod datasets;
mod findings;
mod reading;
mod story;
mod world;
mod writing;
mod views;

/// A tool's text for the model; `Err` is a tool error (`isError`), with a
/// message saying what to do instead.
pub type ToolResult = Result<String, String>;

struct Tool {
    name: &'static str,
    title: &'static str,
    description: &'static str,
    read_only: bool,
    /// The `properties` of the input schema.
    properties: fn() -> Value,
    required: &'static [&'static str],
    run: fn(&mut Server, &Args) -> ToolResult,
}

/// Every tool, in the order `tools/list` gives them.
const GROUPS: &[&[Tool]] = &[reading::TOOLS, story::READ, world::TOOLS, writing::CODEX, story::WRITE, findings::TOOLS, writing::REVIEW, datasets::TOOLS, views::TOOLS];

fn all() -> impl Iterator<Item = &'static Tool> {
    GROUPS.iter().flat_map(|group| group.iter())
}

/// Every tool's definition, for `tools/list`.
pub fn definitions() -> Vec<Value> {
    all()
        .map(|tool| {
            json!({
                "name": tool.name,
                "title": tool.title,
                "description": tool.description,
                "inputSchema": {
                    "type": "object",
                    "properties": (tool.properties)(),
                    "required": tool.required,
                    "additionalProperties": false,
                },
                "annotations": {
                    "title": tool.title,
                    "readOnlyHint": tool.read_only,
                    "destructiveHint": false,
                    "openWorldHint": false,
                },
            })
        })
        .collect()
}

pub fn exists(name: &str) -> bool {
    all().any(|t| t.name == name)
}

/// Run a tool. Arguments are checked against its schema's keys first.
pub fn call(server: &mut Server, name: &str, arguments: &Map<String, Value>) -> ToolResult {
    let tool = all().find(|t| t.name == name).ok_or_else(|| format!("unknown tool {name}"))?;
    let properties = (tool.properties)();
    let known = properties.as_object().expect("properties are an object");
    if let Some(unknown) = arguments.keys().find(|k| !known.contains_key(k.as_str())) {
        let allowed: Vec<&str> = known.keys().map(String::as_str).collect();
        return Err(if allowed.is_empty() {
            format!("{name} takes no arguments, but got `{unknown}`")
        } else {
            format!("{name} has no argument `{unknown}`; it takes: {}", allowed.join(", "))
        });
    }
    for key in tool.required {
        if arguments.get(*key).is_none_or(Value::is_null) {
            return Err(format!("{name} needs `{key}`"));
        }
    }
    if matches!(name, "add_issue" | "update_issue" | "reply_to_issue" | "add_annotation" | "resolve_annotation" | "suggest_entry_change" | "list_annotations" | "list_issues" | "list_suggestions")
        && let Some((key, _)) = arguments.iter().find(|(_, value)| value.is_null())
    {
        return Err(format!("Omit `{key}` instead of passing null."));
    }
    let args = Args(arguments);
    // A bug in a tool must not take the session down with it.
    match std::panic::catch_unwind(AssertUnwindSafe(|| (tool.run)(server, &args))) {
        Ok(result) => result,
        Err(panic) => {
            let message = panic
                .downcast_ref::<String>()
                .map(String::as_str)
                .or_else(|| panic.downcast_ref::<&str>().copied())
                .unwrap_or("unknown panic");
            log(&format!("{name} failed: {message}"));
            Err(format!("internal error in {name}: {message}"))
        }
    }
}

/// A tool's arguments, with typed access that explains mistakes.
pub struct Args<'a>(&'a Map<String, Value>);

impl<'a> Args<'a> {
    /// The keys of an object inside an argument.
    pub fn new(map: &'a Map<String, Value>) -> Self {
        Self(map)
    }
}

impl Args<'_> {
    /// Every argument as given, `null`s included (a `null` removes a value
    /// in the upserts).
    pub fn raw(&self) -> &Map<String, Value> {
        self.0
    }

    pub fn get(&self, key: &str) -> Option<&Value> {
        self.0.get(key).filter(|v| !v.is_null())
    }

    pub fn opt_bool(&self, key: &str) -> Result<Option<bool>, String> {
        match self.get(key) {
            None => Ok(None),
            Some(Value::Bool(b)) => Ok(Some(*b)),
            Some(other) => Err(format!("`{key}` must be true or false, not {other}")),
        }
    }

    pub fn slug_list(&self, key: &str) -> Result<Option<Vec<Slug>>, String> {
        let Some(items) = self.array(key)? else { return Ok(None) };
        let mut out = Vec::with_capacity(items.len());
        for item in items {
            let s = item.as_str().ok_or_else(|| format!("`{key}` items must be strings, not {item}"))?;
            out.push(Slug::new(s.trim()).map_err(|e| format!("`{key}`: {e}"))?);
        }
        Ok(Some(out))
    }

    pub fn str(&self, key: &str) -> Result<Option<&str>, String> {
        match self.get(key) {
            None => Ok(None),
            Some(Value::String(s)) => Ok(Some(s)),
            Some(other) => Err(format!("`{key}` must be a string, not {other}")),
        }
    }

    pub fn required_str(&self, key: &str) -> Result<&str, String> {
        self.str(key)?.ok_or_else(|| format!("`{key}` is required"))
    }

    pub fn slug(&self, key: &str) -> Result<Option<Slug>, String> {
        self.str(key)?.map(|s| Slug::new(s.trim()).map_err(|e| format!("`{key}`: {e}"))).transpose()
    }

    pub fn required_slug(&self, key: &str) -> Result<Slug, String> {
        self.slug(key)?.ok_or_else(|| format!("`{key}` is required"))
    }

    pub fn bool(&self, key: &str) -> Result<bool, String> {
        match self.get(key) {
            None => Ok(false),
            Some(Value::Bool(b)) => Ok(*b),
            Some(other) => Err(format!("`{key}` must be true or false, not {other}")),
        }
    }

    pub fn positive(&self, key: &str) -> Result<Option<usize>, String> {
        match self.get(key) {
            None => Ok(None),
            Some(v) => match v.as_u64() {
                // Saturates on a 32-bit target: a huge count means "as many as there are".
                Some(n) if n >= 1 => Ok(Some(usize::lossy_from(n))),
                _ => Err(format!("`{key}` must be a whole number from 1 up, not {v}")),
            },
        }
    }

    pub fn object(&self, key: &str) -> Result<Option<&Map<String, Value>>, String> {
        match self.get(key) {
            None => Ok(None),
            Some(Value::Object(map)) => Ok(Some(map)),
            Some(other) => Err(format!("`{key}` must be an object, not {other}")),
        }
    }

    pub fn array(&self, key: &str) -> Result<Option<&Vec<Value>>, String> {
        match self.get(key) {
            None => Ok(None),
            Some(Value::Array(items)) => Ok(Some(items)),
            Some(other) => Err(format!("`{key}` must be an array, not {other}")),
        }
    }
}
