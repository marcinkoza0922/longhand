//! Collecting a fixture checkout and the real snapshot: licenses,
//! conversions, duplicates, legibility and the Markdown reports.

use super::*;

fn write(dir: &Path, path: &str, text: &str) {
    let path = dir.join(path);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

const HELIX_DRACULA: &str = "# Author : Someone <s@x>\n\"ui.background\" = { bg = \"bg\" }\n\"ui.text\" = \"fg\"\n[palette]\nbg = \"#282a36\"\nfg = \"#f8f8f2\"\n";
const KITTY_MIT: &str = "## license: MIT\nbackground #2e3440\nforeground #d8dee9\n";
const GHOSTTY: &str = "background = #2e3440\nforeground = #d8dee9\n";

const RENAMED: &[shared::Renamed] =
    &[shared::Renamed { helix: "gruvbox", kitty: "gruvbox-dark", ghostty: "Gruvbox Dark" }];

/// A checkout: what each theme is there for is in the assertions below.
fn fixture() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    for name in ["dracula", "gruvbox", "modus_vivendi", "monokai_pro", "only_helix", "base"] {
        write(d, &format!("helix/themes/{name}.toml"), HELIX_DRACULA);
    }
    write(d, "helix/themes/child.toml", "inherits = \"base\"\n[palette]\nbg = \"#101010\"\n");
    write(d, "helix/themes/modus_child.toml", "inherits = \"modus_vivendi\"\n");
    write(d, "helix/themes/nord.toml", "\"ui.background\" = { }\n\"ui.text\" = \"white\"\n");
    write(d, "helix/themes/zen.toml", "\"ui.background\" = { }\n\"ui.text\" = \"white\"\n");
    write(d, "helix/themes/licenses/README", "not a license");
    for name in ["Dracula", "gruvbox-dark", "Modus_Child", "Monokai_Pro", "Child", "Nord", "Only_Two"] {
        write(d, &format!("kitty/themes/{name}.conf"), KITTY_MIT);
    }
    // No license in the file: kitty-themes' GPL-3.0.
    for name in ["Modus_Vivendi", "Zen"] {
        write(d, &format!("kitty/themes/{name}.conf"), "background #0d0f31\nforeground #ffffff\n");
    }
    let mut licenses = String::new();
    for (name, license) in [
        ("Dracula", "unknown"),
        ("Dracula+", "unknown"),
        ("Gruvbox Dark", "MIT"),
        ("Modus Vivendi", "GPL-3.0-or-later"),
        ("Modus Child", "unknown"),
        ("Monokai Pro", "nonfree"),
        ("Child", "MIT"),
        ("Nord", "MIT"),
        ("Zen", "MIT"),
        ("Only Two", "MIT"),
    ] {
        write(d, &format!("ghostty/themes/{name}"), GHOSTTY);
        licenses.push_str(&format!("{name}:\n  license: {license}\n  source: ''\n"));
    }
    write(d, "ghostty/licenses.yml", &licenses);
    write(d, "ghostty/CREDITS.md", "# Credits\n\nThe Zen theme was created by [mcchrish](https://x)\n");
    dir
}

fn fixture_selection(dir: &Path) -> Selection {
    select_with(&Sources::snapshot(dir), RENAMED).unwrap()
}

fn source(repository: &str, bundled: &[&str]) -> Source {
    Source {
        repository: repository.into(),
        commit: "0123456789abcdef".into(),
        date: "2026-12-01T00:00:00Z".into(),
        path: "themes".into(),
        license: "MIT".into(),
        tag: None,
        note: None,
        bundled: bundled.iter().map(|f| (*f).to_owned()).collect(),
    }
}

