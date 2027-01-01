//! Agent annotations: placing quotes, each kind, replies, resolving, and
//! the messages for quotes that don't place.

use super::*;
use crate::agent::annotations::{locate_quote, where_};

const PROSE: &str =
    "Mara came in on the tide. Nobody was waiting.\n\nThe sea turned with the tide. Mara watched the tide.\n\nShe left.\n";

fn document_with_prose(project: &mut Project) -> Slug {
    let document = project.structure.documents().next().unwrap().clone();
    project.save_document_prose(&document, PROSE).unwrap();
    document
}

fn note(document: &Slug, kind: Kind, quote: &str) -> AnnotationInput {
    AnnotationInput {
        scene: document.clone(),
        kind,
        quote: quote.into(),
        paragraph: None,
        occurrence: None,
        body: "A note.".into(),
        replacement: None,
        target: None,
        field: None,
        field_value: None,
        reply_to: None,
    }
}

/// The quoted text of an annotation, as placed in the document.
fn placed(project: &Project, document: &Slug, id: &str) -> (usize, String) {
    let range = project.annotations(document).range(id).unwrap();
    (range.start, PROSE[range].to_owned())
}

#[test]
fn agent_passage_follows_the_words_across_draft_styles() {
    let (_dir, mut project) = project();
    let document = document_with_prose(&mut project);
    let prose = "Mara [came in]{.run size=24} on the tide.";
    project.save_document_prose(&document, prose).unwrap();
    let (id, _) =
        project.agent_add_annotation(&claude(), note(&document, Kind::Comment, "Mara came in on the tide")).unwrap();
    assert_eq!(project.annotations(&document).range(&id), Some(0..prose.len() - 1));
    let plain = "Mara came in on the tide.";
    project.save_document_prose(&document, plain).unwrap();
    assert_eq!(project.annotations(&document).range(&id), Some(0..plain.len() - 1));
}

#[test]
fn adds_a_comment_by_the_agent() {
    let (_dir, mut project) = project();
    let scene = document_with_prose(&mut project);
    let (id, path) = project.agent_add_annotation(&claude(), note(&scene, Kind::Comment, "Nobody was waiting")).unwrap();
    assert_eq!(path, PathBuf::from(format!("annotations/{scene}.jsonl")));
    assert!(project.root().join(&path).is_file());
    let reopened = Project::open(project.root()).unwrap();
    let set = reopened.annotations(&scene);
    let a = set.get(&id).unwrap();
    assert_eq!((a.kind.clone(), a.author.as_str(), a.body.as_str()), (Kind::Comment, "agent:claude", "A note."));
    assert_eq!(&PROSE[set.range(&id).unwrap()], "Nobody was waiting");
}

#[test]
fn ambiguous_quotes_are_narrowed_by_paragraph_and_occurrence() {
    let (_dir, mut project) = project();
    let document = document_with_prose(&mut project);
    let error = message(project.agent_add_annotation(&claude(), note(&document, Kind::Comment, "the tide")));
    assert!(error.contains("occurs 3 times, in paragraphs 1 and 2 (twice in 2)"), "{error}");
    assert!(error.contains("pass paragraph") && error.contains("occurrence"), "{error}");

    let mut first = note(&document, Kind::Comment, "the tide");
    first.paragraph = Some(1);
    let id = project.agent_add_annotation(&claude(), first).unwrap().0;
    assert_eq!(placed(&project, &document, &id), (16, "the tide".into()));

    let mut second = note(&document, Kind::Comment, "the tide");
    second.paragraph = Some(2);
    let error = message(project.agent_add_annotation(&claude(), second.clone()));
    assert!(error.contains("occurs twice in paragraph 2; pass occurrence"), "{error}");
    second.occurrence = Some(2);
    let id = project.agent_add_annotation(&claude(), second).unwrap().0;
    let last = PROSE.rfind("the tide").unwrap();
    assert_eq!(placed(&project, &document, &id), (last, "the tide".into()));

    let mut by_occurrence = note(&document, Kind::Comment, "Mara");
    by_occurrence.occurrence = Some(2);
    let id = project.agent_add_annotation(&claude(), by_occurrence).unwrap().0;
    assert_eq!(placed(&project, &document, &id).0, PROSE.rfind("Mara").unwrap());

    let mut once = note(&document, Kind::Comment, "She left");
    once.paragraph = Some(3);
    once.occurrence = Some(1);
    project.agent_add_annotation(&claude(), once).unwrap();
}

