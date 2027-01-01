//! Performance benchmark and large-novel fixture generator for Longhand core:
//! `cargo run --release -p longhand-core --example perf -- [--write-fixture DIR]`.
#![expect(clippy::unwrap_used, reason = "benchmark tool; a panic is its error report")]

#[path = "perf/report.rs"]
mod report;

use std::path::{Path, PathBuf};
use std::time::Instant;

use longhand_core::annotation::{Annotation, Kind, DocumentAnnotations};
use longhand_core::issue::IssueKind;
use longhand_core::language::Checker;
use longhand_core::markdown;
use longhand_core::search::{self, Corpus, Options, Query, Scope};
use longhand_core::story::records::{
    Anchor as StoryAnchor, Change, CharacterStates, Event, Fact, KnowledgeState, READER, Thread,
};
use longhand_core::story::StoryRecord as _;
use longhand_core::vcs::{self, Vcs};
use longhand_core::{Project, Slug, sample};

const FIRST_NAMES: &[&str] = &[
    "Mara", "Tobin", "Ada", "Bram", "Cass", "Dov", "Edda", "Finch", "Gale", "Hollis",
    "Ivo", "Jessamy", "Kit", "Lark", "Morrow", "Nell", "Oren", "Pell", "Quinta", "Rhys",
];
const LAST_NAMES: &[&str] = &[
    "Voss", "Hale", "Merrow", "Sile", "Orlo", "Penhal", "Quill", "Arro", "Tamsin", "Wray",
];
const PLACES: &[&str] = &[
    "Port Calder", "Dockside", "The Lantern", "Harbour Tower", "The Teeth", "Salt Quay",
    "East Breakwater", "North Slip", "Old Customs House", "Blackwater Pier",
    "Red Beacon", "Low Market", "High Terrace", "Shipwrights' Row", "Coal Wharf",
    "Tide Gate", "Bell Tower", "West Anchorage", "Drydock Four", "Rope Walk",
];
const FACTIONS: &[&str] = &[
    "Tide Guild", "Admiralty Board", "Harbour Watch", "Coal Factors", "Pilot's Bench",
    "Rope Makers", "Salt Wardens", "Customs Court", "Shipwrights' Hall", "Bell Ringers",
];

fn make_paragraph(idx: usize) -> String {
    let f1 = FIRST_NAMES.get(idx % FIRST_NAMES.len()).copied().unwrap_or("Mara");
    let l1 = LAST_NAMES.get((idx / 3) % LAST_NAMES.len()).copied().unwrap_or("Voss");
    let f2 = FIRST_NAMES.get((idx + 7) % FIRST_NAMES.len()).copied().unwrap_or("Tobin");
    let l2 = LAST_NAMES.get((idx + 2) % LAST_NAMES.len()).copied().unwrap_or("Hale");
    let place = PLACES.get(idx % PLACES.len()).copied().unwrap_or("Dockside");
    let faction = FACTIONS.get(idx % FACTIONS.len()).copied().unwrap_or("Tide Guild");
    match idx % 5 {
        0 => format!(
            "The ship came in on the evening tide near {place}, and *nobody* was waiting. \
             {f1} {l1} stood on the quay with her satchel and watched the harbour lamps flicker on, \
             while gulls quarrelled along the bollards and a bell rang for the change of watch. \
             Somewhere behind the warehouses, {f2} {l2} was already speaking to the {faction} about dues."
        ),
        1 => format!(
            "“Miss {l1}?” {f2} {l2} hurried down the wet stone steps toward {place}, coat flapping in the wind. \
             “The **{faction}** sent word before dusk. They said the *Kestrel* would be late past the Teeth.” \
             She set her lantern on the timber rail and studied the harbour charts pinned to the wall."
        ),
        2 => format!(
            "Inside the office at {place}, the stairs smelled of tar, salt, and wet wool. \
             {f1} counted ninety-one treads to the narrow landing overlooking the slips. \
             Every ledger on the long oak table bore the stamp of the {faction}, and {f2} had underlined \
             *three* dates in red ink before leaving for the quay."
        ),
        3 => format!(
            "> Ships owing dues at {place} at the turn of the tide shall be held by the {faction} \
             until the harbourmaster signs their clearance papers in red ink."
        ),
        _ => format!(
            "By midnight the fog had settled thick over {place}. {f1} {l1} walked past the shuttered \
             storehouses, listening to the tide pull at the pilings beneath her boots. \
             At the corner of the wharf, {f2} sat on a bollard with the sealed letter still dry inside \
             his oilskin coat, waiting for the {faction} runners to clear the lane."
        ),
    }
}

