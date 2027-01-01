//! JSON-RPC feedback across independent writer and agent handles.

use super::{Harness, PROSE, slug};
use longhand_core::{
    Project,
    issue::IssueStatus,
    review::{Document, Outcome, ReviewKey, Target},
};
use serde_json::json;

#[test]
fn mixed_issue_discussion_and_linked_changes_survive_reopening() {
    let mut h = Harness::new();
    let mut writer = Project::open(&h.root).unwrap();
    let entry = slug("mara-voss");
    let scene = slug("dockside");
    h.ok("begin_task", json!({"title":"Continuity"}));
    h.ok(
        "add_issue",
        json!({
            "kind":"contradiction","summary":"Mara's role differs",
            "locations":[{"scene":"dockside","quote":"nobody"},{"entry":"mara-voss","slot":"field","key":"role"}],
            "uncertain":true,"evidence":["Chapter one"]
        }),
    );
    let id = slug("maras-role-differs");
    let issues = h.ok("list_issues", json!({"entry":"mara-voss"}));
    assert!(
        issues.contains("protagonist") && issues.contains("dockside") && issues.contains("Chapter one"),
        "{issues}"
    );
    h.ok("reply_to_issue", json!({"id":id,"body":"Compare the opening."}));
    h.ok(
        "add_annotation",
        json!({"kind":"comment","entry":entry,"slot":"notes","quote":"Grey eyes","body":"When?"}),
    );
    let saved = h.ok(
        "suggest_entry_change",
        json!({"entry":entry,"fields":{"role":"rival"},"reason":"Her first scene","issue":id}),
    );
    let record = h
        .server
        .project
        .open_record_suggestions()
        .0
        .into_iter()
        .find(|p| p.issue == Some(id.clone()))
        .unwrap();
    assert!(saved.contains(&format!("record:{}", record.id)));
    assert_eq!(record.task.as_deref(), Some("Continuity"));
    h.ok("add_annotation",json!({"kind":"suggestion","scene":scene,"quote":"nobody","position":"after","replacement":" at all","issue":id}));
    h.ok("end_task", json!({}));
    let changes = writer.refresh();
    assert!(changes.entry_feedback.contains(&entry) && changes.issues.contains(&id) && changes.record_suggestions);
    let linked = h.ok("list_suggestions", json!({"issue":id}));
    let issues = h.ok("list_issues", json!({"scene":scene}));
    let annotations = h.ok("list_annotations", json!({"scene":scene}));
    let rows = writer.review(None).0;
    let insertion = rows
        .iter()
        .find(|r| r.issue == Some(id.clone()) && matches!(r.key, ReviewKey::Scene(..)))
        .unwrap();
    let ReviewKey::Scene(_, local) = &insertion.key else {
        panic!()
    };
    let key = format!("scene:{scene}:{local}");
    assert!(linked.contains(&key) && issues.contains(&key) && annotations.contains(&key));
    assert!(issues.contains("Compare the opening.") && issues.contains(&record.id));
    assert!(
        h.err("update_issue", json!({"id":id,"withdraw":true}))
            .contains("Reply instead")
    );
    assert_eq!(writer.document(&scene).unwrap().prose(), PROSE);
    let mut meta = writer.entity(&entry).unwrap().meta().clone();
    meta.set_field("summary", Some(json!("Writer's edit")));
    let prose = writer.entity(&entry).unwrap().prose().to_owned();
    writer.save_entity(meta, &prose).unwrap();
    writer.accept_record_suggestion(&record.id).unwrap();
    writer.set_issue_status(&id, IssueStatus::Resolved, None).unwrap();
    let accepted = h.ok("list_suggestions", json!({"status":"accepted","entry":entry}));
    assert!(accepted.contains(&record.id));
    assert!(
        h.err("reply_to_issue", json!({"id":id,"body":"Late reply"}))
            .contains("Reopen")
    );
    let reopened = Project::open(&h.root).unwrap();
    assert_eq!(
        reopened.entity(&entry).unwrap().meta().field("summary"),
        Some(json!("Writer's edit"))
    );
    assert_eq!(
        reopened.entity(&entry).unwrap().meta().field("role"),
        Some(json!("rival"))
    );
    assert_eq!(reopened.issue(&id).unwrap().issue().replies.len(), 1);
    assert_eq!(reopened.document(&scene).unwrap().prose(), PROSE);
}

