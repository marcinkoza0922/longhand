//! Settings in `longhand.toml`: the dictionary, the language checker and
//! goals.

use super::*;

#[test]
fn commands_preserve_comments_and_unknown_keys_in_their_own_sections() {
    let (_dir, mut project) = temp_project();
    let path = project.root().join(MANIFEST_FILE);
    let extra = r#"
# Spelling
[language]
future = 'keep'
dictionary = [
    "Mara", # name
] # words

[goals]
words = 80_000 # book
daily = 500 # sprint

[versioning]
future = 'also keep'
allow_large = ["map.png"] # research

[[revision.passes]] # pass one
id = 'voice'
name = "Voice" # working title
color = 'thread-1'
future = 'more'
"#;
    project.write_manifest_text(&format!("{}{extra}", fs::read_to_string(&path).unwrap())).unwrap();
    project.add_to_dictionary("Tobin").unwrap();
    let mut goals = project.manifest.goals.clone();
    goals.daily = Some(600);
    project.set_goals(goals).unwrap();
    let mut versioning = project.manifest.versioning.clone();
    versioning.allow_large.push("plan.pdf".into());
    project.set_versioning(versioning).unwrap();
    project.add_revision_pass("Second").unwrap();
    project.update_revision_pass("voice", |p| p.name = "Dialogue".into()).unwrap();
    project.delete_revision_pass("second", None).unwrap();
    let text = fs::read_to_string(path).unwrap();
    for kept in [
        "# Spelling", "future = 'keep'", "# name", "# words", "words = 80_000 # book", "daily = 600 # sprint",
        "future = 'also keep'", "# research", "[[revision.passes]] # pass one", "id = 'voice'",
        "name = \"Dialogue\" # working title", "color = 'thread-1'", "future = 'more'",
    ] {
        assert!(text.contains(kept), "lost {kept} in {text}");
    }
    let reopened = Project::open(project.root()).unwrap();
    assert_eq!(reopened.manifest.language.dictionary, ["Mara", "Tobin"]);
    assert_eq!(reopened.manifest.versioning.allow_large, ["map.png", "plan.pdf"]);
    assert_eq!(reopened.revision_passes().len(), 1);
    project.update_revision_pass("voice", |p| {
        p.extra.insert("future".into(), toml::Value::Integer(7));
    }).unwrap();
    assert_eq!(project.revision_pass("voice").unwrap().extra["future"].as_integer(), Some(7));
}

#[test]
fn settings_follow_fresh_text_and_refuse_conflicting_or_broken_edits() {
    let (_dir, mut project) = temp_project();
    let path = project.root().join(MANIFEST_FILE);
    let original = fs::read_to_string(&path).unwrap();
    fs::write(&path, format!("{original}\n# From disk\n[goals]\ndaily = 500\n")).unwrap();
    project.add_to_dictionary("Mara").unwrap();
    assert_eq!(project.manifest.goals.daily, Some(500));
    let text = fs::read_to_string(&path).unwrap();
    assert!(text.contains("# From disk"));
    for changed in [text.replace("500", "800"), format!("{text}bad = [")] {
        fs::write(&path, &changed).unwrap();
        let mut goals = project.manifest.goals.clone();
        goals.daily = None;
        assert!(project.set_goals(goals).is_err());
        assert_eq!(project.manifest.goals.daily, Some(500));
        assert_eq!(fs::read_to_string(&path).unwrap(), changed);
    }
}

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
