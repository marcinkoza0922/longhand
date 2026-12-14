//! Settings in `longhand.toml`: the dictionary, the language checker and
//! goals.

use super::*;

#[test]
fn dictionary_and_language_checker() {
    let (_dir, project) = temp_project();
    // Settings this version doesn't know survive a save.
    let manifest = project.root().join(MANIFEST_FILE);
    let text = fs::read_to_string(&manifest).unwrap();
    fs::write(&manifest, format!("{text}\n[language]\ndialect = \"british\"\n\n[custom]\nkey = \"kept\"\n"))
        .unwrap();
    let mut project = Project::open(project.root()).unwrap();
    assert_eq!(project.manifest.language.dialect.as_deref(), Some("british"));

    let id = project.create_entity(&Slug::new("character").unwrap(), "Mara Voss").unwrap();
    let mut meta = project.entity(&id).unwrap().meta().clone();
    meta.aliases = vec!["the Voss girl".into(), "Tobin".into()];
    project.save_entity(meta, "").unwrap();

    let prose = "Mara’s boat and Tobin’s net lay at Wexmoor. The colour of the harbour.";
    let flagged = |project: &Project| -> Vec<String> {
        project.language_checker().check(prose).into_iter().map(|d| prose[d.range].to_owned()).collect()
    };
    assert_eq!(flagged(&project), ["Wexmoor"]);

    project.add_to_dictionary(" Wexmoor ").unwrap();
    project.add_to_dictionary("Wexmoor").unwrap();
    project.add_to_dictionary("").unwrap();
    assert_eq!(project.manifest.language.dictionary, ["Wexmoor"]);
    assert_eq!(flagged(&project), Vec::<String>::new());

    let reopened = Project::open(project.root()).unwrap();
    assert_eq!(reopened.manifest.language.dictionary, ["Wexmoor"]);
    assert_eq!(reopened.manifest.language.dialect.as_deref(), Some("british"));
    assert_eq!(flagged(&reopened), Vec::<String>::new());
    let text = fs::read_to_string(&manifest).unwrap();
    assert!(text.contains("[custom]") && text.contains("key = \"kept\""), "{text}");
}

#[test]
fn goals_are_saved_in_the_manifest() {
    let (_dir, project) = temp_project();
    let manifest = project.root().join(MANIFEST_FILE);
    let text = fs::read_to_string(&manifest).unwrap();
    assert!(!text.contains("[goals]"), "no goals, no table: {text}");
    fs::write(&manifest, format!("{text}\n[goals]\nwords = 1000\nsprint = 15\n")).unwrap();
    let mut project = Project::open(project.root()).unwrap();
    assert_eq!(project.manifest.goals.words, Some(1000));

    let mut goals = project.manifest.goals.clone();
    goals.words = Some(90_000);
    goals.deadline = Some("2027-06-30".into());
    goals.daily = Some(1000);
    project.set_goals(goals.clone()).unwrap();
    let reopened = Project::open(project.root()).unwrap();
    assert_eq!(reopened.manifest.goals, goals);
    let text = fs::read_to_string(&manifest).unwrap();
    assert!(text.contains("words = 90000") && text.contains("deadline = \"2027-06-30\""), "{text}");
    assert!(text.contains("sprint = 15"), "keys it doesn't know are kept: {text}");
    assert!(!text.contains("session ="), "unset goals aren't written: {text}");
}