#[test]
fn entry_threads_and_explicit_suggestions_have_independent_owners() {
    let mut h = Harness::new();
    let entry = slug("tobin");
    h.ok(
        "add_annotation",
        json!({"entry":entry,"slot":"entry","kind":"comment","body":"Check this"}),
    );
    let id = h
        .server
        .project
        .entry_annotations(&entry)
        .unwrap()
        .iter()
        .next()
        .unwrap()
        .0
        .id
        .clone();
    h.ok(
        "suggest_entry_change",
        json!({"entry":entry,"reason":"Spelling","name":"Tobyn"}),
    );
    assert_eq!(h.server.project.entity(&entry).unwrap().meta().name, "Tobin");
    h.ok(
        "upsert_entry",
        json!({"type":"character","id":"tobin","prose":"A sailor."}),
    );
    assert_eq!(h.server.project.open_record_suggestions().0.len(), 2);
    h.request("initialize", json!({"clientInfo":{"name":"Reader"}}));
    h.ok(
        "add_annotation",
        json!({"entry":entry,"kind":"comment","reply_to":id,"body":"Agreed"}),
    );
    assert!(
        h.err("resolve_annotation", json!({"entry":entry,"id":id}))
            .contains("only resolve your own")
    );
    assert!(
        h.ok("list_annotations", json!({"entry":entry}))
            .contains("agent:reader")
    );
    h.request("initialize", json!({"clientInfo":{"name":"Test Client"}}));
    h.ok("resolve_annotation", json!({"entry":entry,"id":id}));
    assert!(
        h.err(
            "add_annotation",
            json!({"entry":entry,"kind":"comment","reply_to":id,"body":"Later"})
        )
        .contains("open comment")
    );
    assert!(
        h.ok("list_annotations", json!({"entry":entry,"include_closed":true}))
            .contains("resolved")
    );
}

#[test]
fn invalid_inputs_leave_no_partial_feedback() {
    let mut h = Harness::new();
    let entry = slug("mara-voss");
    let initial = h.server.project.review(None).0;
    for location in [
        json!({"entry":entry,"slot":"entry","quote":"Mara"}),
        json!({"entry":entry,"slot":"field","key":"source_hashes"}),
        json!({"entry":entry,"slot":"field","key":"aliases","quote":"Mara"}),
        json!({"entry":entry,"slot":"notes","quote":"missing"}),
        json!({"entry":entry,"slot":"entry","author":"human"}),
        json!({"scene":"dockside","entry":entry,"quote":"nobody"}),
        json!({"entry":entry,"slot":"entry"}),
    ] {
        h.err(
            "add_issue",
            json!({"kind":"other","summary":"A problem","locations":[{"entry":entry,"slot":"entry"},location]}),
        );
    }
    h.err(
        "add_annotation",
        json!({"entry":entry,"kind":"comment","slot":"entry","author":"human","body":"Spoof"}),
    );
    h.err(
        "suggest_entry_change",
        json!({"entry":entry,"reason":"Try","fields":{"provenance":"agent"}}),
    );
    h.err(
        "suggest_entry_change",
        json!({"entry":entry,"reason":"Try","name":"Mara","issue":"missing"}),
    );
    h.err("list_suggestions", json!({"scene":"dockside","entry":entry}));
    h.err("list_annotations", json!({"scene":"dockside","entry":entry}));
    h.err("list_issues", json!({"scene":"dockside","entry":entry}));
    assert_eq!(h.server.project.review(None).0, initial);
}

