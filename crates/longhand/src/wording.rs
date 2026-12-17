//! Tests that what the writer reads uses one word per thing
//! (`docs/design/ui/README.md#one-word-per-thing`): entry, not entity or
//! sheet; type, not entity type; event, fact and thread by name, not
//! record; Mark reviewed, not Mark confirmed; spelling and grammar, not
//! diagnostics. The old words stay where they are looked up rather than
//! read: search keywords, command names, files on disk, agents' tools.

use gpui::TestAppContext;

use crate::menus::{Item, MENUS};
use crate::settings::registry::{Scope, settings};

const OLD_WORDS: [&str; 9] =
    ["entity", "entities", "sheet", "sheets", "record", "records", "confirmed", "diagnostic", "diagnostics"];

/// Where the manual means another thing by one of them.
const OTHER_SENSES: [&str; 2] = ["a sheet in the middle of the editor area", "Keep a record of this export"];

/// The old words in `text`.
fn old_words(text: &str) -> Vec<&'static str> {
    let text = text.to_lowercase();
    // The editorial style sheet is distinct from a Codex entry.
    let mut previous = "";
    let mut words = Vec::new();
    for word in text.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()) {
        if previous != "style" || word != "sheet" {
            words.push(word);
        }
        previous = word;
    }
    OLD_WORDS.into_iter().filter(|old| words.contains(old)).collect()
}

/// Panics with every text that has an old word.
pub fn check(texts: impl IntoIterator<Item = String>) {
    let mut checked = 0;
    let wrong: Vec<String> = texts
        .into_iter()
        .inspect(|_| checked += 1)
        .filter_map(|text| {
            let old = old_words(&text);
            (!old.is_empty()).then(|| format!("{}: {text}", old.join(", ")))
        })
        .collect();
    assert!(checked > 0, "nothing was checked");
    assert!(wrong.is_empty(), "words the app no longer uses:\n{}", wrong.join("\n"));
}

#[test]
fn old_words_are_found() {
    assert_eq!(old_words("Go to entity…"), ["entity"]);
    assert_eq!(old_words("Story Records"), ["records"]);
    assert_eq!(old_words("Mark confirmed"), ["confirmed"]);
    assert!(old_words("New entry…").is_empty());
    assert!(old_words("Editorial · Style Sheet…").is_empty());
    assert_eq!(old_words("Copy the style sheet to a character sheet"), ["sheet"]);
}

#[gpui::test]
fn the_palette_uses_the_settled_words(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        crate::app::init_with(crate::config::Config::default(), None, cx);
        check(crate::commands::all(cx).into_iter().map(|c| c.title.to_string()));
    });
}

#[test]
fn the_menus_use_the_settled_words() {
    fn labels(items: &[Item], out: &mut Vec<String>) {
        for item in items {
            match item {
                Item::Command { label, .. } | Item::Preset { label, .. } => out.push((*label).to_owned()),
                Item::Submenu { label, items } => {
                    out.push((*label).to_owned());
                    labels(items, out);
                }
                Item::Separator | Item::RecentProjects => {}
            }
        }
    }
    let mut found = Vec::new();
    for menu in MENUS {
        labels(menu.items, &mut found);
    }
    check(found);
}

#[test]
fn the_places_keys_apply_use_the_settled_words() {
    check(crate::keymap::describe::PLACES.iter().map(|(_, place)| (*place).to_owned()));
}

#[test]
fn the_settings_use_the_settled_words() {
    let all = [Scope::Config, Scope::Novel].into_iter().flat_map(settings);
    check(all.flat_map(|s| [s.page, s.group, s.name, s.description]).map(str::to_owned));
}

/// Code, command names and the search keywords left out.
#[test]
fn the_manual_uses_the_settled_words() {
    let mut lines = Vec::new();
    for chapter in crate::manual::chapters() {
        for line in crate::manual::prose(chapter.source) {
            let line = OTHER_SENSES.iter().fold(line, |line, sense| line.replace(sense, ""));
            lines.push(format!("{}: {line}", chapter.file));
        }
    }
    check(lines);
}
