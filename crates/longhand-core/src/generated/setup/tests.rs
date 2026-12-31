//! The launcher must be able to prepare several clients in the same novel.

use std::fs;
use std::path::Path;

use super::{AgentSetup, Client};
use crate::{Project, generated};

fn novel() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    Project::create(dir.path().join("My book"), "My book").unwrap();
    dir
}

fn prepare(root: &Path, client: Client) {
    let plan = AgentSetup::preview(root, client).unwrap();
    plan.apply().unwrap();
    assert_eq!(AgentSetup::preview(root, client).unwrap().changes().count(), 0);
}

#[test]
fn setup_previews_current_guidance_and_refuses_a_stale_plan() {
    use crate::levels::Stage;
    let dir = novel();
    let root = dir.path().join("My book");
    let mut project = Project::open(&root).unwrap();
    let agents = root.join("AGENTS.md");
    let mut manifest = project.manifest.clone();
    manifest.manuscript.stage = Some(Stage::Draft);
    fs::write(root.join("longhand.toml"), toml::to_string(&manifest).unwrap()).unwrap();
    fs::write(&agents, "Writer rules").unwrap();
    let plan = AgentSetup::preview(&root, Client::Codex).unwrap();
    assert_eq!(fs::read_to_string(&agents).unwrap(), "Writer rules");
    assert!(plan.changes().any(|path| path == "AGENTS.md"));
    manifest.manuscript.stage = Some(Stage::Revision);
    fs::write(root.join("longhand.toml"), toml::to_string(&manifest).unwrap()).unwrap();
    assert!(plan.apply().is_err());
    prepare(&root, Client::Codex);
    let text = fs::read_to_string(&agents).unwrap();
    assert!(text.starts_with("Writer rules") && text.contains("Stage: Revision"));
    project.refresh();
    let first = project.convert_to_series("One").unwrap();
    project.create_section(&crate::Slug::new("manuscript").unwrap(), "Two", Some(&first)).unwrap();
    let page = root.join(format!("editorial/manuscripts/{first}.md"));
    if page.exists() { fs::remove_file(&page).unwrap(); }
    let plan = AgentSetup::preview(&root, Client::Portable).unwrap();
    assert!(plan.changes().any(|path| path.ends_with(&format!("{first}.md"))));
    assert!(!page.exists());
    plan.apply().unwrap();
    assert!(fs::read_to_string(&agents).unwrap().contains(&format!("editorial/manuscripts/{first}.md")));
    assert!(fs::read_to_string(page).unwrap().contains("Stage: Revision"));
}

#[test]
fn preview_then_share_skills_and_keep_customizations() {
    let dir = novel();
    let root = dir.path().join("My book");
    let skill = root.join(".agents/skills/longhand-codex/SKILL.md");
    let config = root.join(".codex/config.toml");
    let plan = AgentSetup::preview(&root, Client::Codex).unwrap();
    assert_eq!(plan.changes().count(), 3);
    assert!(!config.exists() && !skill.exists());
    fs::create_dir(root.join(".codex")).unwrap();
    fs::write(&config, "# mine\n[mcp_servers.books]\ncommand = 'books'\n").unwrap();
    assert!(plan.apply().is_err());
    assert!(!skill.exists());
    prepare(&root, Client::Codex);
    let toml = fs::read_to_string(&config).unwrap();
    assert!(toml.starts_with("# mine\n[mcp_servers.books]\ncommand = 'books'"));
    let table: toml::Table = toml::from_str(&toml).unwrap();
    assert_eq!(table["mcp_servers"]["longhand"]["args"][0].as_str(), Some("mcp"));
    let original = fs::read_to_string(&skill).unwrap();
    assert!(original.contains("name: longhand-codex"));
    fs::write(&skill, "personal").unwrap();
    fs::write(root.join("CLAUDE.md"), "personal rules").unwrap();
    for client in [
        Client::Claude,
        Client::Antigravity,
        Client::Hermes,
        Client::Pi,
        Client::Portable,
    ] {
        prepare(&root, client);
    }
    assert_eq!(fs::read_to_string(&skill).unwrap(), "personal");
    assert_eq!(fs::read_to_string(root.join("CLAUDE.md")).unwrap(), "personal rules");
    assert_eq!(
        fs::read_to_string(root.join(".claude/skills/longhand-codex/SKILL.md")).unwrap(),
        original
    );
    assert!(!root.join(".hermes").exists());
    for path in [".agents/mcp_config.json", ".pi/mcp.json", ".mcp.json"] {
        let value: serde_json::Value = serde_json::from_str(&fs::read_to_string(root.join(path)).unwrap()).unwrap();
        assert_eq!(value["mcpServers"]["longhand"]["args"], serde_json::json!(["mcp"]));
    }
    let moved = dir.path().join("Moved");
    fs::rename(root, &moved).unwrap();
    assert_eq!(AgentSetup::preview(&moved, Client::Codex).unwrap().changes().count(), 0);
}