#[test]
fn dismissal_tracks_the_value_at_decision_and_protects_writer_attachments() {
    let mut h = Harness::new();
    let entry = slug("mara-voss");
    let id = slug("conflicting-role");
    let issue = json!({"kind":"continuity","summary":"Conflicting role","locations":[{"entry":entry,"slot":"field","key":"role"}]});
    h.ok("add_issue", issue.clone());
    let mut writer = Project::open(&h.root).unwrap();
    writer
        .add_issue_location(&id, &Target::Scene(slug("dockside"), 0..4), "Check opening")
        .unwrap();
    h.err("update_issue", json!({"id":id,"withdraw":true}));
    let mut meta = writer.entity(&entry).unwrap().meta().clone();
    meta.set_field("role", Some(json!("rival")));
    writer.save_entity(meta.clone(), "Notes").unwrap();
    writer
        .set_issue_status(&id, IssueStatus::Dismissed, Some("Intentional"))
        .unwrap();
    assert!(h.err("add_issue", issue.clone()).contains("Intentional"));
    meta.set_field("role", Some(json!("ally")));
    writer.save_entity(meta, "Notes").unwrap();
    h.ok("add_issue", issue);
    let rows = h.server.project.review(Some(&Document::Entry(entry))).0;
    assert!(rows.iter().any(|r| r.outcome == Outcome::Dismissed));
    assert!(
        rows.iter()
            .any(|r| r.outcome == Outcome::Open && matches!(r.key, ReviewKey::Issue(_)))
    );
}

#[test]
fn stage_guidance_tracks_the_saved_scope_and_preserves_writer_files() {
    use longhand_core::levels::Stage;
    use std::fs;
    let mut h = Harness::new();
    let mut writer = Project::open(&h.root).unwrap();
    let first = writer.convert_to_series("Tide").unwrap();
    let second = writer
        .create_section(&slug("manuscript"), "Harbour", Some(&first))
        .unwrap();
    let mut manifest = writer.manifest.clone();
    manifest.manuscript.stage = Some(Stage::Revision);
    manifest.manuscript.books.entry(first.clone()).or_default().stage = Some(Stage::Draft);
    writer
        .write_manifest_text(&toml::to_string(&manifest).unwrap())
        .unwrap();
    let dir = h.root.join("editorial/manuscripts");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("mine.md"), "Writer instructions").unwrap();
    let agents = h.root.join("AGENTS.md");
    fs::write(
        &agents,
        format!("Before\n{}\nAfter", fs::read_to_string(&agents).unwrap()),
    )
    .unwrap();
    let info = h.ok("project_info", json!({}));
    assert!(
        info.contains("Stage: Revision") && info.contains("Stage: Draft"),
        "{info}"
    );
    let structure = h.ok("list_structure", json!({}));
    assert!(
        structure.contains(&format!("`{first}` stage: draft"))
            && structure.contains(&format!("`{second}` stage: revision"))
    );
    assert!(
        fs::read_to_string(dir.join(format!("{second}.md")))
            .unwrap()
            .contains("Stage: Revision")
    );
    manifest.manuscript.stage = None;
    writer
        .write_manifest_text(&toml::to_string(&manifest).unwrap())
        .unwrap();
    h.ok("project_info", json!({}));
    assert!(!dir.join(format!("{second}.md")).exists());
    assert_eq!(fs::read_to_string(dir.join("mine.md")).unwrap(), "Writer instructions");
    let guidance = fs::read_to_string(agents).unwrap();
    assert!(guidance.starts_with("Before") && guidance.ends_with("After"));
}

#[test]
fn typed_feedback_uses_the_same_key_and_preserves_unchanged_prose() {
    let mut h = Harness::new();
    let document = slug("dockside");
    let entry = slug("mara-voss");
    h.ok(
        "add_annotation",
        json!({"kind":"suggestion","entry":entry,"slot":"field","key":"summary","quote":"young","replacement":""}),
    );
    let listed = h.ok("list_annotations", json!({"entry":entry}));
    let row = h
        .server
        .project
        .review(Some(&Document::Entry(entry.clone())))
        .0
        .into_iter()
        .find(|r| matches!(r.key, ReviewKey::Entry(..)))
        .unwrap();
    let ReviewKey::Entry(_, local) = row.key else { panic!() };
    let key = format!("entry:{entry}:{local}");
    assert!(listed.contains(&key) && h.ok("list_suggestions", json!({"entry":entry})).contains(&key));
    h.ok("resolve_annotation", json!({"entry":entry,"id":local}));
    assert!(h.ok("list_suggestions", json!({"status":"rejected"})).contains(&key));
    assert_eq!(h.server.project.document(&document).unwrap().prose(), PROSE);
    assert!(
        h.server
            .project
            .slot_text(&entry, &longhand_core::review::TextSlot::Field("summary".into()))
            .unwrap()
            .contains("young")
    );
}

