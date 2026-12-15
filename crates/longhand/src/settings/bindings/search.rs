//! Finding commands on the Key bindings page, as Settings' search finds
//! settings: by title (highlighted), then name (`workspace::Save`) or
//! keyword, then description, where every word of the query must appear.

use std::collections::HashSet;

use gpui_kit::{App, SharedString};

use crate::fuzzy;

/// A command, as the page lists it.
#[derive(Debug, Clone)]
pub struct CommandRow {
    pub name: &'static str,
    pub title: SharedString,
    /// What it does: the action's doc comment.
    pub description: Option<&'static str>,
    pub keywords: &'static [&'static str],
}

/// Every command the palette lists, by title.
pub fn commands(cx: &App) -> Vec<CommandRow> {
    let docs = cx.action_documentation();
    crate::commands::all(cx)
        .into_iter()
        .map(|c| CommandRow {
            name: c.name,
            title: c.title,
            description: docs.get(c.name).copied().map(first_paragraph),
            keywords: c.keywords,
        })
        .collect()
}

/// A doc comment's first paragraph, on one line.
fn first_paragraph(doc: &'static str) -> &'static str {
    doc.trim().split("\n\n").next().unwrap_or(doc).trim()
}

/// A command that matched, with the matched characters of its title.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    /// Its place in the list searched.
    pub index: usize,
    pub positions: Vec<usize>,
}

/// The commands that match `query`, best first. An empty query matches
/// every command, in order.
pub fn search(query: &str, commands: &[CommandRow]) -> Vec<Found> {
    let query = query.trim();
    if query.is_empty() {
        return (0..commands.len()).map(|index| Found { index, positions: Vec::new() }).collect();
    }
    let mut found = Vec::new();
    let mut seen = HashSet::new();
    let mut add = |index: usize, positions: Vec<usize>, found: &mut Vec<Found>| {
        if seen.insert(index) {
            found.push(Found { index, positions });
        }
    };
    for ranked in fuzzy::rank(query, commands.iter().map(|c| c.title.as_ref())) {
        add(ranked.index, ranked.positions, &mut found);
    }
    let others: Vec<(usize, &str)> = (commands.iter().enumerate())
        .flat_map(|(ix, c)| std::iter::once(c.name).chain(c.keywords.iter().copied()).map(move |text| (ix, text)))
        .collect();
    for ranked in fuzzy::rank(query, others.iter().map(|(_, text)| *text)) {
        if let Some((ix, _)) = others.get(ranked.index) {
            add(*ix, Vec::new(), &mut found);
        }
    }
    let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
    for (ix, command) in commands.iter().enumerate() {
        let Some(description) = command.description.map(str::to_lowercase) else { continue };
        if words.iter().all(|w| description.contains(w.as_str())) {
            add(ix, Vec::new(), &mut found);
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::{CommandRow, search};

    fn row(name: &'static str, title: &'static str, description: &'static str, keywords: &'static [&'static str]) -> CommandRow {
        CommandRow { name, title: title.into(), description: Some(description), keywords }
    }

    #[test]
    fn titles_then_names_and_keywords_then_descriptions() {
        let commands = [
            row("workspace::Checkpoint", "Checkpoint…", "Commit the project now, with a message.", &["snapshot"]),
            row("workspace::Save", "Save", "Write every change to disk now.", &[]),
            row("workspace::OpenSettings", "Settings…", "Open Settings: your own settings.", &["preferences"]),
        ];
        let first = |q: &str| search(q, &commands).first().map(|f| f.index);
        assert_eq!(first("save"), Some(1));
        assert_eq!(first("snapshot"), Some(0), "a keyword");
        assert_eq!(first("workspace::OpenSet"), Some(2), "a name");
        assert_eq!(first("disk now"), Some(1), "a description, every word");
        assert_eq!(first("preferences"), Some(2));
        assert_eq!(search("", &commands).len(), 3, "an empty query lists everything");
        assert!(search("zzzz", &commands).is_empty());
        assert_eq!(search("save", &commands).first().map(|f| f.positions.len()), Some(4), "the title's match, to highlight");
    }
}
