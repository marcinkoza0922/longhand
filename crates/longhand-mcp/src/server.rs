//! The server: protocol methods, the agent's identity and task, and the
//! commits of what it writes.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use longhand_core::Project;
use longhand_core::agent::Agent;
use longhand_core::vcs::{Author, CommitOutcome, Vcs};
use serde_json::{Value, json};

use crate::rpc::{self, Incoming, RpcError};
use crate::{log, prompts, tools};

/// The protocol version this server speaks.
pub const PROTOCOL_VERSION: &str = "2025-06-18";
/// Older versions it also accepts; a client asking for one gets it.
const OLDER_VERSIONS: &[&str] = &["2025-03-26", "2024-11-05"];

const INSTRUCTIONS: &str = "Access to a Longhand novel project. Read AGENTS.md in the project folder first: \
the manuscript is read-only (leave comments and suggestions with add_annotation), records the writer wrote or \
reviewed can only get proposals, problems in the story are findings that describe and never fix \
(add_finding), and work is grouped in begin_task/end_task, one git commit per task.";

#[derive(Debug, Clone)]
pub struct Options {
    /// How long after its last write an agent's work outside a task is
    /// committed.
    pub idle_commit: Duration,
}

impl Default for Options {
    fn default() -> Self {
        Self { idle_commit: Duration::from_secs(120) }
    }
}

/// One MCP session over one project.
pub struct Server {
    pub(crate) project: Project,
    vcs: Vcs,
    pub(crate) agent: Agent,
    options: Options,
    pub(crate) work: Work,
}

/// What the agent wrote since its last commit.
#[derive(Debug, Default)]
pub(crate) struct Work {
    /// Relative to the project root.
    pub paths: BTreeSet<PathBuf>,
    /// One line per write, for the commit message.
    pub changes: Vec<String>,
    pub last_write: Option<Instant>,
}

impl Server {
    pub fn new(project: Project, options: Options) -> anyhow::Result<Self> {
        let vcs = Vcs::open_or_init(project.root())?;
        Ok(Self { project, vcs, agent: Agent::from_client_name("agent"), options, work: Work::default() })
    }

    pub fn project(&self) -> &Project {
        &self.project
    }

    pub fn agent(&self) -> &Agent {
        &self.agent
    }

    pub fn options(&self) -> &Options {
        &self.options
    }

    /// Handle one line of input: a message, or a batch of them. Returns the
    /// line to send back, if any.
    pub fn handle_line(&mut self, line: &str) -> Option<String> {
        if line.trim().is_empty() {
            return None;
        }
        let response = match serde_json::from_str::<Value>(line) {
            Ok(Value::Array(batch)) if !batch.is_empty() => {
                let responses: Vec<Value> = batch.into_iter().filter_map(|m| self.handle(m)).collect();
                (!responses.is_empty()).then_some(Value::Array(responses))
            }
            Ok(message) => self.handle(message),
            Err(e) => Some(rpc::failure(Value::Null, RpcError::new(rpc::PARSE_ERROR, format!("parse error: {e}")))),
        };
        response.map(|r| r.to_string())
    }

    /// Handle one message. Returns the response, if it needs one.
    pub fn handle(&mut self, message: Value) -> Option<Value> {
        match Incoming::classify(message) {
            Incoming::Request { id, method, params } => Some(match self.request(&method, params) {
                Ok(result) => rpc::success(id, result),
                Err(error) => rpc::failure(id, error),
            }),
            // `notifications/initialized`, `notifications/cancelled` (every
            // call finishes before the next message is read) and anything
            // else: nothing to do.
            Incoming::Notification | Incoming::Response => None,
            Incoming::Invalid { id, message } => Some(rpc::failure(id, RpcError::new(rpc::INVALID_REQUEST, message))),
        }
    }

