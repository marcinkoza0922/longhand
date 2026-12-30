//! `cargo xtask ux` runs a fresh Longhand session for one task and input profile.
//! Only the observer commands see checks, saved state and previous attempts.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde::{Deserialize, Serialize};

use crate::{Result, new_project, sample_project, workspace_root};
use goals::{Goal, Start};

mod agent;
mod goals;
mod report;
#[cfg(test)]
mod tests;

const HELP: &str = "\
cargo xtask ux list
cargo xtask ux run PROFILE GOAL [--size WxH] [--out NEW_DIR] [--script FILE]
cargo xtask ux serve PROFILE GOAL [--size WxH] [--out NEW_DIR]  (MCP over stdio)
cargo xtask ux replay RUN_DIR
cargo xtask ux report [--summary] RUN_DIR...
cargo xtask ux smoke

Profiles: mouse, standard, vim, helix. Each run uses a disposable project on
Linux. Read the goal and the first PNG, then enter one command per line.
Use 'done' or 'stuck REASON' to finish. See docs/usability.md.";

const RULES: &str = "\
Work from the screenshots and familiar conventions alone. No manual, shortcut
reference, source, state files or earlier runs. Use command search for the task.
Before trying an unfamiliar control, record 'expect WHAT AND WHY'. Record a
wrong turn with 'detour WHY', a failed search with 'miss QUERY', a recovery
with 'recover HOW', or any other observation with 'note TEXT'. Stop after
three failed approaches or a loop. Use 'wait MS' for delays. Finish with
'done [RESULT]' or 'stuck REASON'.";

const PROFILES: [&str; 4] = ["mouse", "standard", "vim", "helix"];

#[derive(Serialize, Deserialize)]
struct Run {
    profile: String,
    goal: String,
    size: (u16, u16),
}

impl Run {
    fn new(profile: &str, goal: &str) -> Self {
        Self {
            profile: profile.into(),
            goal: goal.into(),
            size: (1280, 820),
        }
    }

    fn validate(&self) -> Result<&'static Goal> {
        if !PROFILES.contains(&self.profile.as_str()) {
            return Err(format!("unknown profile {:?}, expected {PROFILES:?}", self.profile).into());
        }
        if !(640..=3840).contains(&self.size.0) || !(480..=2160).contains(&self.size.1) {
            return Err("expected a window between 640x480 and 3840x2160".into());
        }
        goals::find(&self.goal)
    }

    fn load(dir: &Path) -> Result<Self> {
        Ok(serde_json::from_slice(&fs::read(dir.join("run.json"))?)?)
    }

    fn preset(&self) -> &str {
        if self.profile == "mouse" {
            "standard"
        } else {
            &self.profile
        }
    }
}

pub(crate) fn run(args: &[String]) -> Result<()> {
    match args {
        [] => println!("{HELP}"),
        [cmd] if matches!(cmd.as_str(), "help" | "--help") => println!("{HELP}"),
        [cmd] if cmd == "list" => {
            for goal in goals::GOALS {
                println!("{:14} {}", goal.id, goal.prompt);
            }
        }
        [cmd, profile, goal, options @ ..] if matches!(cmd.as_str(), "run" | "serve") => {
            let mut run = Run::new(profile, goal);
            let mut out = None;
            let mut script = None;
            let mut options = options.iter();
            while let Some(name) = options.next() {
                let value = options.next().ok_or_else(|| format!("missing value for {name}"))?;
                match name.as_str() {
                    "--out" => out = Some(Path::new(value)),
                    "--script" if cmd == "run" => script = Some(fs::read_to_string(value)?),
                    "--size" => {
                        let (w, h) = value.split_once('x').ok_or("expected WxH")?;
                        run.size = (w.parse()?, h.parse()?);
                    }
                    _ => return Err(format!("unknown option {name}").into()),
                }
            }
            let goal = run.validate()?;
            if cmd == "serve" {
                agent::serve(&run, goal, out)?;
            } else {
                launch(&binary()?, &run, out, script.as_deref())?;
            }
        }
        [cmd, dir] if cmd == "replay" => {
            let dir = Path::new(dir);
            let run = Run::load(dir)?;
            run.validate()?;
            let script = report::script(dir)?;
            let replay = launch(&binary()?, &run, None, Some(&script))?;
            report::show(&replay, false)?;
        }
        [cmd, opt, dirs @ ..] if cmd == "report" && opt == "--summary" && !dirs.is_empty() => {
            for dir in dirs {
                report::show(Path::new(dir), true)?;
            }
        }
        [cmd, dirs @ ..] if cmd == "report" && !dirs.is_empty() => {
            for dir in dirs {
                report::show(Path::new(dir), false)?;
            }
        }
        [cmd] if cmd == "smoke" => smoke()?,
        _ => return Err(HELP.into()),
    }
    Ok(())
}

