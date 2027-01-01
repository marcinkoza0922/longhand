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
            Item::Separator | Item::RecentProjects | Item::Split => {}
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
fn folder_combination_requires_a_compatible_folder(cx: &mut TestAppContext) {
    init(Preset::Standard, cx);
    cx.update(|cx: &mut App| {
        for state in [false, true] {
            cx.set_global(super::MenuToggles { folder_combination: state, ..Default::default() });
            let menus = build(Options { project: true, mnemonics: false }, cx);
            let manuscript = submenu(find(&menus, "Story"), "Manuscript");
            let enabled = manuscript.items.iter().find_map(|item| match item {
                MenuItem::Action { name, disabled, .. } if name.as_ref() == "Combine Folder into One File…" => Some(!disabled),
                _ => None,
            });
            assert_eq!(enabled, Some(state));
        }
    });
}

#[gpui::test]
fn the_menus_follow_the_design(cx: &mut TestAppContext) {
    init(Preset::Standard, cx);
    cx.update(|cx: &mut App| {
        let menus = build(Options { project: true, mnemonics: false }, cx);
        let names: Vec<&str> = menus.iter().map(|m| m.name.as_ref()).collect();
        assert_eq!(names, ["File", "Edit", "Media", "Format", "View", "Go", "Story", "Help"]);
        let file = labels(find(&menus, "File"));
        assert_eq!(
            &file[..8],
            ["New Project…", "Open Project…", "Open Recent >", "Open Project Archive…", "-", "New Document…", "New Folder…", "New Manuscript…"]
        );
        assert_eq!(
            labels(submenu(find(&menus, "File"), "Import")),
            ["Document…", "Files…", "Web Bookmark…", "Scrivener Project…"]
        );
        for old in [
            "New Note…", "New Page…", "New Research Page…", "New Notes or Research Folder…",
            "Add Research…", "Add Files…", "Add Web Page…", "Browse Folder Images…",
        ] {
            assert!(!file.iter().any(|item| item.eq_ignore_ascii_case(old)));
        }
        assert_eq!(file.last().map(String::as_str), Some("Quit"));
        let settings = file.iter().position(|l| l == "Settings…").expect("File has Settings…");
        assert_eq!(file.get(settings + 1).map(String::as_str), Some("Manuscript Settings…"), "{file:?}");
        assert_eq!(
            labels(submenu(find(&menus, "File"), "Version Control")),
            ["Checkpoint…", "History", "Save Snapshot…", "Snapshots and Backups…", "Restore Version…", "-", "Check for Changes", "Push", "Large Files…"]
        );
        assert_eq!(
            labels(submenu(find(&menus, "Edit"), "Reminder")),
            ["Leave a Reminder…", "Jump to Reminder", "Dismiss Reminder"]
        );
        let edit_labels = labels(find(&menus, "Edit"));
        let paste_ix = edit_labels.iter().position(|l| l == "Paste").expect("Edit has Paste");
        assert_eq!(edit_labels.get(paste_ix + 1).map(String::as_str), Some("Paste as Plain Text"));
        assert!(!labels(find(&menus, "Format")).contains(&"Paste as Plain Text".to_owned()));
        assert_eq!(crate::keys::keys_for_name("input::Paste", cx).as_deref(), Some("Ctrl+V"));
        assert_eq!(crate::keys::keys_for_name("scene_editor::PastePlain", cx).as_deref(), Some("Ctrl+Shift+V"));
        let cuts_disabled = |menu: &Menu| {
            menu.items.iter().find_map(|item| match item {
                MenuItem::Action { name, disabled, .. } if name.as_ref() == "Scene Cuts…" => Some(*disabled),
                _ => None,
            })
        };
        assert_eq!(cuts_disabled(find(&menus, "Edit")), Some(true));
        cx.set_global(super::MenuToggles { has_cuts: true, ..Default::default() });
        let menus_with_cuts = build(Options { project: true, mnemonics: false }, cx);
        assert_eq!(cuts_disabled(find(&menus_with_cuts, "Edit")), Some(false));
        cx.set_global(super::MenuToggles::default());
        let go = find(&menus, "Go");
        let go_labels = labels(go);
        assert!(go_labels.contains(&"Open Command Palette".to_owned()), "{go_labels:?}");
        assert!(go_labels.contains(&"Go to Codex Entry".to_owned()), "{go_labels:?}");
        assert!(go_labels.contains(&"Next Review Item".to_owned()), "{go_labels:?}");
        assert!(go_labels.contains(&"Previous Review Item".to_owned()), "{go_labels:?}");
        assert!(!go_labels.contains(&"Next Spelling or Grammar Issue".to_owned()), "{go_labels:?}");
        assert!(!go_labels.contains(&"Previous Spelling or Grammar Issue".to_owned()), "{go_labels:?}");
        let go_to_entry_disabled = |menu: &Menu| {
            menu.items.iter().find_map(|item| match item {
                MenuItem::Action { name, disabled, .. } if name.as_ref() == "Go to Codex Entry" => Some(*disabled),
                _ => None,
            })
        };
        let unlink_entry_disabled = |menu: &Menu| {
            menu.items.iter().find_map(|item| match item {
                MenuItem::Action { name, disabled, .. } if name.as_ref() == "Unlink Entry" => Some(*disabled),
                _ => None,
            })
        };
        assert_eq!(go_to_entry_disabled(go), Some(true));
        assert_eq!(unlink_entry_disabled(find(&menus, "Story")), Some(true));
        cx.set_global(crate::editor::ProseSelection { codex_entry: true, ..Default::default() });
        let menus_on_entry = build(Options { project: true, mnemonics: false }, cx);
        assert_eq!(go_to_entry_disabled(find(&menus_on_entry, "Go")), Some(false));
        assert_eq!(unlink_entry_disabled(find(&menus_on_entry, "Story")), Some(false));
        cx.set_global(crate::editor::ProseSelection::default());
        let story = find(&menus, "Story");
        assert_eq!(
            labels(story),
            ["New Codex Entry…", "Link to Entry…", "Unlink Entry", "Mark Up to Date", "-", "Highlight",
              "Highlight Color…", "Add Comment…", "Suggesting", "Suggest Change…", "-",
             "Issues", "Report Issue…", "Add to Issue…", "Scene Review >", "-", "Manuscript >", "Agent >"]
        );
        assert_eq!(labels(submenu(story, "Scene Review")), ["Mark Scene Reviewed", "Reopen Scene Review", "Next Scene to Review"]);
        assert_eq!(
            labels(submenu(story, "Manuscript")),
            ["Exclude / Include in Draft", "Collation Hint…", "Assign Collation Hints…", "Convert to Folder",
             "Combine Folder into One File…", "-", "Explore Manuscript Datasets…"]
        );
        assert_eq!(crate::keys::keys_for_name("workspace::ShowDiagnostics", cx).as_deref(), Some("Ctrl+Shift+D"));
        let view = labels(find(&menus, "View"));
        assert!(view.contains(&"Open Item in Other Pane".to_owned()));
        assert!(!view.contains(&"Open Selection in Other Pane".to_owned()));
        assert!(view.contains(&"Draft".to_owned()));
        assert!(view.contains(&"Reading Mode".to_owned()));
        assert!(view.contains(&"History".to_owned()));
        let close_pane_disabled = |menu: &Menu| {
            menu.items.iter().find_map(|item| match item {
                MenuItem::Action { name, disabled, .. } if name.as_ref() == "Close Pane" => Some(*disabled),
                _ => None,
            })
        };
        assert_eq!(close_pane_disabled(find(&menus, "View")), Some(true));
        cx.set_global(super::MenuToggles { two_panes: true, ..Default::default() });
        let menus_two_panes = build(Options { project: true, mnemonics: false }, cx);
        assert_eq!(close_pane_disabled(find(&menus_two_panes, "View")), Some(false));
        cx.set_global(super::MenuToggles::default());
        assert_eq!(
            labels(submenu(story, "Agent")),
            ["Approve Agent Item", "Undo Agent Task…", "Open Agent", "Choose Agent…", "-", "Agent Instructions…"]
        );
        let help = labels(find(&menus, "Help"));
        assert_eq!(help, ["Manual", "Search Manual", "Keyboard Reference", "-", "Open the Sample Novel", "-", "About Longhand…"]);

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
            ["New Project…", "Open Project…", "Open Recent >", "Open Project Archive…", "-", "Import >", "-", "Settings…", "Quit"]
        );
        assert_eq!(labels(submenu(find(&menus, "File"), "Import")), ["Document…", "Scrivener Project…"]);
        assert_eq!(labels(find(&menus, "View")), ["Color Theme…", "Keymap >"]);
        let help = labels(find(&menus, "Help"));
        assert_eq!(help, ["Manual", "Search Manual", "Keyboard Reference", "-", "Open the Sample Novel", "-", "About Longhand…"]);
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
        assert_eq!(checked(cx), ["Entry Links *", "Comments *", "Highlights *", "Issues *", "Spelling and Grammar *"]);
        cx.set_global(MarkSettings { clean_page: true, ..marks });
        assert_eq!(checked(cx), ["Hide All Marks *", "Highlights *"]);
    });
}