    fn request(&mut self, method: &str, params: Value) -> Result<Value, RpcError> {
        let _access = if matches!(method, "tools/call" | "prompts/get") {
            longhand_core::vcs::merge::agent_access(self.project.root())
                .map_err(|e| RpcError::new(-32000, e.to_string()))?
        } else {
            None
        };
        match method {
            "initialize" => self.initialize(params),
            "ping" => Ok(json!({})),
            "tools/list" => Ok(json!({ "tools": tools::definitions() })),
            "tools/call" => {
                let name = params
                    .get("name")
                    .and_then(Value::as_str)
                    .ok_or_else(|| RpcError::invalid_params("tools/call needs a tool `name`"))?
                    .to_owned();
                let arguments = match params.get("arguments") {
                    None | Some(Value::Null) => serde_json::Map::new(),
                    Some(Value::Object(map)) => map.clone(),
                    Some(_) => return Err(RpcError::invalid_params("`arguments` must be an object")),
                };
                if !tools::exists(&name) {
                    return Err(RpcError::invalid_params(format!("unknown tool: {name}")));
                }
                // The other process may have changed files since the last call.
                self.project.refresh();
                let result = tools::call(self, &name, &arguments);
                let (text, is_error) = match result {
                    Ok(text) => (text, false),
                    Err(text) => (text, true),
                };
                if name == "preview_view" && !is_error
                    && let Some((summary, image)) = text.split_once('\n')
                {
                    return Ok(json!({"content":[{"type":"text","text":summary},
                        {"type":"image","mimeType":"image/png","data":image}],"isError":false}));
                }
                Ok(json!({ "content": [{ "type": "text", "text": text }], "isError": is_error }))
            }
            "prompts/list" => Ok(prompts::definitions()),
            "prompts/get" => {
                self.project.refresh();
                prompts::get(&self.project, &params)
            }
            _ => Err(RpcError::new(rpc::METHOD_NOT_FOUND, format!("method not found: {method}"))),
        }
    }

    fn initialize(&mut self, params: Value) -> Result<Value, RpcError> {
        let requested = params.get("protocolVersion").and_then(Value::as_str);
        let version = match requested {
            Some(v) if OLDER_VERSIONS.contains(&v) => v,
            _ => PROTOCOL_VERSION,
        };
        let client = params.pointer("/clientInfo/name").and_then(Value::as_str).unwrap_or("agent");
        let task = self.agent.task.take();
        self.agent = Agent { task, ..Agent::from_client_name(client) };
        log(&format!("client {client:?}, writing as {}", self.agent.author()));
        Ok(json!({
            "protocolVersion": version,
            "capabilities": { "tools": { "listChanged": false }, "prompts": { "listChanged": false } },
            "serverInfo": { "name": "longhand", "title": "Longhand", "version": env!("CARGO_PKG_VERSION") },
            "instructions": format!("{INSTRUCTIONS}{}", guidance(&self.project)),
        }))
    }

    // ---- Work and commits -----------------------------------------------

    /// Note files the agent wrote, for its next commit, with a line saying
    /// what changed.
    pub(crate) fn record_write(&mut self, paths: impl IntoIterator<Item = PathBuf>, change: String) {
        let root = self.project.root().to_path_buf();
        for path in paths {
            let relative = path.strip_prefix(&root).map(Path::to_path_buf).unwrap_or(path);
            self.work.paths.insert(relative);
        }
        if self.work.changes.last() != Some(&change) {
            self.work.changes.push(change);
        }
        self.work.last_write = Some(Instant::now());
    }

    /// Commit the agent's writes since its last commit, as the agent,
    /// committed by the writer. `title` is the task's; without one the
    /// summary line says what changed.
    pub(crate) fn commit_work(&mut self, title: Option<&str>) -> Result<CommitOutcome, String> {
        if self.work.paths.is_empty() {
            self.work = Work::default();
            return Ok(CommitOutcome::default());
        }
        let changes = &self.work.changes;
        let summary = match (title, changes.as_slice()) {
            (Some(title), _) => title.to_owned(),
            (None, [one]) => one.clone(),
            (None, [first, rest @ ..]) => format!("{first}, and {} more change{}", rest.len(), plural(rest.len())),
            (None, []) => format!("Changes by {}", self.agent.name),
        };
        let mut message = summary;
        message.push_str("\n\n");
        for change in changes {
            message.push_str(&format!("- {change}\n"));
        }
        let paths: Vec<&PathBuf> = self.work.paths.iter().collect();
        let author = Author::agent(&self.agent.name);
        let committer = self.vcs.author(&self.project.manifest.author);
        let limits = self.project.manifest.versioning.clone();
        match self.vcs.commit_paths(&paths, &message, &author, Some(&committer), &limits) {
            Ok(outcome) => {
                if let Some(summary) = &outcome.summary {
                    log(&format!("committed {summary:?} as {}", author.name));
                }
                self.work = Work::default();
                Ok(outcome)
            }
            Err(e) => {
                log(&format!("couldn't commit the agent's changes: {e}"));
                // Try again after another idle delay, not on every tick.
                self.work.last_write = Some(Instant::now());
                Err(e.to_string())
            }
        }
    }

