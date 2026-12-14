//! Development tools for Longhand, run as `cargo xtask <command>`.
//!
//! - `shot`: launch the app on a project, open one item per run, and
//!   screenshot the window. See `.claude/skills/run-longhand/SKILL.md`.

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::time::Duration;
use std::{env, fs, thread};

use longhand_core::Project;

type Result<T, E = Box<dyn std::error::Error>> = std::result::Result<T, E>;

/// Binder id prefixes `shot` accepts.
const ITEM_KINDS: &[&str] = &["scene:", "entity:", "type:", "event:", "fact:", "thread:", "calendar:", "view:"];

const USAGE: &str = "\
cargo xtask <command>

Commands:
  shot [OPTIONS] [ITEM...]   Launch Longhand on each ITEM in turn and screenshot the window.
                             ITEM is a binder id: scene:<id>, entity:<id>, type:<id>,
                             event:<id>, fact:<id>, thread:<id>, calendar:<id>, or
                             view:timeline, view:knowledge, view:threads
                             (default scene:untitled-scene). Prints each PNG's path.
      --out DIR              Where screenshots go (default: a new temp dir)
      --project DIR          An existing project (default: a fresh copy of the sample)
      --view VIEW            source | preview | rendered (default source)
      --wait SECONDS         How long the window gets before the shot (default 4)
      --annotation ID        In a scene, show this annotation with its hover card
                             (sets LONGHAND_SHOW_ANNOTATION for the app)
      --keys KEYS            Press these keys a second after opening (and after
                             --annotation): keystrokes separated by spaces, text in
                             double quotes, \\n in it for Enter; e.g. to show the
                             comment dialog: 'ctrl-alt-m \"Two\\nlines\"'
                             (sets LONGHAND_KEYS for the app)
      --panel TAB            Show the bottom panel at a tab: review or diagnostics
      --collapse KEYS        Inspector sections to start collapsed, comma-separated
                             (scene, facts, mentions, ambiguous, annotations, orphaned,
                             closed; +key expands one), to show those below
      --external PATH=FILE   Two seconds after opening, write FILE's contents to PATH
                             (relative to the project) as an agent would (temp file,
                             then rename), to see the app follow a change from
                             outside; may be repeated
      --view-state KEY=VALUE For a view: item, a mode to open it in, as UI state
                             keeps it (e.g. order=both, lanes=pov for the timeline);
                             may be repeated
  help                       Show this.
";

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let result = match args.first().map(String::as_str) {
        Some("shot") => ShotArgs::parse(&args[1..]).and_then(shot),
        Some("help" | "-h" | "--help") | None => {
            print!("{USAGE}");
            Ok(())
        }
        Some(other) => Err(format!("unknown command {other:?}\n\n{USAGE}").into()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("xtask: {e}");
            ExitCode::FAILURE
        }
    }
}

// ---- shot ---------------------------------------------------------------

#[derive(Debug, PartialEq)]
struct ShotArgs {
    items: Vec<String>,
    out: Option<PathBuf>,
    project: Option<PathBuf>,
    view: String,
    wait: Duration,
    /// An annotation to show, with its card.
    annotation: Option<String>,
    /// Inspector sections to collapse (or, with `+`, expand).
    collapse: Option<String>,
    /// Keys to press once the window is up.
    keys: Option<String>,
    /// Files to write into the project while the app runs: (path in the
    /// project, file whose contents to write).
    external: Vec<(PathBuf, PathBuf)>,
    /// The bottom panel's tab, to show it.
    panel: Option<String>,
    /// A story view's modes, as its UI state keeps them.
    view_state: Vec<(String, String)>,
}

/// How long after opening `--external` writes happen.
const EXTERNAL_AFTER: Duration = Duration::from_secs(2);