fn make_scene_prose(seed: usize, paragraphs: usize) -> String {
    let mut out = String::with_capacity(paragraphs * 320);
    for p in 0..paragraphs {
        if p > 0 {
            out.push_str("\n\n");
            if p % 12 == 6 {
                out.push_str("***\n\n");
            }
        }
        out.push_str(&make_paragraph(seed + p));
    }
    out.push('\n');
    out
}

fn build_large_novel(dir: &Path, workload: &str) -> PathBuf {
    assert!(!dir.exists(), "choose a fresh fixture directory");
    let mut project = Project::create(dir, "The Long Harbour").unwrap();
    let initial_chapter = project.structure.chapters(project.levels()).next().unwrap().id.clone();
    let initial_scene = project.structure.documents().next().cloned().unwrap();
    project.delete_document(&initial_scene).unwrap();
    project.delete_section(&initial_chapter).unwrap();

    let mut scene_ids = Vec::with_capacity(121);
    let mut character_ids = Vec::new();

    // Codex: 50 characters, 20 locations, 10 factions = 80 entities
    let char_kind = Slug::new("character").unwrap();
    let loc_kind = Slug::new("location").unwrap();
    let fac_kind = Slug::new("faction").unwrap();
    for i in 0..50 {
        let f = FIRST_NAMES.get(i % FIRST_NAMES.len()).copied().unwrap_or("Mara");
        let l = LAST_NAMES.get((i / FIRST_NAMES.len() + i) % LAST_NAMES.len()).copied().unwrap_or("Voss");
        let name = if i < FIRST_NAMES.len() { format!("{f} {l}") } else { format!("{f} {l} {i}") };
        let id = project.create_entity(&char_kind, &name).unwrap();
        let mut meta = project.entity(&id).unwrap().meta().clone();
        meta.aliases = vec![format!("Miss {l}"), format!("{f} of Calder {i}")];
        let body = format!("{name} has worked around the docks of Port Calder for twelve winters.\n");
        project.save_entity(meta, &body).unwrap();
        character_ids.push(id);
    }
    for place in PLACES {
        let id = project.create_entity(&loc_kind, place).unwrap();
        let meta = project.entity(&id).unwrap().meta().clone();
        project.save_entity(meta, &format!("{place} sits along the tidal basin.\n")).unwrap();
    }
    for faction in FACTIONS {
        let id = project.create_entity(&fac_kind, faction).unwrap();
        let meta = project.entity(&id).unwrap().meta().clone();
        project.save_entity(meta, &format!("The {faction} controls trade and harbour dues.\n")).unwrap();
    }

    // 40 chapters x 3 scenes = 120 scenes (~100k words)
    for ch in 1..=40 {
        let chapter_id = project.create_chapter(&format!("Chapter {ch}")).unwrap();
        for sc in 1..=3 {
            let idx = (ch - 1) * 3 + (sc - 1);
            let scene_id = project.append_document(&chapter_id, &format!("Scene {ch}.{sc}")).unwrap();
            let paragraphs = match workload {
                "short" => 11,
                "long" => 76,
                _ => 16,
            };
            let prose = make_scene_prose(idx * 17, paragraphs);
            project.save_document_prose(&scene_id, &prose).unwrap();
            let mut meta = project.document(&scene_id).unwrap().meta().clone();
            meta.pov = character_ids.get(idx % 6).cloned();
            meta.synopsis = format!("Events unfold at the harbour during chapter {ch}, scene {sc}.");
            project.set_document_meta(meta).unwrap();
            scene_ids.push(scene_id);
        }
    }

    // One mega scene (~8,000 words, 150 paragraphs)
    let mega_chapter = project.create_chapter("Chapter 41 (Long Scene)").unwrap();
    let mega_scene = project.append_document(&mega_chapter, "The Long Storm").unwrap();
    let mega_prose = make_scene_prose(999, 150);
    project.save_document_prose(&mega_scene, &mega_prose).unwrap();
    scene_ids.push(mega_scene.clone());

    // Annotations on 60 scenes (3 per scene = 180) + 20 on mega scene
    for (i, sid) in scene_ids.iter().take(60).enumerate() {
        let prose = project.document(sid).unwrap().prose().to_owned();
        let mut set = DocumentAnnotations::default();
        for k in 0..3 {
            let needle = match k {
                0 => "*nobody* was waiting",
                1 => "coat flapping",
                _ => "red ink",
            };
            if let Some(at) = prose.find(needle) {
                let mut ann = Annotation::new(Kind::Comment, "human");
                ann.body = format!("Check pacing and detail #{k} in scene {i}.");
                set.add(ann, Some(at..at + needle.len()), &prose);
            }
        }
        if !set.is_empty() {
            project.set_annotations(sid, set).unwrap();
        }
    }
    {
        let prose = project.document(&mega_scene).unwrap().prose().to_owned();
        let mut set = DocumentAnnotations::default();
        let mut cursor = 0;
        for k in 0..20 {
            if let Some(rel) = prose.get(cursor..).and_then(|s| s.find("harbour")) {
                let at = cursor + rel;
                let mut ann = Annotation::new(Kind::Comment, "human");
                ann.body = format!("Mega scene note #{k}.");
                set.add(ann, Some(at..at + 7), &prose);
                cursor = at + 400;
            }
        }
        if workload == "marks" {
            for (i, (offset, word)) in prose.match_indices(char::is_alphabetic).take(2000).enumerate() {
                let mut mark = Annotation::new(Kind::Comment, "human");
                mark.body = format!("Detail {i}");
                set.add(mark, Some(offset..offset + word.len()), &prose);
            }
        }
        project.set_annotations(&mega_scene, set).unwrap();
    }

    // Threads (12), Events (60), Facts (80), Findings (40), Notes (25)
    for t in 0..12 {
        let id = Slug::new(format!("thread-{t}")).unwrap();
        let mut th = Thread::new(id, &format!("Plot Thread {t}"));
        th.summary = format!("Arc tracking plot thread {t} across the harbour.");
        project.overwrite_record(th).unwrap();
    }
    for e in 0..if workload == "timeline" { 2000 } else { 60 } {
        let id = Slug::new(format!("event-{e}")).unwrap();
        let mut ev = Event::new(id, &format!("Harbour Event {e}"));
        ev.depicted_in = scene_ids.get(e * 2).cloned().into_iter().collect();
        if workload == "timeline" {
            ev.time = Some(longhand_core::story::time::TimeSpec::at((1000 + e).to_string()));
        }
        ev.summary = format!("Event {e} occurs during the tide.");
        project.overwrite_record(ev).unwrap();
    }
    for f in 0..80 {
        let id = Slug::new(format!("fact-{f}")).unwrap();
        let mut fact = Fact::new(id, &format!("Secret Fact {f} about the guild"));
        if let Some(sid) = scene_ids.get(f % scene_ids.len()) {
            fact.states.push(CharacterStates {
                who: READER.to_owned(),
                changes: vec![Change::new(KnowledgeState::Knows, StoryAnchor::Scene(sid.clone()))],
                extra: toml::Table::new(),
            });
            if let Some(cid) = character_ids.get(f % 10) {
                fact.states.push(CharacterStates {
                    who: cid.to_string(),
                    changes: vec![Change::new(KnowledgeState::Knows, StoryAnchor::Scene(sid.clone()))],
                    extra: toml::Table::new(),
                });
            }
        }
        project.overwrite_record(fact).unwrap();
    }
    for fi in 0..40 {
        let mut passages = Vec::new();
        if let Some(sid) = scene_ids.get(fi * 2) {
            let prose = project.document(sid).unwrap().prose();
            if let Some(at) = prose.find("harbour") {
                passages.push((sid.clone(), at..at + 7, format!("Mention #{fi}")));
            }
        }
        project
            .create_issue(
                IssueKind::Contradiction,
                &format!("Continuity check #{fi}"),
                "human",
                &passages,
                Vec::new(),
            )
            .unwrap();
    }
    let research_dir = project.create_note_folder(None, "Research").unwrap();
    let drafts_dir = project.create_note_folder(None, "Drafts").unwrap();
    for n in 0..25 {
        let folder = if n % 3 == 0 { &research_dir } else { &drafts_dir };
        let path = project.create_note(Some(folder), &format!("Note {n}"), None).unwrap();
        let note_text = format!("Notes about harbour lore #{n}.\n\n{}\n", make_paragraph(n));
        project.save_note(&path, None, &note_text).unwrap();
    }

    if workload == "series" {
        use longhand_core::structure::SectionRole::{Chapter, Manuscript};
        for n in 2..=5 {
            let book = project.add_top_level(Manuscript, &format!("Volume {n}")).unwrap();
            project.create_document(Chapter, "Return", Some(&book), None, &make_scene_prose(n, 16), |_| {}).unwrap();
        }
        assert_eq!(project.manuscripts().count(), 5);
    }
    if workload == "codex" {
        // Serialize the extra sheets in one batch to avoid rebuilding the mention
        // index ten thousand times during fixture preparation.
        use longhand_core::entity::{EntityFile, EntityMeta};
        let path = project.entity_path(character_ids.first().unwrap()).unwrap();
        for i in project.entities().count()..10_000 {
            let id = Slug::new(format!("sailor-{i}")).unwrap();
            let file = path.with_file_name(format!("{id}.md"));
            let meta = EntityMeta::new(id, char_kind.clone(), format!("Sailor {i}"));
            let entity = EntityFile::new(meta, "Serves on a ship.").unwrap();
            std::fs::write(file, entity.to_text()).unwrap();
        }
        project = Project::open(dir).unwrap();
        assert_eq!(project.entities().count(), 10_000);
    }
    let mut vcs = Vcs::open_or_init(project.root()).unwrap();
    let author = vcs.author(&project.manifest.author);
    vcs.commit_all(Some("Seed large novel fixture"), &author, &project.manifest.versioning).unwrap();
    project.root().to_path_buf()
}

