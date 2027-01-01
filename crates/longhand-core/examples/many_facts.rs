//! Fill a project with many characters and facts, to see the knowledge
//! matrix at scale:
//! `cargo run -p longhand-core --example many_facts -- PROJECT [FACTS] [CHARACTERS]`.
#![expect(clippy::unwrap_used, reason = "a development tool; a panic is its error report")]
//!
//! Adds CHARACTERS characters (20 by default) and FACTS facts (150), each
//! with changes for some of the characters (and the reader) at the
//! project's placed scenes, a few at events, and a few that can't be
//! placed. Deterministic, so screenshots compare.

use longhand_core::num::LossyFrom;
use longhand_core::story::records::{Anchor, Change, CharacterStates, Fact, KnowledgeState, READER};
use longhand_core::story::{Event, StoryRecord as _};
use longhand_core::{Project, Slug};

const NAMES: &[&str] = &[
    "Ada Merrow",
    "Bram Sile",
    "Cass Orlo",
    "Dov Penhal",
    "Edda Quill",
    "Finch Arro",
    "Gale Tamsin",
    "Hollis Wray",
    "Ivo Darrow",
    "Jessamy Kell",
    "Kit Lowan",
    "Lark Emberly",
    "Morrow Vane",
    "Nell Asher",
    "Oren Fallow",
    "Pell Garrick",
    "Quinta Rook",
    "Rhys Moran",
    "Sabine Hollow",
    "Tam Pryor",
    "Ula Grieve",
    "Vesper Coyle",
];

const SUBJECTS: &[&str] = &[
    "the harbourmaster",
    "the Guild",
    "the Admiral",
    "the Kestrel's captain",
    "the lamplighter",
    "the widow at the quay",
    "the customs clerk",
    "the night watch",
    "the chandler",
    "the pilot",
];

const PREDICATES: &[&str] = &[
    "keeps a second ledger",
    "was paid to look away",
    "sailed under another name",
    "owes money to the Guild",
    "burned the old charts",
    "knows where the cargo went",
    "lied about the storm",
    "has a child in Port Calder",
    "forged the harbour seal",
    "never left the island",
];

fn main() {
    let mut args = std::env::args().skip(1);
    let root = args.next().expect("a project folder");
    let facts: usize = args.next().map_or(150, |a| a.parse().expect("a number"));
    let characters: usize = args.next().map_or(20, |a| a.parse().expect("a number")).min(NAMES.len());
    let mut project = Project::open(&root).expect("a project");

    let character = Slug::new("character").unwrap();
    let mut who: Vec<String> = Vec::new();
    for name in NAMES.iter().take(characters) {
        let id = Slug::from_title(name).unwrap();
        if project.entity(&id).is_none() {
            project.create_entity(&character, name).expect("create a character");
        }
        who.push(id.to_string());
    }
    let scenes: Vec<Slug> = project.structure.documents().cloned().collect();
    let events: Vec<Slug> = project.records::<Event>().keys().cloned().collect();
    assert!(!scenes.is_empty(), "the project needs placed scenes");

    // A small deterministic generator.
    let mut seed: u64 = 0x5eed;
    let mut next = move |n: usize| {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        usize::lossy_from(seed >> 33) % n.max(1)
    };
    let states =
        [KnowledgeState::Suspects, KnowledgeState::Knows, KnowledgeState::BelievesFalse, KnowledgeState::Forgot];
    for n in 0..facts {
        let statement = format!(
            "{} {} ({}).",
            capitalize(SUBJECTS.get(n % SUBJECTS.len()).copied().unwrap_or_default()),
            PREDICATES.get((n / SUBJECTS.len()) % PREDICATES.len()).copied().unwrap_or_default(),
            n + 1
        );
        let id = Slug::new(format!("fact-{:03}", n + 1)).unwrap();
        let mut fact = Fact::new(id, &statement);
        fact.truth = next(7) != 0;
        let mut people: Vec<&String> = who.iter().filter(|_| next(3) == 0).collect();
        people.dedup();
        for person in people.into_iter().map(String::as_str).chain([READER]) {
            let mut changes = Vec::new();
            if next(3) == 0 {
                changes.push(Change::new(KnowledgeState::Unaware, Anchor::Start));
            }
            for _ in 0..1 + next(3) {
                // `next(n)` is below `n`, so these lookups always find one.
                let anchor = match next(12) {
                    0 if !events.is_empty() => events.get(next(events.len())).cloned().map(Anchor::Event),
                    1 => Some(Anchor::Event(Slug::new("an-event-nobody-wrote").unwrap())),
                    _ => scenes.get(next(scenes.len())).cloned().map(Anchor::Scene),
                };
                let state = states.get(next(states.len())).copied();
                if let (Some(anchor), Some(state)) = (anchor, state) {
                    changes.push(Change::new(state, anchor));
                }
            }
            fact.states.push(CharacterStates { who: person.to_owned(), changes, extra: toml::Table::new() });
        }
        project.overwrite_record(fact).expect("write a fact");
    }
    println!("{facts} facts, {characters} characters added to {root}");
}

fn capitalize(s: &str) -> String {
    let mut chars = s.chars();
    chars.next().map(|c| c.to_uppercase().chain(chars).collect()).unwrap_or_default()
}
