//! Agents' findings: adding, the writer's say in what is raised again, and
//! changing only their own open ones.

use super::*;
use crate::finding::{FindingKind, FindingStatus};

const PROSE: &str = "The tide was out. Nobody came.\n\nThe tide was in. Nobody came.";

fn with_prose() -> (tempfile::TempDir, Project, Slug) {
    let (dir, mut project) = project();
    let scene = project.structure.scenes().next().unwrap().clone();
    project.save_scene_prose(&scene, PROSE).unwrap();
    (dir, project, scene)
}

fn passage(scene: &Slug, quote: &str) -> PassageInput {
    PassageInput { scene: scene.clone(), quote: quote.into(), paragraph: None, occurrence: None, note: String::new() }
}

fn tide(scene: &Slug, quote: &str) -> FindingInput {
    FindingInput {
        review: Default::default(),
        kind: FindingKind::Contradiction,
        summary: "The tide is both out and in.".into(),
        passages: vec![passage(scene, quote)],
        records: Vec::new(),
    }
}

#[test]
fn an_agent_adds_a_finding() {
    let (_dir, mut project, scene) = with_prose();
    let mut input = tide(&scene, "The tide was out");
    input.passages.push(PassageInput { paragraph: Some(2), ..passage(&scene, "Nobody came") });
    let (id, path) = project.agent_add_finding(&claude(), input).unwrap();
    assert_eq!(path, Path::new("findings").join(format!("{id}.toml")));
    let finding = project.finding(&id).unwrap();
    assert_eq!(finding.finding().author, "agent:claude");
    assert!(finding.range(1).unwrap().start > 40, "in the second paragraph");
}

#[test]
fn a_finding_is_checked() {
    let (_dir, mut project, scene) = with_prose();
    let mut add = |change: &dyn Fn(&mut FindingInput)| {
        let mut input = tide(&scene, "The tide was out");
        change(&mut input);
        message(project.agent_add_finding(&claude(), input))
    };
    assert!(add(&|i| i.summary = " ".into()).contains("needs a summary"));
    assert!(add(&|i| i.summary = "x".repeat(401)).contains("401 characters"));
    assert!(add(&|i| i.passages.clear()).contains("at least one passage"));
    assert!(add(&|i| i.passages[0].quote = "Nobody came".into()).contains("paragraphs 1 and 2"));
    assert!(add(&|i| i.passages[0].quote = "Somebody came".into()).contains("isn't in the scene's prose"));
    assert!(add(&|i| i.records = vec!["event:nope".into()]).contains("no record event:nope"));
    assert!(add(&|i| i.records = vec!["nope".into()]).contains("isn't a record"));
}

#[test]
fn a_dismissed_finding_isnt_raised_again_until_its_text_changes() {
    let (_dir, mut project, scene) = with_prose();
    let (id, _) = project.agent_add_finding(&claude(), tide(&scene, "The tide was out")).unwrap();
    project.set_finding_status(&id, FindingStatus::Dismissed, Some("Two days")).unwrap();

    let again = message(project.agent_add_finding(&claude(), tide(&scene, "tide was out. Nobody")));
    assert!(again.contains(id.as_str()) && again.contains("Two days"), "{again}");
    let other_kind = FindingInput { kind: FindingKind::Continuity, ..tide(&scene, "The tide was out") };
    project.agent_add_finding(&claude(), other_kind).unwrap();
    project.agent_add_finding(&claude(), tide(&scene, "The tide was in")).unwrap();

    project.save_scene_prose(&scene, &PROSE.replace("tide was out", "tide was nearly out")).unwrap();
    project.agent_add_finding(&claude(), tide(&scene, "The tide was nearly out")).unwrap();
}

