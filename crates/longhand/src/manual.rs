//! The user manual (`docs/design/ui/help.md`): Markdown chapters in
//! `crates/longhand/manual/`, built into the binary, shown by [`view`].
//!
//! Keys are written as the command's name in braces, `{workspace::Save}`,
//! and shown as the key that runs it in the active keymap ([`expand`]).
//! Sections are the chapters' headings, down to `###`; a section's anchor is
//! its heading in GitHub's style (`## The command palette` →
//! `the-command-palette`), so `[the palette](keyboard.md#the-command-palette)`
//! links to it.
//!
//! A section can list other words it should be found by, in a comment under
//! its heading: `<!-- keywords: typeface, font size -->` ([`keywords`]).

use std::sync::OnceLock;

use gpui_kit::{App, Global, KeyContext};

pub mod search;
pub mod view;

/// The chapters, in reading order: file name and text.
const FILES: &[(&str, &str)] = &[
    ("getting-started.md", include_str!("../manual/getting-started.md")),
    ("writing.md", include_str!("../manual/writing.md")),
    ("structure.md", include_str!("../manual/structure.md")),
    ("planning.md", include_str!("../manual/planning.md")),
    ("keyboard.md", include_str!("../manual/keyboard.md")),
    ("codex.md", include_str!("../manual/codex.md")),
    ("notes.md", include_str!("../manual/notes.md")),
    ("annotations.md", include_str!("../manual/annotations.md")),
    ("story.md", include_str!("../manual/story.md")),
    ("revision.md", include_str!("../manual/revision.md")),
    ("goals.md", include_str!("../manual/goals.md")),
    ("agents.md", include_str!("../manual/agents.md")),
    ("files.md", include_str!("../manual/files.md")),
    ("export.md", include_str!("../manual/export.md")),
    ("appearance.md", include_str!("../manual/appearance.md")),
    ("settings.md", include_str!("../manual/settings.md")),
    ("configuration.md", include_str!("../manual/configuration.md")),
];

/// The last chapter, generated from the bundled themes.
const ABOUT_THEMES: &str = "about-themes.md";

/// Which section of the manual explains the focused panel, by key context.
/// The first entry whose context is anywhere in the focused element's
/// context stack wins, so a panel inside another comes before it (an entity
/// sheet's prose is a `SceneEditor` inside `EntitySheet`).
pub const CONTEXT_HELP: &[(&str, &str)] = &[
    ("Picker", "keyboard.md#pickers"),
    ("Manual", "getting-started.md#getting-help"),
    ("Settings", "settings.md"),
    ("Progress", "goals.md#the-progress-view"),
    ("ImportView", "export.md#importing-a-manuscript"),
    ("CalendarEditor", "story.md#calendars"),
    ("DatePanel", "story.md#choosing-a-date"),
    ("RecordSheet", "story.md#event-fact-and-thread-forms"),
    ("TimelineView", "story.md#the-timeline"),
    ("KnowledgeView", "story.md#the-knowledge-matrix"),
    ("ThreadGraph", "story.md#the-thread-graph"),
    ("IssuesView", "story.md#issues"),
    ("Corkboard", "planning.md#the-corkboard"),
    ("Outline", "planning.md#the-outline"),
    ("ReadingPage", "planning.md#continuous-draft"),
    ("TypeEditor", "codex.md#types"),
    // Around a note's sheet or editor.
    ("Note", "notes.md"),
    ("EntitySheet", "codex.md#entries"),
    ("SceneEditor", "writing.md"),
    ("Inspector", "structure.md#the-inspector"),
    ("Search", "writing.md#find-and-replace-in-the-project"),
    ("BottomPanel", "keyboard.md#the-bottom-panel"),
    ("Binder", "structure.md#the-binder"),
    ("Workspace", "getting-started.md"),
];

/// Where F1 goes when nothing in [`CONTEXT_HELP`] is focused.
pub const DEFAULT_HELP: &str = "getting-started.md";

/// The section of the manual for the focused element, given its context
/// stack (outermost first).
pub fn help_for(stack: &[KeyContext]) -> &'static str {
    CONTEXT_HELP
        .iter()
        .find(|(context, _)| stack.iter().any(|c| c.contains(context)))
        .map_or(DEFAULT_HELP, |(_, section)| section)
}

