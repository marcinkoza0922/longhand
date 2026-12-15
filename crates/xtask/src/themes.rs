//! `cargo xtask themes update`: refresh the theme snapshots in
//! `crates/longhand-theme/upstream/` (`docs/design/ui/themes.md`).
//!
//! Clones each upstream collection (shallow, sparse) into a temp dir,
//! picks the themes to bundle, those all three have
//! (`longhand_theme::bundle::select`), copies only those themes' files and the license files into the snapshot,
//! and rewrites `SOURCES.toml` and `EXCLUDED.md`.
//!
//! Ghostty's themes come from iTerm2-Color-Schemes, at the release Ghostty
//! itself pins in its `build.zig.zon` (`iterm2_themes`).

use std::fs;
use std::path::Path;
use std::process::Command;

use longhand_theme::bundle::{self, Entry, Selection, Source, Sources, SourcesFile};
use longhand_theme::{Collection, license};

use crate::{Result, copy_dir, workspace_root};

const HELIX: &str = "https://github.com/helix-editor/helix";
const KITTY: &str = "https://github.com/kovidgoyal/kitty-themes";
const GHOSTTY: &str = "https://github.com/ghostty-org/ghostty";
const ITERM: &str = "https://github.com/mbadolato/iTerm2-Color-Schemes";

pub fn run(args: &[String]) -> Result<()> {
    match args.first().map(String::as_str) {
        Some("update") => update(),
        _ => Err("usage: cargo xtask themes update".into()),
    }
}

fn update() -> Result<()> {
    let work = std::env::temp_dir().join(format!("longhand-themes-{}", std::process::id()));
    if work.exists() {
        fs::remove_dir_all(&work)?;
    }
    fs::create_dir_all(&work)?;
    let result = update_in(&work);
    fs::remove_dir_all(&work).ok();
    result
}

fn update_in(work: &Path) -> Result<()> {
    eprintln!("cloning Helix…");
    let helix = clone(HELIX, None, &["runtime/themes"], &work.join("helix"))?;
    eprintln!("cloning kitty-themes…");
    let kitty = clone(KITTY, None, &["themes"], &work.join("kitty"))?;
    eprintln!("reading Ghostty's pinned theme release…");
    let ghostty = clone(GHOSTTY, None, &[], &work.join("ghostty"))?;
    let zon = fs::read_to_string(work.join("ghostty/build.zig.zon"))?;
    let tag = iterm_tag(&zon).ok_or("no iterm2_themes release in Ghostty's build.zig.zon")?;
    eprintln!("cloning iTerm2-Color-Schemes at {tag}…");
    let iterm = clone(ITERM, Some(&tag), &["ghostty"], &work.join("iterm"))?;

    let checkout = Sources {
        helix_themes: work.join("helix/runtime/themes"),
        kitty_themes: work.join("kitty/themes"),
        ghostty_themes: work.join("iterm/ghostty"),
        ghostty_licenses: work.join("iterm/licenses.yml"),
        ghostty_credits: work.join("iterm/CREDITS.md"),
    };
    let selection = bundle::select(&checkout)?;

    let upstream = workspace_root().join("crates/longhand-theme/upstream");
    for dir in ["helix", "kitty", "ghostty"] {
        let dir = upstream.join(dir);
        if dir.exists() {
            fs::remove_dir_all(&dir)?;
        }
    }
    let snapshot = Sources::snapshot(&upstream);
    copy_bundled(&selection, &checkout, &snapshot)?;
    // For each collection bundled from: its own license, and its per-theme
    // license records.
    let files = |collection| -> Vec<String> {
        selection.bundled.iter().filter(|e| e.collection == collection).map(|e| e.file.clone()).collect()
    };
    let (from_helix, from_kitty, from_ghostty) =
        (files(Collection::Helix), files(Collection::Kitty), files(Collection::Ghostty));
    if !from_helix.is_empty() {
        copy_file(&work.join("helix/LICENSE"), &upstream.join("helix/LICENSE"))?;
        fs::create_dir_all(snapshot.helix_themes.join("licenses"))?;
        copy_dir(&checkout.helix_themes.join("licenses"), &snapshot.helix_themes.join("licenses"))?;
    }
    if !from_kitty.is_empty() {
        copy_file(&work.join("kitty/LICENSE"), &upstream.join("kitty/LICENSE"))?;
    }
    if !from_ghostty.is_empty() {
        copy_file(&work.join("iterm/LICENSE"), &upstream.join("ghostty/LICENSE"))?;
        copy_file(&checkout.ghostty_licenses, &snapshot.ghostty_licenses)?;
        copy_file(&checkout.ghostty_credits, &snapshot.ghostty_credits)?;
    }

    let sources = SourcesFile {
        helix: Source {
            path: "runtime/themes".into(),
            license: license::HELIX_LICENSE.into(),
            bundled: from_helix,
            ..helix
        },
        kitty: Source { path: "themes".into(), license: license::KITTY_LICENSE.into(), bundled: from_kitty, ..kitty },
        ghostty: Source {
            path: "ghostty".into(),
            license: "MIT (the collection; each theme's own license is in licenses.yml)".into(),
            tag: Some(tag.clone()),
            note: Some(format!(
                "the release Ghostty's build.zig.zon pins (iterm2_themes), as of {GHOSTTY} commit {}",
                ghostty.commit
            )),
            bundled: from_ghostty,
            ..iterm
        },
    };
    let header = "# Where the bundled themes come from: the ones all three collections have, from the first\n\
                  # that allows it. Written by `cargo xtask themes update`.\n\n";
    fs::write(upstream.join("SOURCES.toml"), format!("{header}{}", toml::to_string_pretty(&sources)?))?;
    fs::write(upstream.join("EXCLUDED.md"), bundle::excluded_markdown(&selection, &sources))?;

    // The snapshot must give the build exactly the same set.
    let names = |entries: &[Entry]| entries.iter().map(|e| (e.collection, e.theme.name.clone())).collect::<Vec<_>>();
    let again = bundle::load(&snapshot, &sources).map_err(|e| format!("the snapshot doesn't load: {e}"))?;
    if names(&again) != names(&selection.bundled) {
        return Err("the snapshot doesn't reproduce the bundled set".into());
    }
    for (collection, found) in &selection.found {
        let bundled = selection.bundled.iter().filter(|e| e.collection == *collection).count();
        eprintln!("{}: {found} themes, {bundled} bundled from here", collection.label());
    }
    for e in &selection.excluded {
        eprintln!("left out, though in all three: {}", e.name);
    }
    eprintln!("wrote {}", upstream.display());
    Ok(())
}

