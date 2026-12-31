//! Development tools for Longhand, run as `cargo xtask <command>`.
//!
//! - `shot`: run the app on a project, open one item per run, and
//!   screenshot it, without a window ([`shot`]). See `.claude/skills/run-longhand/SKILL.md`.
//! - `export <format>`: export the sample project headlessly ([`export`]).
//! - `themes update`: refresh the bundled theme snapshots ([`themes`]).
//! - `fuzz`: run the fuzz targets of `crates/longhand-fuzz` ([`fuzz`]).
//! - `lint`: check the size and structure rules of `AGENTS.md` ([`lint`]).

// Tests may slice strings, cast with `as` and match with `_`: a panic or a
// wrong value there is a failed test. Non-test code is still checked, in the
// build without `cfg(test)`. (clippy.toml exempts tests from the rest.)
#![cfg_attr(
    test,
    allow(
        clippy::string_slice,
        clippy::as_conversions,
        clippy::wildcard_enum_match_arm,
        reason = "a panic or a wrong value in a test is a failed test"
    )
)]

mod bundle;
mod export;
mod fuzz;
mod import;
mod lint;
mod perf;
mod sample;
mod shot;
mod themes;
mod upgrade_review;
mod ux;
#[cfg(test)]
mod review_tests;

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::{env, fs};

use sample::{new_project, sample_project};

type Result<T, E = Box<dyn std::error::Error>> = std::result::Result<T, E>;

const USAGE: &str = "\
cargo xtask <command>