impl ShotArgs {
    fn parse(args: &[String]) -> Result<Self> {
        let mut parsed = Self {
            items: Vec::new(),
            out: None,
            project: None,
            view: "source".into(),
            wait: Duration::from_secs(4),
            annotation: None,
            collapse: None,
            keys: None,
            external: Vec::new(),
            panel: None,
            view_state: Vec::new(),
        };
        let mut args = args.iter();
        while let Some(arg) = args.next() {
            let mut value = |name: &str| args.next().cloned().ok_or_else(|| format!("{name} needs a value"));
            match arg.as_str() {
                "--out" => parsed.out = Some(value("--out")?.into()),
                "--project" => parsed.project = Some(value("--project")?.into()),
                "--annotation" => parsed.annotation = Some(value("--annotation")?),
                "--collapse" => parsed.collapse = Some(value("--collapse")?),
                "--keys" => parsed.keys = Some(value("--keys")?),
                "--external" => {
                    let spec = value("--external")?;
                    let (path, file) = spec.split_once('=').ok_or("--external takes PATH=FILE")?;
                    parsed.external.push((path.into(), file.into()));
                }
                "--view-state" => {
                    let spec = value("--view-state")?;
                    let (key, value) = spec.split_once('=').ok_or("--view-state takes KEY=VALUE")?;
                    parsed.view_state.push((key.into(), value.into()));
                }
                "--panel" => {
                    let tab = value("--panel")?;
                    if !["review", "diagnostics"].contains(&tab.as_str()) {
                        return Err(format!("--panel must be review or diagnostics, not {tab:?}").into());
                    }
                    parsed.panel = Some(tab);
                }
                "--view" => {
                    let view = value("--view")?;
                    if !["source", "preview", "rendered"].contains(&view.as_str()) {
                        return Err(format!("--view must be source, preview or rendered, not {view:?}").into());
                    }
                    parsed.view = view;
                }
                "--wait" => {
                    let seconds: f64 = value("--wait")?.parse().map_err(|_| "--wait takes a number of seconds")?;
                    parsed.wait = Duration::from_secs_f64(seconds.max(0.));
                }
                flag if flag.starts_with("--") => return Err(format!("unknown option {flag}").into()),
                item => {
                    if !ITEM_KINDS.iter().any(|p| item.starts_with(p)) {
                        return Err(format!("{item:?} isn't a binder id (scene:<id>, entity:<id>, view:timeline, …)").into());
                    }
                    parsed.items.push(item.to_owned());
                }
            }
        }
        if parsed.items.is_empty() {
            parsed.items.push("scene:untitled-scene".into());
        }
        Ok(parsed)
    }
}

/// Nothing can type or click into a window on KDE Wayland here, so each run
/// starts the app on the item to look at: Longhand reopens what its UI state
/// says was open, and the state lives in a private `XDG_STATE_HOME`, so the
/// writer's own is never touched.
fn shot(args: ShotArgs) -> Result<()> {
    which("spectacle").ok_or("spectacle (KDE) is needed for screenshots")?;
    let root = workspace_root();
    let out = match args.out {
        Some(out) => out,
        None => env::temp_dir().join(format!("longhand-shot-{}", std::process::id())),
    };
    fs::create_dir_all(&out)?;
    let out = out.canonicalize()?;

    let status = Command::new(env::var_os("CARGO").unwrap_or("cargo".into()))
        .args(["build", "--quiet", "--package", "longhand"])
        .current_dir(&root)
        .status()?;
    if !status.success() {
        return Err("building longhand failed".into());
    }
    let target = env::var_os("CARGO_TARGET_DIR").map_or_else(|| root.join("target"), PathBuf::from);
    let app = target.join("debug/longhand");

    let project = match args.project {
        Some(dir) => dir.canonicalize()?,
        None => sample_project(&out.join("Harbour"))?,
    };
    let uuid = Project::open(&project)?.manifest.id;
    let state = out.join("state");
    let ui = state.join("longhand").join(uuid.to_string()).join("ui.toml");
    fs::create_dir_all(ui.parent().expect("has a parent"))?;
    let log = out.join("app.log");

    for item in &args.items {
        fs::write(&ui, with_view_state(&ui_state(item, &args.view, args.panel.as_deref()), item, &args.view_state))?;
        let mut command = Command::new(&app);
        if let Some(id) = &args.annotation {
            command.env("LONGHAND_SHOW_ANNOTATION", id);
        }
        if let Some(keys) = &args.collapse {
            command.env("LONGHAND_INSPECTOR_COLLAPSE", keys);
        }
        if let Some(keys) = &args.keys {
            command.env("LONGHAND_KEYS", keys);
        }
        let mut child = command
            .arg(&project)
            .env("XDG_STATE_HOME", &state)
            .stdout(fs::File::create(&log)?)
            .stderr(Stdio::from(fs::File::options().append(true).open(&log)?))
            .spawn()?;
        if args.external.is_empty() {
            thread::sleep(args.wait);
        } else {
            thread::sleep(EXTERNAL_AFTER);
            for (path, file) in &args.external {
                write_external(&project.join(path), &fs::read(file)?)?;
            }
            thread::sleep(args.wait.saturating_sub(EXTERNAL_AFTER).max(Duration::from_secs(1)));
        }
        if let Some(status) = child.try_wait()? {
            let log_text = fs::read_to_string(&log).unwrap_or_default();
            return Err(format!("longhand exited early ({status}); {}:\n{log_text}", log.display()).into());
        }
        let mut name = match &args.annotation {
            Some(id) => format!("{}-{id}", item.replace(':', "-")),
            None => item.replace(':', "-"),
        };
        if let Some(tab) = &args.panel {
            name.push_str(&format!("-{tab}"));
        }
        if args.keys.is_some() {
            name.push_str("-keys");
        }
        let png = out.join(format!("{name}.png"));
        // The new window has focus; -a takes the active window.
        let shot = Command::new("spectacle").args(["-b", "-n", "-a", "-o"]).arg(&png).status();
        child.kill()?;
        child.wait()?;
        if !shot?.success() {
            return Err("spectacle failed".into());
        }
        println!("{}", png.display());
    }
    eprintln!("project: {}", project.display());
    Ok(())
}

