//! A single-task MCP server for a fresh tester. Only pixels and input cross
//! the tool boundary. Keep test harness output and observer data off stdout.

use std::fs;
use std::io::{self, BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdout, Stdio};

use base64::Engine as _;
use serde_json::{Value, json};

use super::{Goal, Result, Run, report};

struct Window {
    child: Child,
    output: BufReader<ChildStdout>,
    dir: PathBuf,
}

impl Window {
    fn start(run: &Run, goal: &Goal, out: Option<&Path>) -> Result<Self> {
        let binary = super::binary()?;
        let dir = super::folder(out)?;
        eprintln!("UX evidence in {}", dir.display());
        let mut child = super::driver(&binary, &dir, run, goal)?
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?;
        let output = BufReader::new(child.stdout.take().expect("piped stdout"));
        Ok(Self { child, output, dir })
    }

    fn act(&mut self, input: Option<&str>) -> Result<Value> {
        if let Some(line) = input {
            let stdin = self.child.stdin.as_mut().ok_or("driver stopped")?;
            writeln!(stdin, "{line}")?;
            stdin.flush()?;
        }
        for line in (&mut self.output).lines() {
            let line = line?;
            if let Some(path) = line.strip_prefix("frame ") {
                let path = Path::new(path);
                if path.parent() != Some(self.dir.join("frames").as_path())
                    || path.extension().is_none_or(|e| e != "png")
                {
                    return Err("unexpected screenshot path".into());
                }
                let data = base64::engine::general_purpose::STANDARD.encode(fs::read(path)?);
                return Ok(json!({"content":[{"type":"image","mimeType":"image/png","data":data}]}));
            }
            if line == "recorded" || line.starts_with("rejected:") {
                return Ok(message(&line, line != "recorded"));
            }
        }
        Err("driver closed without returning a frame".into())
    }

    fn finish(mut self) -> Result<()> {
        // Closing stdin also marks a disconnected tester's run incomplete.
        drop(self.child.stdin.take());
        io::copy(&mut self.output, &mut io::sink())?;
        let status = self.child.wait()?;
        report::finish(&self.dir)?;
        if !status.success() {
            return Err("walkthrough driver failed".into());
        }
        Ok(())
    }
}

fn message(text: &str, error: bool) -> Value {
    json!({"isError":error, "content":[{"type":"text","text":text}]})
}

struct Server<'a> {
    run: &'a Run,
    goal: &'a Goal,
    out: Option<&'a Path>,
    window: Option<Window>,
    finished: bool,
}

impl Server<'_> {
    fn call(&mut self, params: &Value) -> Result<Value> {
        if self.finished {
            return Ok(message("The session has ended.", true));
        }
        if params.get("name").and_then(Value::as_str) != Some("walkthrough") {
            return Ok(message("Unknown tool.", true));
        }
        let Some(line) = params
            .pointer("/arguments/input")
            .and_then(Value::as_str)
            .filter(|s| !s.trim().is_empty() && !s.contains(['\r', '\n']) && s.len() <= 4096)
        else {
            return Ok(message("Send a single input line.", true));
        };
        if self.window.is_none() {
            if line != "start" {
                return Ok(message("Use start to see the first screen.", true));
            }
            self.window = Some(Window::start(self.run, self.goal, self.out)?);
            return self.window.as_mut().expect("just opened").act(None);
        }
        let response = self.window.as_mut().expect("already open").act(Some(line))?;
        if matches!(line.split(' ').next(), Some("done" | "stuck")) {
            self.finished = true;
            self.window.take().expect("already open").finish()?;
        }
        Ok(response)
    }

    fn respond(&mut self, request: &Value) -> Option<Value> {
        let id = request.get("id")?;
        let result = match request.get("method").and_then(Value::as_str) {
            Some("initialize") => {
                let protocol = request
                    .pointer("/params/protocolVersion")
                    .and_then(Value::as_str)
                    .filter(|v| matches!(*v, "2024-11-05" | "2025-03-26"))
                    .unwrap_or("2025-06-18");
                json!({
                    "protocolVersion":protocol, "capabilities":{"tools":{}},
                    "serverInfo":{"name":"longhand-walkthrough","version":env!("CARGO_PKG_VERSION")},
                    "instructions":super::brief(self.run,self.goal)
                })
            }
            Some("ping") => json!({}),
            Some("tools/list") => json!({"tools":[{
                "name":"walkthrough",
                "description":format!("Send start for the first screenshot, then one input per call.\n{}",
                    super::brief(self.run,self.goal)),
                "inputSchema":{"type":"object","properties":{"input":{"type":"string"}},"required":["input"],
                    "additionalProperties":false}
            }]}),
            Some("tools/call") => match self.call(request.get("params").unwrap_or(&Value::Null)) {
                Ok(value) => value,
                Err(e) => {
                    eprintln!("UX driver: {e}");
                    self.finished = true;
                    message("The driver failed. End this attempt.", true)
                }
            },
            _ => return Some(json!({"jsonrpc":"2.0","id":id,"error":{"code":-32601,"message":"Unknown method"}})),
        };
        Some(json!({"jsonrpc":"2.0","id":id,"result":result}))
    }
}

pub(super) fn serve(run: &Run, goal: &Goal, out: Option<&Path>) -> Result<()> {
    let mut server = Server {
        run,
        goal,
        out,
        window: None,
        finished: false,
    };
    let mut stdout = io::stdout().lock();
    for line in io::stdin().lock().lines() {
        let response = match serde_json::from_str(&line?) {
            Ok(request) => server.respond(&request),
            Err(_) => Some(json!({"jsonrpc":"2.0","id":null,"error":{"code":-32700,"message":"Parse error"}})),
        };
        if let Some(response) = response {
            writeln!(stdout, "{response}")?;
            stdout.flush()?;
        }
    }
    if let Some(window) = server.window {
        window.finish()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tools_only_offer_the_current_brief_and_one_line_of_input() {
        let run = Run::new("mouse", "compare");
        let mut server = Server {
            run: &run,
            goal: run.validate().unwrap(),
            out: None,
            window: None,
            finished: false,
        };
        assert!(server.respond(&json!({"method":"notifications/initialized"})).is_none());
        let tools = server.respond(&json!({"id":1,"method":"tools/list"})).unwrap();
        let text = tools.to_string();
        assert!(text.contains("click X Y"));
        assert!(!text.contains("ctrl-w") && !text.contains("scene:the-lantern"));
        let input = json!({"name":"walkthrough","arguments":{"input":"start\ndone"}});
        assert_eq!(server.call(&input).unwrap()["isError"], true);
        assert!(server.window.is_none());
    }
}