#[test]
fn an_open_finding_is_extended_not_repeated() {
    let (_dir, mut project, scene) = with_prose();
    let (id, _) = project.agent_add_finding(&claude(), tide(&scene, "The tide was out")).unwrap();
    let again = message(project.agent_add_finding(&claude(), tide(&scene, "was out")));
    assert!(again.contains(id.as_str()) && again.contains("update_finding"), "{again}");

    let update = FindingUpdate {
        summary: Some("Which is it?".into()),
        add_passages: vec![passage(&scene, "The tide was in")],
        remove_passages: vec![1],
        ..Default::default()
    };
    project.agent_update_finding(&claude(), &id, update).unwrap();
    let finding = project.finding(&id).unwrap().finding();
    assert_eq!(finding.summary, "Which is it?");
    let quotes: Vec<&str> = finding.passages.iter().map(|p| p.quote.as_str()).collect();
    assert_eq!(quotes, ["The tide was in"]);
}

#[test]
fn an_update_is_checked() {
    let (_dir, mut project, scene) = with_prose();
    let (id, _) = project.agent_add_finding(&claude(), tide(&scene, "The tide was out")).unwrap();
    let (other, _) = project
        .agent_add_finding(&claude(), FindingInput { kind: FindingKind::Other, ..tide(&scene, "The tide was out") })
        .unwrap();
    let mut update = |id: &Slug, update| message(project.agent_update_finding(&claude(), id, update));
    assert!(update(&id, FindingUpdate::default()).contains("nothing to change"));
    let remove = |n| FindingUpdate { remove_passages: vec![n], ..Default::default() };
    assert!(update(&id, remove(1)).contains("at least one passage"));
    assert!(update(&id, remove(0)).contains("no passage 0"));
    let same = FindingUpdate { kind: Some(FindingKind::Contradiction), ..Default::default() };
    assert!(update(&other, same).contains(id.as_str()), "its new kind repeats the first");
}

#[test]
fn only_the_agents_own_open_findings_change() {
    let (_dir, mut project, scene) = with_prose();
    let at = [(scene.clone(), 0..8, String::new())];
    let writers = project.create_finding(FindingKind::Other, "Mine", AUTHOR_HUMAN, &at, vec![]).unwrap();
    assert!(message(project.agent_withdraw_finding(&claude(), &writers)).contains("by the writer"));

    let (id, _) = project.agent_add_finding(&claude(), tide(&scene, "The tide was out")).unwrap();
    project.set_finding_status(&id, FindingStatus::Resolved, None).unwrap();
    assert!(message(project.agent_withdraw_finding(&claude(), &id)).contains("resolved"));
    project.set_finding_status(&id, FindingStatus::Open, None).unwrap();
    project.agent_withdraw_finding(&claude(), &id).unwrap();
    assert!(project.finding(&id).is_none() && !project.finding_path(&id).exists());
}

#[test]
fn only_the_relevant_check_can_reopen_a_question_after_the_text_changes() {
    use crate::editorial::Check;
    let (_dir, mut project, scene) = with_prose();
    let input = |key: &str, quote: &str| {
        let mut input = tide(&scene, quote);
        input.review.check = Some(Slug::new(key).unwrap());
        input
    };
    for key in ["time", "voice"] {
        let check = Check::compose(None, Slug::new(key).unwrap(), key, true, "Review.").unwrap();
        project.save_check(None, &check).unwrap();
    }
    let (id, _) = project.agent_add_finding(&claude(), input("time", "The tide was out")).unwrap();
    let (voice, _) = project.agent_add_finding(&claude(), input("voice", "The tide was out")).unwrap();
    project.set_finding_status(&id, FindingStatus::Dismissed, Some("Two days")).unwrap();
    let again = message(project.agent_add_finding(&claude(), input("time", "The tide was out")));
    assert!(again.contains("Two days"));
    project.save_scene_prose(&scene, &PROSE.replace("tide was out", "tide was nearly out")).unwrap();
    let (new, _) = project.agent_add_finding(&claude(), input("time", "The tide was nearly out")).unwrap();
    assert_ne!(new, id);
    assert_eq!(project.finding(&id).unwrap().finding().status, FindingStatus::Dismissed);
    assert_eq!(project.finding(&voice).unwrap().finding().status, FindingStatus::Open);
}
