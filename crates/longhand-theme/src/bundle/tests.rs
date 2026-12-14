//! Collecting a fixture checkout and the real snapshot: licenses,
//! conversions, duplicates, legibility and the Markdown reports.

use super::*;

fn write(dir: &Path, path: &str, text: &str) {
    let path = dir.join(path);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

const HELIX_DRACULA: &str = "# Author : Someone <s@x>\n\"ui.background\" = { bg = \"bg\" }\n\"ui.text\" = \"fg\"\n[palette]\nbg = \"#282a36\"\nfg = \"#f8f8f2\"\n";

fn fixture() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    write(d, "helix/themes/dracula.toml", HELIX_DRACULA);
    write(
        d,
        "helix/themes/dracula_light.toml",
        "inherits = \"dracula\"\n[palette]\nbg = \"#f8f8f2\"\nfg = \"#282a36\"\n",
    );
    write(d, "helix/themes/modus_vivendi.toml", HELIX_DRACULA);
    write(d, "helix/themes/modus_vivendi_tinted.toml", "inherits = \"modus_vivendi\"\n");
    write(d, "helix/themes/term16.toml", "\"ui.background\" = { }\n\"ui.text\" = \"white\"\n");
    write(d, "helix/themes/monokai_pro.toml", HELIX_DRACULA);
    write(d, "helix/themes/licenses/README", "not a license");
    write(
        d,
        "kitty/themes/Dracula.conf",
        "## name: Dracula\n## license: MIT\nbackground #282a36\nforeground #f8f8f2\n",
    );
    write(d, "kitty/themes/Nord.conf", "## name: Nord\n## license: MIT\nbackground #2e3440\nforeground #d8dee9\n");
    write(d, "kitty/themes/1984_dark.conf", "background #0d0f31\nforeground #ffffff\n");
    write(d, "ghostty/themes/Nord", "background = #2e3440\nforeground = #d8dee9\n");
    write(d, "ghostty/themes/Zenwritten Dark", "background = #191919\nforeground = #bbbbbb\n");
    write(d, "ghostty/themes/Espresso", "background = #323232\nforeground = #ffffff\n");
    write(d, "ghostty/themes/Mystery", "background = #000000\nforeground = #ffffff\n");
    write(
        d,
        "ghostty/licenses.yml",
        "Nord:\n  license: MIT\n  source: https://nordtheme.com\nZenwritten Dark:\n  license: MIT\n  source: ''\n\
         Espresso:\n  license: nonfree\n  source: ''\n  note: Comes from the built-in Mac Terminal\n\
         Mystery:\n  license: unknown\n  source: ''\nMonokai Pro:\n  license: nonfree\n  source: https://monokai.pro/license\n",
    );
    write(d, "ghostty/CREDITS.md", "# Credits\n\nThe Zenwritten Dark theme was created by [mcchrish](https://x)\n");
    dir
}

#[test]
fn collects_licenses_conversions_and_duplicates() {
    let dir = fixture();
    let collected = collect(&Sources::snapshot(dir.path())).unwrap();
    let bundled: Vec<_> = collected.bundled.iter().map(|e| (e.theme.name.as_str(), e.collection)).collect();
    assert_eq!(
        bundled,
        [
            ("Dracula", Collection::Helix),
            ("Dracula Light", Collection::Helix),
            ("Nord", Collection::Kitty),
            ("Zenwritten Dark", Collection::Ghostty),
        ]
    );
    let why = |name: &str, collection: Collection| {
        let e = collected.excluded.iter().find(|e| e.name == name && e.collection == collection).unwrap();
        (e.category, e.reason.clone())
    };
    assert_eq!(why("Dracula", Collection::Kitty).0, Category::Duplicate);
    assert!(why("Nord", Collection::Ghostty).1.contains("kitty"));
    assert_eq!(why("Modus Vivendi", Collection::Helix).0, Category::Copyleft);
    let (category, reason) = why("Modus Vivendi Tinted", Collection::Helix);
    assert_eq!(category, Category::Copyleft);
    assert!(reason.contains("GPL"), "{reason}");
    assert_eq!(why("Term16", Collection::Helix).0, Category::Conversion);
    assert!(why("Monokai Pro", Collection::Helix).1.contains("nonfree"));
    assert_eq!(why("1984 Dark", Collection::Kitty).0, Category::Copyleft, "kitty-themes' GPL-3.0");
    assert!(why("Espresso", Collection::Ghostty).1.contains("Mac Terminal"));
    assert!(why("Mystery", Collection::Ghostty).1.contains("unknown"));

    let dracula_light = &collected.bundled[1];
    assert_eq!(dracula_light.files.len(), 2, "it inherits dracula.toml");
    assert_eq!(dracula_light.theme.license.as_deref(), Some("MPL-2.0"));
    let zen = &collected.bundled[3];
    assert_eq!(zen.theme.author.as_deref(), Some("mcchrish"));
    assert_eq!(zen.theme.license.as_deref(), Some("MIT"));
}

