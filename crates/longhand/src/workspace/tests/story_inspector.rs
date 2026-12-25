//! Story records in the inspector, the binder and Review: a scene's time,
//! threads, events and the records based on it; a record's summary and what
//! refers to it; stale marks that follow scene edits and go with Mark up to
//! date; the binder's events in story order.

use std::fs;
use std::path::PathBuf;

use gpui::{Entity, TestAppContext, VisualTestContext};
use longhand_core::story::Event;
use longhand_core::story::time::TimeSpec;
use longhand_core::{Project, Slug};

use super::{init, open_with_root};
use crate::binder::{self, BinderRef, StoryView};
use crate::bottom_panel::ReviewItem;
use crate::inspector::{InspectorEvent, Link, Subject, TimeShown};
use crate::story::StoryEvent;
use crate::ui_state::UiStateStore;
use crate::workspace::{AUTOSAVE_DELAY, Doc, MarkUpToDate, ToggleEmptyTypes, Workspace};

const MARA: &str = "codex/characters/mara-voss.md";
const HARBOUR: &str = "manuscript/scenes/harbour.html";
const ARRIVES: &str = "codex/events/arrives.md";

fn slug(s: &str) -> Slug {
    Slug::new(s).unwrap()
}

/// Two scenes (Arrival, then Harbour); Mara, derived from Harbour; events
/// out of title order (one undated, one relative), the first derived from
/// Arrival; a fact derived from Harbour; a thread. Nothing is stale yet.
fn project(dir: &tempfile::TempDir) -> PathBuf {
    let mut project = Project::create(dir.path().join("novel"), "Novel").unwrap();
    let chapter = project.structure.sections[0].id.clone();
    project.create_scene(&chapter, "Harbour").unwrap();
    let root = project.root().to_path_buf();
    let scene = |id: &str, title: &str, prose: &str| format!("<html><head><template id='longhand'>id: {id}\ntitle: {title}\n</template></head><body><p>{prose}\n</p></body></html>");
    let arrival = "Mara walked to Dockside. Her hands were cold.";
    fs::write(root.join("manuscript/scenes/untitled-scene.html"), scene("untitled-scene", "Arrival", arrival)).unwrap();
    fs::write(root.join(HARBOUR), scene("harbour", "Harbour", "The tide came in. Nobody waited.")).unwrap();
    let project = Project::open(&root).unwrap();
    let hash = |id: &str| project.scene_hash(&slug(id)).unwrap();
    let (arrival, harbour) = (hash("untitled-scene"), hash("harbour"));

    fs::create_dir_all(root.join("codex/characters")).unwrap();
    fs::write(
        root.join(MARA),
        format!(
            "---\nid: mara-voss\ntype: character\nname: Mara Voss\nprovenance: agent\n\
             source_hashes: {{ harbour: \"{harbour}\" }}\n---\n\nA smuggler's daughter.\n"
        ),
    )
    .unwrap();
    let write = |path: &str, text: String| {
        let path = root.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    };
    write(
        ARRIVES,
        format!(
            "---\nid: arrives\ntype: event\nname: Mara arrives\ntime:\n  at: \"1182-01-14\"\n\
             participants: [mara-voss]\nthreads: [inheritance]\ndepicted_in: [untitled-scene]\n\
             leads_to: [leaves]\nprovenance: agent\nsource_hashes: {{ untitled-scene: \"{arrival}\" }}\n---\n"
        ),
    );
    write(
        "codex/events/born.md",
        "---\nid: born\ntype: event\nname: Mara is born\ntime:\n  at: \"1158\"\n---\n".into(),
    );
    write(
        "codex/events/leaves.md",
        "---\nid: leaves\ntype: event\nname: Leaves\ntime:\n  after:\n    event: arrives\n    offset: 2d\n---\n".into(),
    );
    write("codex/events/aftermath.md", "---\nid: aftermath\ntype: event\nname: Aftermath\n---\n".into());
    write(
        "codex/facts/owes.toml",
        format!(
            "id = \"owes\"\nstatement = \"Tobin owes the Guild.\"\nsource_hashes = {{ harbour = \"{harbour}\" }}\n\n\
             [[state]]\nwho = \"mara-voss\"\nchanges = [ {{ state = \"suspects\", at_scene = \"harbour\" }} ]\n"
        ),
    );
    write(
        "threads/inheritance.toml",
        "id = \"inheritance\"\ntitle = \"The Inheritance\"\nevents = [\"born\", \"arrives\"]\n".into(),
    );
    write("threads/smuggling.toml", "id = \"smuggling\"\ntitle = \"Smuggling\"\n".into());
    root
}