#[gpui::test]
fn view_toggles_reflect_menu_toggles_and_typewriter(cx: &mut TestAppContext) {
    use super::MenuToggles;
    init(Preset::Standard, cx);
    cx.update(|cx| {
        let checked = |cx: &App| {
            let menus = build(Options { project: true, mnemonics: false }, cx);
            labels(find(&menus, "View")).into_iter().filter(|s| s.ends_with(" *")).collect::<Vec<_>>()
        };
        assert_eq!(checked(cx), Vec::<String>::new());

        cx.set_global(MenuToggles {
            toolbars: Default::default(),
            binder: true,
            inspector: false,
            bottom_panel: true,
            focus_mode: false,
            reading_mode: true,
            suggesting: false,
            can_suggest: false,
            typewriter: false,
            has_cuts: false,
            two_panes: false,
            ..Default::default()
        });
        assert_eq!(checked(cx), ["Binder *", "Bottom Panel *", "Navigation Controls *", "Reading Mode *"]);

        cx.global_mut::<Config>().editor.typewriter = true;
        cx.set_global(MenuToggles {
            toolbars: Default::default(),
            binder: false,
            inspector: true,
            bottom_panel: false,
            focus_mode: true,
            reading_mode: false,
            suggesting: false,
            can_suggest: false,
            typewriter: true,
            has_cuts: false,
            two_panes: false,
            ..Default::default()
        });
        assert_eq!(checked(cx), ["Inspector *", "Navigation Controls *", "Focus Mode *", "Typewriter Scrolling *"]);
    });
}