/// A section F1 should open instead of the one for the focused element:
/// set by a picker, which isn't inside the workspace, before it hands F1
/// over.
pub struct HelpRequest(pub &'static str);

impl Global for HelpRequest {}

pub struct Chapter {
    /// `keyboard.md`.
    pub file: &'static str,
    /// The text of its `# ` heading.
    pub title: String,
    /// Its Markdown, with placeholders.
    pub source: &'static str,
}

/// Every chapter, in order.
pub fn chapters() -> &'static [Chapter] {
    static CHAPTERS: OnceLock<Vec<Chapter>> = OnceLock::new();
    CHAPTERS.get_or_init(|| {
        FILES
            .iter()
            .copied()
            .chain([(ABOUT_THEMES, crate::theme::about_themes_markdown())])
            .map(|(file, source)| {
                let title = headings(source)
                    .into_iter()
                    .find(|h| h.level == 1)
                    .map_or_else(|| file.trim_end_matches(".md").to_owned(), |h| h.title);
                Chapter { file, title, source }
            })
            .collect()
    })
}

pub fn chapter_index(file: &str) -> Option<usize> {
    chapters().iter().position(|c| c.file == file)
}

/// A heading in a chapter's Markdown.
#[derive(Debug, Clone, PartialEq)]
pub struct Heading {
    /// 1 for `#`, 2 for `##`, 3 for `###`.
    pub level: usize,
    /// The heading's text, without Markdown marks.
    pub title: String,
    pub anchor: String,
    /// Byte offset of the heading's line.
    pub offset: usize,
}

/// Lines with their byte offsets, and whether each is inside a fenced code
/// block (or is a fence).
fn lines(text: &str) -> impl Iterator<Item = (usize, &str, bool)> {
    let mut fence: Option<&str> = None;
    let mut offset = 0;
    text.split_inclusive('\n').map(move |line| {
        let start = offset;
        offset += line.len();
        let trimmed = line.trim_start();
        let marker = ["```", "~~~"].into_iter().find(|m| trimmed.starts_with(m));
        let in_code = match (fence, marker) {
            (Some(open), Some(m)) if m == open => {
                fence = None;
                true
            }
            (Some(_), _) => true,
            (None, Some(m)) => {
                fence = Some(m);
                true
            }
            (None, None) => false,
        };
        (start, line.trim_end_matches(['\n', '\r']), in_code)
    })
}

/// The `#`, `##` and `###` headings of a chapter, outside code blocks.
pub fn headings(text: &str) -> Vec<Heading> {
    lines(text)
        .filter(|(_, _, code)| !code)
        .filter_map(|(offset, line, _)| {
            let after_marks = line.trim_start_matches('#');
            let level = line.len() - after_marks.len();
            let rest = after_marks.strip_prefix(' ')?;
            (1..=3).contains(&level).then(|| {
                let title = plain(rest.trim());
                Heading { level, anchor: slug(&title), title, offset }
            })
        })
        .collect()
}

/// A heading's text without Markdown marks: `` `config.toml` `` → `config.toml`.
fn plain(text: &str) -> String {
    text.chars().filter(|c| !matches!(c, '`' | '*' | '_')).collect()
}

/// A heading's anchor, as GitHub makes them: lowercase, letters, digits and
/// hyphens kept, spaces made hyphens, the rest dropped.
pub fn slug(title: &str) -> String {
    title
        .chars()
        .filter_map(|c| match c {
            ' ' => Some('-'),
            '-' | '_' => Some(c),
            c if c.is_alphanumeric() => Some(c),
            _ => None,
        })
        .flat_map(char::to_lowercase)
        .collect()
}

/// Where a link in `from` (a chapter's file) goes: a chapter and maybe a
/// section's anchor. `None` for links out of the manual (`https:`).
pub fn resolve_link(from: &str, href: &str) -> Option<(usize, Option<String>)> {
    if href.contains("://") || href.starts_with("mailto:") {
        return None;
    }
    let (file, anchor) = match href.split_once('#') {
        Some((file, anchor)) => (file, Some(anchor.to_owned())),
        None => (href, None),
    };
    let file = if file.is_empty() { from } else { file.trim_start_matches("./") };
    Some((chapter_index(file)?, anchor.filter(|a| !a.is_empty())))
}