fn setup(cx: &mut TestAppContext) -> (tempfile::TempDir, PathBuf, Entity<Workspace>, &mut VisualTestContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let root = project(&dir);
    let (workspace, cx) = open_with_root(cx, &root, UiStateStore::none());
    (dir, root, workspace, cx)
}

fn run(cx: &mut VisualTestContext, keys: &str) {
    cx.simulate_keystrokes(keys);
    cx.run_until_parked();
}

fn save(cx: &mut VisualTestContext) {
    cx.executor().advance_clock(AUTOSAVE_DELAY * 2);
    cx.run_until_parked();
}

/// The inspector's subject, as it would draw it now.
fn subject(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> Subject {
    workspace.update_in(cx, |ws, window, cx| {
        ws.refresh_inspector(window, cx);
        ws.inspector.read(cx).subject().clone()
    })
}

fn open(workspace: &Entity<Workspace>, item: BinderRef, cx: &mut VisualTestContext) {
    workspace.update_in(cx, |ws, window, cx| ws.open_item(item, true, window, cx));
    cx.run_until_parked();
}

/// The binder ids marked stale, records only (not groups), sorted.
fn stale_marks(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> Vec<String> {
    workspace.read_with(cx, |ws, _| {
        let mut ids: Vec<String> = (ws.stale_ids.keys())
            .map(|id| id.to_string())
            .filter(|id| {
                !id.starts_with("story:")
                    && !id.starts_with("type:")
                    && !id.starts_with("group:")
                    && !id.starts_with("view:")
            })
            .collect();
        ids.sort();
        ids
    })
}

fn review_rows(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> Vec<String> {
    workspace.update(cx, |ws, cx| {
        ws.sync_bottom_panel(cx);
        (ws.bottom_panel.read(cx).review().iter())
            .map(|item| match item {
                ReviewItem::Proposal(p) => format!("proposal:{}", p.id),
                ReviewItem::Finding(f) => format!("finding:{}", f.id),
                ReviewItem::Note(n) => format!("{}:{}", n.scene, n.id),
                ReviewItem::Diagnostic(d) => format!("diagnostic:{}", d.index),
                ReviewItem::Stale(s) => format!("stale:{}", s.key),
            })
            .collect()
    })
}

fn open_target(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> Option<BinderRef> {
    workspace.read_with(cx, |ws, _| ws.pane.open.as_ref().map(|open| open.target.clone()))
}

/// Type at the start of the open scene and let it save.
fn edit_scene(text: &str, cx: &mut VisualTestContext) {
    cx.simulate_input(text);
    save(cx);
}

#[gpui::test]
fn a_scene_shows_its_time_threads_events_and_records(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup(cx);
    let Subject::Scene(arrival) = subject(&workspace, cx) else { panic!("a scene is open") };
    assert_eq!(arrival.meta.id, slug("untitled-scene"));
    // No time of its own: the event it shows gives it one.
    assert_eq!(arrival.time, TimeShown::FromEvents("14 January 1182".into()));
    assert_eq!(arrival.depicted, vec![(slug("arrives"), "Mara arrives".to_owned())]);
    assert_eq!(arrival.event_threads, vec![slug("inheritance")], "through the event it shows");
    let threads: Vec<_> = arrival.threads.iter().map(|(id, _)| id.as_str()).collect();
    assert_eq!(threads, ["inheritance", "smuggling"]);
    assert_eq!(
        arrival.based_on,
        vec![(BinderRef::Entity(slug("arrives")), "Mara arrives".into(), "Event".into(), false)]
    );

    open(&workspace, BinderRef::Scene(slug("harbour")), cx);
    let Subject::Scene(harbour) = subject(&workspace, cx) else { panic!("a scene is open") };
    assert_eq!(harbour.time, TimeShown::Undated);
    let based_on: Vec<_> = harbour.based_on.iter().map(|(target, ..)| target.clone()).collect();
    assert_eq!(based_on, vec![BinderRef::Entity(slug("mara-voss")), BinderRef::Fact(slug("owes"))]);
}

#[gpui::test]
fn records_and_entities_show_what_refers_to_them(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup(cx);
    open(&workspace, BinderRef::Entity(slug("arrives")), cx);
    let Subject::Entity(event) = subject(&workspace, cx) else { panic!("an event entity is open") };
    assert_eq!(event.id, slug("arrives"));
    assert!(event.stale.is_empty());
    let event_refs: Vec<_> = event.referenced_by.iter().map(|(target, _, how)| (target.clone(), how.clone())).collect();
    assert!(
        event_refs.iter().any(|(t, h)| {
            matches!(t, BinderRef::Entity(id) | BinderRef::Event(id) if id == &slug("leaves"))
                && h.ends_with("time relative to it")
        }),
        "{event_refs:?}"
    );
    assert!(
        event_refs.iter().any(|(t, h)| *t == BinderRef::Thread(slug("inheritance")) && h == "thread · events"),
        "{event_refs:?}"
    );

    open(&workspace, BinderRef::Thread(slug("inheritance")), cx);
    let Subject::Record(thread) = subject(&workspace, cx) else { panic!("a thread is open") };
    let events: Vec<_> =
        thread.details.iter().find(|(l, _)| *l == "Events").unwrap().1.iter().map(|l| l.label.clone()).collect();
    assert_eq!(events, ["Mara is born", "Mara arrives"]);
    let refs: Vec<_> = thread.referenced_by.iter().map(|(target, ..)| target.clone()).collect();
    assert_eq!(refs, vec![BinderRef::Entity(slug("arrives"))]);

    open(&workspace, BinderRef::Fact(slug("owes")), cx);
    let Subject::Record(fact) = subject(&workspace, cx) else { panic!("a fact is open") };
    let who = fact.details.iter().find(|(l, _)| *l == "Characters").unwrap().1.clone();
    assert_eq!(who, vec![Link::to(BinderRef::Entity(slug("mara-voss")), "Mara Voss (suspects)")]);

    // An entity: its references from story records and other Codex entries.
    open(&workspace, BinderRef::Entity(slug("mara-voss")), cx);
    let Subject::Entity(mara) = subject(&workspace, cx) else { panic!("an entity is open") };
    let refs: Vec<_> = mara.referenced_by.iter().map(|(target, _, how)| (target.clone(), how.clone())).collect();
    assert!(
        refs.iter().any(|(t, _)| matches!(t, BinderRef::Entity(id) | BinderRef::Event(id) if id == &slug("arrives"))),
        "{refs:?}"
    );
    assert!(
        refs.iter().any(|(t, h)| *t == BinderRef::Fact(slug("owes")) && h == "fact · who knows"),
        "{refs:?}"
    );
    assert!(mara.stale.is_empty());
}

#[gpui::test]
fn editing_a_scenes_time_and_threads(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    let inspector = workspace.read_with(cx, |ws, _| ws.inspector.clone());
    let mut meta = workspace.read_with(cx, |ws, _| ws.project.scene(&slug("untitled-scene")).unwrap().meta().clone());
    meta.time = Some(crate::story::time_text::parse("after born + 1w", &Default::default(), |_| false).unwrap());
    meta.threads = vec![slug("smuggling")];
    inspector.update(cx, |_, cx| cx.emit(InspectorEvent::SceneMetaChanged(meta.clone())));
    cx.run_until_parked();

    // Resolved at once, before it's written.
    let Subject::Scene(info) = subject(&workspace, cx) else { panic!("a scene is open") };
    assert_eq!(info.time, TimeShown::Own("8 January 1158 – 7 January 1159".into()), "a year, a week later");
    assert_eq!(info.meta.threads, vec![slug("smuggling")]);
    save(cx);
    let text = fs::read_to_string(root.join("manuscript/scenes/untitled-scene.html")).unwrap();
    assert!(text.contains("threads:\n- smuggling") || text.contains("threads: [smuggling]"), "{text}");
    assert!(text.contains("after:") && text.contains("event: born") && text.contains("offset: 1w"), "{text}");
    // The story follows: the scene is now in story order before Mara arrives.
    let order = workspace
        .read_with(cx, |ws, _| ws.project.timeline().story.iter().map(|i| i.item.to_string()).collect::<Vec<_>>());
    let at = |item: &str| order.iter().position(|i| i.contains(item)).unwrap();
    assert!(at("\"untitled-scene\"") < at("\"arrives\""), "{order:?}");

    // A time that doesn't resolve says why.
    meta.time = Some(TimeSpec { calendar: Some(slug("nowhere")), ..TimeSpec::at("1182") });
    inspector.update(cx, |_, cx| cx.emit(InspectorEvent::SceneMetaChanged(meta.clone())));
    cx.run_until_parked();
    let Subject::Scene(info) = subject(&workspace, cx) else { panic!("a scene is open") };
    assert!(matches!(&info.time, TimeShown::Wrong(why) if why.contains("nowhere")), "{:?}", info.time);
}

#[gpui::test]
fn a_scene_selected_in_a_story_view_is_inspected_and_edited(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    open(&workspace, BinderRef::View(StoryView::Timeline), cx);
    let view = workspace.read_with(cx, |ws, _| match &ws.pane.open.as_ref().unwrap().doc {
        Doc::Timeline(view) => view.clone(),
        _ => panic!("the timeline is open"),
    });
    // The view opens with its first row selected, and the inspector shows it
    // from the start.
    let first = view.read_with(cx, |view, _| view.selected()).expect("a row is selected");
    let shown = match subject(&workspace, cx) {
        Subject::Scene(info) => BinderRef::Scene(info.meta.id),
        Subject::Record(info) => info.target,
        _ => panic!("the selected row is inspected"),
    };
    assert_eq!(shown, first);

    view.update(cx, |_, cx| cx.emit(StoryEvent::Selected(Some(BinderRef::Event(slug("born"))))));
    cx.run_until_parked();
    assert!(matches!(subject(&workspace, cx), Subject::Record(info) if info.title == "Mara is born"));

    view.update(cx, |_, cx| cx.emit(StoryEvent::Selected(Some(BinderRef::Scene(slug("harbour"))))));
    cx.run_until_parked();
    let Subject::Scene(info) = subject(&workspace, cx) else { panic!("the selected scene") };
    let mut meta = info.meta.clone();
    meta.time = Some(TimeSpec::at("1182-02"));
    let inspector = workspace.read_with(cx, |ws, _| ws.inspector.clone());
    inspector.update(cx, |_, cx| cx.emit(InspectorEvent::SceneMetaChanged(meta)));
    cx.run_until_parked();
    save(cx);
    assert!(fs::read_to_string(root.join(HARBOUR)).unwrap().contains("at: 1182-02"));

    view.update(cx, |_, cx| cx.emit(StoryEvent::Selected(None)));
    cx.run_until_parked();
    assert!(matches!(subject(&workspace, cx), Subject::None));
}

#[gpui::test]
fn stale_marks_follow_scene_edits_and_mark_up_to_date(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    assert!(stale_marks(&workspace, cx).is_empty());

    // Editing Harbour makes Mara and the fact stale; Arrival's event isn't.
    open(&workspace, BinderRef::Scene(slug("harbour")), cx);
    edit_scene("Rain. ", cx);
    assert_eq!(stale_marks(&workspace, cx), ["entity:mara-voss", "fact:owes"]);
    workspace.read_with(cx, |ws, _| {
        assert_eq!(ws.stale_ids.get(&BinderRef::View(StoryView::Knowledge).id()), Some(&1), "Knowledge Matrix counts it");
        assert_eq!(ws.stale_ids.get(&binder::CODEX.id()), Some(&2), "and the Codex row counts both the entity and fact");
    });
    let Subject::Scene(info) = subject(&workspace, cx) else { panic!("a scene is open") };
    assert!(info.based_on.iter().all(|(.., stale)| *stale), "marked in the scene's inspector");

    // The entity sheet says so, and its Mark up to date clears it.
    open(&workspace, BinderRef::Entity(slug("mara-voss")), cx);
    let sheet = workspace.read_with(cx, |ws, _| match &ws.pane.open.as_ref().unwrap().doc {
        Doc::Entity(sheet) => sheet.clone(),
        _ => panic!("a sheet is open"),
    });
    let stale = sheet.read_with(cx, |sheet, _| sheet.stale_scenes().to_vec());
    assert_eq!(stale.iter().map(|s| s.title.as_str()).collect::<Vec<_>>(), ["Harbour"]);
    let Subject::Entity(info) = subject(&workspace, cx) else { panic!("an entity is open") };
    assert_eq!(info.stale.len(), 1);
    sheet.update(cx, |_, cx| cx.emit(crate::sheet::EntitySheetEvent::MarkUpToDate(slug("mara-voss"))));
    cx.run_until_parked();
    assert_eq!(stale_marks(&workspace, cx), ["fact:owes"]);
    assert!(sheet.read_with(cx, |sheet, _| sheet.stale_scenes().is_empty()));
    let hash = workspace.read_with(cx, |ws, _| ws.project.scene_hash(&slug("harbour")).unwrap());
    assert!(fs::read_to_string(root.join(MARA)).unwrap().contains(&hash), "restamped");

    // Editing the sheet afterwards keeps the new hashes (and makes it the writer's).
    cx.simulate_keystrokes("ctrl-alt-p");
    cx.run_until_parked();
    cx.simulate_input("More. ");
    cx.simulate_keystrokes("ctrl-s");
    cx.run_until_parked();
    let text = fs::read_to_string(root.join(MARA)).unwrap();
    assert!(text.contains(&hash) && text.contains("More."), "{text}");

    // Opening the fact and marking it up to date clears it.
    open(&workspace, BinderRef::Fact(slug("owes")), cx);
    cx.dispatch_action(MarkUpToDate);
    cx.run_until_parked();
    assert!(stale_marks(&workspace, cx).is_empty());
    assert!(fs::read_to_string(root.join("codex/facts/owes.toml")).unwrap().contains(&hash));
    workspace.read_with(cx, |ws, _| assert!(ws.notice.is_none(), "{:?}", ws.notice));

    // Nothing stale to mark: said so.
    cx.dispatch_action(MarkUpToDate);
    cx.run_until_parked();
    let notice = workspace.read_with(cx, |ws, _| ws.notice.as_ref().map(|n| n.to_string()));
    assert_eq!(notice.as_deref(), Some("“Tobin owes the Guild.” is up to date."));
}

#[gpui::test]
fn an_unchanged_stale_set_leaves_the_marks_alone(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup(cx);
    edit_scene("A. ", cx);
    let first = workspace.read_with(cx, |ws, _| ws.stale_ids.clone());
    assert_eq!(stale_marks(&workspace, cx), ["entity:arrives"]);
    edit_scene("B. ", cx);
    let second = workspace.read_with(cx, |ws, _| ws.stale_ids.clone());
    assert!(std::rc::Rc::ptr_eq(&first, &second), "the same set isn't rebuilt");
}

#[gpui::test]
fn review_lists_stale_records_and_f7_opens_them(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup(cx);
    assert!(review_rows(&workspace, cx).is_empty());
    open(&workspace, BinderRef::Scene(slug("harbour")), cx);
    edit_scene("Rain. ", cx);
    open(&workspace, BinderRef::Scene(slug("untitled-scene")), cx);
    edit_scene("Fog. ", cx);
    assert_eq!(review_rows(&workspace, cx), ["stale:entity:arrives", "stale:entity:mara-voss", "stale:fact:owes"]);
    let item = workspace.update(cx, |ws, cx| ws.bottom_panel.read(cx).review()[0].clone());
    let ReviewItem::Stale(stale) = item else { panic!("a stale row") };
    assert_eq!((stale.name.as_str(), stale.kind.as_str()), ("Mara arrives", "Event"));
    assert_eq!(stale.scenes.iter().map(|s| (s.title.as_str(), s.missing)).collect::<Vec<_>>(), [("Arrival", false)]);
    let item = workspace.update(cx, |ws, cx| ws.bottom_panel.read(cx).review()[1].clone());
    assert!(matches!(item, ReviewItem::Stale(s) if s.kind == "Character"));

    run(cx, "f7");
    assert_eq!(open_target(&workspace, cx), Some(BinderRef::Entity(slug("mara-voss"))));
    run(cx, "f7");
    assert_eq!(open_target(&workspace, cx), Some(BinderRef::Fact(slug("owes"))));
    run(cx, "shift-f7");
    assert_eq!(open_target(&workspace, cx), Some(BinderRef::Entity(slug("mara-voss"))));

    // Activating a row from the panel opens it too.
    run(cx, "ctrl-4 up enter");
    assert_eq!(open_target(&workspace, cx), Some(BinderRef::Entity(slug("arrives"))));

    // A deleted scene: its records say so.
    workspace.update(cx, |ws, cx| ws.delete_scene(&slug("harbour"), cx));
    cx.run_until_parked();
    let item = workspace.update(cx, |ws, cx| {
        ws.sync_bottom_panel(cx);
        ws.bottom_panel.read(cx).review().last().cloned()
    });
    let Some(ReviewItem::Stale(stale)) = item else { panic!("a stale row") };
    assert_eq!(stale.scenes.iter().map(|s| (s.title.as_str(), s.missing)).collect::<Vec<_>>(), [("harbour", true)]);
}

#[gpui::test]
fn the_binder_lists_events_in_story_order(cx: &mut TestAppContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let root = project(&dir);
    let project = Project::open(&root).unwrap();
    assert!(project.problems.is_empty(), "{:?}", project.problems);
    let items = binder::items(&project, "", &Default::default(), false);
    let codex = items.iter().find(|i| i.id == binder::CODEX.id()).unwrap();
    assert!(codex.children.iter().all(|i| i.id != binder::CALENDARS.id()), "the novel has no calendar of its own");
    let events_group = codex
        .children
        .iter()
        .find(|i| i.id == BinderRef::EntityType(slug("event")).id())
        .expect("Events type under Codex");
    assert!(
        codex.children.iter().any(|i| i.id == BinderRef::View(StoryView::Knowledge).id()),
        "Knowledge Matrix under Codex"
    );
    let events: Vec<_> = (events_group.children.iter())
        .filter_map(|i| match BinderRef::parse(&i.id) {
            Some(BinderRef::Entity(id)) => Some(id.to_string()),
            _ => None,
        })
        .collect();
    assert_eq!(events, ["born", "arrives", "leaves", "aftermath"], "dated by time, then the undated");
    assert_eq!(project.records::<Event>().len(), 4);
}

#[gpui::test]
fn staleness_follows_changes_from_outside(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    open(&workspace, BinderRef::Entity(slug("mara-voss")), cx);
    let text = fs::read_to_string(root.join(MARA)).unwrap();
    let hash = workspace.read_with(cx, |ws, _| ws.project.scene_hash(&slug("harbour")).unwrap());
    fs::write(root.join(MARA), text.replace(&hash, "b3:0000000000000000")).unwrap();
    workspace.update_in(cx, |ws, window, cx| ws.refresh_from_disk(window, cx));
    cx.run_until_parked();
    assert_eq!(stale_marks(&workspace, cx), ["entity:mara-voss"]);
    let sheet = workspace.read_with(cx, |ws, _| match &ws.pane.open.as_ref().unwrap().doc {
        Doc::Entity(sheet) => sheet.clone(),
        _ => panic!("a sheet is open"),
    });
    assert_eq!(sheet.read_with(cx, |sheet, _| sheet.stale_scenes().len()), 1, "the open sheet says so");
}

#[gpui::test]
fn enter_in_the_binder_opens_story_records_and_views(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup(cx);
    // The built-in calendar is listed with the empty types.
    workspace.update_in(cx, |ws, window, cx| ws.on_toggle_empty_types(&ToggleEmptyTypes, window, cx));
    for item in [
        BinderRef::Entity(slug("arrives")),
        BinderRef::Calendar(slug("gregorian")),
    ] {
        workspace.update_in(cx, |ws, window, cx| {
            ws.select_in_binder(&item, cx);
            ws.on_focus_binder(&super::super::FocusBinder, window, cx);
        });
        cx.run_until_parked();
        run(cx, "enter");
        assert_eq!(open_target(&workspace, cx), Some(item.clone()));
    }
}

#[gpui::test]
fn long_detail_values_wrap_inside_the_inspector(cx: &mut TestAppContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let root = project(&dir);
    // A long name for Mara, a participant of `arrives`.
    let long = "name: Mara Voss of the Long Harbour Families and the Southern Tide Guild";
    let text = fs::read_to_string(root.join(MARA)).unwrap().replace("name: Mara Voss", long);
    fs::write(root.join(MARA), text).unwrap();
    let (workspace, cx) = open_with_root(cx, &root, UiStateStore::none());
    run(cx, "ctrl-alt-i");
    open(&workspace, BinderRef::Fact(slug("owes")), cx);
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let link = cx.debug_bounds("detail-1-0").expect("the character is drawn");
    let section = cx.debug_bounds("section-details").expect("the details are drawn");
    assert!(link.right() <= section.right() + gpui::px(1.), "{link:?} runs past {section:?}");
    assert!(link.size.height > gpui::px(30.), "on more than one line: {link:?}");
}
