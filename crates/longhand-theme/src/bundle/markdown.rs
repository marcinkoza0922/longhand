//! The Markdown reports: `upstream/EXCLUDED.md` and the manual's "About
//! themes" page.

use std::fmt::Write as _;

use super::{Entry, Selection, SourcesFile};
use crate::Collection;

/// A Markdown table cell: no pipes or line breaks.
fn cell(text: &str) -> String {
    text.replace('|', "\\|").replace(['\n', '\r'], " ")
}

/// A commit hash shortened to 12 digits.
fn short_commit(commit: &str) -> &str {
    commit.get(..12).unwrap_or(commit)
}

/// `upstream/EXCLUDED.md`: how the bundled themes were picked, and the ones
/// all three collections have that are left out.
pub fn excluded_markdown(selection: &Selection, sources: &SourcesFile) -> String {
    let mut md = String::new();
    md.push_str("# Themes left out\n\n<!-- Written by `cargo xtask themes update`; don't edit. -->\n\n");
    // Writing to a `String` can't fail.
    writeln!(
        md,
        "Longhand bundles the color themes that Helix, kitty and Ghostty all ship: {} themes are in all three, and \
         {} of them are bundled. The collections have many more:\n",
        selection.bundled.len() + selection.excluded.len(),
        selection.bundled.len(),
    )
    .ok();
    for (collection, found) in &selection.found {
        let source = sources.get(*collection).expect("a collection");
        let commit = short_commit(&source.commit);
        writeln!(md, "- {}: {found} themes ({} at `{commit}`).", collection.label(), source.repository).ok();
    }
    if selection.excluded.is_empty() {
        return md;
    }
    md.push_str(
        "\nThese are in all three, but no version of them can be bundled. A copyleft theme compiled into Longhand \
         would put its binary under the theme's terms.\n\n| Theme | Why |\n|---|---|\n",
    );
    for e in &selection.excluded {
        let why: Vec<String> = e.reasons.iter().map(|(c, reason)| format!("{}: {reason}", c.label())).collect();
        writeln!(md, "| {} | {} |", cell(&e.name), cell(&why.join("; "))).ok();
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
    let mut md = String::new();
    md.push_str("# About themes\n\n");
    // Writing to a `String` can't fail.
    writeln!(
        md,
        "Besides its own Longhand Light and Longhand Dark, Longhand comes with {} color themes: the ones that \
         Helix, kitty and Ghostty all have, converted to Longhand themes when Longhand was built. Each keeps its \
         upstream name, author and license. Choose one with {{picker::Themes}}.\n",
        bundled.len(),
    )
    .ok();
    md.push_str(
        "Any other theme from these collections can be imported with {workspace::ImportTheme}.\n\n\
         ## Collections\n\n",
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