#[test]
fn missing_quotes_and_bad_places_are_explained() {
    let (_dir, mut project) = project();
    let document = document_with_prose(&mut project);
    let error = message(project.agent_add_annotation(&claude(), note(&document, Kind::Comment, "nobody came")));
    assert!(error.contains("isn't in the scene's prose") && error.contains("exact text"), "{error}");
    let error = message(project.agent_add_annotation(&claude(), note(&document, Kind::Comment, "[3] She left.")));
    assert!(error.contains("paragraph number"), "{error}");
    let error = message(project.agent_add_annotation(&claude(), note(&document, Kind::Comment, "nobody was waiting")));
    assert!(error.contains("capitalization"), "{error}");

    let mut wrong = note(&document, Kind::Comment, "Nobody");
    wrong.paragraph = Some(2);
    let error = message(project.agent_add_annotation(&claude(), wrong.clone()));
    assert!(error.contains("isn't in paragraph 2; it occurs in paragraph 1"), "{error}");
    wrong.paragraph = Some(9);
    let error = message(project.agent_add_annotation(&claude(), wrong.clone()));
    assert!(error.contains("no paragraph 9: the scene has 3 paragraphs"), "{error}");
    wrong.paragraph = None;
    wrong.occurrence = Some(2);
    let error = message(project.agent_add_annotation(&claude(), wrong));
    assert!(error.contains("no occurrence 2") && error.contains("occurs once"), "{error}");

    let error = message(project.agent_add_annotation(&claude(), note(&document, Kind::Comment, "")));
    assert!(error.contains("give quote"), "{error}");
    let error = message(project.agent_add_annotation(&claude(), note(&slug("nowhere"), Kind::Comment, "x")));
    assert!(error.contains("no scene nowhere"), "{error}");
    assert!(project.annotations(&document).is_empty(), "nothing was written");
}

#[test]
fn checks_each_kind() {
    let (_dir, mut project) = project();
    let document = document_with_prose(&mut project);
    let error = message(project.agent_add_annotation(&claude(), note(&document, Kind::Other("revision".into()), "She left")));
    assert!(error.contains("comment, suggestion, link and no-link"), "{error}");
    let mut empty = note(&document, Kind::Comment, "She left");
    empty.body = "  ".into();
    assert!(message(project.agent_add_annotation(&claude(), empty)).contains("needs a body"));

    let error = message(project.agent_add_annotation(&claude(), note(&document, Kind::Suggestion, "She left")));
    assert!(error.contains("needs a replacement"), "{error}");
    let mut same = note(&document, Kind::Suggestion, "She left");
    same.replacement = Some("She left".into());
    assert!(message(project.agent_add_annotation(&claude(), same)).contains("change nothing"));
    let mut suggestion = note(&document, Kind::Suggestion, "She left");
    suggestion.body = String::new();
    suggestion.replacement = Some("She went".into());
    let id = project.agent_add_annotation(&claude(), suggestion).unwrap().0;
    assert_eq!(project.annotations(&document).get(&id).unwrap().replacement.as_deref(), Some("She went"));

    let mut misplaced = note(&document, Kind::Comment, "She left");
    misplaced.replacement = Some("x".into());
    assert!(message(project.agent_add_annotation(&claude(), misplaced)).contains("only for suggestions"));

    let error = message(project.agent_add_annotation(&claude(), note(&document, Kind::Link, "She left")));
    assert!(error.contains("needs a target"), "{error}");
    let mut link = note(&document, Kind::Link, "Nobody");
    link.target = Some(slug("nobody"));
    assert!(message(project.agent_add_annotation(&claude(), link.clone())).contains("no entity nobody"));
    project.agent_upsert_entity(&claude(), input("character", None, Some("Nobody"), json!({}))).unwrap();
    let id = project.agent_add_annotation(&claude(), link).unwrap().0;
    assert_eq!(project.annotations(&document).get(&id).unwrap().target, Some(slug("nobody")));

    let mut no_link = note(&document, Kind::NoLink, "Mara");
    no_link.occurrence = Some(1);
    project.agent_add_annotation(&claude(), no_link).unwrap();
    assert_eq!(project.annotations(&document).link_overrides().len(), 2);
}