#[test]
fn opencode_respects_comments_versions_and_existing_servers() {
    let dir = novel();
    let root = dir.path().join("My book");
    let path = root.join("opencode.jsonc");
    fs::write(
        &path,
        r#"{
        // important
        "mcp": { "servers": { "mine": { "url": "https://example.org" }, } },
    }"#,
    )
    .unwrap();
    prepare(&root, Client::OpenCode);
    let result = fs::read_to_string(&path).unwrap();
    for kept in ["// important", "https://example.org", "longhand", "local"] {
        assert!(result.contains(kept), "{result}");
    }
    assert!(!root.join("opencode.json").exists());
    assert!(AgentSetup::preview(&root, Client::OpenCodeV1).is_err());
    fs::write(&path, "{}").unwrap();
    prepare(&root, Client::OpenCodeV1);
    let value: serde_json::Value = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(
        value["mcp"]["longhand"]["command"],
        serde_json::json!(["longhand", "mcp"])
    );
    assert!(AgentSetup::preview(&root, Client::OpenCode).is_err());
    fs::write(&path, "{ broken").unwrap();
    assert!(AgentSetup::preview(&root, Client::OpenCode).is_err());
}

#[test]
fn invalid_config_or_markers_stop_the_whole_setup() {
    let dir = novel();
    let root = dir.path().join("My book");
    fs::create_dir(root.join(".codex")).unwrap();
    let path = root.join(".codex/config.toml");
    fs::write(&path, "[mcp_servers").unwrap();
    assert!(AgentSetup::preview(&root, Client::Codex).is_err());
    let mine = "[mcp_servers.longhand]\ncommand = 'mine' # customized";
    fs::write(&path, mine).unwrap();
    fs::write(root.join("AGENTS.md"), generated::BEGIN_MARKER).unwrap();
    assert!(AgentSetup::preview(&root, Client::Codex).is_err());
    assert!(!root.join(".agents").exists());
    fs::write(root.join("AGENTS.md"), "my rules").unwrap();
    prepare(&root, Client::Codex);
    assert_eq!(fs::read_to_string(&path).unwrap(), mine);
    assert!(
        fs::read_to_string(root.join("AGENTS.md"))
            .unwrap()
            .starts_with("my rules")
    );
}

#[cfg(unix)]
#[test]
fn linked_parent_inserted_after_preview_is_refused() {
    let dir = novel();
    let root = dir.path().join("My book");
    let plan = AgentSetup::preview(&root, Client::Pi).unwrap();
    std::os::unix::fs::symlink(dir.path(), root.join(".pi")).unwrap();
    assert!(plan.apply().is_err());
    assert!(!dir.path().join("mcp.json").exists());
    assert!(!root.join(".agents").exists());
}

#[test]
fn manual_settings_escape_local_paths_and_follow_hermes_workspace() {
    let path = "/tmp/Two \"books\"";
    let config: toml::Table = toml::from_str(&Client::Codex.snippet(path, path)).unwrap();
    assert_eq!(config["mcp_servers"]["longhand"]["command"].as_str(), Some(path));
    let hermes = Client::Hermes.snippet("longhand", path);
    assert!(hermes.contains("${workspaceFolder}") && !hermes.contains(path));
}

#[test]
fn setup_travels_in_archives_and_a_repeat_makes_no_git_diff() {
    use crate::export::archive;
    use crate::vcs::Vcs;

    let dir = novel();
    let root = dir.path().join("My book");
    let mut vcs = Vcs::open_or_init(&root).unwrap();
    let author = vcs.author("Writer");
    prepare(&root, Client::Pi);
    assert!(
        vcs.commit_all(None, &author, &crate::manifest::Versioning::default())
            .unwrap()
            .commit
            .is_some()
    );
    prepare(&root, Client::Pi);
    assert!(
        vcs.commit_all(None, &author, &crate::manifest::Versioning::default())
            .unwrap()
            .commit
            .is_none()
    );
    let archive = dir.path().join("backup.longhand.zip");
    archive::write(&root, &archive, archive::ArchiveOptions::default()).unwrap();
    let copy = dir.path().join("copy");
    archive::unpack(&archive, &copy).unwrap();
    assert_eq!(AgentSetup::preview(&copy, Client::Pi).unwrap().changes().count(), 0);
}

#[test]
fn malformed_and_read_only_settings_are_kept() {
    let dir = novel();
    let root = dir.path().join("My book");
    let file = root.join(".pi/mcp.json");
    fs::create_dir(root.join(".pi")).unwrap();
    for input in [
        r#"{"mcpServers":null}"#,
        r#"{"mcpServers":{},"mcpServers":{}}"#,
        r#"{"mcpServers":{"longhand":123}}"#,
    ] {
        fs::write(&file, input).unwrap();
        let error = AgentSetup::preview(&root, Client::Pi).unwrap_err();
        assert!(error.to_string().contains(".pi/mcp.json"), "{error}");
        assert_eq!(fs::read_to_string(&file).unwrap(), input);
    }
    fs::write(&file, "{}").unwrap();
    let mut permissions = file.metadata().unwrap().permissions();
    permissions.set_readonly(true);
    fs::set_permissions(&file, permissions).unwrap();
    assert!(AgentSetup::preview(&root, Client::Pi).is_err());
    assert!(!root.join(".agents").exists());
}

#[test]
fn another_novel_taking_the_same_path_invalidates_the_preview() {
    let dir = novel();
    let root = dir.path().join("My book");
    let setup = AgentSetup::preview(&root, Client::Hermes).unwrap();
    fs::rename(&root, dir.path().join("Old")).unwrap();
    let replacement = Project::create(&root, "My book").unwrap();
    assert!(!setup.matches_project(&replacement));
    assert!(setup.apply().is_err());
    assert!(!root.join(".agents").exists());
}