Commands:
  build [OPTIONS]            Build Longhand and the Linux playback helper side by side.
  run [OPTIONS] [-- ARGS...] Build both and launch Longhand with ARGS.
      --release              Build both in release mode (default debug)
      --no-default-features  Omit PDF export from Longhand
  perf-compare BASELINE CANDIDATE  Compare benchmark logs for matching workloads.
  upgrade-review SOURCE DEST  Convert a closed development project into a separate copy.
  ux help                    Run a usability walkthrough, replay it or check results (docs/usability.md).
  shot compare [CASE...]     Compare settled Linux screenshots. Use --update CASE... to record.
  shot [OPTIONS] [ITEM...]   Run Longhand on each ITEM in turn and screenshot it, without
                             opening a window.
                             ITEM is a binder id: scene:<id>, entity:<id>, type:<id>,
                             note:<path>, research:<path>,
                             event:<id>, fact:<id>, thread:<id>, issue:<id>,
                             calendar:<id>, or view:timeline, view:knowledge,
                             view:threads, view:issues, view:progress,
                             manuscript:corkboard, manuscript:outline,
                             manuscript:reading, section:<id> (a part or chapter
                             to read), or
                             manual:<chapter>[#<section>] for the manual there
                             (manual:keyboard.md#pickers; manual: alone for its start),
                             settings:[<page>] for Settings at a page (settings:Keyboard),
                             or welcome for the welcome screen
                             (its recent projects are the ones shot before it in the same run)
                             (default scene:untitled-scene). Prints each PNG's path.
      --out DIR              Where screenshots go (default: a new temp dir)
      --beside ITEM          Open a second item in the right pane
      --hide-navigation      Hide the document navigation controls
      --project DIR          An existing project (default: a fresh copy of the sample)
      --new                  A new novel with nothing in it, instead of the sample
      --wait SECONDS         How long the app gets before the shot (default 4; without a
                             window that is the app's own clock, which runs fast)
      --scale N              Device pixels per pixel (default 1), to see details
      --size WxH             The window's size (default 1280x820)
      --window               Open a real window and shoot that with Spectacle (KDE), for
                             the title bar, the desktop's scaling or animations
      --annotation ID        In a scene, show this annotation with its hover card
                             (issue:<id>: that issue's first passage)
                             (sets LONGHAND_SHOW_ANNOTATION for the app)
      --keys KEYS            Press these keys a second after opening (and after
                             --annotation): keystrokes separated by spaces, text in
                             double quotes, \\n in it for Enter; e.g. to show the
                             comment dialog: 'ctrl-alt-m \"Two\\nlines\"'; on the
                             welcome screen too: 'welcome --keys f1' shows its manual.
                             The pointer too: move:X,Y click:X,Y right-click:X,Y, and to
                             drag, press:X,Y move:X,Y release:X,Y
                             (sets LONGHAND_KEYS for the app)
      --hover X,Y            Then put the pointer there, in pixels from the window's
                             top left, under its title bar (sets LONGHAND_HOVER)
      --config FILE          Start with FILE as config.toml, in a private
                             XDG_CONFIG_HOME (default: the writer's own config)
      --panel TAB            Show the bottom panel at a tab: search or highlights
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
                             Harbour.scriv); a .docx, .odt, .md or .txt file opens the split
                             view in the project or, with the welcome item, for a new novel.
                             sample-md, sample-docx or sample-odt, a generated
                             eight-chapter manuscript
      --view-state KEY=VALUE For a view:… item, what the view remembers in UI state
                             (a TOML value, or else a string), e.g. the thread
                             graph's `event=mara-arrives` or the timeline's
                             `order=both`; may be repeated
      --collapse KEYS        Inspector sections to start collapsed, comma-separated
                             (scene, mentions, ambiguous, annotations, orphaned,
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
      --manuscript ID        Which manuscript to export (required in a series)
      --layout LAYOUT        A PDF's layout: book or manuscript (default book)
      --trim TRIM            A book PDF's page: digest (5.5 x 8.5 in) or a5 (default digest)
      --page PAGE            A manuscript's paper: letter or a4 (default letter)
      --font FONT            A manuscript's font: times or courier (default times)
      --include STATUS       The lowest status exported: all, idea, outline, draft, revised
                             or final (default: the project's [export] include, else all)
  themes update              Refresh the theme snapshots in crates/longhand-theme/upstream/
                             from Helix, kitty-themes and the iTerm2-Color-Schemes release
                             Ghostty pins: the themes all three have. Rewrites SOURCES.toml
                             and EXCLUDED.md. Needs git and the network.
  fuzz [OPTIONS] [TARGET...] Fuzz the parsers, writers and text commands (all targets, or
                             those named) and report each kind of failure with a small
                             input that shows it. Needs nightly and cargo-fuzz; see
                             docs/fuzzing.md.
      --list                 List the targets and what each checks
      --seconds N            How long each target runs (default 60); 0 only looks again at
                             the failures found before
      --jobs N               Targets run at once (default: half the cores, at most 6)
      --max-len N            The longest input tried, in bytes (default 2048)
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
    let (command, rest): (Option<&str>, &[String]) = match args.split_first() {
        Some((command, rest)) => (Some(command.as_str()), rest),
        None => (None, &[]),
    };
    let result = match command {
        Some("build" | "run") => bundle::run(command == Some("run"), rest),
        Some("shot") if rest.first().is_some_and(|arg| arg == "compare") => shot::compare::run(rest),
        Some("shot") => shot::ShotArgs::parse(rest).and_then(shot::run),
        Some("ux") => ux::run(rest),
        Some("export") => export::ExportArgs::parse(rest).and_then(export::run),
        Some("themes") => themes::run(rest),
        Some("fuzz") => fuzz::FuzzArgs::parse(rest).and_then(fuzz::run),
        Some("perf-compare") => perf::run(rest),
        Some("lint") => lint::run(rest),
        Some("upgrade-review") => upgrade_review::run(rest),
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

/// `crates/xtask` in the checkout `cargo xtask` was run from. Cargo sets
/// `CARGO_MANIFEST_DIR` when it runs the binary, too; the path compiled in
/// is only the fallback, since worktrees sharing one build folder share one
/// `xtask` binary, built from whichever of them built last.
fn manifest_dir() -> PathBuf {
    env::var_os("CARGO_MANIFEST_DIR").map_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")), PathBuf::from)
}

fn workspace_root() -> PathBuf {
    manifest_dir().ancestors().nth(2).expect("crates/xtask is two levels down").to_path_buf()
}

fn which(program: &str) -> Option<PathBuf> {
    env::split_paths(&env::var_os("PATH")?).map(|dir| dir.join(program)).find(|p| p.is_file())
}
