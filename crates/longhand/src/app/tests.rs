//! Tests of the window's root view: opening archives and projects.

use gpui::TestAppContext;

use super::{LonghandApp, Screen, is_archive};

#[test]
fn archives_are_longhand_files() {
    let dir = tempfile::tempdir().unwrap();
    let archive = dir.path().join("Harbour.longhand");
    std::fs::write(&archive, "PK").unwrap();
    assert!(is_archive(&archive));
    let upper = dir.path().join("Harbour.LONGHAND");
    std::fs::write(&upper, "PK").unwrap();
    assert!(is_archive(&upper));
    // A folder named so is a project folder, and other files aren't archives.
    let folder = dir.path().join("Odd.longhand");
    std::fs::create_dir(&folder).unwrap();
    assert!(!is_archive(&folder));
    assert!(!is_archive(&dir.path().join("Missing.longhand")));
    let toml = dir.path().join("longhand.toml");
    std::fs::write(&toml, "").unwrap();
    assert!(!is_archive(&toml));
}

#[gpui::test]
fn opening_an_archive_asks_where_to_unpack_it(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        crate::app::init_with(crate::config::Config::default(), None, cx);
    });
    let dir = tempfile::tempdir().unwrap();
    // Not a real archive: unpacking it fails, before archives are built
    // and after.
    let archive = dir.path().join("Harbour.longhand");
    std::fs::write(&archive, "not a zip file").unwrap();
    let (app, cx) = cx.add_window_view({
        let archive = archive.clone();
        move |window, cx| LonghandApp::new(Some(archive), window, cx)
    });
    cx.run_until_parked();
    assert!(cx.did_prompt_for_new_path(), "asks where to unpack it");
    let mut folder = None;
    cx.simulate_new_path_selection(|dir| {
        folder = Some(dir.to_path_buf());
        Some(dir.join("Harbour"))
    });
    cx.run_until_parked();
    assert_eq!(folder.as_deref(), Some(dir.path()), "beside the archive");
    app.read_with(cx, |app, _| {
        assert!(matches!(app.screen, Screen::Welcome));
        let error = app.error.as_deref().unwrap_or_default();
        assert!(error.starts_with("Couldn't unpack Harbour.longhand: "), "{error}");
    });
}

#[gpui::test]
fn starting_without_a_project_opens_the_last_one_only_if_asked(cx: &mut TestAppContext) {
    use crate::config::{Config, Launch};
    let dir = tempfile::tempdir().unwrap();
    cx.update(|cx| {
        gpui_kit::init(cx);
        crate::app::init_with(Config::default(), None, cx);
        crate::recent_projects::add(dir.path(), cx);
        assert_eq!(super::projects::launch_project(cx), None, "the welcome screen by default");
        cx.global_mut::<Config>().startup.launch = Launch::LastProject;
        let last = super::projects::launch_project(cx).expect("the last project");
        assert_eq!(last, dir.path().canonicalize().unwrap());
    });
}