#[test]
fn selects_the_themes_all_three_have() {
    let dir = fixture();
    let selection = fixture_selection(dir.path());
    let bundled: Vec<_> = selection.bundled.iter().map(|e| (e.theme.name.as_str(), e.collection)).collect();
    assert_eq!(
        bundled,
        [
            ("Child", Collection::Helix),
            ("Dracula", Collection::Helix),
            ("Gruvbox", Collection::Helix), // under another name in the others
            ("Modus Child", Collection::Kitty), // Helix's inherits from a GPL theme
            ("Nord", Collection::Kitty), // Helix's can't be converted
            ("Zen", Collection::Ghostty), // nor can this, and kitty's is GPL
        ],
        "not Only Helix, Base or Only Two"
    );
    assert_eq!(
        selection.found,
        [(Collection::Helix, 10), (Collection::Kitty, 9), (Collection::Ghostty, 10)],
        "everything in the collections"
    );

    let excluded: Vec<_> = selection.excluded.iter().map(|e| e.name.as_str()).collect();
    assert_eq!(excluded, ["Modus Vivendi", "Monokai Pro"]);
    let [modus, monokai] = selection.excluded.as_slice() else { unreachable!() };
    assert_eq!(modus.reasons.len(), 3, "one for each collection");
    assert!(modus.reasons.iter().all(|(_, r)| r.contains("copyleft: GPL-3.0")), "{:?}", modus.reasons);
    assert!(monokai.reasons.iter().all(|(_, r)| r.contains("not redistributable")), "{:?}", monokai.reasons);

    let child = &selection.bundled[0];
    assert_eq!(child.files.len(), 2, "it inherits base.toml");
    assert_eq!(child.theme.license.as_deref(), Some("MPL-2.0"));
    let zen = &selection.bundled[5];
    assert_eq!(zen.theme.author.as_deref(), Some("mcchrish"));
    assert_eq!(zen.theme.license.as_deref(), Some("MIT"));
}

#[test]
fn a_renamed_theme_that_is_gone_is_an_error() {
    let dir = fixture();
    std::fs::remove_file(dir.path().join("ghostty/themes/Gruvbox Dark")).unwrap();
    let err = select_with(&Sources::snapshot(dir.path()), RENAMED).unwrap_err();
    assert!(err.contains("Ghostty no longer has “Gruvbox Dark”"), "{err}");
}

#[test]
fn loads_what_sources_lists() {
    let dir = fixture();
    let snapshot = Sources::snapshot(dir.path());
    std::fs::remove_dir_all(dir.path().join("ghostty")).unwrap();
    let mut sources = SourcesFile {
        helix: source("h", &["dracula.toml", "child.toml"]),
        kitty: source("k", &["Nord.conf"]),
        ghostty: source("g", &[]),
    };
    let names: Vec<_> = load(&snapshot, &sources).unwrap().into_iter().map(|e| e.theme.name).collect();
    assert_eq!(names, ["Child", "Dracula", "Nord"], "not Base, which Child inherits from");
    sources.helix.bundled = vec!["gone.toml".into()];
    assert_eq!(load(&snapshot, &sources).unwrap_err(), "gone.toml is missing");
    sources.helix.bundled = vec!["modus_vivendi.toml".into()];
    assert!(load(&snapshot, &sources).unwrap_err().contains("copyleft"));
}

#[test]
fn other_names_for_bundled_themes() {
    assert_eq!(shared::helix_name("Gruvbox Dark"), Some("gruvbox"));
    assert_eq!(shared::helix_name("iterm2 solarized light"), Some("solarized_light"));
    assert_eq!(shared::helix_name("Dracula"), None);
}

/// The committed snapshot: what `cargo xtask themes update` wrote.
fn snapshot() -> (Vec<Entry>, String) {
    let upstream = Path::new(env!("CARGO_MANIFEST_DIR")).join("upstream");
    let sources: SourcesFile =
        toml::from_str(&std::fs::read_to_string(upstream.join("SOURCES.toml")).unwrap()).unwrap();
    let bundled = load(&Sources::snapshot(&upstream), &sources).unwrap();
    (bundled, std::fs::read_to_string(upstream.join("EXCLUDED.md")).unwrap())
}

#[test]
fn the_snapshot_holds_only_bundled_themes() {
    use std::collections::BTreeSet;
    let (bundled, excluded_md) = snapshot();
    assert!(excluded_md.contains(&format!(" {} of them are bundled", bundled.len())), "{excluded_md}");
    let needed: BTreeSet<PathBuf> = bundled.iter().flat_map(|e| e.files.clone()).collect();
    let sources = Sources::snapshot(&Path::new(env!("CARGO_MANIFEST_DIR")).join("upstream"));
    let held: BTreeSet<PathBuf> = [sources.helix_themes, sources.kitty_themes, sources.ghostty_themes]
        .iter()
        .filter_map(|dir| std::fs::read_dir(dir).ok())
        .flatten()
        .map(|f| f.unwrap().path())
        .filter(|p| p.is_file())
        .collect();
    assert_eq!(held, needed, "run `cargo xtask themes update`");
    // Each renamed theme is there, under its Helix name.
    for r in shared::RENAMED {
        let key = normalize_name(r.helix);
        assert!(bundled.iter().any(|e| normalize_name(&e.theme.name) == key), "{}", r.helix);
    }
}

