//! The Markdown reports: `upstream/EXCLUDED.md` and the manual's "About
//! themes" page.

use std::fmt::Write as _;

use super::{Category, Collected, Entry, Excluded, SourcesFile};
use crate::Collection;

/// A Markdown table cell: no pipes or line breaks.
fn cell(text: &str) -> String {
    text.replace('|', "\\|").replace(['\n', '\r'], " ")
}

/// A commit hash shortened to 12 digits.
fn short_commit(commit: &str) -> &str {
    commit.get(..12).unwrap_or(commit)
}

const CATEGORIES: [(Category, &str, &str); 4] = [
    (
        Category::License,
        "License unknown or not redistributable",
        "No license could be established for these, or their collection's research says they may not be redistributed.",
    ),
    (
        Category::Copyleft,
        "Copyleft",
        "These are under GPL, LGPL or CC-BY-SA terms, or inherit from such a theme. Compiled into Longhand they \
         would put its binary under those terms, so they are not bundled. They can still be imported.",
    ),
    (Category::Conversion, "Can't be converted", "These don't have the colors a Longhand theme needs."),
    (
        Category::Duplicate,
        "Duplicates",
        "The same theme in more than one collection is bundled once: from Helix, else kitty, else Ghostty.",
    ),
];

/// `upstream/EXCLUDED.md`: every theme left out, by reason.
pub fn excluded_markdown(collected: &Collected, sources: &SourcesFile) -> String {
    let mut md = String::new();
    md.push_str("# Themes left out\n\n");
    md.push_str(
        "<!-- Written by `cargo xtask themes update`; don't edit. -->\n\n\
         These themes from the upstream collections are not bundled with Longhand. The snapshots in this \
         directory hold only the bundled ones.\n\n",
    );
    for collection in [Collection::Helix, Collection::Kitty, Collection::Ghostty] {
        let source = sources.get(collection).expect("a collection");
        let left_out = collected.excluded.iter().filter(|e| e.collection == collection).count();
        // Writing to a `String` can't fail.
        writeln!(
            md,
            "- {}: {} bundled, {left_out} left out ({} at `{}`).",
            collection.label(),
            collected.count(collection),
            source.repository,
            short_commit(&source.commit),
        )
        .ok();
    }
    md.push('\n');
    for (category, title, about) in CATEGORIES {
        let rows: Vec<&Excluded> = collected.excluded.iter().filter(|e| e.category == category).collect();
        if rows.is_empty() {
            continue;
        }
        writeln!(md, "## {title} ({})\n\n{about}\n", rows.len()).ok();
        md.push_str("| Theme | Collection | File | Why |\n|---|---|---|---|\n");
        for e in rows {
            writeln!(
                md,
                "| {} | {} | `{}` | {} |",
                cell(&e.name),
                e.collection.label(),
                cell(&e.file),
                cell(&e.reason)
            )
            .ok();
        }
        md.push('\n');
    }
    md
}

/// A bundled theme, as the "About themes" page lists it.
#[derive(Debug, Clone, Copy)]
pub struct AboutRow<'a> {
    pub name: &'a str,
    pub mode: crate::Mode,
    pub collection: Collection,
    pub author: Option<&'a str>,
    pub license: &'a str,
    pub upstream: Option<&'a str>,
}

impl<'a> From<&'a Entry> for AboutRow<'a> {
    fn from(e: &'a Entry) -> Self {
        let t = &e.theme;
        Self {
            name: &t.name,
            mode: t.mode(),
            collection: e.collection,
            author: t.author.as_deref(),
            license: &e.license.spdx,
            upstream: t.upstream.as_deref(),
        }
    }
}

/// The manual's "About themes" page: every bundled theme with its
/// collection, author, license and upstream, then `EXCLUDED.md`.
pub fn about_markdown(bundled: &[AboutRow], sources: &SourcesFile, excluded_md: &str) -> String {
    let count = |c: Collection| bundled.iter().filter(|b| b.collection == c).count();
    let mut md = String::new();
    md.push_str("# About themes\n\n");
    // Writing to a `String` can't fail.
    writeln!(
        md,
        "Longhand comes with {} color themes: Longhand Light and Longhand Dark, and {} from Helix, {} from kitty \
         and {} from Ghostty, converted to Longhand themes when Longhand was built. Each keeps its upstream name, \
         author and license. Choose one with {{picker::Themes}}.\n",
        bundled.len(),
        count(Collection::Helix),
        count(Collection::Kitty),
        count(Collection::Ghostty),
    )
    .ok();
    md.push_str(
        "Themes whose license couldn't be established as allowing redistribution, copyleft themes, and \
         duplicates are left out; they are listed at the end of this page. Any of them can still be imported \
         with {workspace::ImportTheme}.\n\n## Collections\n\n",
    );
    for (collection, what) in [
        (Collection::Helix, "the themes in Helix's `runtime/themes`"),
        (Collection::Kitty, "kitty-themes, the themes kitty's theme kitten offers"),
        (Collection::Ghostty, "the themes Ghostty ships, from iTerm2-Color-Schemes"),
    ] {
        let s = sources.get(collection).expect("a collection");
        let at = s
            .tag
            .as_deref()
            .map_or_else(|| format!("commit `{}`", short_commit(&s.commit)), |t| format!("`{t}`"));
        writeln!(
            md,
            "- **{}**: {what}, {} at {at} ({}); the collection is under {}.",
            collection.label(),
            s.repository,
            s.date.split('T').next().unwrap_or(&s.date),
            s.license
        )
        .ok();
    }
    md.push_str("\n## Bundled themes\n\n| Theme | Mode | Collection | Author | License |\n|---|---|---|---|---|\n");
    for row in bundled {
        let name = match row.upstream {
            Some(url) => format!("[{}]({url})", cell(row.name)),
            None => cell(row.name),
        };
        let (mode, collection, author) = (row.mode.label(), row.collection.label(), cell(row.author.unwrap_or("")));
        writeln!(md, "| {name} | {mode} | {collection} | {author} | {} |", cell(row.license)).ok();
    }
    md.push('\n');
    // EXCLUDED.md, one heading level down, without its own title and note.
    let body = excluded_md.split_once('\n').map_or("", |(_, rest)| rest);
    let body: Vec<&str> = body.lines().filter(|l| !l.starts_with("<!--")).collect();
    md.push_str("## Themes left out\n");
    for line in body {
        if line.starts_with('#') {
            md.push('#');
        }
        md.push_str(line);
        md.push('\n');
    }
    md
}
