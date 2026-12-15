//! Tests for the manual: anchors, links, keys and the F1 table.
use gpui::TestAppContext;

use super::*;

/// Commands milestone 7 is adding on other branches; the manual already
/// documents them. longhand(m7 merge): empty this once they exist.
const M7_PENDING: &[&str] = &[];

#[test]
fn anchors_follow_github() {
    assert_eq!(slug("The command palette"), "the-command-palette");
    assert_eq!(slug("Events, facts and threads"), "events-facts-and-threads");
    assert_eq!(slug("config.toml"), "configtoml");
    assert_eq!(slug("Spelling and grammar"), "spelling-and-grammar");
    assert_eq!(plain("`keymap.toml`"), "keymap.toml");
}

#[test]
fn headings_skip_code_blocks() {
    let text = "# Title\n\nIntro.\n\n```toml\n# not a heading\n```\n\n## One\n\nText\n\n### Two `x`\n#### Four\n";
    let found: Vec<_> = headings(text).into_iter().map(|h| (h.level, h.anchor)).collect();
    assert_eq!(found, [(1, "title".to_owned()), (2, "one".into()), (3, "two-x".into())]);
    let parts = sections(text);
    assert_eq!(parts.iter().map(|s| s.anchor.as_str()).collect::<Vec<_>>(), ["", "one", "two-x"]);
    assert!(parts[0].text.contains("# not a heading"), "code stays in its section");
    assert!(parts[2].text.contains("#### Four"));
}

#[test]
fn placeholders_become_keys_outside_code() {
    let text = "Press {workspace::Save} or {picker::Scenes}.\n<!-- m7: check -->\nNot `{workspace::Save}`, {not a command}.\n\n```\n{workspace::Save}\n```\n";
    let out = expand_with(text, |name| (name == "workspace::Save").then(|| "Ctrl+S".to_owned()));
    assert_eq!(
        out,
        "Press `Ctrl+S` or *not bound*.\nNot `{workspace::Save}`, {not a command}.\n\n```\n{workspace::Save}\n```\n"
    );
    assert_eq!(placeholders(text), ["workspace::Save", "picker::Scenes"]);
    assert_eq!(strip_comments("a <!-- x --> b\n"), "a  b\n", "a comment inside a line");
}

#[test]
fn links_resolve_to_chapters_and_anchors() {
    assert_eq!(links("See [pickers](keyboard.md#pickers) and `[x](y)`.\n"), ["keyboard.md#pickers"]);
    let keyboard = chapter_index("keyboard.md").unwrap();
    assert_eq!(resolve_link("writing.md", "keyboard.md#pickers"), Some((keyboard, Some("pickers".into()))));
    assert_eq!(resolve_link("keyboard.md", "#presets"), Some((keyboard, Some("presets".into()))));
    assert_eq!(resolve_link("writing.md", "https://example.com"), None);
    assert_eq!(resolve_link("writing.md", "nowhere.md"), None);
}

#[test]
fn every_chapter_has_one_title_and_unique_anchors() {
    for chapter in chapters() {
        let headings = headings(chapter.source);
        assert_eq!(headings.iter().filter(|h| h.level == 1).count(), 1, "{}: one `# ` title", chapter.file);
        assert_eq!(headings.first().map(|h| h.level), Some(1), "{}: starts with its title", chapter.file);
        let mut anchors: Vec<_> = headings.iter().map(|h| h.anchor.as_str()).collect();
        anchors.sort_unstable();
        let before = anchors.len();
        anchors.dedup();
        assert_eq!(anchors.len(), before, "{}: two headings with one anchor", chapter.file);
    }
}

/// Whether `location` (`chapter.md` or `chapter.md#anchor`) is a place in
/// the manual.
fn exists(location: &str) -> bool {
    let (file, anchor) = location.split_once('#').map_or((location, None), |(f, a)| (f, Some(a)));
    let Some(chapter) = chapter_index(file) else { return false };
    anchor.is_none_or(|a| headings(chapters()[chapter].source).iter().any(|h| h.anchor == a))
}

