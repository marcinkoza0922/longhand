//! Development tools for Longhand, run as `cargo xtask <command>`.
//!
//! - `shot`: launch the app on a project, open one item per run, and
//!   screenshot the window. See `.claude/skills/run-longhand/SKILL.md`.
//! - `export <format>`: export the sample project headlessly ([`export`]).
//! - `themes update`: refresh the bundled theme snapshots ([`themes`]).
//! - `lint`: check the size and structure rules of `AGENTS.md` ([`lint`]).

mod export;
mod import;
mod lint;
mod themes;

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::time::Duration;
use std::{env, fs, thread};

use longhand_core::Project;

type Result<T, E = Box<dyn std::error::Error>> = std::result::Result<T, E>;

/// Binder id prefixes `shot` accepts.
const ITEM_KINDS: &[&str] =
    &["scene:", "entity:", "type:", "event:", "fact:", "thread:", "calendar:", "view:", "manual:"];

const USAGE: &str = "\
cargo xtask <command>

Commands:
  shot [OPTIONS] [ITEM...]   Launch Longhand on each ITEM in turn and screenshot the window.
                             ITEM is a binder id: scene:<id>, entity:<id>, type:<id>,
                             event:<id>, fact:<id>, thread:<id>, calendar:<id>, or
                             view:timeline, view:knowledge, view:threads, view:progress, or
                             manual:<chapter>[#<section>] for the manual there
                             (manual:keyboard.md#pickers; manual: alone for its start)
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
      --config FILE          Start with FILE as config.toml, in a private
                             XDG_CONFIG_HOME (default: the writer's own config)
      --panel TAB            Show the bottom panel at a tab: review or diagnostics
      --theme NAME           Use this color theme (set through a private XDG_CONFIG_HOME,
                             so your own config isn't read; with --config, set in a copy
                             of it); may be repeated: one shot per theme and item
      --hide-panels          Start with the binder and the inspector hidden
      --export FORMAT        Open the Export dialog (Ctrl+Shift+X, before any --keys) with
                             FORMAT chosen: docx, odt, epub, pdf or md; pdf:manuscript
                             for a PDF in the manuscript layout
      --import SOURCE        Start an import without the file dialog (sets LONGHAND_IMPORT):
                             a .scriv folder shows the Scrivener preview on the welcome
                             screen (crates/longhand-core/tests/fixtures/scrivener/
                             Harbour.scriv); a .docx, .md or .txt file opens the split
                             view in the project; sample-md or sample-docx, a generated
                             eight-chapter manuscript
      --pass ID              Start with this revision pass active (the sample has
                             `trim` and `dialogue`)
      --view-state KEY=VALUE For a view:… item, what the view remembers in UI state
                             (a TOML value, or else a string), e.g. the thread
                             graph's `event=mara-arrives` or the timeline's
                             `order=both`; may be repeated
      --collapse KEYS        Inspector sections to start collapsed, comma-separated
                             (scene, facts, mentions, ambiguous, annotations, orphaned,
                             closed; +key expands one), to show those below
      --external PATH=FILE   Two seconds after opening, write FILE's contents to PATH
                             (relative to the project) as an agent would (temp file,
                             then rename), to see the app follow a change from
                             outside; may be repeated
  export FORMAT [OPTIONS]    Export the sample project headlessly, through the same functions
                             as the app's Export dialog, and print the file's path. FORMAT is
                             docx, odt, epub, pdf or md. Manuscripts get a sample contact block.
      --out DIR              Where the file goes (default: a new temp dir)
      --project DIR          An existing project (default: a fresh copy of the sample)
      --layout LAYOUT        A PDF's layout: book or manuscript (default book)
      --trim TRIM            A book PDF's page: digest (5.5 x 8.5 in) or a5 (default digest)
      --page PAGE            A manuscript's paper: letter or a4 (default letter)
      --font FONT            A manuscript's font: times or courier (default times)
      --include STATUS       The lowest status exported: all, idea, outline, draft, revised
                             or final (default: the project's [export] include, else all)
  themes update              Refresh the theme snapshots in crates/longhand-theme/upstream/
                             from Helix, kitty-themes and the iTerm2-Color-Schemes release
                             Ghostty pins; rewrite SOURCES.toml and EXCLUDED.md. Needs git
                             and the network.
  lint [--warnings-as-errors]
                             Check the size and structure rules of AGENTS.md: .rs files at
                             most 500 lines and starting with a //! doc; docs at most 3,000
                             words (warning over 2,000); a README.md indexing every directory
                             under docs/; relative links, #anchors and docs/….md mentions that
                             resolve. Exceptions: crates/xtask/lint-allow.toml. Prints
                             path:line: problems and fails on errors.
  help                       Show this.
";

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let result = match args.first().map(String::as_str) {
        Some("shot") => ShotArgs::parse(&args[1..]).and_then(shot),
        Some("export") => export::ExportArgs::parse(&args[1..]).and_then(export::run),
        Some("themes") => themes::run(&args[1..]),
        Some("lint") => lint::run(&args[1..]),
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
    /// A config.toml to start with, instead of the writer's.
    config: Option<PathBuf>,
    /// Files to write into the project while the app runs: (path in the
    /// project, file whose contents to write).
    external: Vec<(PathBuf, PathBuf)>,
    /// The bottom panel's tab, to show it.
    panel: Option<String>,
    /// Start with the binder and the inspector hidden.
    hide_panels: bool,
    /// What a story view remembers: (key, TOML value).
    view_state: Vec<(String, String)>,
    /// The active revision pass.
    pass: Option<String>,
    /// Open the Export dialog with this format (and PDF layout) chosen.
    export: Option<(String, Option<String>)>,
    /// Color themes to shoot each item in.
    themes: Vec<String>,
    /// What to import: a `.scriv`, a manuscript, `sample-md` or `sample-docx`.
    import: Option<String>,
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
            config: None,
            external: Vec::new(),
            panel: None,
            hide_panels: false,
            view_state: Vec::new(),
            pass: None,
            export: None,
            themes: Vec::new(),
            import: None,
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
                "--config" => parsed.config = Some(value("--config")?.into()),
                "--hide-panels" => parsed.hide_panels = true,
                "--pass" => parsed.pass = Some(value("--pass")?),
                "--import" => parsed.import = Some(value("--import")?),
                "--export" => {
                    let spec = value("--export")?;
                    let (format, layout) = match spec.split_once(':') {
                        Some((format, layout)) => (format.to_owned(), Some(layout.to_owned())),
                        None => (spec, None),
                    };
                    if !["docx", "odt", "epub", "pdf", "md"].contains(&format.as_str()) {
                        return Err(format!("--export takes docx, odt, epub, pdf or md, not {format:?}").into());
                    }
                    if !matches!(layout.as_deref(), None | Some("book" | "manuscript")) {
                        return Err("--export pdf: takes book or manuscript".into());
                    }
                    parsed.export = Some((format, layout));
                }
                "--theme" => parsed.themes.push(value("--theme")?),
                "--view-state" => {
                    let spec = value("--view-state")?;
                    let (key, value) = spec.split_once('=').ok_or("--view-state takes KEY=VALUE")?;
                    parsed.view_state.push((key.into(), value.into()));
                }
                "--external" => {
                    let spec = value("--external")?;
                    let (path, file) = spec.split_once('=').ok_or("--external takes PATH=FILE")?;
                    parsed.external.push((path.into(), file.into()));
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
    // With --config, a private XDG_CONFIG_HOME holding it, so the writer's
    // own config is neither read nor written (settings saved from the app).
    let config_home = match &args.config {
        Some(file) => {
            let home = out.join("config");
            fs::create_dir_all(home.join("longhand"))?;
            fs::copy(file, home.join("longhand/config.toml"))?;
            Some(home)
        }
        None => None,
    };

    // An import: a Scrivener project's preview is on the welcome screen.
    let import = args.import.as_deref().map(|spec| import::source(spec, &out)).transpose()?;
    let welcome = import.as_deref().is_some_and(import::is_scrivener);

    // With themes: each in a config directory of its own.
    let themes: Vec<Option<&String>> =
        if args.themes.is_empty() { vec![None] } else { args.themes.iter().map(Some).collect() };
    for (item, theme) in args.items.iter().flat_map(|i| themes.iter().map(move |t| (i, *t))) {
        let ui_text = ui_state(item, &args.view, args.panel.as_deref());
        let mut ui_text = with_layout(&ui_text, item, args.hide_panels, &args.view_state);
        if let Some(pass) = &args.pass {
            let mut table: toml::Table = ui_text.parse()?;
            table.insert("revision_pass".into(), pass.as_str().into());
            ui_text = toml::to_string(&table)?;
        }
        if let Some((format, layout)) = &args.export {
            let mut table: toml::Table = ui_text.parse()?;
            let mut export = toml::Table::from_iter([("format".to_owned(), format.as_str().into())]);
            if let Some(layout) = layout {
                export.insert("pdf_layout".into(), layout.as_str().into());
            }
            table.insert("export".into(), export.into());
            ui_text = toml::to_string(&table)?;
        }
        fs::write(&ui, ui_text)?;
        let mut command = Command::new(&app);
        if let Some(id) = &args.annotation {
            command.env("LONGHAND_SHOW_ANNOTATION", id);
        }
        if let Some(keys) = &args.collapse {
            command.env("LONGHAND_INSPECTOR_COLLAPSE", keys);
        }
        let keys = match (&args.export, &args.keys) {
            (Some(_), Some(keys)) => Some(format!("ctrl-shift-x {keys}")),
            (Some(_), None) => Some("ctrl-shift-x".to_owned()),
            (None, keys) => keys.clone(),
        };
        if let Some(keys) = &keys {
            command.env("LONGHAND_KEYS", keys);
        }
        if let Some(path) = &import {
            command.env("LONGHAND_IMPORT", path);
        }
        if !welcome {
            command.arg(&project);
        }
        if let Some(theme) = theme {
            // The --config file, if any, with the theme set in it.
            let config = out.join("config-themes").join(theme_slug(theme));
            fs::create_dir_all(config.join("longhand"))?;
            let mut table: toml::Table = match &args.config {
                Some(file) => fs::read_to_string(file)?.parse()?,
                None => toml::Table::new(),
            };
            let section = table.entry("theme").or_insert_with(|| toml::Table::new().into());
            let Some(section) = section.as_table_mut() else { return Err("[theme] in --config isn't a table".into()) };
            section.insert("name".into(), theme.as_str().into());
            fs::write(config.join("longhand/config.toml"), toml::to_string(&table)?)?;
            command.env("XDG_CONFIG_HOME", &config);
        } else if let Some(home) = &config_home {
            command.env("XDG_CONFIG_HOME", home);
        }
        let mut child = command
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
        let file_name = item.replace([':', '#'], "-").replace(".md", "");
        let mut name = match &args.annotation {
            Some(id) => format!("{file_name}-{id}"),
            None => file_name,
        };
        if let Some(tab) = &args.panel {
            name.push_str(&format!("-{tab}"));
        }
        if let Some((format, layout)) = &args.export {
            name.push_str(&format!("-export-{format}"));
            if let Some(layout) = layout {
                name.push_str(&format!("-{layout}"));
            }
        }
        if let Some(path) = &import {
            let stem = path.file_stem().map(|s| s.to_string_lossy().to_lowercase()).unwrap_or_default();
            let kind = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
            name = format!("import-{stem}-{kind}");
        }
        if args.keys.is_some() {
            name.push_str("-keys");
        }
        if let Some(theme) = theme {
            name.push_str(&format!("-{}", theme_slug(theme)));
        }
        let png = out.join(format!("{name}.png"));
        fs::remove_file(&png).ok();
        // Other apps (another Longhand) may have taken focus meanwhile: bring
        // this one's window to the front, and give it time to draw.
        if activate_window(child.id(), &out) {
            thread::sleep(Duration::from_millis(800));
        }
        // -a takes the active window. Spectacle is one instance per
        // session: while another shot is being taken, it may report success
        // and write nothing, so check and try again.
        let mut shot = Ok(());
        for attempt in 0..4 {
            if attempt > 0 {
                thread::sleep(Duration::from_secs(2));
                activate_window(child.id(), &out);
                thread::sleep(Duration::from_millis(500));
            }
            shot = match Command::new("spectacle").args(["-b", "-n", "-a", "-o"]).arg(&png).status() {
                Ok(status) if status.success() && png.is_file() => Ok(()),
                Ok(status) if status.success() => Err("spectacle wrote no screenshot".to_owned()),
                Ok(_) => Err("spectacle failed".to_owned()),
                Err(e) => Err(format!("spectacle: {e}")),
            };
            if shot.is_ok() {
                break;
            }
        }
        child.kill()?;
        child.wait()?;
        shot?;
        println!("{}", png.display());
    }
    eprintln!("project: {}", project.display());
    Ok(())
}

/// A theme name as part of a file name.
fn theme_slug(name: &str) -> String {
    name.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).collect()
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
    // Goals, with the deadline half a year from today.
    let today = jiff::Timestamp::now().to_zoned_datetime(jiff::tz::TimeZone::system()).date();
    let deadline = today.checked_add(jiff::Span::new().months(6))?;
    let goals = toml::Table::from_iter([
        ("words".to_owned(), toml::Value::Integer(60_000)),
        ("deadline".to_owned(), deadline.to_string().into()),
        ("daily".to_owned(), toml::Value::Integer(600)),
        ("session".to_owned(), toml::Value::Integer(500)),
    ]);
    table.insert("goals".into(), goals.into());
    // Two revision passes; Arrival has marks of both.
    let pass = |id: &str, name: &str, color: &str| {
        toml::Value::from(toml::Table::from_iter([
            ("id".to_owned(), id.into()),
            ("name".to_owned(), name.into()),
            ("color".to_owned(), color.into()),
        ]))
    };
    let passes = vec![pass("trim", "Pass 1 – trim", "thread-1"), pass("dialogue", "Pass 2 – dialogue", "thread-3")];
    table.insert("revision".into(), toml::Table::from_iter([("passes".to_owned(), passes.into())]).into());
    fs::write(&manifest, toml::to_string(&table)?)?;
    shift_sessions(project.root(), today)?;
    Ok(project.root().canonicalize()?)
}

/// Move the sample's writing sessions by whole days, so the last one is
/// today and Progress has a current month to show.
fn shift_sessions(root: &Path, today: jiff::civil::Date) -> Result<()> {
    use longhand_core::stats;
    let tz = jiff::tz::TimeZone::system();
    let (mut sessions, problems) = stats::read(root)?;
    if let Some(problem) = problems.first() {
        return Err(format!("{}: {}", problem.path.display(), problem.message).into());
    }
    let Some(last) = sessions.iter().map(|s| stats::local_date(s.start, &tz)).max() else { return Ok(()) };
    let shift = jiff::SignedDuration::from_hours(24 * stats::days_between(last, today));
    let mut text = String::new();
    for session in &mut sessions {
        session.start = session.start.checked_add(shift)?;
        session.end = session.end.checked_add(shift)?;
        text.push_str(&session.to_line());
        text.push('\n');
    }
    fs::write(stats::sessions_path(root), text)?;
    Ok(())
}

/// The UI state file that makes Longhand open `item` (and the bottom panel
/// at `panel`).
fn ui_state(item: &str, view: &str, panel: Option<&str>) -> String {
    let mut table = toml::Table::new();
    match item.strip_prefix("manual:") {
        // The manual is one binder id; where it is open is the view's state.
        Some(location) => {
            table.insert("item".into(), "manual:".into());
            if !location.is_empty() {
                let manual = toml::Table::from_iter([("location".to_owned(), toml::Value::from(location))]);
                table.insert("views".into(), toml::Table::from_iter([("manual".to_owned(), manual.into())]).into());
            }
        }
        None => {
            table.insert("item".into(), item.into());
        }
    }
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

/// Make the window of process `pid` the active one, through a KWin script
/// (KDE Plasma 6). Whether it ran.
fn activate_window(pid: u32, out: &Path) -> bool {
    let Some(qdbus) = which("qdbus") else { return false };
    let script = out.join("activate-window.js");
    let window = format!("for (const w of workspace.windowList()) if (w.pid === {pid})");
    let source = format!("{window} {{ w.keepAbove = true; workspace.activeWindow = w; }}");
    if fs::write(&script, source).is_err() {
        return false;
    }
    let name = format!("longhand-shot-{pid}");
    let kwin = |path: &str, method: &str, args: &[&str]| {
        let mut command = Command::new(&qdbus);
        let output = command.args(["org.kde.KWin", path, method]).args(args).stderr(Stdio::null()).output();
        output.ok().filter(|o| o.status.success()).map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
    };
    let scripting = "org.kde.kwin.Scripting";
    let id = kwin("/Scripting", &format!("{scripting}.loadScript"), &[&script.to_string_lossy(), &name]);
    let id = id.and_then(|id| id.parse::<i64>().ok()).filter(|id| *id >= 0);
    let ran = id.is_some_and(|id| kwin(&format!("/Scripting/Script{id}"), "org.kde.kwin.Script.run", &[]).is_some());
    kwin("/Scripting", &format!("{scripting}.unloadScript"), &[&name]);
    ran
}

/// UI state with the panels hidden and what a story view remembers.
fn with_layout(state: &str, item: &str, hide_panels: bool, view_state: &[(String, String)]) -> String {
    let mut table: toml::Table = state.parse().expect("ui_state writes TOML");
    if hide_panels {
        table.insert("hide_binder".into(), true.into());
        table.insert("hide_inspector".into(), true.into());
    }
    if let (Some(view), false) = (item.strip_prefix("view:"), view_state.is_empty()) {
        let values = view_state.iter().map(|(key, value)| {
            let parsed = format!("v = {value}").parse::<toml::Table>().ok().and_then(|mut t| t.remove("v"));
            (key.clone(), parsed.unwrap_or_else(|| value.as_str().into()))
        });
        let views = toml::Table::from_iter([(view.to_owned(), toml::Value::Table(values.collect()))]);
        table.insert("views".into(), views.into());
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
        let parsed = ShotArgs::parse(&args(&["--config", "/tmp/focus.toml"])).unwrap();
        assert_eq!(parsed.config, Some(PathBuf::from("/tmp/focus.toml")));
        let parsed = ShotArgs::parse(&args(&["--external", "bible/x.md=/tmp/x.md"])).unwrap();
        assert_eq!(parsed.external, vec![(PathBuf::from("bible/x.md"), PathBuf::from("/tmp/x.md"))]);
        assert!(ShotArgs::parse(&args(&["--external", "bible/x.md"])).is_err());
        assert_eq!(ShotArgs::parse(&args(&["--panel", "review"])).unwrap().panel.as_deref(), Some("review"));
        assert!(ShotArgs::parse(&args(&["--panel", "history"])).is_err());
        let parsed = ShotArgs::parse(&args(&["--theme", "Nord", "--theme", "Longhand Dark"])).unwrap();
        assert_eq!(parsed.themes, ["Nord", "Longhand Dark"]);
        assert_eq!(theme_slug("Longhand Dark"), "longhand-dark");
        let parsed = ShotArgs::parse(&args(&["--export", "pdf:manuscript"])).unwrap();
        assert_eq!(parsed.export, Some(("pdf".into(), Some("manuscript".into()))));
        assert!(ShotArgs::parse(&args(&["--export", "rtf"])).is_err());
        assert_eq!(ShotArgs::parse(&args(&["--import", "sample-docx"])).unwrap().import.as_deref(), Some("sample-docx"));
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
        // Revision marks of two passes, one of them where text was deleted.
        let marks: Vec<_> = notes.iter().filter(|(a, _)| a.is_revision()).map(|(_, r)| r.cloned().unwrap()).collect();
        assert_eq!(marks.len(), 4);
        let empty = notes.range("v1a003").unwrap();
        assert!(empty.is_empty() && prose[empty.start..].starts_with(". She let him."), "{empty:?}");
        assert_eq!(project.revision_passes().len(), 2);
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
        // Goals, and sessions up to today.
        assert_eq!(project.manifest.goals.words, Some(60_000));
        assert!(project.manifest.goals.deadline.is_some());
        let (sessions, problems) = longhand_core::stats::read(&root).unwrap();
        assert!(problems.is_empty(), "{problems:?}");
        let tz = jiff::tz::TimeZone::system();
        let today = jiff::Timestamp::now().to_zoned_datetime(tz.clone()).date();
        let last = sessions.iter().map(|s| longhand_core::stats::local_date(s.start, &tz)).max();
        assert_eq!(last, Some(today));
    }

    #[test]
    fn ui_state_names_the_item() {
        let table: toml::Table = toml::from_str(&ui_state("type:faction", "rendered", None)).unwrap();
        assert_eq!(table["item"].as_str(), Some("type:faction"));
        let manual: toml::Table = toml::from_str(&ui_state("manual:keyboard.md#pickers", "source", None)).unwrap();
        assert_eq!(manual["item"].as_str(), Some("manual:"));
        assert_eq!(manual["views"]["manual"]["location"].as_str(), Some("keyboard.md#pickers"));
        assert_eq!(table["view"].as_str(), Some("rendered"));
        assert!(!table.contains_key("show_bottom_panel"));
        let table: toml::Table = toml::from_str(&ui_state("scene:a", "source", Some("review"))).unwrap();
        assert_eq!((table["show_bottom_panel"].as_bool(), table["bottom_tab"].as_str()), (Some(true), Some("review")));
        let modes = [("order".to_owned(), "both".to_owned())];
        let ui = with_layout(&ui_state("view:timeline", "source", None), "view:timeline", false, &modes);
        let table: toml::Table = toml::from_str(&ui).unwrap();
        assert_eq!(table["views"]["timeline"]["order"].as_str(), Some("both"));
        let plain: toml::Table = toml::from_str(&with_layout("item = \"scene:a\"\n", "scene:a", false, &modes)).unwrap();
        assert!(!plain.contains_key("views"), "only a view: item gets a view's state");
    }

    #[test]
    fn layout_hides_panels_and_sets_a_views_state() {
        let state = ui_state("view:threads", "source", None);
        let view_state = [("event".to_owned(), "mara-arrives".to_owned()), ("scroll_x".to_owned(), "300".to_owned())];
        let table: toml::Table = toml::from_str(&with_layout(&state, "view:threads", true, &view_state)).unwrap();
        assert_eq!((table["hide_binder"].as_bool(), table["hide_inspector"].as_bool()), (Some(true), Some(true)));
        let threads = table["views"]["threads"].as_table().unwrap();
        assert_eq!(threads["event"].as_str(), Some("mara-arrives"));
        assert_eq!(threads["scroll_x"].as_integer(), Some(300));
        let parsed = ShotArgs::parse(&args(&["--hide-panels", "--view-state", "a=b"])).unwrap();
        assert!(parsed.hide_panels);
        assert_eq!(parsed.view_state, [("a".to_owned(), "b".to_owned())]);
        assert!(ShotArgs::parse(&args(&["--view-state", "a"])).is_err());
    }
}
