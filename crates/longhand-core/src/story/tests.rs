//! The sample project's story (`crates/longhand-core/sample`), read straight from
//! its files (no `Project`): calendars, timeline, threads and knowledge
//! together.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use super::knowledge::{Knowledge, Order, Step};
use super::records::{Event, Fact, KnowledgeState, Thread, from_toml};
use super::time::TimeRef;
use super::timeline::{DocumentTime, Timeline, thread_members};
use super::{Calendar, Calendars};
use crate::Slug;
use crate::scene::DocumentFile;
use crate::structure::Structure;

fn slug(s: &str) -> Slug {
    Slug::new(s).unwrap()
}

fn sample(path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("sample").join(path)
}

/// Every `.toml` (or `.md`) file in a sample folder, by file stem.
fn files(dir: &str, extension: &str) -> BTreeMap<Slug, (PathBuf, String)> {
    let mut out = BTreeMap::new();
    for entry in fs::read_dir(sample(dir)).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|e| e == extension) {
            let id = slug(path.file_stem().unwrap().to_str().unwrap());
            let text = fs::read_to_string(&path).unwrap();
            out.insert(id, (path, text));
        }
    }
    out
}

fn records<R: super::StoryRecord>(dir: &str) -> BTreeMap<Slug, R> {
    files(dir, "toml").into_iter().map(|(id, (_, text))| (id, from_toml(&text).unwrap())).collect()
}

struct Sample {
    calendars: Calendars,
    events: BTreeMap<Slug, Event>,
    facts: BTreeMap<Slug, Fact>,
    threads: BTreeMap<Slug, Thread>,
    reading: Vec<Slug>,
    timeline: Timeline,
}

fn load() -> Sample {
    let calendars =
        files("codex/calendars", "toml").into_iter().map(|(id, (_, text))| (id, Calendar::parse(&text).unwrap()));
    // `cargo xtask` writes the sample's longhand.toml with Calder as the default.
    let (calendars, problems) = Calendars::new(Some(&slug("calder")), calendars.collect());
    assert_eq!(problems, []);
    let events: BTreeMap<Slug, Event> = files("codex/events", "md")
        .into_iter()
        .map(|(id, (path, text))| {
            let entity = crate::entity::EntityFile::parse(&path, &text, || {
                crate::entity::EntityMeta::new(id.clone(), slug("event"), id.to_string())
            })
            .unwrap();
            (id, crate::project::story::events::event_from_entity(&entity))
        })
        .collect();
    let structure: Structure =
        toml::from_str(&fs::read_to_string(sample("manuscript/structure.toml")).unwrap()).unwrap();
    let reading: Vec<Slug> = structure.documents().cloned().collect();
    let scenes: Vec<DocumentFile> = files("manuscript/scenes", "html")
        .into_values()
        .map(|(path, text)| DocumentFile::parse(&path, &text, || unreachable!()).unwrap())
        .collect();
    let scene_times: Vec<DocumentTime<'_>> = scenes
        .iter()
        .map(|scene| {
            let meta = scene.meta();
            DocumentTime {
                id: &meta.id,
                title: &meta.title,
                time: meta.time.as_ref(),
                threads: &meta.threads,
                pov: meta.pov.as_ref(),
            }
        })
        .collect();
    let timeline = Timeline::build(&calendars, &events, &scene_times, &reading);
    Sample { calendars, events, facts: records("codex/facts"), threads: records("threads"), reading, timeline }
}

fn names<'a>(items: impl IntoIterator<Item = &'a super::timeline::Item>) -> Vec<String> {
    items
        .into_iter()
        .map(|item| match &item.item {
            TimeRef::Event(id) => format!("e:{id}"),
            TimeRef::Scene(id) => format!("s:{id}"),
        })
        .collect()
}

#[test]
fn the_sample_story_order() {
    let s = load();
    assert_eq!(s.timeline.unresolved, []);
    assert_eq!(
        names(&s.timeline.story),
        [
            // The flashback: first in story order, fifth in reading order.
            "s:the-summer-house",
            "e:the-affair",
            "e:mara-is-born",
            "e:tobin-borrows",
            "s:untitled-scene",
            "e:mara-arrives",
            "s:the-lantern",
            "e:supper-at-the-lantern",
            "s:the-passenger-list",
            "s:the-crossing",
            "s:the-audience",
            "e:the-audience-held",
            "s:the-counterfoil",
            "s:the-letter",
            "e:mara-reads-the-letter",
            // Undated, depicted nowhere.
            "e:the-run-to-the-teeth",
        ]
    );
    assert_eq!(s.timeline.story[0].reading, Some(4));
    assert_eq!(
        names(s.timeline.reading_order()),
        [
            "s:untitled-scene",
            "e:mara-arrives",
            "s:the-lantern",
            "e:supper-at-the-lantern",
            "s:the-passenger-list",
            "s:the-crossing",
            "s:the-summer-house",
            "e:the-affair",
            "s:the-audience",
            "e:the-audience-held",
            "s:the-counterfoil",
            "s:the-letter",
            "e:mara-reads-the-letter",
        ]
    );
}

