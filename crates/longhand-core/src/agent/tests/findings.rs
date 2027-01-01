//! Agents can report issues and edit their own open issues.
//! Dismissed issues stay closed while the evidence is unchanged.

use super::*;
use crate::issue::{IssueKind, IssueStatus};

const PROSE: &str = "The tide was out. Nobody came.\n\nThe tide was in. Nobody came.";

fn with_prose() -> (tempfile::TempDir, Project, Slug) {
    let (dir, mut project) = project();
    let document = project.structure.documents().next().unwrap().clone();
    project.save_document_prose(&document, PROSE).unwrap();
    (dir, project, document)
}

fn passage(document: &Slug, quote: &str) -> (crate::review::Target, String) {
    let start = PROSE.find(quote).unwrap();
    (crate::review::Target::Scene(document.clone(), start..start + quote.len()), String::new())
}

fn tide(document: &Slug, quote: &str) -> IssueInput {
    IssueInput {
        evidence: Vec::new(),
        uncertain: false,
        kind: IssueKind::Contradiction,
        summary: "The tide is both out and in.".into(),
        locations: vec![passage(document, quote)],
        records: Vec::new(),
    }
}

#[test]
fn an_agent_adds_a_finding() {
    let (_dir, mut project, document) = with_prose();
    let mut input = tide(&document, "The tide was out");
    input.locations.push((project.agent_quote(&crate::review::Document::Scene(document.clone()), None, "Nobody came", Some(2), None).unwrap(), String::new()));
    let (id, path) = project.agent_add_issue(&claude(), input).unwrap();
    assert_eq!(path, Path::new("issues").join(format!("{id}.toml")));
    let placed = project.issue(&id).unwrap();
    assert_eq!(placed.issue().author, "agent:claude");
    assert!(placed.range(1).unwrap().start > 40, "in the second paragraph");
}

#[test]
fn undo_agent_task_removes_new_review_files_and_keeps_later_decisions() {
    let (_dir, mut project, document) = with_prose();
    let root = project.root().to_path_buf();
    let mut vcs = crate::vcs::Vcs::open_or_init(&root).unwrap();
    let author = vcs.author("Writer");
    vcs.commit_all(Some("Draft"), &author, &Default::default()).unwrap();
    let (first, _) = project.agent_add_issue(&claude(), tide(&document, "The tide was out")).unwrap();
    let (second, _) = project.agent_add_issue(&claude(), tide(&document, "The tide was in")).unwrap();
    vcs.commit_all(Some("Review"), &crate::vcs::Author::agent("claude"), &Default::default()).unwrap();
    let commit = crate::vcs::history::head_id(&root).unwrap();
    project.set_issue_status(&first, IssueStatus::Resolved, None).unwrap();
    crate::vcs::undo::plan(&root, &commit).unwrap().apply(&root).unwrap();
    let reopened = Project::open(&root).unwrap();
    assert_eq!(reopened.issue(&first).unwrap().issue().status, IssueStatus::Resolved);
    assert!(reopened.issue(&second).is_none());
}

#[test]
fn a_finding_is_checked() {
    let (_dir, mut project, document) = with_prose();
    let mut add = |change: &dyn Fn(&mut IssueInput)| {
        let mut input = tide(&document, "The tide was out");
        change(&mut input);
        message(project.agent_add_issue(&claude(), input))
    };
    assert!(add(&|i| i.summary = " ".into()).contains("needs a summary"));
    assert!(add(&|i| i.summary = "x".repeat(401)).contains("401 characters"));
    assert!(add(&|i| i.locations.clear()).contains("at least one location"));
    assert!(add(&|i| i.records = vec!["event:nope".into()]).contains("no record event:nope"));
    assert!(add(&|i| i.records = vec!["nope".into()]).contains("isn't a record"));
    let quote = |text| message(project.agent_quote(&crate::review::Document::Scene(document.clone()), None, text, None, None));
    assert!(quote("Nobody came").contains("paragraphs 1 and 2"));
    assert!(quote("Somebody came").contains("isn't in the scene's prose"));
}

