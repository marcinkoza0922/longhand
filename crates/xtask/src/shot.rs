//! `cargo xtask shot`: launch the app on one item per run and screenshot
//! the window. Its arguments are parsed in `shot/args.rs`, the UI state that
//! opens the item is written by `shot/ui_state.rs`.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;
use std::{env, fs, thread};

use longhand_core::Project;

use crate::{Result, import, sample_project, which, workspace_root};

mod args;
#[cfg(test)]
mod tests;
mod ui_state;

use ui_state::{ui_state, with_layout};

#[derive(Debug, PartialEq)]
pub(crate) struct ShotArgs {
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
    /// Where in the window to put the pointer, `X,Y`.
    hover: Option<String>,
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

/// Nothing can type or click into a window on KDE Wayland here, so each run
/// starts the app on the item to look at: Longhand reopens what its UI state
/// says was open, and the state lives in a private `XDG_STATE_HOME`, so the
/// writer's own is never touched.
pub(crate) fn run(args: ShotArgs) -> Result<()> {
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
        if let Some(at) = &args.hover {
            command.env("LONGHAND_HOVER", at);
        }
        if let Some(path) = &import {
            command.env("LONGHAND_IMPORT", path);
        }
        // `welcome`: the welcome screen, listing the projects shot before it.
        if !welcome && item != "welcome" {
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
        // A note in a folder has a `/` in its id.
        let png = out.join(format!("{}.png", name.replace('/', "-")));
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

/// Write a file into the project as an agent does: a temp file, then a rename.
fn write_external(path: &Path, contents: &[u8]) -> Result<()> {
    fs::create_dir_all(path.parent().ok_or("a path in the project")?)?;
    let name = path.file_name().ok_or("a file name")?.to_string_lossy();
    let tmp = path.with_file_name(format!(".{name}.xtask.tmp"));
    fs::write(&tmp, contents)?;
    fs::rename(&tmp, path)?;
    Ok(())
}
