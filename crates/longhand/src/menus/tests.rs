//! Tests for the menu table and how menus are built from it.

use gpui::TestAppContext;
use gpui_kit::{App, Menu, MenuItem};

use super::table::{Item, MENUS};
use super::{Options, build, mnemonic, plain_name, tidy_separators};
use crate::config::{Config, Preset};

fn init(preset: Preset, cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        let mut config = Config::default();
        config.keymap.preset = preset;
        crate::app::init_with(config, None, cx);
    });
}

/// Every command name in the table, submenus included.
fn commands(items: &'static [Item], out: &mut Vec<&'static str>) {
    for item in items {
        match item {
            Item::Command { command, .. } | Item::Preset { command, .. } => out.push(command),
            Item::Submenu { items, .. } => commands(items, out),
            Item::Separator | Item::RecentProjects => {}
        }
    }
}

/// A menu's items as text: labels, `-` for separators, `Name >` for submenus,
/// `*` after a checked item.
fn labels(menu: &Menu) -> Vec<String> {
    menu.items
        .iter()
        .map(|item| match item {
            MenuItem::Separator => "-".to_owned(),
            MenuItem::Submenu(menu) => format!("{} >", menu.name),
            MenuItem::Action { name, checked: true, .. } => format!("{name} *"),
            MenuItem::Action { name, .. } => name.to_string(),
            MenuItem::SystemMenu(menu) => menu.name.to_string(),
        })
        .collect()
}

fn find<'a>(menus: &'a [Menu], name: &str) -> &'a Menu {
    menus.iter().find(|m| m.name.as_ref() == name).unwrap_or_else(|| panic!("no {name} menu"))
}