/// A place in the manual, `chapter.md` or `chapter.md#anchor`, resolved:
/// the chapter, and the anchor if the chapter has that section.
pub fn locate(location: &str) -> Option<(usize, Option<String>)> {
    let file = location.split_once('#').map_or(location, |(f, _)| f);
    let (chapter, anchor) = resolve_link(file, location)?;
    let source = chapters().get(chapter)?.source;
    let anchor = anchor.filter(|a| headings(source).iter().any(|h| &h.anchor == a));
    Some((chapter, anchor))
}

/// The targets of a chapter's Markdown links, `[text](target)`, outside
/// code.
#[cfg(test)]
pub fn links(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    for (_, line, code) in lines(text) {
        if code {
            continue;
        }
        let line = without_code_spans(line);
        let mut rest = line.as_str();
        while let Some(ix) = rest.find("](") {
            let after = &rest[ix + 2..];
            let Some(end) = after.find(')') else { break };
            found.push(after[..end].trim().to_owned());
            rest = &after[end..];
        }
    }
    found
}

/// `line` with the contents of its `` `code spans` `` blanked out.
#[cfg(test)]
fn without_code_spans(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut in_code = false;
    for c in line.chars() {
        if c == '`' {
            in_code = !in_code;
            out.push(c);
        } else if in_code {
            out.push(' ');
        } else {
            out.push(c);
        }
    }
    out
}

/// The lines a writer reads as words: without comments, code and keys.
#[cfg(test)]
pub fn prose(text: &str) -> Vec<String> {
    let text = expand_with(text, |_| Some("key".to_owned()));
    lines(&text).filter(|(_, _, code)| !code).map(|(_, line, _)| without_code_spans(line)).collect()
}

/// The command names in a chapter's `{namespace::Command}` placeholders,
/// outside code.
#[cfg(test)]
pub fn placeholders(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    expand_with(text, |name| {
        found.push(name.to_owned());
        None
    });
    found
}

/// Whether `text` is a command name: `snake_case::CamelCase`.
fn is_command_name(text: &str) -> bool {
    let Some((namespace, name)) = text.split_once("::") else { return false };
    !namespace.is_empty()
        && namespace.chars().all(|c| c.is_ascii_lowercase() || c == '_')
        && name.chars().next().is_some_and(|c| c.is_ascii_uppercase())
        && name.chars().all(|c| c.is_ascii_alphanumeric())
}

/// The chapter as shown: HTML comments dropped, and each placeholder
/// replaced by its keys in the active keymap, or "not bound".
pub fn expand(text: &str, cx: &App) -> String {
    expand_with(text, |name| crate::keys::keys_for_name(name, cx))
}

fn expand_with(text: &str, mut keys: impl FnMut(&str) -> Option<String>) -> String {
    let text = strip_comments(text);
    let mut out = String::with_capacity(text.len());
    for (_, line, code) in lines(&text) {
        if code {
            out.push_str(line);
            out.push('\n');
            continue;
        }
        let mut rest = line;
        let mut in_code = false;
        while !rest.is_empty() {
            let next = rest.find(['{', '`']);
            let Some(ix) = next else {
                out.push_str(rest);
                break;
            };
            let (before, after) = rest.split_at_checked(ix).expect("`find` gives a char boundary");
            out.push_str(before);
            if let Some(after_tick) = after.strip_prefix('`') {
                in_code = !in_code;
                out.push('`');
                rest = after_tick;
                continue;
            }
            // `after` starts with the `{` found above.
            let inner = after.strip_prefix('{').unwrap_or_default();
            let name = inner.split_once('}').filter(|(n, _)| !in_code && is_command_name(n));
            match name {
                Some((name, tail)) => {
                    match keys(name) {
                        Some(keys) if keys.contains('`') => out.push_str(&format!("`` {keys} ``")),
                        Some(keys) => out.push_str(&format!("`{keys}`")),
                        None => out.push_str("*not bound*"),
                    }
                    rest = tail;
                }
                None => {
                    out.push('{');
                    rest = inner;
                }
            }
        }
        out.push('\n');
    }
    out
}

