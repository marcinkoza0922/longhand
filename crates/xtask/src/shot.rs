//! `cargo xtask shot`: run the app on one item per run and screenshot it,
//! without a window (`shot/headless.rs`) unless `--window` asks for one
//! (`shot/window.rs`). Its arguments are parsed in `shot/args.rs`, the UI state that
//! opens the item is written by `shot/ui_state.rs`.

use std::path::{Path, PathBuf};
use std::time::Duration;
use std::{env, fs, thread};

use longhand_core::Project;

use crate::{Result, import, new_project, sample_project};

mod args;
pub(crate) mod compare;
mod headless;
#[cfg(test)]
mod tests;
mod ui_state;
mod window;

use ui_state::{ui_state, with_layout};

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ShotArgs {
    compare: bool,
    binary: Option<PathBuf>,
    items: Vec<String>,
    beside: Option<String>,
    hide_navigation: bool,
    out: Option<PathBuf>,
    project: Option<PathBuf>,
    /// Start from a new novel with nothing in it, not the sample.
    new_novel: bool,
    wait: Duration,
    /// Open a real window and screenshot that.
    window: bool,
    /// Device pixels per pixel, without a window.
    scale: f32,
    /// How large the app's window would be, without one.
    size: (u16, u16),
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
    /// Open the Export dialog with this format (and PDF layout) chosen.
    export: Option<(String, Option<String>)>,
    /// Color themes to shoot each item in.
    themes: Vec<String>,
    /// What to import: a `.scriv`, a manuscript, `sample-md` or `sample-docx`.
    import: Option<String>,
}

/// How long after opening `--external` writes happen.
const EXTERNAL_AFTER: Duration = Duration::from_secs(2);

/// The `--external` files, to write while the app runs.
struct External<'a> {
    project: &'a Path,
    files: &'a [(PathBuf, PathBuf)],
}

impl External<'_> {
    fn is_empty(&self) -> bool {
        self.files.is_empty()
    }

    /// Give the app time to open, then write them.
    fn write(&self) -> Result<()> {
        if !self.is_empty() {
            thread::sleep(EXTERNAL_AFTER);
        }
        for (path, file) in self.files {
            write_external(&self.project.join(path), &fs::read(file)?)?;
        }
        Ok(())
    }
}

/// Each run starts the app on the item to look at: Longhand reopens what its UI state
/// says was open, and the state lives in a private `XDG_STATE_HOME`, so the
/// writer's own is never touched.
pub(crate) fn run(args: ShotArgs) -> Result<()> {
    let out = match &args.out {
        Some(out) => out.clone(),
        None => env::temp_dir().join(format!("longhand-shot-{}", std::process::id())),
    };
    fs::create_dir_all(&out)?;
    let out = out.canonicalize()?;

    let app = if args.window {
        Some(window::build()?)
    } else {
        if args.binary.is_none() {
            headless::build()?;
        }
        None
    };

    let project = match &args.project {
        Some(dir) => dir.canonicalize()?,
        None if args.compare => compare::fixture(&out.join("Harbour"))?,
        None if args.new_novel => new_project(&out.join("New"))?,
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
        let ui_text = ui_state(item, args.panel.as_deref());
        let mut ui_text = with_layout(&ui_text, item, args.hide_panels, &args.view_state);
        if args.beside.is_some() || args.hide_navigation {
            let mut table: toml::Table = ui_text.parse()?;
            if let Some(beside) = &args.beside {
                table.insert("beside".into(), beside.as_str().into());
            }
            if args.hide_navigation {
                let toolbars = toml::Table::from_iter([("hide_navigation".to_owned(), true.into())]);
                table.insert("toolbars".into(), toolbars.into());
            }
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
        // `welcome`: the welcome screen, listing the projects shot before it.
        let open = (!welcome && item != "welcome").then_some(project.as_path());
        let mut command = match &app {
            Some(app) => window::command(app, open),
            None => headless::command(open, args.binary.as_deref()),
        };
        if let Some(id) = &args.annotation {
            command.env("LONGHAND_SHOW_ANNOTATION", id);
        }
        if args.compare {
            command.env("VK_DRIVER_FILES", compare::lavapipe()?);
            command.env_remove("VK_ADD_DRIVER_FILES");
            command.env("LONGHAND_SHOT_EXPECT", item);
            command.env("LANG", "C.UTF-8").env("LC_ALL", "C.UTF-8").env("TZ", "UTC");
            command.env("XDG_DATA_HOME", out.join("data"));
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
        command.env("XDG_STATE_HOME", &state);
        if item == "welcome" {
            // Where "Open the sample novel" puts its copy.
            command.env("XDG_DATA_HOME", out.join("data"));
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
        let external = External { project: &project, files: &args.external };
        if args.window {
            window::shoot(command, &args, &external, &png, &log)?;
        } else {
            headless::shoot(command, &args, &external, &png, &log)?;
        }
        println!("{}", png.display());
    }
    eprintln!("project: {}", project.display());
    Ok(())
}

/// A theme name as part of a file name.
fn theme_slug(name: &str) -> String {
    name.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).collect()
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