#[test]
fn every_bundled_theme_is_legible() {
    use crate::derive::{MIN_CHROME_DISTANCE, MIN_COLOR_CONTRAST, MIN_MUTED_CONTRAST, MIN_SELECTION_CONTRAST, MIN_TEXT_CONTRAST, Resolved};
    let mut adjusted_text = Vec::new();
    let (bundled, _) = snapshot();
    for entry in &bundled {
        let theme = &entry.theme;
        assert_eq!(Theme::parse(&theme.to_toml()).as_ref(), Ok(theme), "{} round-trips", theme.name);
        assert!(license::verdict(theme.license.as_deref().unwrap()) == Verdict::Bundle, "{}", theme.name);
        let r = Resolved::new(theme);
        let bg = r.page;
        if r.foreground != theme.colors.foreground {
            adjusted_text.push(theme.name.as_str());
        }
        for (on, surface) in [("page", bg), ("desk", r.desk), ("panel", r.panel), ("status bar", r.status_bar)] {
            let name = &theme.name;
            assert!(r.foreground.contrast(surface) >= MIN_TEXT_CONTRAST - 0.05, "{name}: on the {on}");
            assert!(r.muted.contrast(surface) >= MIN_MUTED_CONTRAST - 0.05, "{name}: muted on the {on}");
            assert!(r.accent.contrast(surface) >= MIN_COLOR_CONTRAST - 0.05, "{name}: accent on the {on}");
            let distance = (surface.lightness() - bg.lightness()).abs();
            assert!(on == "page" || distance >= MIN_CHROME_DISTANCE - 0.003, "{name}: the {on} is {distance} off the page");
        }
        let colors = crate::derive::gpui_colors(theme);
        let (_, field) = colors.iter().find(|(key, _)| *key == "input.border").unwrap();
        for surface in [r.page, r.panel] {
            assert!(field.distance(surface) >= 0.05, "{}: a field's border {field:?} on {surface:?}", theme.name);
        }
        // What lights up under the pointer shows on the page and the panels;
        // GPUI Kit draws a button's at half strength in dark themes.
        let color = |key: &str| colors.iter().find(|(k, _)| *k == key).unwrap().1;
        let strength = if r.mode.is_dark() { 0.5 } else { 1. };
        for surface in [r.page, r.panel] {
            let button = surface.mix(color("accent.background"), strength);
            assert!(button.distance(surface) >= 0.025, "{}: a hovered button {button:?} on {surface:?}", theme.name);
            let row = color("list.hover.background");
            assert!(row.distance(surface) >= 0.02, "{}: a hovered row {row:?} on {surface:?}", theme.name);
        }
        assert!(r.foreground.contrast(r.selection) >= MIN_SELECTION_CONTRAST - 0.05, "{}: selection", theme.name);
        for c in crate::semantic::palette(theme) {
            assert!(c.contrast(bg) >= MIN_COLOR_CONTRAST - 0.05, "{}: semantic {c:?}", theme.name);
        }
        for c in crate::semantic::sections(theme) {
            assert!(c.contrast(r.panel) >= MIN_TEXT_CONTRAST - 0.05, "{}: section {c:?}", theme.name);
        }
    }
    // Most themes' text is legible as it is, on the page and around it.
    assert!(
        adjusted_text.len() <= bundled.len() / 10,
        "{} adjusted: {adjusted_text:?}",
        adjusted_text.len()
    );
}

#[test]
fn markdown_reports() {
    let dir = fixture();
    let selection = fixture_selection(dir.path());
    let sources = SourcesFile { helix: source("h", &[]), kitty: source("k", &[]), ghostty: source("g", &[]) };
    let excluded = excluded_markdown(&selection, &sources);
    assert!(excluded.starts_with("# Themes left out\n"));
    assert!(excluded.contains("8 themes are in all three, and 6 of them are bundled"), "{excluded}");
    assert!(excluded.contains("- kitty: 9 themes (k at `0123456789ab`)."), "{excluded}");
    assert!(excluded.contains("| Modus Vivendi | Helix: copyleft: GPL-3.0-or-later"), "{excluded}");
    let bundled: Vec<AboutRow> = selection.bundled.iter().map(AboutRow::from).collect();
    let about = about_markdown(&bundled, &sources, &excluded);
    assert!(about.starts_with("# About themes\n"));
    assert!(about.contains("comes with 6 color themes"), "{about}");
    assert!(
        about.contains("| [Zen](https://github.com/mbadolato/iTerm2-Color-Schemes) | Dark | Ghostty | mcchrish | MIT |"),
        "{about}"
    );
    assert!(about.contains("\n## Themes left out\n"), "{about}");
    assert!(!about.contains("<!--"));
}