/// `text` without `<!-- … -->` comments; a line that held only a comment
/// goes with it.
fn strip_comments(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find("<!--") {
        let (before, comment) = rest.split_at_checked(start).expect("`find` gives a char boundary");
        let Some((_, after)) = comment.split_once("-->") else { break };
        let line_start = before.rfind('\n').map_or(0, |i| i + 1);
        let (earlier_lines, line_before) = before.split_at_checked(line_start).expect("just after a newline");
        let alone = line_before.trim().is_empty() && after.split('\n').next().is_some_and(|l| l.trim().is_empty());
        if alone {
            out.push_str(earlier_lines);
            rest = after.split_once('\n').map_or("", |(_, r)| r);
        } else {
            out.push_str(before);
            rest = after;
        }
    }
    out.push_str(rest);
    out
}

/// A chapter split at its headings: the part before the first `##` (with
/// the title) and one part per `##` or `###` heading.
#[derive(Debug, Clone, PartialEq)]
pub struct Section {
    pub level: usize,
    pub title: String,
    /// Empty for the chapter's first part.
    pub anchor: String,
    /// Its Markdown, heading included.
    pub text: String,
}

/// Split a chapter's (expanded) Markdown into sections.
pub fn sections(text: &str) -> Vec<Section> {
    let headings: Vec<Heading> = headings(text).into_iter().filter(|h| h.level > 1).collect();
    let title = self::headings(text).into_iter().find(|h| h.level == 1).map(|h| h.title).unwrap_or_default();
    let mut starts: Vec<(usize, usize, String, String)> = vec![(0, 1, title, String::new())];
    starts.extend(headings.into_iter().map(|h| (h.offset, h.level, h.title, h.anchor)));
    let mut sections = Vec::with_capacity(starts.len());
    for (i, (start, level, title, anchor)) in starts.iter().enumerate() {
        let end = starts.get(i + 1).map_or(text.len(), |s| s.0);
        // Heading offsets are line starts in `text`, so the range is always there.
        let text = text.get(*start..end).unwrap_or_default().trim().to_owned();
        sections.push(Section { level: *level, title: title.clone(), anchor: anchor.clone(), text });
    }
    // A chapter that starts with a `##` has nothing before it.
    if sections.len() > 1 && sections.first().is_some_and(|s| s.text.is_empty()) {
        sections.remove(0);
    }
    sections
}

/// The words a section's Markdown (as written, comments in) lists to be
/// found by: `<!-- keywords: rename, change name -->`, comma-separated.
pub fn keywords(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut rest = text;
    while let Some((_, after)) = rest.split_once("<!--") {
        let Some((comment, tail)) = after.split_once("-->") else { break };
        if let Some(list) = comment.trim().strip_prefix("keywords:") {
            found.extend(list.split(',').map(str::trim).filter(|k| !k.is_empty()).map(str::to_owned));
        }
        rest = tail;
    }
    found
}

/// Each section's keywords, by anchor (empty for the chapter's first part),
/// from a chapter's source.
pub fn section_keywords(source: &str) -> Vec<(String, Vec<String>)> {
    sections(source).into_iter().map(|s| (s.anchor, keywords(&s.text))).filter(|(_, k)| !k.is_empty()).collect()
}

/// A section's text for searching: its words, without Markdown marks.
pub fn search_text(section: &Section) -> String {
    let body = section.text.split_once('\n').map_or("", |(_, body)| body);
    let mut out = String::with_capacity(body.len());
    let mut in_link_target = false;
    let mut previous = ' ';
    for c in body.chars() {
        match c {
            '(' if previous == ']' => in_link_target = true,
            ')' if in_link_target => in_link_target = false,
            _ if in_link_target => {}
            '*' | '_' | '`' | '#' | '[' | ']' | '|' | '>' => {}
            '\n' => out.push(' '),
            c => out.push(c),
        }
        previous = c;
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests;