/// Get the exact test executable, even in worktrees sharing a target dir.
/// Run it directly so the interactive process owns stdin and has its own HOME.
fn binary() -> Result<PathBuf> {
    if !cfg!(target_os = "linux") {
        return Err("the Longhand headless renderer requires Linux".into());
    }
    let output = Command::new(env::var_os("CARGO").unwrap_or("cargo".into()))
        .current_dir(workspace_root())
        .args([
            "nextest",
            "list",
            "--list-type",
            "binaries-only",
            "--message-format",
            "json",
            "-p",
            "longhand",
            "--bin",
            "longhand",
        ])
        .stderr(Stdio::inherit())
        .output()?;
    if !output.status.success() {
        return Err("could not build Longhand through nextest".into());
    }
    let json: serde_json::Value = serde_json::from_slice(&output.stdout)?;
    Ok(json
        .pointer("/rust-binaries/longhand::bin~1longhand/binary-path")
        .and_then(|v| v.as_str())
        .ok_or("missing longhand test executable")?
        .into())
}

fn folder(out: Option<&Path>) -> Result<PathBuf> {
    let dir = match out {
        Some(dir) => {
            fs::create_dir(dir)?;
            dir.to_owned()
        }
        None => tempfile::Builder::new().prefix("longhand-ux-").tempdir()?.keep(),
    };
    Ok(dir.canonicalize()?)
}

fn prepare(dir: &Path, run: &Run, goal: &Goal) -> Result<Option<PathBuf>> {
    fs::write(dir.join("run.json"), serde_json::to_vec_pretty(run)?)?;
    for name in ["frames", "home", "data", "state", "cache", "config/longhand"] {
        fs::create_dir_all(dir.join(name))?;
    }
    let config = format!(
        "[keymap]\npreset = {:?}\n[theme]\nname = \"Longhand Light\"\n",
        run.preset()
    );
    fs::write(dir.join("config/longhand/config.toml"), config)?;
    let project = match goal.start {
        Start::Welcome => None,
        Start::Blank => Some(new_project(&dir.join("book"))?),
        Start::Harbour => Some(sample_project(&dir.join("book"))?),
    };
    report::baseline(dir)?;
    Ok(project)
}

fn driver(binary: &Path, dir: &Path, run: &Run, goal: &Goal) -> Result<Command> {
    let project = prepare(dir, run, goal)?;
    let mut cmd = Command::new(binary);
    for (key, _) in env::vars_os() {
        if key.to_string_lossy().starts_with("LONGHAND_") {
            cmd.env_remove(key);
        }
    }
    cmd.current_dir(dir)
        .args(["--exact", "--ignored", "--nocapture", "headless::walkthrough::run"])
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .env_remove("DBUS_SESSION_BUS_ADDRESS")
        .env("HOME", dir.join("home"))
        .env("XDG_CONFIG_HOME", dir.join("config"))
        .env("XDG_STATE_HOME", dir.join("state"))
        .env("XDG_DATA_HOME", dir.join("data"))
        .env("XDG_CACHE_HOME", dir.join("cache"))
        .env("LONGHAND_UX", dir)
        .env("LONGHAND_UX_PROFILE", &run.profile)
        .env("LONGHAND_SHOT_WIDTH", run.size.0.to_string())
        .env("LONGHAND_SHOT_HEIGHT", run.size.1.to_string());
    if let Some(project) = project {
        cmd.env("LONGHAND_SHOT_PROJECT", project);
    }
    Ok(cmd)
}

fn brief(run: &Run, goal: &Goal) -> String {
    let controls = if run.profile == "mouse" {
        "click X Y | right-click X Y | move X Y | press X Y | release X Y | scroll X Y LINES (negative down)"
    } else {
        "key KEY [KEY ...] | text LITERAL TEXT   (key names such as ctrl-a, shift-tab, enter)"
    };
    format!("{}\n{}\nProfile: {}\n{controls}", goal.prompt, RULES, run.profile)
}

fn launch(binary: &Path, run: &Run, out: Option<&Path>, script: Option<&str>) -> Result<PathBuf> {
    let goal = run.validate()?;
    let dir = folder(out)?;
    println!("Run {}", dir.display());
    let mut cmd = driver(binary, &dir, run, goal)?;
    if let Some(script) = script {
        let path = dir.join("input.txt");
        fs::write(&path, script)?;
        cmd.env("LONGHAND_UX_SCRIPT", "1").stdin(fs::File::open(path)?);
    }
    println!("{}", brief(run, goal));
    if !cmd.status()?.success() || !dir.join("trace.jsonl").is_file() {
        return Err(format!("walkthrough failed in {}", dir.display()).into());
    }
    report::finish(&dir)?;
    println!("Run saved in {}", dir.display());
    Ok(dir)
}

/// Known routes exercise the transport and observer. Keep these away from blind testers.
fn smoke() -> Result<()> {
    let binary = binary()?;
    let mut failed = Vec::new();
    for profile in PROFILES {
        let script = match profile {
            "mouse" => "right-click 106 258\nclick 167 275\nclick 1236 47\ndone",
            "standard" => "key ctrl-shift-p\ntext split\nkey enter\ntext lantern\nkey enter\nkey ctrl-w\ndone",
            "vim" => "key ctrl-w v\nkey down down enter\nkey ctrl-w q\ndone",
            "helix" => "key :\ntext split\nkey enter\ntext lantern\nkey enter\nkey ctrl-w q\ndone",
            _ => unreachable!("the four profiles above"),
        };
        let dir = launch(&binary, &Run::new(profile, "compare"), None, Some(script))?;
        if !report::show(&dir, false)? {
            failed.push(profile);
        }
    }
    if !failed.is_empty() {
        return Err(format!("comparison failed for {failed:?}").into());
    }
    Ok(())
}
