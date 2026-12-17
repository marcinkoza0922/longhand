//! Tests for the Findings view: the list and its filters, and the view's
//! selection, keys and what it remembers.

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::rc::Rc;

use gpui::{Entity, TestAppContext, VisualTestContext};
use longhand_core::finding::{FindingKind, FindingStatus};
use longhand_core::{Project, Slug};

use super::model::{Filter, Item, StatusFilter, items, rows};
use super::FindingsView;
use crate::binder::BinderRef;
use crate::story::StoryEvent;

fn slug(s: &str) -> Slug {
    Slug::new(s).unwrap()
}

#[test]
fn check_filters_match_ids_even_after_rename_and_flag_changes_separately() {
    use longhand_core::editorial::{Check, Evidence};
    let (_dir, mut project, _) = novel();
    let check = Check::compose(None, slug("voice"), "Voice", true, "Review dialogue.").unwrap();
    project.save_check(None, &check).unwrap();
    let review = Evidence { check: Some(check.id.clone()), ..Default::default() };
    project.create_review_finding(FindingKind::Other, "Whose voice?", "human", &[(slug("dock"), 0..8, String::new())],
        vec![], review).unwrap();
    let edited = Check::compose(Some(&check), check.id.clone(), "Speech", true, check.instructions()).unwrap();
    project.save_check(Some(&check), &edited).unwrap();
    let rows = rows(&project);
    let filter = Filter { check: Some(slug("voice")), ..Default::default() };
    let list = items(&rows, &filter, &BTreeSet::new());
    let [Item::Finding(ix)] = list.as_slice() else { panic!("only Voice should match") };
    let row = &rows[*ix];
    assert!(row.check_changed && !row.changed);
    assert_eq!(row.check.as_ref().unwrap().1, "Voice");
}

/// Two scenes and four findings: two open (a contradiction with a passage
/// in each scene, a loose end in the second), one dismissed, one resolved.
fn novel() -> (tempfile::TempDir, Project, [Slug; 4]) {
    let dir = tempfile::tempdir().unwrap();
    let mut project = Project::create(dir.path().join("novel"), "Novel").unwrap();
    let chapter = project.structure.sections[0].id.clone();
    let dock = project.create_scene(&chapter, "Dock").unwrap();
    let first = slug("untitled-scene");
    project.save_scene_prose(&first, "The tide was out. She left.").unwrap();
    project.save_scene_prose(&dock, "The tide was in. He stayed.").unwrap();
    let mut add = |kind, summary: &str, passages: &[(&Slug, std::ops::Range<usize>)]| {
        let passages: Vec<_> = passages.iter().map(|(s, r)| ((*s).clone(), r.clone(), String::new())).collect();
        project.create_finding(kind, summary, "agent:claude", &passages, Vec::new()).unwrap()
    };
    let loose = add(FindingKind::LooseEnd, "He stays for nothing", &[(&dock, 17..26)]);
    let tide = add(FindingKind::Contradiction, "The tide is in and out", &[(&first, 0..16), (&dock, 0..15)]);
    let done = add(FindingKind::Continuity, "She leaves twice", &[(&first, 18..26)]);
    let no = add(FindingKind::Other, "Odd word", &[(&first, 4..8)]);
    project.set_finding_status(&done, FindingStatus::Resolved, None).unwrap();
    project.set_finding_status(&no, FindingStatus::Dismissed, Some("It's her voice")).unwrap();
    (dir, project, [tide, loose, no, done])
}

#[test]
fn rows_say_where_and_by_whom() {
    let (_dir, project, [tide, loose, no, done]) = novel();
    let rows = rows(&project);
    let ids: Vec<_> = rows.iter().map(|r| r.id.clone()).collect();
    assert_eq!(ids, [tide, loose, no, done], "open first in reading order, then dismissed, then resolved");
    assert_eq!(rows[0].scene_names(), "Untitled scene, Dock");
    assert_eq!(rows[0].author, "claude (agent)");
    assert!(!rows[0].changed);
    assert_eq!(rows[2].reason.as_deref(), Some("It's her voice"));
    let mut many = rows[0].clone();
    many.scenes.push((slug("c"), "C".into()));
    assert_eq!(many.scene_names(), "Untitled scene, Dock +1");
}

