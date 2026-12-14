//! Tests for the lint's checks, on small repositories in temp dirs.

use std::collections::BTreeSet;
use std::fs;

use super::*;

/// A repository of these files (path, text), written to a temp dir.
fn repo(files: &[(&str, &str)]) -> (tempfile::TempDir, Repo) {
    let dir = tempfile::tempdir().unwrap();
    for (path, text) in files {
        let full = dir.path().join(path);
        fs::create_dir_all(full.parent().unwrap()).unwrap();
        fs::write(full, text).unwrap();
    }
    let paths: BTreeSet<String> = files.iter().map(|(p, _)| p.to_string()).collect();
    let repo = Repo::new(dir.path(), paths);
    (dir, repo)
}

fn messages(problems: Vec<Problem>) -> Vec<String> {
    problems.into_iter().map(|p| p.to_string()).collect()
}

#[test]
fn resolves_relative_paths() {
    assert_eq!(resolve("docs/design", "../spikes/x.md").as_deref(), Some("docs/spikes/x.md"));
    assert_eq!(resolve("docs", "./design/").as_deref(), Some("docs/design/"));
    assert_eq!(resolve("", "docs/a.md").as_deref(), Some("docs/a.md"));
    assert_eq!(resolve("docs", "../../x.md"), None);
    assert_eq!(resolve("a/b", "/c.md").as_deref(), Some("c.md"));
    assert_eq!(decode("My%20File.md"), "My File.md");
    assert_eq!(thousands(1234567), "1,234,567");
    assert_eq!(thousands(999), "999");
}

#[test]
fn readmes_must_link_every_file_and_directory() {
    let (_dir, repo) = repo(&[
        ("docs/README.md", "# Docs\n\n- [Design](design/README.md): the design.\n- [Spikes](spikes/)\n"),
        ("docs/design/README.md", "# Design\n\n- [Formats](formats.md): files.\n"),
        ("docs/design/formats.md", "# Formats\n"),
        ("docs/design/ui.md", "# UI\n"),
        ("docs/design/views/README.md", "# Views\n"),
        ("docs/spikes/editor.md", "# Editor\n"),
        ("docs/new/one.md", "# One\n"),
    ]);
    assert_eq!(
        messages(readmes(&repo)),
        [
            "docs/README.md:1: error: doesn't link `new`: give it a line with a one-line summary",
            "docs/design/README.md:1: error: doesn't link `ui.md`: give it a line with a one-line summary",
            "docs/design/README.md:1: error: doesn't link `views`: give it a line with a one-line summary",
            "docs/new:1: error: directory has no README.md indexing it",
            "docs/spikes:1: error: directory has no README.md indexing it",
        ]
    );
}

#[test]
fn links_and_anchors_must_resolve() {
    let doc = "# Top\n\n## Two words\n\nSee [b](b.md#part), [bad](b.md#nope), [self](#two-words),\n\
               [gone](missing.md), [dir](../docs/), [up](../../out.md), [web](https://x.org),\n\
               [made](../crates/longhand/manual/about.md), `[code](no.md)`.\n";
    let (_dir, repo) = repo(&[("docs/a.md", doc), ("docs/b.md", "# B\n\n## Part\n"), ("README.md", "[x](docs/b.md)")]);
    let mut allow = Allowlist::default();
    allow.generated.insert("crates/longhand/manual/about.md".into(), "build.rs".into());
    assert_eq!(
        messages(links(&repo, &allow)),
        [
            "docs/a.md:5: error: link `b.md#nope`: `docs/b.md` has no heading with anchor `#nope`",
            "docs/a.md:6: error: link `missing.md`: no such file `docs/missing.md`",
            "docs/a.md:6: error: link `../../out.md` leaves the repository",
        ]
    );
}

#[test]
fn mentions_must_resolve_unless_new() {
    let code = "//! See `docs/b.md#part` and `docs/b.md#nope`.\n// `docs/plan.md` (new), docs/gone.md\n";
    let (_dir, repo) = repo(&[
        ("crates/x/src/lib.rs", code),
        ("docs/b.md", "# B\n\n## Part\n\n```\ndocs/in-code.md\n```\n"),
        ("Cargo.toml", "# docs/b.md is fine; docs/c.md isn't\n"),
    ]);
    assert_eq!(
        messages(mentions(&repo, &Allowlist::default())),
        [
            "Cargo.toml:1: error: mentions `docs/c.md`: no such file `docs/c.md` (mark a doc still to be written \
             ` (new)`)",
            "crates/x/src/lib.rs:1: error: mentions `docs/b.md#nope`: `docs/b.md` has no heading with anchor \
             `#nope` (mark a doc still to be written ` (new)`)",
            "crates/x/src/lib.rs:2: error: mentions `docs/gone.md`: no such file `docs/gone.md` (mark a doc still \
             to be written ` (new)`)",
        ]
    );
}

#[test]
fn sizes_and_docs_follow_the_rules_and_the_allowlist() {
    let long = "//! Long.\n".to_owned() + &"x\n".repeat(MAX_RS_LINES);
    let words = |n: usize| "word ".repeat(n);
    let (_dir, repo) = repo(&[
        ("crates/a/src/long.rs", &long),
        ("crates/a/src/allowed.rs", &long),
        ("crates/a/src/short.rs", "\n//! Short.\n"),
        ("crates/a/src/nodoc.rs", "// Not a doc.\nfn x() {}\n"),
        ("docs/big.md", &words(3_001)),
        ("docs/table.md", &words(3_001)),
        ("docs/longish.md", &words(2_001)),
        ("AGENTS.md", &words(2_000)),
        ("crates/longhand/manual/story.md", &words(2_500)),
    ]);
    let allow = Allowlist::parse(
        "[[exception]]\npath = \"docs/table.md\"\nreason = \"one table\"\n\n\
         [[exception]]\npath = \"crates/a/src/allowed.rs\"\nreason = \"tables\"\n\n\
         [[exception]]\npath = \"crates/a/src/short.rs\"\nreason = \"was long\"\n",
    )
    .unwrap();
    let mut found = messages(rust_files(&repo, &allow));
    found.extend(messages(doc_sizes(&repo, &allow)));
    found.extend(messages(stale_allowances(&repo, &allow)));
    assert_eq!(
        found,
        [
            "crates/a/src/long.rs:501: error: 501 lines, over 500: split it along a clean seam",
            "crates/a/src/nodoc.rs:1: error: doesn't start with a `//!` doc saying what it holds",
            "crates/longhand/manual/story.md:1: info: 2,500 words, (the manual isn't held to the doc limit)",
            "docs/big.md:1: error: 3,001 words, over 3,000: split it into a directory with a README.md",
            "docs/longish.md:1: warning: 2,001 words, over 2,000: aim lower, or split it",
            "crates/xtask/lint-allow.toml:1: error: `crates/a/src/short.rs` is an exception but is within its \
             limit now: remove it",
        ]
    );
}