/// A fresh project with the current default types, plus the sample bible,
/// scenes and story records from `crates/xtask/sample`.
fn sample_project(dir: &Path) -> Result<PathBuf> {
    if dir.exists() {
        fs::remove_dir_all(dir)?;
    }
    let project = Project::create(dir, "Harbour")?;
    copy_dir(&Path::new(env!("CARGO_MANIFEST_DIR")).join("sample"), project.root())?;
    // The sample's prose is British ("harbourmaster", "quarrelled").
    let manifest = project.root().join(longhand_core::manifest::MANIFEST_FILE);
    let mut table: toml::Table = fs::read_to_string(&manifest)?.parse()?;
    table.insert("language".into(), toml::Table::from_iter([("dialect".to_owned(), "british".into())]).into());
    // Dates are in the sample's own calendar (timeline/calendars/calder.toml).
    table.insert("timeline".into(), toml::Table::from_iter([("calendar".to_owned(), "calder".into())]).into());
    fs::write(&manifest, toml::to_string(&table)?)?;
    Ok(project.root().canonicalize()?)
}

/// The UI state file that makes Longhand open `item` (and the bottom panel
/// at `panel`).
fn ui_state(item: &str, view: &str, panel: Option<&str>) -> String {
    let mut table = toml::Table::new();
    table.insert("item".into(), item.into());
    table.insert("cursor".into(), 0.into());
    table.insert("view".into(), view.into());
    table.insert("hide_binder".into(), false.into());
    table.insert("hide_inspector".into(), false.into());
    if let Some(tab) = panel {
        table.insert("show_bottom_panel".into(), true.into());
        table.insert("bottom_tab".into(), tab.into());
    }
    toml::to_string(&table).expect("plain values serialize")
}

/// UI state with a story view's modes (`[views.timeline]`), for a `view:`
/// item.
fn with_view_state(ui: &str, item: &str, modes: &[(String, String)]) -> String {
    let Some(view) = item.strip_prefix("view:").filter(|_| !modes.is_empty()) else { return ui.to_owned() };
    let mut table: toml::Table = toml::from_str(ui).expect("ui_state writes TOML");
    let state: toml::Table = modes.iter().map(|(k, v)| (k.clone(), toml::Value::from(v.as_str()))).collect();
    let views = table.entry("views").or_insert_with(|| toml::Table::new().into());
    if let Some(views) = views.as_table_mut() {
        views.insert(view.into(), state.into());
    }
    toml::to_string(&table).expect("plain values serialize")
}

/// Write a file into the project as an agent does: a temp file, then a rename.
fn write_external(path: &Path, contents: &[u8]) -> Result<()> {
    fs::create_dir_all(path.parent().ok_or("a path in the project")?)?;
    let name = path.file_name().ok_or("a file name")?.to_string_lossy();
    let tmp = path.with_file_name(format!(".{name}.xtask.tmp"));
    fs::write(&tmp, contents)?;
    fs::rename(&tmp, path)?;
    Ok(())
}

fn copy_dir(from: &Path, to: &Path) -> Result<()> {
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            fs::create_dir_all(&target)?;
            copy_dir(&entry.path(), &target)?;
        } else {
            fs::copy(entry.path(), &target)?;
        }
    }
    Ok(())
}

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).ancestors().nth(2).expect("crates/xtask is two levels down").to_path_buf()
}