#[test]
fn a_dismissed_finding_isnt_raised_again_until_its_text_changes() {
    let (_dir, mut project, document) = with_prose();
    let (id, _) = project.agent_add_issue(&claude(), tide(&document, "The tide was out")).unwrap();
    project.set_issue_status(&id, IssueStatus::Dismissed, Some("Two days")).unwrap();

    let again = message(project.agent_add_issue(&claude(), tide(&document, "tide was out. Nobody")));
    assert!(again.contains(id.as_str()) && again.contains("Two days"), "{again}");
    let other_kind = IssueInput { kind: IssueKind::Continuity, ..tide(&document, "The tide was out") };
    project.agent_add_issue(&claude(), other_kind).unwrap();
    project.agent_add_issue(&claude(), tide(&document, "The tide was in")).unwrap();

    project.save_document_prose(&document, &PROSE.replace("tide was out", "tide was nearly out")).unwrap();
    let mut changed = tide(&document, "The tide was out");
    changed.locations = vec![(project.agent_quote(&crate::review::Document::Scene(document), None, "The tide was nearly out", None, None).unwrap(), String::new())];
    project.agent_add_issue(&claude(), changed).unwrap();
}

#[test]
fn an_open_finding_is_extended_not_repeated() {
    let (_dir, mut project, document) = with_prose();
    let (id, _) = project.agent_add_issue(&claude(), tide(&document, "The tide was out")).unwrap();
    let again = message(project.agent_add_issue(&claude(), tide(&document, "was out")));
    assert!(again.contains(id.as_str()) && again.contains("update_issue"), "{again}");

    let update = IssueUpdate {
        summary: Some("Which is it?".into()),
        add_locations: vec![passage(&document, "The tide was in")],
        remove_locations: vec![project.issue(&id).unwrap().issue().passages[0].id.clone()],
        ..Default::default()
    };
    project.agent_update_issue(&claude(), &id, update).unwrap();
    let issue = project.issue(&id).unwrap().issue();
    assert_eq!(issue.summary, "Which is it?");
    let quotes: Vec<&str> = issue.passages.iter().map(|p| p.quote.as_str()).collect();
    assert_eq!(quotes, ["The tide was in"]);
}

#[test]
fn an_update_is_checked() {
    let (_dir, mut project, document) = with_prose();
    let (id, _) = project.agent_add_issue(&claude(), tide(&document, "The tide was out")).unwrap();
    let (other, _) = project
        .agent_add_issue(&claude(), IssueInput { kind: IssueKind::Other, ..tide(&document, "The tide was out") })
        .unwrap();
    let location = project.issue(&id).unwrap().issue().passages[0].id.clone();
    let mut update = |id: &Slug, update| message(project.agent_update_issue(&claude(), id, update));
    assert!(update(&id, IssueUpdate::default()).contains("nothing to change"));
    let remove = |n| IssueUpdate { remove_locations: vec![n], ..Default::default() };
    assert!(update(&id, remove(location)).contains("at least one location"));
    assert!(update(&id, remove(Slug::new("missing").unwrap())).contains("no location missing"));
    let same = IssueUpdate { kind: Some(IssueKind::Contradiction), ..Default::default() };
    assert!(update(&other, same).contains(id.as_str()), "its new kind repeats the first");
}

#[test]
fn only_the_agents_own_open_findings_change() {
    let (_dir, mut project, document) = with_prose();
    let at = [(document.clone(), 0..8, String::new())];
    let writers = project.create_issue(IssueKind::Other, "Mine", AUTHOR_HUMAN, &at, vec![]).unwrap();
    assert!(message(project.agent_withdraw_issue(&claude(), &writers)).contains("by the writer"));

    let (id, _) = project.agent_add_issue(&claude(), tide(&document, "The tide was out")).unwrap();
    project.set_issue_status(&id, IssueStatus::Resolved, None).unwrap();
    assert!(message(project.agent_withdraw_issue(&claude(), &id)).contains("resolved"));
    project.set_issue_status(&id, IssueStatus::Open, None).unwrap();
    project.agent_withdraw_issue(&claude(), &id).unwrap();
    assert!(project.issue(&id).is_none() && !project.issue_path(&id).exists());
}

#[test]
fn legacy_finding_with_check_table_still_deserializes() {
    let id = Slug::new("tide-check").unwrap();
    let toml = r#"
id = "tide-check"
kind = "contradiction"
summary = "The tide drifts."
status = "open"
evidence = ["chapter 1"]
uncertain = true

[check]
id = "time"
name = "Time"
hash = "abc123"

[[passages]]
id = "loc-1"
scene = "scene-1"
quote = "The tide was out."
"#;
    let issue = crate::issue::Issue::parse(toml, &id).unwrap();
    assert_eq!(issue.evidence, vec!["chapter 1"]);
    assert!(issue.uncertain);
    assert!(issue.extra.contains_key("check"));
    let rewritten = issue.to_toml().unwrap();
    assert!(rewritten.contains("[check]"), "{rewritten}");
}
