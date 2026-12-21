//! Handoffs use a separate argv and current directory, even for unusual paths.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use super::{Preferences, Programs, TARGETS, Target, spawn};
use longhand_core::generated::Client;

fn novel() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("Å long 'book' \"#1\" $HOME; & ?%");
    fs::create_dir(&root).unwrap();
    (dir, root.canonicalize().unwrap())
}

fn tool(name: &str) -> Target {
    Target::find(name).expect("a known preset")
}

#[test]
fn launches_a_rust_process_in_the_novel_with_literal_arguments() {
    let (_dir, root) = novel();
    let prefs = Preferences {
        program: env::current_exe().unwrap().display().to_string(),
        arguments: vec![
            "--exact".into(),
            "launcher::tests::record_handoff".into(),
            "--".into(),
            "{project}".into(),
        ],
        setup: Some("claude".into()),
        ..Preferences::default()
    };
    let target = tool("custom-desktop");
    assert_eq!(target.client(&prefs), Client::Claude);
    let mut command = target.command(&Programs::discover(&prefs), &prefs, &root).unwrap();
    command.env("LONGHAND_TEST_HANDOFF", &root);
    assert!(spawn(command).unwrap().wait().unwrap().success());
    assert_eq!(
        fs::read_to_string(root.join("result")).unwrap(),
        root.display().to_string()
    );
}

#[test]
fn record_handoff() {
    if let Some(expected) = env::var_os("LONGHAND_TEST_HANDOFF") {
        assert_eq!(env::args_os().next_back().as_deref(), Some(expected.as_os_str()));
        let here = env::current_dir().unwrap();
        assert_eq!(here, Path::new(&expected));
        fs::write("result", here.display().to_string()).unwrap();
    }
}

#[test]
fn explicit_overrides_do_not_fall_back_and_presets_use_folder_arguments() {
    let (_dir, root) = novel();
    let exe = env::current_exe().unwrap();
    let mut prefs = Preferences {
        paths: [
            "hermes",
            "claude",
            "pi-gpui",
            "antigravity-ide",
            "konsole",
            "codex",
            "agy",
            "opencode",
            "pi",
        ]
        .map(|name| format!("{name}={}", exe.display()))
        .into(),
        terminal: Some("konsole".into()),
        ..Preferences::default()
    };
    let mut programs = Programs::discover(&prefs);
    programs.claude_desktop = true;
    let dir = root.to_str().unwrap();
    let binary = exe.to_str().unwrap();
    for name in ["codex", "claude", "agy", "pi", "hermes", "opencode"] {
        let cmd = tool(name).command(&programs, &prefs, &root).unwrap();
        assert_eq!(cmd.get_current_dir(), Some(root.as_path()));
        let mut args = vec!["--workdir", dir, "-e", binary];
        if name == "hermes" {
            args.extend(["--in", dir]);
        }
        assert!(cmd.get_args().eq(args));
    }
    for (name, args) in [
        ("claude-desktop", vec!["--desktop"]),
        ("hermes-desktop", vec!["desktop", "--cwd", dir]),
        ("pi-gpui", vec![dir]),
        ("antigravity-ide", vec![dir]),
    ] {
        let cmd = tool(name).command(&programs, &prefs, &root).unwrap();
        assert_eq!(cmd.get_program(), exe);
        assert_eq!(cmd.get_current_dir(), Some(root.as_path()));
        assert!(cmd.get_args().eq(args));
    }
    prefs.paths = vec!["codex=./codex".into(), "pi=/no/such/file".into()];
    let programs = Programs::discover(&prefs);
    for name in ["codex", "pi", "./bad", ""] {
        assert!(programs.resolve(name).is_err());
    }
    assert!(tool("antigravity-app").command(&programs, &prefs, &root).is_err());
    assert_eq!(TARGETS.iter().filter(|t| !t.launchable()).count(), 1);
}

#[test]
fn links_encode_a_single_directory_and_require_a_handler() {
    let (_dir, root) = novel();
    let prefs = Preferences {
        paths: vec![format!("xdg-open={}", env::current_exe().unwrap().display())],
        ..Preferences::default()
    };
    let mut programs = Programs::discover(&prefs);
    programs.schemes.clear();
    assert!(tool("codex-desktop").command(&programs, &prefs, &root).is_err());
    programs.schemes.extend(["codex".to_owned(), "opencode".to_owned()]);
    for (name, prefix) in [
        ("codex-desktop", "codex://new?path="),
        ("opencode-desktop", "opencode://open-project?directory="),
    ] {
        let command = tool(name).command(&programs, &prefs, &root).unwrap();
        let mut args = command.get_args();
        let encoded = args.next().unwrap().to_str().unwrap().strip_prefix(prefix).unwrap();
        assert!(args.next().is_none() && !encoded.contains(['&', '#', ' ', '?']));
        assert_eq!(
            percent_encoding::percent_decode_str(encoded).decode_utf8().unwrap(),
            root.to_string_lossy()
        );
    }
}