fn which(program: &str) -> Option<PathBuf> {
    env::split_paths(&env::var_os("PATH")?).map(|dir| dir.join(program)).find(|p| p.is_file())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn parses_shot_arguments() {
        let parsed = ShotArgs::parse(&args(&["entity:mara-voss", "--view", "preview", "--wait", "1.5", "type:faction"]))
            .unwrap();
        assert_eq!(parsed.items, vec!["entity:mara-voss", "type:faction"]);
        assert_eq!(parsed.view, "preview");
        assert_eq!(parsed.wait, Duration::from_millis(1500));
        assert_eq!(ShotArgs::parse(&[]).unwrap().items, vec!["scene:untitled-scene"]);
        assert!(ShotArgs::parse(&args(&["mara-voss"])).is_err());
        assert!(ShotArgs::parse(&args(&["--view", "fancy"])).is_err());
        assert!(ShotArgs::parse(&args(&["--out"])).is_err());
        let parsed = ShotArgs::parse(&args(&["--annotation", "c1a7f3", "--keys", "ctrl-alt-m"])).unwrap();
        assert_eq!(parsed.annotation.as_deref(), Some("c1a7f3"));
        assert_eq!(parsed.keys.as_deref(), Some("ctrl-alt-m"));
        let parsed = ShotArgs::parse(&args(&["--external", "bible/x.md=/tmp/x.md"])).unwrap();
        assert_eq!(parsed.external, vec![(PathBuf::from("bible/x.md"), PathBuf::from("/tmp/x.md"))]);
        assert!(ShotArgs::parse(&args(&["--external", "bible/x.md"])).is_err());
        assert_eq!(ShotArgs::parse(&args(&["--panel", "review"])).unwrap().panel.as_deref(), Some("review"));
        assert!(ShotArgs::parse(&args(&["--panel", "history"])).is_err());
    }

    #[test]
    fn the_sample_project_opens_cleanly() {
        let dir = tempfile::tempdir().unwrap();
        let root = sample_project(&dir.path().join("Harbour")).unwrap();
        let project = Project::open(&root).unwrap();
        assert!(project.problems.is_empty(), "{:?}", project.problems);
        let mara = longhand_core::Slug::new("mara-voss").unwrap();
        assert!(project.entity(&mara).is_some());
        let scene = longhand_core::Slug::new("untitled-scene").unwrap();
        assert!(!project.mentions().entities_in(&scene).is_empty(), "the scene mentions the bible");
        assert_eq!(project.linker().ambiguous().len(), 1, "“Hale” is ambiguous");
        // Annotations: all placed but one orphan; the no-link is on the
        // second “Hale”, not Tobin's.
        let notes = project.annotations(&scene);
        let orphans: Vec<_> = notes.orphans().map(|a| a.id.as_str()).collect();
        assert_eq!(orphans, vec!["o5f312"]);
        let prose = project.scene(&scene).unwrap().prose();
        let no_link = notes.range("n4e877").unwrap();
        assert!(prose[no_link.start..].starts_with("Hale said"), "{no_link:?}");
        // Proposals: an entity and a type, both still current.
        let (proposals, problems) = project.proposals();
        assert!(problems.is_empty(), "{problems:?}");
        assert_eq!(proposals.len(), 2);
        for proposal in &proposals {
            assert_eq!(project.proposal_state(proposal), longhand_core::proposal::ProposalState::Current, "{}", proposal.id);
        }
        // Story records: all loaded, in the sample's calendar, and only the
        // two whose hashes are deliberately wrong are stale.
        use longhand_core::story::{Event, Fact, RecordRef, Thread};
        assert_eq!(project.records::<Event>().len(), 8);
        assert_eq!(project.records::<Fact>().len(), 2);
        assert_eq!(project.records::<Thread>().len(), 2);
        assert_eq!(project.calendars().default_id().as_str(), "calder");
        let timeline = project.timeline();
        assert!(timeline.unresolved.is_empty(), "{:?}", timeline.unresolved);
        let stale: Vec<RecordRef> = project.stale_records().into_iter().map(|s| s.record).collect();
        let slug = |s: &str| longhand_core::Slug::new(s).unwrap();
        assert_eq!(stale, [RecordRef::Event(slug("mara-arrives")), RecordRef::Fact(slug("tobin-owes-the-guild"))]);
    }

    #[test]
    fn ui_state_names_the_item() {
        let table: toml::Table = toml::from_str(&ui_state("type:faction", "rendered", None)).unwrap();
        assert_eq!(table["item"].as_str(), Some("type:faction"));
        assert_eq!(table["view"].as_str(), Some("rendered"));
        assert!(!table.contains_key("show_bottom_panel"));
        let table: toml::Table = toml::from_str(&ui_state("scene:a", "source", Some("review"))).unwrap();
        assert_eq!((table["show_bottom_panel"].as_bool(), table["bottom_tab"].as_str()), (Some(true), Some("review")));
        let modes = [("order".to_owned(), "both".to_owned())];
        let ui = with_view_state(&ui_state("view:timeline", "source", None), "view:timeline", &modes);
        let table: toml::Table = toml::from_str(&ui).unwrap();
        assert_eq!(table["views"]["timeline"]["order"].as_str(), Some("both"));
        assert_eq!(with_view_state("item = \"scene:a\"\n", "scene:a", &modes), "item = \"scene:a\"\n");
    }
}