/// Copy each bundled theme's files, and those it inherits from, to the same place in the snapshot.
fn copy_bundled(selection: &Selection, checkout: &Sources, snapshot: &Sources) -> Result<()> {
    let dirs = [
        (&checkout.helix_themes, &snapshot.helix_themes),
        (&checkout.kitty_themes, &snapshot.kitty_themes),
        (&checkout.ghostty_themes, &snapshot.ghostty_themes),
    ];
    for entry in &selection.bundled {
        for file in &entry.files {
            let (from, to) = dirs
                .iter()
                .find(|(from, _)| file.starts_with(from))
                .ok_or_else(|| format!("{} is outside the checkout", file.display()))?;
            copy_file(file, &to.join(file.strip_prefix(from)?))?;
        }
    }
    Ok(())
}

fn copy_file(from: &Path, to: &Path) -> Result<()> {
    fs::create_dir_all(to.parent().expect("has a parent"))?;
    fs::copy(from, to).map_err(|e| format!("{} → {}: {e}", from.display(), to.display()))?;
    Ok(())
}

/// A shallow, sparse clone of `repo` (at `tag`, or its default branch)
/// with only the top-level files and `dirs`; where it was taken from.
fn clone(repo: &str, tag: Option<&str>, dirs: &[&str], into: &Path) -> Result<Source> {
    let mut args: Vec<String> =
        ["clone", "--quiet", "--depth", "1", "--filter=blob:none", "--sparse"].map(String::from).into();
    if let Some(tag) = tag {
        args.extend(["--branch".into(), tag.into()]);
    }
    args.extend([format!("{repo}.git"), into.to_string_lossy().into_owned()]);
    git(None, &args)?;
    if !dirs.is_empty() {
        let mut set = vec!["sparse-checkout".to_owned(), "set".to_owned()];
        set.extend(dirs.iter().map(|d| d.to_string()));
        git(Some(into), &set)?;
    }
    let log = git(Some(into), &["log".into(), "-1".into(), "--format=%H %cI".into()])?;
    let (commit, date) = log.trim().split_once(' ').ok_or("unexpected git log output")?;
    Ok(Source {
        repository: repo.into(),
        commit: commit.into(),
        date: date.into(),
        path: String::new(),
        license: String::new(),
        tag: None,
        note: None,
        bundled: Vec::new(),
    })
}

fn git(dir: Option<&Path>, args: &[String]) -> Result<String> {
    let mut command = Command::new("git");
    if let Some(dir) = dir {
        command.arg("-C").arg(dir);
    }
    let output = command.args(args).output()?;
    if !output.status.success() {
        return Err(format!("git {}: {}", args.join(" "), String::from_utf8_lossy(&output.stderr).trim()).into());
    }
    Ok(String::from_utf8(output.stdout)?)
}

/// The iTerm2-Color-Schemes release Ghostty pins: its `build.zig.zon` has
/// `.iterm2_themes = .{ .url = ".../ghostty-themes-release-20261207-150629-efd3818.tgz", … }`.
fn iterm_tag(zon: &str) -> Option<String> {
    let (_, pinned) = zon.split_once(".iterm2_themes")?;
    let url = pinned.split(".url").nth(1)?.split('"').nth(1)?;
    let file = url.rsplit('/').next()?;
    let tag = file.strip_prefix("ghostty-themes-")?.strip_suffix(".tgz")?;
    tag.starts_with("release-").then(|| tag.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_pinned_release() {
        let zon = r#"
        .apple_sdk = .{ .path = "./pkg/apple-sdk" },
        .iterm2_themes = .{
            .url = "https://deps.files.ghostty.org/ghostty-themes-release-20261207-150629-efd3818.tgz",
            .hash = "N-V-__8AAAsGCQAEFI1TGQgHrP6-PqiN1hn8kEv_6It2dC0X",
            .lazy = true,
        },"#;
        assert_eq!(iterm_tag(zon).as_deref(), Some("release-20261207-150629-efd3818"));
        assert_eq!(iterm_tag(".other = .{ .url = \"x\" }"), None);
    }
}