/// The committed snapshot: what `cargo xtask themes update` wrote.
fn snapshot() -> (Collected, SourcesFile, String) {
    let upstream = Path::new(env!("CARGO_MANIFEST_DIR")).join("upstream");
    let collected = collect(&Sources::snapshot(&upstream)).unwrap();
    let sources: SourcesFile =
        toml::from_str(&std::fs::read_to_string(upstream.join("SOURCES.toml")).unwrap()).unwrap();
    let excluded = std::fs::read_to_string(upstream.join("EXCLUDED.md")).unwrap();
    (collected, sources, excluded)
}

#[test]
fn the_snapshot_holds_only_bundled_themes() {
    let (collected, _, excluded_md) = snapshot();
    let stray: Vec<_> = collected.excluded.iter().map(|e| format!("{}: {}", e.file, e.reason)).collect();
    assert_eq!(stray, Vec::<String>::new(), "run `cargo xtask themes update`");
    for collection in [Collection::Helix, Collection::Kitty, Collection::Ghostty] {
        let line = format!("- {}: {} bundled,", collection.label(), collected.count(collection));
        assert!(excluded_md.contains(&line), "EXCLUDED.md says otherwise: {line}");
        assert!(collected.count(collection) > 100, "{collection:?}");
    }
}

#[test]
fn every_bundled_theme_is_legible() {
    use crate::derive::{MIN_COLOR_CONTRAST, MIN_MUTED_CONTRAST, MIN_SELECTION_CONTRAST, Resolved};
    let mut adjusted_text = Vec::new();
    let (collected, _, _) = snapshot();
    for entry in &collected.bundled {
        let theme = &entry.theme;
        assert_eq!(Theme::parse(&theme.to_toml()).as_ref(), Ok(theme), "{} round-trips", theme.name);
        assert!(crate::license::verdict(theme.license.as_deref().unwrap()) == Verdict::Bundle, "{}", theme.name);
        let r = Resolved::new(theme);
        let bg = r.background;
        if r.foreground != theme.colors.foreground {
            adjusted_text.push(theme.name.as_str());
        }
        assert!(r.foreground.contrast(bg) >= crate::derive::MIN_TEXT_CONTRAST - 0.05, "{}", theme.name);
        assert!(r.muted.contrast(bg) >= MIN_MUTED_CONTRAST - 0.05, "{}: muted", theme.name);
        assert!(r.accent.contrast(bg) >= MIN_COLOR_CONTRAST - 0.05, "{}: accent", theme.name);
        assert!(r.foreground.contrast(r.selection) >= MIN_SELECTION_CONTRAST - 0.05, "{}: selection", theme.name);
        for c in crate::semantic::palette(theme) {
            assert!(c.contrast(bg) >= MIN_COLOR_CONTRAST - 0.05, "{}: semantic {c:?}", theme.name);
        }
    }
    // Most themes' text is legible as it is.
    assert!(
        adjusted_text.len() < collected.bundled.len() / 10,
        "{} adjusted: {adjusted_text:?}",
        adjusted_text.len()
    );
}

#[test]
fn markdown_reports() {
    let dir = fixture();
    let collected = collect(&Sources::snapshot(dir.path())).unwrap();
    let source = |repo: &str| Source {
        repository: repo.into(),
        commit: "0123456789abcdef".into(),
        date: "2026-12-01T00:00:00Z".into(),
        path: "themes".into(),
        license: "MIT".into(),
        tag: None,
        note: None,
    };
    let sources = SourcesFile { helix: source("h"), kitty: source("k"), ghostty: source("g") };
    let excluded = excluded_markdown(&collected, &sources);
    assert!(excluded.starts_with("# Themes left out\n"));
    assert!(excluded.contains("## Copyleft (3)"), "{excluded}");
    assert!(excluded.contains("| Modus Vivendi | Helix | `modus_vivendi.toml` |"), "{excluded}");
    let bundled: Vec<AboutRow> = collected.bundled.iter().map(AboutRow::from).collect();
    let about = about_markdown(&bundled, &sources, &excluded);
    assert!(about.starts_with("# About themes\n"));
    assert!(about.contains("| [Zenwritten Dark](https://github.com/mbadolato/iTerm2-Color-Schemes) | Dark | Ghostty | mcchrish | MIT |"), "{about}");
    assert!(about.contains("\n### Copyleft (3)"), "headings one level down: {about}");
    assert!(!about.contains("<!--"));
}