#[test]
fn undo_preserves_later_writer_work_in_the_same_feedback_files() {
    let mut h = Harness::new();
    let entry = slug("mara-voss");
    h.ok("begin_task", json!({"title":"Check Mara"}));
    h.ok(
        "add_annotation",
        json!({"entry":entry,"kind":"comment","slot":"entry","body":"Agent comment"}),
    );
    h.ok(
        "add_annotation",
        json!({"entry":entry,"kind":"suggestion","slot":"notes","quote":"Grey","replacement":"Blue"}),
    );
    h.ok("end_task", json!({}));
    let commit = longhand_core::vcs::history::head_id(&h.root).unwrap();
    let mut writer = Project::open(&h.root).unwrap();
    let key = writer
        .review(Some(&Document::Entry(entry.clone())))
        .0
        .into_iter()
        .find(|r| matches!(r.key, ReviewKey::Entry(..)) && r.kind == longhand_core::review::Kind::Suggestion)
        .unwrap()
        .key;
    writer.decide_suggestion(&key, false).unwrap();
    writer
        .comment(&Target::Entry(entry.clone()), "human", "Keep this")
        .unwrap();
    longhand_core::vcs::undo::plan(&h.root, &commit)
        .unwrap()
        .apply(&h.root)
        .unwrap();
    let reopened = Project::open(&h.root).unwrap();
    let rows = reopened.review(Some(&Document::Entry(entry))).0;
    assert!(rows.iter().any(|r| r.key == key && r.outcome == Outcome::Rejected));
    assert!(rows.iter().any(|r| r.title == "Keep this"));
    assert!(!rows.iter().any(|r| r.title == "Agent comment"));
}

#[test]
fn documented_eye_color_example_uses_an_inherited_field() {
    let mut h = Harness::new();
    h.ok(
        "upsert_type",
        json!({
            "id":"sailor","name":"Sailor","parent":"character",
            "fields":[{"key":"eye_color","kind":"text"}]
        }),
    );
    h.ok(
        "upsert_type",
        json!({
            "id":"captain","name":"Captain","parent":"sailor","fields":[]
        }),
    );
    h.ok(
        "upsert_entry",
        json!({
            "id":"mara","name":"Mara","type":"captain","fields":{"eye_color":"Green"},
            "prose":"She returned to Calder."
        }),
    );
    let section = h.server.project.structure.sections[0].id.clone();
    let arrival = h.server.project.append_document(&section, "Arrival").unwrap();
    h.server
        .project
        .save_document_prose(&arrival, "He noticed her blue eyes.")
        .unwrap();
    h.ok(
        "add_issue",
        json!({
            "kind":"contradiction","summary":"Mara’s eye color differs between Arrival and the Codex.",
            "locations":[{"scene":"arrival","quote":"her blue eyes"},{"entry":"mara","slot":"field","key":"eye_color"}]
        }),
    );
    let issue = h.server.project.issues()[0].issue().id.clone();
    h.ok(
        "add_annotation",
        json!({
            "kind":"comment","entry":"mara","slot":"notes","quote":"returned to Calder",
            "body":"Was this before the shipwreck?"
        }),
    );
    h.ok("suggest_entry_change", json!({
        "entry":"mara","fields":{"eye_color":"Blue"},"reason":"Both published scenes describe blue eyes.","issue":issue
    }));
    let listed = h.ok("list_suggestions", json!({"issue":issue}));
    assert!(listed.contains("Blue") && listed.contains("Green"));
    assert_eq!(
        h.server
            .project
            .entity(&slug("mara"))
            .unwrap()
            .meta()
            .field("eye_color"),
        Some(json!("Green"))
    );
    assert!(h.ok("list_issues", json!({"entry":"mara"})).contains("eye_color"));
    assert!(h.ok("list_annotations", json!({"entry":"mara"})).contains("shipwreck"));
}