#[test]
fn replies_go_to_top_level_comments() {
    let (_dir, mut project) = project();
    let document = document_with_prose(&mut project);
    let comment = project.agent_add_annotation(&claude(), note(&document, Kind::Comment, "She left")).unwrap().0;
    let reply = |to: &str| AnnotationInput {
        quote: String::new(),
        reply_to: Some(to.into()),
        body: "Agreed.".into(),
        ..note(&document, Kind::Comment, "")
    };
    let id = project.agent_add_annotation(&claude(), reply(&comment)).unwrap().0;
    let set = project.annotations(&document);
    assert_eq!(set.get(&id).unwrap().reply_to.as_deref(), Some(comment.as_str()));
    assert!(set.get(&id).unwrap().anchor.is_none());
    assert_eq!(set.replies(&comment).count(), 1);

    assert!(message(project.agent_add_annotation(&claude(), reply(&id))).contains("itself a reply"));
    assert!(message(project.agent_add_annotation(&claude(), reply("ffffff"))).contains("no annotation ffffff"));
    let with_quote = AnnotationInput { quote: "She left".into(), ..reply(&comment) };
    assert!(message(project.agent_add_annotation(&claude(), with_quote)).contains("no quote"));
    let mut suggestion = note(&document, Kind::Suggestion, "Mara came");
    suggestion.replacement = Some("Mara sailed".into());
    let suggestion = project.agent_add_annotation(&claude(), suggestion).unwrap().0;
    assert!(message(project.agent_add_annotation(&claude(), reply(&suggestion))).contains("only comments take replies"));
}

#[test]
fn resolves_only_the_agents_own_annotations() {
    let (_dir, mut project) = project();
    let scene = document_with_prose(&mut project);
    let agent = claude();
    let comment = project.agent_add_annotation(&agent, note(&scene, Kind::Comment, "She left")).unwrap().0;
    let reply = AnnotationInput { quote: String::new(), reply_to: Some(comment.clone()), ..note(&scene, Kind::Comment, "") };
    let reply = project.agent_add_annotation(&agent, reply).unwrap().0;
    let mut suggestion = note(&scene, Kind::Suggestion, "Mara came");
    suggestion.replacement = Some("Mara sailed".into());
    let suggestion = project.agent_add_annotation(&agent, suggestion).unwrap().0;
    let mut link = note(&scene, Kind::NoLink, "Nobody");
    link.body = String::new();
    let link = project.agent_add_annotation(&agent, link).unwrap().0;

    // The writer's comment.
    let mut set = project.annotations(&scene);
    let prose = project.document(&scene).unwrap().prose().to_owned();
    let mut theirs = Annotation::new(Kind::Comment, AUTHOR_HUMAN);
    theirs.body = "Mine.".into();
    let theirs = set.add(theirs, Some(0..4), &prose);
    project.set_annotations(&scene, set).unwrap();

    let document = crate::review::Document::Scene(scene.clone());
    let error = message(project.agent_resolve_feedback(&agent, &document, &theirs));
    assert!(error.contains("by the writer") && error.contains("only resolve your own"), "{error}");
    let other = Agent::from_client_name("Other");
    assert!(message(project.agent_resolve_feedback(&other, &document, &comment)).contains("by agent:claude"));
    assert!(message(project.agent_resolve_feedback(&agent, &document, &reply)).contains("is a reply"));
    assert!(message(project.agent_resolve_feedback(&agent, &document, &link)).contains("Only comments and suggestions"));
    assert!(message(project.agent_resolve_feedback(&agent, &document, "ffffff")).contains("no annotation"));

    let path = project.agent_resolve_feedback(&agent, &document, &comment).unwrap();
    assert_eq!(path, PathBuf::from(format!("annotations/{scene}.jsonl")));
    project.agent_resolve_feedback(&agent, &document, &suggestion).unwrap();
    let set = Project::open(project.root()).unwrap().annotations(&scene);
    assert_eq!(set.get(&comment).unwrap().status, Status::Resolved);
    assert_eq!(set.get(&reply).unwrap().status, Status::Resolved, "the thread is resolved");
    assert_eq!(set.get(&suggestion).unwrap().status, Status::Rejected, "a suggestion is withdrawn");
    assert_eq!(set.get(&theirs).unwrap().status, Status::Open);

    // A closed thread cannot be decided again.
    assert!(project.agent_resolve_feedback(&agent, &document, &comment).is_err());
}

#[test]
fn quote_messages() {
    assert_eq!(where_(&[3]), "paragraph 3");
    assert_eq!(where_(&[2, 5, 5, 7]), "paragraphs 2, 5 and 7 (twice in 5)");
    assert_eq!(locate_quote("ab ab", "ab", None, Some(2)), Ok(3..5));
    assert_eq!(locate_quote("aaa", "aa", None, Some(2)), Ok(1..3), "overlapping occurrences count");
    assert_eq!(locate_quote("é é", "é", Some(1), Some(2)), Ok(3..5));
    let long = "word ".repeat(30);
    let error = locate_quote("", &long, None, None).unwrap_err();
    assert!(error.contains('…') && error.len() < long.len() + 300, "{error}");
}