#[test]
fn filters_choose_what_is_listed() {
    use Item::Finding;
    let (_dir, project, _) = novel();
    let rows = rows(&project);
    let heading = |status, expanded| Item::Heading { status, count: 1, expanded };
    let list = |status: StatusFilter, kind, scene: Option<&str>| {
        items(&rows, &Filter { check: None, status, kind, scene: scene.map(slug) }, &status.expanded())
    };
    let (dismissed, resolved) = (FindingStatus::Dismissed, FindingStatus::Resolved);
    assert_eq!(
        list(StatusFilter::Open, None, None),
        [Finding(0), Finding(1), heading(dismissed, false), heading(resolved, false)],
        "closed ones under collapsed headings"
    );
    assert_eq!(
        list(StatusFilter::All, None, None),
        [Finding(0), Finding(1), heading(dismissed, true), Finding(2), heading(resolved, true), Finding(3)]
    );
    assert_eq!(list(StatusFilter::Resolved, None, None), [heading(resolved, true), Finding(3)]);
    assert_eq!(list(StatusFilter::Open, Some(FindingKind::LooseEnd), None), [Finding(1)], "no empty headings");
    assert_eq!(list(StatusFilter::Open, None, Some("dock")), [Finding(0), Finding(1)], "with a passage there");
    let expanded = BTreeSet::from([dismissed]);
    assert_eq!(items(&rows, &Filter::default(), &expanded)[2..4], [heading(dismissed, true), Finding(2)]);
}

type Events = Rc<RefCell<Vec<StoryEvent>>>;

fn view<'a>(
    cx: &'a mut TestAppContext,
    project: &Project,
) -> (Entity<FindingsView>, Events, &'a mut VisualTestContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        crate::app::init_with(crate::config::Config::default(), None, cx);
    });
    let (view, cx) = cx.add_window_view(|_, cx| FindingsView::new(project, cx));
    let events = Events::default();
    let sink = events.clone();
    cx.update(|window, cx| {
        cx.subscribe(&view, move |_, event: &StoryEvent, _| sink.borrow_mut().push(event.clone())).detach();
        view.update(cx, |view, cx| view.focus(window, cx));
    });
    cx.run_until_parked();
    (view, events, cx)
}

fn selected(view: &Entity<FindingsView>, cx: &mut VisualTestContext) -> Option<BinderRef> {
    view.read_with(cx, |view, _| view.selected())
}

#[gpui::test]
fn keys_move_and_open(cx: &mut TestAppContext) {
    let (_dir, project, [tide, loose, no, _]) = novel();
    let (view, events, cx) = view(cx, &project);
    assert_eq!(selected(&view, cx), Some(BinderRef::Finding(tide.clone())), "the first one from the start");
    cx.simulate_keystrokes("enter");
    assert!(matches!(events.borrow().last(), Some(StoryEvent::OpenPassage(id)) if *id == tide));
    cx.simulate_keystrokes("down");
    assert_eq!(selected(&view, cx), Some(BinderRef::Finding(loose)));
    // Enter on a heading shows what is under it.
    cx.simulate_keystrokes("down");
    assert_eq!(selected(&view, cx), None);
    cx.simulate_keystrokes("enter down");
    assert_eq!(selected(&view, cx), Some(BinderRef::Finding(no)));
    // `s` goes round the statuses; what was selected isn't listed, so the
    // selection moves to what is.
    cx.simulate_keystrokes("s s");
    view.read_with(cx, |view, _| assert_eq!(view.filter.status, StatusFilter::Resolved));
    cx.simulate_keystrokes("end");
    assert!(selected(&view, cx).is_some());
}

#[gpui::test]
fn a_closed_findings_place_goes_to_the_next(cx: &mut TestAppContext) {
    let (_dir, mut project, [tide, loose, ..]) = novel();
    let (view, _, cx) = view(cx, &project);
    project.set_finding_status(&tide, FindingStatus::Dismissed, None).unwrap();
    view.update(cx, |view, cx| view.project_changed(&project, cx));
    assert_eq!(selected(&view, cx), Some(BinderRef::Finding(loose)));
    // Shown by name, it is found under its heading.
    view.update(cx, |view, cx| view.reveal(&tide, cx));
    assert_eq!(selected(&view, cx), Some(BinderRef::Finding(tide)));
}

#[gpui::test]
fn it_remembers_its_filters_and_selection(cx: &mut TestAppContext) {
    let (_dir, project, [_, loose, ..]) = novel();
    let (view, _, cx) = view(cx, &project);
    let dock = (slug("dock"), "Dock".to_owned());
    cx.simulate_keystrokes("i");
    view.read_with(cx, |view, _| assert_eq!(view.filter.scene, None, "no scene was open yet"));
    view.update(cx, |view, cx| view.set_open_scene(Some(dock.clone()), cx));
    cx.simulate_keystrokes("i");
    view.update(cx, |view, cx| view.set_kind(Some(FindingKind::LooseEnd), cx));
    assert_eq!(selected(&view, cx), Some(BinderRef::Finding(loose.clone())));
    let state = view.read_with(cx, |view, _| view.view_state());

    let again = cx.update(|_, cx| {
        gpui::AppContext::new(cx, |cx| {
            let mut view = FindingsView::new(&project, cx);
            view.set_open_scene(Some(dock), cx);
            view.restore_view_state(&state, cx);
            view
        })
    });
    again.read_with(cx, |view, _| {
        assert_eq!(view.filter, Filter { check: None, status: StatusFilter::Open, kind: Some(FindingKind::LooseEnd), scene: Some(slug("dock")) });
        assert_eq!(view.selected(), Some(BinderRef::Finding(loose)));
    });
}