fn read_rss_mb() -> (f64, f64, f64) {
    let Ok(status) = std::fs::read_to_string("/proc/self/status") else {
        return (0.0, 0.0, 0.0);
    };
    let parse_kb = |prefix: &str| -> f64 {
        status
            .lines()
            .find_map(|l| l.strip_prefix(prefix))
            .and_then(|rest| rest.split_whitespace().next())
            .and_then(|n| n.parse::<f64>().ok())
            .unwrap_or(0.0)
            / 1024.0
    };
    (parse_kb("VmRSS:"), parse_kb("RssAnon:"), parse_kb("VmHWM:"))
}

fn bench_project(label: &str, root: &Path) {
    println!("\n=== {label} ({}) ===", root.display());

    let mut open_times = Vec::new();
    let mut project = None;
    for _ in 0..3 {
        let t0 = Instant::now();
        let p = Project::open(root).unwrap();
        open_times.push(t0.elapsed());
        project = Some(p);
    }
    let mut project = project.unwrap();
    let mut report = report::Report::new(label, &project);
    let (first, rest) = open_times.split_first().expect("three measured opens");
    report.timings("open_first", std::slice::from_ref(first));
    report.timings("reopen", rest);
    let total_words: usize = project.documents().map(|(_, s)| longhand_core::text::word_count(s.prose())).sum();
    let (rss, anon, hwm) = read_rss_mb();
    println!(
        "  scenes={}, entities={}, words={} | RSS={rss:.1} MB (Anon={anon:.1} MB, HWM={hwm:.1} MB)",
        project.documents().count(),
        project.entities().count(),
        total_words,
    );
    println!(
        "  Project::open:           run1={:.2}ms  run2={:.2}ms  run3={:.2}ms",
        open_times.first().map_or(0.0, |d| d.as_secs_f64() * 1000.0),
        open_times.get(1).map_or(0.0, |d| d.as_secs_f64() * 1000.0),
        open_times.get(2).map_or(0.0, |d| d.as_secs_f64() * 1000.0),
    );

    let t0 = Instant::now();
    let _vcs = Vcs::open_or_init(root).unwrap();
    let vcs_open = t0.elapsed();
    let t0 = Instant::now();
    let log = vcs::history::log(root, None, 50).unwrap();
    let vcs_log = t0.elapsed();
    println!(
        "  Vcs::open_or_init:       {:.2}ms | vcs::history::log(50) ({} commits): {:.2}ms",
        vcs_open.as_secs_f64() * 1000.0,
        log.commits.len(),
        vcs_log.as_secs_f64() * 1000.0
    );

    let t0 = Instant::now();
    let _ = project.refresh();
    let refresh_cold = t0.elapsed();
    let t0 = Instant::now();
    let _ = project.refresh();
    let refresh_warm = t0.elapsed();
    report.timings("refresh_first", &[refresh_cold]);
    report.timings("refresh_warm", &[refresh_warm]);
    println!(
        "  Project::refresh:        first={:.2}ms  warm={:.2}ms",
        refresh_cold.as_secs_f64() * 1000.0,
        refresh_warm.as_secs_f64() * 1000.0
    );

    let t0 = Instant::now();
    let stale = project.stale_records();
    println!("  stale_records ({}):      {:.2}ms", stale.len(), t0.elapsed().as_secs_f64() * 1000.0);

    let (longest_id, longest_prose) = project
        .documents()
        .max_by_key(|(_, s)| s.prose().len())
        .map(|(id, s)| (id.clone(), s.prose().to_owned()))
        .unwrap();
    let longest_words = longhand_core::text::word_count(&longest_prose);

    let t0 = Instant::now();
    let mut span_count = 0;
    for _ in 0..20 {
        span_count = markdown::spans(&longest_prose).len();
    }
    let spans_ms = t0.elapsed().as_secs_f64() * 1000.0 / 20.0;

    let t0 = Instant::now();
    let mut conc_count = 0;
    for _ in 0..20 {
        conc_count = markdown::concealed(&longest_prose).len();
    }
    let conc_ms = t0.elapsed().as_secs_f64() * 1000.0 / 20.0;

    let linker = project.linker().clone();
    let t0 = Instant::now();
    let mut mention_count = 0;
    for _ in 0..20 {
        mention_count = linker.find_with(&longest_prose, &[]).len();
    }
    let link_ms = t0.elapsed().as_secs_f64() * 1000.0 / 20.0;

    println!(
        "  longest scene ({longest_id}, {longest_words} words, {} B): spans({span_count})={spans_ms:.2}ms  concealed({conc_count})={conc_ms:.2}ms  linker({mention_count})={link_ms:.2}ms",
        longest_prose.len(),
    );

    let t0 = Instant::now();
    let corpus = Corpus::build(&project, Scope::Everything);
    let corpus_ms = t0.elapsed().as_secs_f64() * 1000.0;
    let query = Query::new("harbour", Options::default()).unwrap();
    let t0 = Instant::now();
    let results = search::search(&corpus, &query);
    let search_time = t0.elapsed();
    report.timings("search", &[search_time]);
    assert!(results.total > 0);
    println!(
        "  search('harbour'):       corpus={corpus_ms:.2}ms  search={:.2}ms ({} hits in {} docs)",
        search_time.as_secs_f64() * 1000.0,
        results.total,
        results.total_docs,
    );

    let mut edited = longest_prose.clone();
    edited.push_str("\nOne more sentence at the end.\n");
    let t0 = Instant::now();
    project.save_document_prose(&longest_id, &edited).unwrap();
    let save = t0.elapsed();
    report.timings("save", &[save]);
    println!("  save_scene_prose:        {:.2}ms", save.as_secs_f64() * 1000.0);
    assert_eq!(Project::open(root).unwrap().document(&longest_id).unwrap().prose(), edited);
    project.save_document_prose(&longest_id, &longest_prose).unwrap();

    let (rss_before, anon_before, _) = read_rss_mb();
    let t0 = Instant::now();
    let build = project.language_checker_builder();
    let checker: Checker = build();
    let harper_build = t0.elapsed();
    let (rss_after, anon_after, hwm_after) = read_rss_mb();
    let t0 = Instant::now();
    let diags = checker.check(&longest_prose);
    let harper_check_cold = t0.elapsed();
    let mut one_para_edit = longest_prose.clone();
    one_para_edit.push_str(" Extra word.");
    let t0 = Instant::now();
    let _ = checker.check(&one_para_edit);
    let harper_check_inc = t0.elapsed();
    report.timings("language_build", &[harper_build]);
    report.timings("language_edit", &[harper_check_inc]);
    report.finish();
    println!(
        "  Harper build:            {:.2}ms | check(cold)={:.2}ms ({} diags) | check(1-para edit)={:.2}ms",
        harper_build.as_secs_f64() * 1000.0,
        harper_check_cold.as_secs_f64() * 1000.0,
        diags.len(),
        harper_check_inc.as_secs_f64() * 1000.0,
    );
    println!(
        "  Memory delta (Harper):   RSS {rss_before:.1} -> {rss_after:.1} MB (+{:.1} MB) | Anon {anon_before:.1} -> {anon_after:.1} MB | HWM={hwm_after:.1} MB",
        rss_after - rss_before,
    );
}

fn main() {
    let mut args = std::env::args().skip(1);
    let mut write_fixture: Option<PathBuf> = None;
    let mut workload = "standard".to_owned();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--write-fixture" => write_fixture = Some(args.next().expect("fixture directory").into()),
            "--workload" => workload = args.next().expect("workload name"),
            _ => {
                eprintln!("unknown option {arg}");
                std::process::exit(2);
            }
        }
    }
    assert!(matches!(workload.as_str(), "standard" | "short" | "long" | "codex" | "marks" | "timeline" | "series"));

    let tmp = tempfile::tempdir().unwrap();
    let sample_dir = tmp.path().join("sample");
    sample::create_with_problems(&sample_dir).unwrap();

    let large_dir = write_fixture.unwrap_or_else(|| tmp.path().join("large-novel"));
    let t0 = Instant::now();
    let large_root = build_large_novel(&large_dir, &workload);
    println!(
        "Built large novel fixture in {:.2}s at {}",
        t0.elapsed().as_secs_f64(),
        large_root.display()
    );

    report::begin(2, 1);
    bench_project("Sample novel (Harbour)", &sample_dir);
    bench_project(&format!("Large novel ({workload})"), &large_root);
    report::end();
}