fn submenu<'a>(menu: &'a Menu, name: &str) -> &'a Menu {
    menu.items
        .iter()
        .find_map(|item| match item {
            MenuItem::Submenu(m) if m.name.as_ref() == name => Some(m),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no {name} submenu"))
}

#[gpui::test]
fn every_item_is_a_listed_command(cx: &mut TestAppContext) {
    init(Preset::Standard, cx);
    cx.update(|cx: &mut App| {
        let listed = crate::commands::all(cx);
        let mut names = Vec::new();
        for menu in MENUS {
            commands(menu.items, &mut names);
        }
        for name in names {
            assert!(cx.build_action(name, None).is_ok(), "{name} is not a command");
            // The text box's own commands are GPUI Kit's, which the palette doesn't list.
            if !name.starts_with("input::") {
                assert!(listed.iter().any(|c| c.name == name), "{name} isn't in the palette");
            }
        }
    });
}

#[test]
fn every_menu_has_its_own_letter() {
    let letters: Vec<char> = MENUS.iter().filter_map(|m| mnemonic(m.name)).collect();
    assert_eq!(letters.len(), MENUS.len(), "every menu has a letter");
    let mut unique = letters.clone();
    unique.sort_unstable();
    unique.dedup();
    assert_eq!(unique.len(), letters.len(), "{letters:?}");
    assert_eq!(plain_name("F&ormat"), "Format");
    assert_eq!(mnemonic("F&ormat"), Some('o'));
    assert_eq!(plain_name("Fish && &Chips"), "Fish & Chips");
    assert_eq!(mnemonic("Fish && &Chips"), Some('c'));
}

#[gpui::test]
fn the_menus_follow_the_design(cx: &mut TestAppContext) {
    init(Preset::Standard, cx);
    cx.update(|cx: &mut App| {
        let menus = build(Options { project: true, mnemonics: false }, cx);
        let names: Vec<&str> = menus.iter().map(|m| m.name.as_ref()).collect();
        assert_eq!(names, ["File", "Edit", "Format", "View", "Go", "Project", "Codex", "Revise", "Help"]);
        let file = labels(find(&menus, "File"));
        assert_eq!(
            &file[..6],
            ["New Project…", "Open Project…", "Open Recent >", "Open Archive…", "Close Project", "-"]
        );
        assert_eq!(file.last().map(String::as_str), Some("Quit"));
        let settings = file.iter().position(|l| l == "Settings…").expect("File has Settings…");
        assert_eq!(file.get(settings + 1).map(String::as_str), Some("Project Settings…"), "{file:?}");
        assert_eq!(
            labels(submenu(find(&menus, "File"), "Version Control")),
            ["Checkpoint…", "History", "Save Snapshot…", "Snapshots and Backups…", "Restore Version…", "-", "Check for Changes", "Push", "Large Files…"]
        );
        let revise = find(&menus, "Revise");
        assert_eq!(
            labels(submenu(find(&menus, "Edit"), "Next Time")),
            ["Leave a Reminder…", "Jump to Reminder", "Dismiss Reminder"]
        );
        assert_eq!(
            labels(revise),
            [
                "Move Selection to Cuts",
                "Save Scene Version…",
                "Scene Cuts…",
                "-",
                "Start Revision Pass…",
                "Stop Revision Pass",
                "Finish Scene Review",
                "Reopen Scene Review",
                "Next Scene to Review",
                "Manage Passes >",
                "-",
                "Review",
                "Spelling and Grammar",
                "Findings",
                "Findings >",
                "Editorial >",
                "Proposals >"
            ]
        );
        assert_eq!(
            labels(submenu(revise, "Manage Passes")),
            ["Accept All Marks in a Pass…", "Rename Pass…", "Recolor Pass…", "Delete Pass…"]
        );
        assert_eq!(
            labels(submenu(revise, "Proposals")),
            ["Accept Proposal", "Reject Proposal", "Undo Agent Task…"]
        );
        assert_eq!(
            labels(submenu(revise, "Findings")).len(),
            7,
            "the six commands on findings"
        );
        assert_eq!(
            labels(submenu(find(&menus, "View"), "Progress Options")),
            ["Switch Word and Revision Progress", "Set Daily Revision Goal…", "Choose Revision Scope…",
                "Toggle Writing Streak", "Toggle Projected Finish Date"],
        );
        let help = labels(find(&menus, "Help"));
        assert_eq!(help, ["Manual", "Search the Manual…", "Keyboard Reference", "-", "Open the Sample Novel", "-", "About Longhand"]);

        let marked = build(Options { project: true, mnemonics: true }, cx);
        assert_eq!(marked.first().map(|m| m.name.as_ref()), Some("&File"));
    });
}

#[gpui::test]
fn the_welcome_screen_has_file_view_and_help(cx: &mut TestAppContext) {
    init(Preset::Standard, cx);
    cx.update(|cx: &mut App| {
        let menus = build(Options { project: false, mnemonics: false }, cx);
        let names: Vec<&str> = menus.iter().map(|m| m.name.as_ref()).collect();
        assert_eq!(names, ["File", "View", "Help"]);
        assert_eq!(
            labels(find(&menus, "File")),
            ["New Project…", "Open Project…", "Open Recent >", "Open Archive…", "-", "Import >", "-", "Settings…", "Quit"]
        );
        assert_eq!(labels(submenu(find(&menus, "File"), "Import")), ["Manuscript…", "Scrivener Project…"]);
        assert_eq!(labels(find(&menus, "View")), ["Color Theme…", "Keymap >"]);
        let help = labels(find(&menus, "Help"));
        assert_eq!(help, ["Manual", "Search the Manual…", "Keyboard Reference", "-", "Open the Sample Novel", "-", "About Longhand"]);
        let recent = labels(submenu(find(&menus, "File"), "Open Recent"));
        assert_eq!(recent, ["No Recent Projects"]);
    });
}

#[gpui::test]
fn the_active_keymap_is_checked(cx: &mut TestAppContext) {
    init(Preset::Helix, cx);
    cx.update(|cx: &mut App| {
        let menus = build(Options { project: true, mnemonics: false }, cx);
        let keymap = labels(submenu(find(&menus, "View"), "Keymap"));
        assert_eq!(keymap, ["Standard", "Helix *", "Vim"]);
    });
}

#[gpui::test]
fn recent_projects_are_listed(cx: &mut TestAppContext) {
    init(Preset::Standard, cx);
    let dir = tempfile::tempdir().unwrap();
    let (a, b) = (dir.path().join("Harbour"), dir.path().join("Lighthouse"));
    std::fs::create_dir(&a).unwrap();
    std::fs::create_dir(&b).unwrap();
    cx.update(|cx: &mut App| {
        crate::recent_projects::add(&a, cx);
        crate::recent_projects::add(&b, cx);
        let menus = build(Options { project: false, mnemonics: false }, cx);
        let recent = labels(submenu(find(&menus, "File"), "Open Recent"));
        assert_eq!(recent.len(), 2);
        assert!(recent.first().unwrap().ends_with("Lighthouse"), "{recent:?}");
        assert!(recent.last().unwrap().ends_with("Harbour"), "{recent:?}");
    });
}

#[gpui::test]
fn mnemonics_are_bound_in_standard_only(cx: &mut TestAppContext) {
    let bound = |cx: &mut TestAppContext| {
        cx.update(|cx: &mut App| {
            let keymap = cx.key_bindings();
            let keymap = keymap.borrow();
            let open = super::OpenMenu { menu: "File".into() };
            keymap.bindings_for_action(&open).count()
        })
    };
    init(Preset::Standard, cx);
    assert_eq!(bound(cx), 1, "Alt+F opens File");
    cx.update(|cx: &mut App| {
        cx.global_mut::<Config>().keymap.preset = Preset::Vim;
        crate::keymap::reload(cx);
    });
    assert_eq!(bound(cx), 0, "Vim may bind Alt-letters");
}

#[test]
fn separators_only_between_items() {
    let item = |name: &'static str| MenuItem::action(name, crate::menus::FocusMenuBar);
    let tidied = tidy_separators(vec![
        MenuItem::Separator,
        item("a"),
        MenuItem::Separator,
        MenuItem::Separator,
        item("b"),
        MenuItem::Separator,
    ]);
    let shown: Vec<&str> = tidied
        .iter()
        .map(|i| match i {
            MenuItem::Action { name, .. } => name.as_ref(),
            _ => "-",
        })
        .collect();
    assert_eq!(shown, ["a", "-", "b"]);
}

#[gpui::test]
fn layout_menu_checks_only_the_active_layout(cx: &mut TestAppContext) {
    use crate::ui_state::Layout;
    init(Preset::Standard, cx);
    cx.update(|cx| {
        for layout in [Layout::Writing, Layout::Reviewing] {
            cx.set_global(layout);
            let menus = build(Options { project: true, mnemonics: false }, cx);
            let items = labels(submenu(find(&menus, "View"), "Layout"));
            let checked = items.into_iter().filter(|s| s.ends_with(" *")).collect::<Vec<_>>();
            assert_eq!(checked, [format!("{} *", layout.label())]);
        }
    });
}

#[gpui::test]
fn marks_menu_checks_the_visible_kinds(cx: &mut TestAppContext) {
    use crate::editor::MarkSettings;
    init(Preset::Standard, cx);
    cx.update(|cx| {
        let marks = MarkSettings { hide_suggestions: true, ..Default::default() };
        let checked = |cx: &App| {
            let menus = build(Options { project: true, mnemonics: false }, cx);
            labels(submenu(find(&menus, "View"), "Marks")).into_iter().filter(|s| s.ends_with(" *")).collect::<Vec<_>>()
        };
        cx.set_global(marks);
        assert_eq!(checked(cx), ["Entry Links *", "Comments *", "Findings *", "Revision Marks *", "Spelling and Grammar *"]);
        cx.set_global(MarkSettings { clean_page: true, ..marks });
        assert_eq!(checked(cx), ["Clean Page *"]);
    });
}
