//! Parsing shot's arguments and writing its UI state.

use super::*;

fn args(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

#[test]
fn parses_shot_arguments() {
    let parsed = ShotArgs::parse(&args(&["entity:mara-voss", "--view", "preview", "--wait", "1.5", "type:faction"]))
        .unwrap();
    assert_eq!(parsed.items, vec!["entity:mara-voss", "type:faction"]);
    assert_eq!(parsed.view, "preview");
    assert_eq!(parsed.wait, Duration::from_millis(1500));
    assert_eq!(ShotArgs::parse(&[]).unwrap().items, vec!["scene:untitled-scene"]);
    let pages = ["manuscript:corkboard", "section:part-one"];
    assert_eq!(ShotArgs::parse(&args(&pages)).unwrap().items, pages);
    assert!(ShotArgs::parse(&args(&["--new"])).unwrap().new_novel);
    assert!(ShotArgs::parse(&args(&["mara-voss"])).is_err());
    assert!(ShotArgs::parse(&args(&["--view", "fancy"])).is_err());
    assert!(ShotArgs::parse(&args(&["--out"])).is_err());
    assert_eq!(ShotArgs::parse(&args(&["--size", "900x420"])).unwrap().size, (900, 420));
    for size in ["900", "900x", "90x420"] {
        assert!(ShotArgs::parse(&args(&["--size", size])).is_err(), "{size}");
    }
    let parsed = ShotArgs::parse(&args(&["--annotation", "c1a7f3", "--keys", "ctrl-alt-m"])).unwrap();
    assert_eq!(parsed.annotation.as_deref(), Some("c1a7f3"));
    assert_eq!(parsed.keys.as_deref(), Some("ctrl-alt-m"));
    let parsed = ShotArgs::parse(&args(&["--config", "/tmp/focus.toml"])).unwrap();
    assert_eq!(parsed.config, Some(PathBuf::from("/tmp/focus.toml")));
    let parsed = ShotArgs::parse(&args(&["--external", "codex/x.md=/tmp/x.md"])).unwrap();
    assert_eq!(parsed.external, vec![(PathBuf::from("codex/x.md"), PathBuf::from("/tmp/x.md"))]);
    assert!(ShotArgs::parse(&args(&["--external", "codex/x.md"])).is_err());
    assert_eq!(ShotArgs::parse(&args(&["--panel", "review"])).unwrap().panel.as_deref(), Some("review"));
    assert!(ShotArgs::parse(&args(&["--panel", "history"])).is_err());
    let parsed = ShotArgs::parse(&args(&["--theme", "Nord", "--theme", "Longhand Dark"])).unwrap();
    assert_eq!(parsed.themes, ["Nord", "Longhand Dark"]);
    assert_eq!(theme_slug("Longhand Dark"), "longhand-dark");
    let parsed = ShotArgs::parse(&args(&["--export", "pdf:manuscript"])).unwrap();
    assert_eq!(parsed.export, Some(("pdf".into(), Some("manuscript".into()))));
    assert!(ShotArgs::parse(&args(&["--export", "rtf"])).is_err());
    assert_eq!(ShotArgs::parse(&args(&["--import", "sample-docx"])).unwrap().import.as_deref(), Some("sample-docx"));
}

#[test]
fn ui_state_names_the_item() {
    let table: toml::Table = toml::from_str(&ui_state("type:faction", "rendered", None)).unwrap();
    assert_eq!(table["item"].as_str(), Some("type:faction"));
    let manual: toml::Table = toml::from_str(&ui_state("manual:keyboard.md#pickers", "source", None)).unwrap();
    assert_eq!(manual["item"].as_str(), Some("manual:"));
    assert_eq!(manual["views"]["manual"]["location"].as_str(), Some("keyboard.md#pickers"));
    let settings: toml::Table = toml::from_str(&ui_state("settings:Key bindings", "source", None)).unwrap();
    assert_eq!(settings["item"].as_str(), Some("settings:"));
    assert_eq!(settings["views"]["settings"]["page"].as_str(), Some("Key bindings"));
    assert_eq!(table["view"].as_str(), Some("rendered"));
    assert!(!table.contains_key("show_bottom_panel"));
    let table: toml::Table = toml::from_str(&ui_state("scene:a", "source", Some("review"))).unwrap();
    assert_eq!((table["show_bottom_panel"].as_bool(), table["bottom_tab"].as_str()), (Some(true), Some("review")));
    let modes = [("order".to_owned(), "both".to_owned())];
    let ui = with_layout(&ui_state("view:timeline", "source", None), "view:timeline", false, &modes);
    let table: toml::Table = toml::from_str(&ui).unwrap();
    assert_eq!(table["views"]["timeline"]["order"].as_str(), Some("both"));
    let plain: toml::Table = toml::from_str(&with_layout("item = \"scene:a\"\n", "scene:a", false, &modes)).unwrap();
    assert!(!plain.contains_key("views"), "only a view: item gets a view's state");
}

#[test]
fn layout_hides_panels_and_sets_a_views_state() {
    let state = ui_state("view:threads", "source", None);
    let view_state = [("event".to_owned(), "mara-arrives".to_owned()), ("scroll_x".to_owned(), "300".to_owned())];
    let table: toml::Table = toml::from_str(&with_layout(&state, "view:threads", true, &view_state)).unwrap();
    assert_eq!((table["hide_binder"].as_bool(), table["hide_inspector"].as_bool()), (Some(true), Some(true)));
    let threads = table["views"]["threads"].as_table().unwrap();
    assert_eq!(threads["event"].as_str(), Some("mara-arrives"));
    assert_eq!(threads["scroll_x"].as_integer(), Some(300));
    let parsed = ShotArgs::parse(&args(&["--hide-panels", "--view-state", "a=b"])).unwrap();
    assert!(parsed.hide_panels);
    assert_eq!(parsed.view_state, [("a".to_owned(), "b".to_owned())]);
    assert!(ShotArgs::parse(&args(&["--view-state", "a"])).is_err());
}