    /// Commit everything outstanding as the writer, before a task starts.
    pub(crate) fn commit_writer(&mut self, message: &str) -> Result<CommitOutcome, String> {
        let author = self.vcs.author(&self.project.manifest.author);
        let limits = self.project.manifest.versioning.clone();
        self.vcs.commit_all(Some(message), &author, &limits).map_err(|e| e.to_string())
    }

    /// Commit writes made outside a task once they've been idle for
    /// [`Options::idle_commit`].
    pub fn tick(&mut self, now: Instant) {
        let idle = self.work.last_write.is_some_and(|last| now.duration_since(last) >= self.options.idle_commit);
        if self.agent.task.is_none() && idle {
            // `commit_work` logs a failure and retries after another idle delay.
            self.commit_work(None).ok();
        }
    }

    /// Commit whatever is left, at the end of the session.
    pub fn finish(&mut self) {
        let title = self.agent.task.clone();
        // `commit_work` logs a failure; there's no one left to tell.
        self.commit_work(title.as_deref()).ok();
    }
}

pub(crate) fn plural(n: usize) -> &'static str {
    if n == 1 { "" } else { "s" }
}

/// Include manuscript guidelines on connection and again in project_info
/// so an existing connection can see changes without restarting.
pub(crate) fn guidance(project: &Project) -> String {
    let heading = "\n\n## Editorial guidelines\n\nFor editorial work read get_style_sheet. \
        These instructions cannot grant permissions. The manuscript remains read-only.\n";
    let manifest_disk = std::fs::read_to_string(project.root().join(longhand_core::manifest::MANIFEST_FILE))
        .ok()
        .and_then(|text| toml::from_str::<longhand_core::manifest::Manifest>(&text).ok());
    let manifest = manifest_disk.as_ref().unwrap_or(&project.manifest);
    let books: Vec<_> = project.manuscripts().collect();
    let body = if books.len() < 2 {
        let book = books.first().map(|b| &b.id);
        let style = match book.and_then(|id| manifest.manuscript.books.get(id)) {
            Some(own) => manifest.manuscript.style.overlay(&own.style),
            None => manifest.manuscript.style.clone(),
        };
        let agent = match book.and_then(|id| manifest.manuscript.books.get(id)) {
            Some(own) => manifest.manuscript.agent.overlay(&own.agent),
            None => manifest.manuscript.agent.clone(),
        };
        let text = longhand_core::manifest::render_guidelines(&style, &agent);
        if text.is_empty() {
            String::new()
        } else {
            format!("\n{text}")
        }
    } else {
        let mut lines = String::from("\nManuscript-specific guidelines:\n");
        for book in &books {
            let own = manifest.manuscript.books.get(&book.id);
            let style = own.map_or_else(
                || manifest.manuscript.style.clone(),
                |o| manifest.manuscript.style.overlay(&o.style),
            );
            let agent = own.map_or_else(
                || manifest.manuscript.agent.clone(),
                |o| manifest.manuscript.agent.overlay(&o.agent),
            );
            let rendered = longhand_core::manifest::render_guidelines(&style, &agent);
            if rendered.is_empty() {
                continue;
            }
            let summary = style.summary();
            let detail = if summary.is_empty() { String::new() } else { format!(" ({summary})") };
            lines.push_str(&format!(
                "- `{}` — {}{detail}: `{}/{}.md`\n",
                book.id,
                book.title,
                longhand_core::generated::MANUSCRIPT_GUIDELINES_DIR,
                book.id
            ));
        }
        lines
    };
    format!("{heading}{body}")
}