#[test]
fn the_sample_dates_as_shown() {
    let s = load();
    let shown = |item: TimeRef| s.calendars.format(&s.timeline.span(&item).unwrap(), None);
    assert_eq!(shown(TimeRef::Scene(slug("the-summer-house"))), "Highsun – Reaping 1157 AC");
    assert_eq!(shown(TimeRef::Event(slug("mara-is-born"))), "2 Longnight 1158 AC");
    assert_eq!(shown(TimeRef::Event(slug("tobin-borrows"))), "1181 AC");
    assert_eq!(shown(TimeRef::Scene(slug("the-lantern"))), "14 Thaw 1182 AC, 21:00");
    assert_eq!(shown(TimeRef::Scene(slug("the-letter"))), "17 Thaw 1182 AC, 10:00");
    let at = |id: &str| s.timeline.span(&TimeRef::Event(slug(id))).unwrap().start;
    assert_eq!(s.calendars.gap(at("mara-arrives"), at("supper-at-the-lantern")), "3 hours later");
    assert_eq!(s.calendars.gap(at("mara-arrives"), at("the-audience-held")), "1 day later");
    assert_eq!(s.calendars.gap(at("mara-arrives"), at("mara-is-born")), "23 years earlier");
    // In the Gregorian calendar, placed by Calder's epoch (1 Thaw 1 AC is
    // 21 March 803), which has 9 fewer leap days by then.
    let arrival = s.timeline.span(&TimeRef::Event(slug("mara-arrives"))).unwrap();
    assert_eq!(s.calendars.format(&arrival, Some(&slug("gregorian"))), "11 April 1984, 18:00");
}

#[test]
fn the_sample_threads() {
    let s = load();
    let members = |id: &str| thread_members(&s.threads[&slug(id)], &s.events);
    assert_eq!(
        members("the-inheritance"),
        ["the-affair", "mara-is-born", "mara-arrives", "the-audience-held", "mara-reads-the-letter"].map(slug)
    );
    assert_eq!(
        members("smuggling-ring"),
        ["tobin-borrows", "mara-arrives", "supper-at-the-lantern", "the-run-to-the-teeth"].map(slug)
    );
}

#[test]
fn the_sample_knowledge() {
    let s = load();
    let father = &s.facts[&slug("admiral-is-maras-father")];
    let debt = &s.facts[&slug("tobin-owes-the-guild")];
    let state = |k: &Knowledge, fact: &Fact, who: &str, step: &Step| k.cell(fact, who, k.step_of(step).unwrap()).state;
    let scene = |id: &str| Step::Scene(slug(id));
    let event = |id: &str| Step::Event(slug(id));

    let reading = Knowledge::build(Order::Reading, &s.timeline, &s.facts, &s.events, &s.reading, &s.calendars);
    assert_eq!(reading.steps.len(), 9);
    use KnowledgeState::*;
    assert_eq!(state(&reading, father, "mara-voss", &scene("the-summer-house")), Unaware);
    assert_eq!(state(&reading, father, "mara-voss", &scene("the-audience")), Suspects);
    assert_eq!(state(&reading, father, "mara-voss", &scene("the-letter")), Knows);
    // At the event, so at the scene that shows it.
    assert_eq!(state(&reading, father, "admiral-hale", &scene("the-summer-house")), Suspects);
    assert_eq!(state(&reading, father, "admiral-hale", &scene("the-audience")), Knows);
    assert_eq!(state(&reading, father, "@reader", &scene("the-lantern")), Unaware);
    assert_eq!(state(&reading, father, "@reader", &scene("the-summer-house")), Knows);
    assert_eq!(state(&reading, father, "tobin-hale", &Step::Start), BelievesFalse);
    assert_eq!(state(&reading, debt, "mara-voss", &scene("untitled-scene")), Unaware);
    assert_eq!(state(&reading, debt, "mara-voss", &scene("the-lantern")), Suspects);

    let story = Knowledge::build(Order::Story, &s.timeline, &s.facts, &s.events, &s.reading, &s.calendars);
    assert_eq!(story.steps.len(), 16);
    // The reader learns it in the flashback, the first step in story order.
    assert_eq!(story.step_of(&scene("the-summer-house")), Some(1));
    assert_eq!(state(&story, father, "@reader", &scene("the-summer-house")), Knows);
    assert_eq!(state(&story, father, "admiral-hale", &scene("the-audience")), Suspects);
    assert_eq!(state(&story, father, "admiral-hale", &event("the-audience-held")), Knows);
    assert_eq!(state(&story, debt, "mara-voss", &scene("the-lantern")), Unaware);
    assert_eq!(state(&story, debt, "mara-voss", &event("supper-at-the-lantern")), Suspects);
    assert_eq!(story.cell(father, "mara-voss", 12).unplaced, 0);
}