#[test]
fn every_internal_link_resolves() {
    let mut broken = Vec::new();
    for chapter in chapters() {
        for target in links(chapter.source) {
            if target.contains("://") || target.starts_with("mailto:") {
                continue;
            }
            let location = if target.starts_with('#') { format!("{}{target}", chapter.file) } else { target.clone() };
            if !exists(&location) {
                broken.push(format!("{}: ({target})", chapter.file));
            }
        }
    }
    assert!(broken.is_empty(), "links to nowhere:\n{}", broken.join("\n"));
}

#[test]
fn every_help_context_names_a_section() {
    for (context, section) in CONTEXT_HELP.iter().chain([&("default", DEFAULT_HELP)]) {
        assert!(exists(section), "F1 in {context} opens {section}, which isn't in the manual");
    }
}

#[test]
fn help_picks_the_innermost_panel() {
    let stack = |names: &[&str]| names.iter().map(|n| KeyContext::parse(n).unwrap()).collect::<Vec<_>>();
    assert_eq!(help_for(&stack(&["Workspace", "EntitySheet", "SceneEditor", "Input"])), "codex.md#entity-sheets");
    assert_eq!(help_for(&stack(&["Workspace", "SceneEditor", "Input"])), "writing.md");
    assert_eq!(help_for(&stack(&["Workspace", "Binder", "Tree"])), "structure.md#the-binder");
    assert_eq!(help_for(&stack(&["Longhand"])), DEFAULT_HELP);
}

#[gpui::test]
fn every_placeholder_names_a_command(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        crate::app::init_with(crate::config::Config::default(), None, cx);
        let mut unknown = Vec::new();
        for chapter in chapters() {
            for name in placeholders(chapter.source) {
                if !M7_PENDING.contains(&name.as_str()) && cx.build_action(&name, None).is_err() {
                    unknown.push(format!("{}: {{{name}}}", chapter.file));
                }
            }
        }
        assert!(unknown.is_empty(), "not commands:\n{}", unknown.join("\n"));
    });
}

#[test]
fn keywords_come_from_comments_under_headings() {
    let text = "# Title\n<!-- keywords: intro -->\n\n## Fonts\n<!-- keywords: typeface, font size , -->\n\nText.\n\n## Plain\n\n<!-- m7: check -->\nNone.\n";
    assert_eq!(keywords("a <!-- keywords: x, y z --> b <!-- keywords: w -->"), ["x", "y z", "w"]);
    assert_eq!(keywords("<!-- m7: check -->"), Vec::<String>::new());
    let found = section_keywords(text);
    assert_eq!(
        found,
        [("".to_owned(), vec!["intro".to_owned()]), ("fonts".into(), vec!["typeface".into(), "font size".into()])]
    );
    assert!(!expand_with(text, |_| None).contains("keywords"), "not shown on the page");
}

/// Every `keywords` comment in the manual lists some, directly under its
/// section's heading, and none repeats the section's title.
#[test]
fn manual_keywords_are_well_formed() {
    let mut problems = Vec::new();
    for chapter in chapters() {
        for section in sections(chapter.source) {
            // The heading's line, then the comment.
            let under_heading = section.text.lines().nth(1).is_some_and(|l| l.starts_with("<!-- keywords:"));
            let comments = section.text.matches("<!-- keywords").count();
            if comments > 1 || (comments == 1 && (!under_heading || keywords(&section.text).is_empty())) {
                problems.push(format!("{}#{}: one keywords comment, right under the heading", chapter.file, section.anchor));
            }
            let title = section.title.to_lowercase();
            for keyword in keywords(&section.text) {
                if keyword.to_lowercase() == title {
                    problems.push(format!("{}#{}: “{keyword}” is the title", chapter.file, section.anchor));
                }
            }
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}
